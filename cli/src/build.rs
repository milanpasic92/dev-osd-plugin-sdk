// SPDX-License-Identifier: MIT

//! `cargo devosd build`: compiles a WASM plugin to `wasm32-unknown-unknown`, extracts the
//! Manifest v2 embedded in the module by `#[devosd::plugin]`, validates it and writes `dist/`.

use crate::validate::validate_manifest;
use crate::{MANIFEST_BEGIN_MARKER, MANIFEST_END_MARKER};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Result of a successful plugin build.
#[derive(Debug)]
pub struct BuildOutput {
    /// Path to `dist/plugin.wasm`.
    pub wasm_path: PathBuf,
    /// Path to `dist/devosd-plugin.json`.
    pub manifest_path: PathBuf,
    /// Parsed and validated manifest.
    pub manifest: Value,
    /// Size of the WASM module in bytes.
    pub wasm_size: usize,
}

/// Builds the plugin crate in `dir` and writes `dist/plugin.wasm` + `dist/devosd-plugin.json`.
pub fn build_plugin(dir: &Path) -> Result<BuildOutput, String> {
    let dir = dir
        .canonicalize()
        .map_err(|e| format!("plugin directory '{}' not found: {e}", dir.display()))?;
    let dir = PathBuf::from(strip_verbatim(&dir.to_string_lossy()));
    if !dir.join("Cargo.toml").is_file() {
        return Err(format!(
            "no Cargo.toml found in '{}' (run inside a plugin crate or pass --path)",
            dir.display()
        ));
    }

    let mut command = Command::new("cargo");
    command
        .args([
            "build",
            "--target",
            "wasm32-unknown-unknown",
            "--release",
            "--message-format=json-render-diagnostics",
        ])
        .current_dir(&dir);
    // When invoked as `cargo devosd build --path <dir>` from another directory, Cargo/rustup
    // exports RUSTUP_TOOLCHAIN for the caller's directory. That would override the plugin's
    // rust-toolchain.toml (which pins Rust + wasm32-unknown-unknown), so let rustup resolve the
    // toolchain from the plugin directory when it has a toolchain file.
    if ["rust-toolchain.toml", "rust-toolchain", ".rust-toolchain.toml", ".rust-toolchain"]
        .iter()
        .any(|name| dir.join(name).is_file())
    {
        command.env_remove("RUSTUP_TOOLCHAIN");
    }
    let output = command
        .output()
        .map_err(|e| format!("failed to run cargo: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut details = String::new();
        for line in stdout.lines() {
            if let Ok(message) = serde_json::from_str::<Value>(line) {
                if message.get("reason").and_then(Value::as_str) == Some("compiler-message") {
                    if let Some(rendered) = message
                        .get("message")
                        .and_then(|m| m.get("rendered"))
                        .and_then(Value::as_str)
                    {
                        details.push_str(rendered);
                    }
                }
            }
        }
        if details.trim().is_empty() {
            details = stderr.to_string();
        }
        return Err(format!(
            "cargo build failed with {}:\n{}",
            output.status,
            details.trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let wasm_path = find_wasm_artifact(&stdout).ok_or_else(|| {
        "cargo build succeeded but no cdylib .wasm artifact was found; is crate-type = [\"cdylib\"] set?".to_string()
    })?;
    let wasm = std::fs::read(&wasm_path)
        .map_err(|e| format!("failed to read '{}': {e}", wasm_path.display()))?;

    if wasm.len() < 8 || &wasm[..4] != b"\0asm" {
        return Err(format!(
            "'{}' is not a valid WASM module (missing \\0asm magic)",
            wasm_path.display()
        ));
    }
    if wasm[4..8] != [1, 0, 0, 0] {
        return Err(format!(
            "'{}' is not a WASM version 1 module",
            wasm_path.display()
        ));
    }

    let manifest_text = extract_manifest(&wasm)?;
    let manifest: Value = serde_json::from_str(&manifest_text).map_err(|e| {
        format!("embedded Manifest v2 in plugin.wasm is not valid JSON: {e}")
    })?;
    validate_manifest(&manifest)
        .map_err(|errors| format!("generated manifest is invalid:\n  - {}", errors.join("\n  - ")))?;

    let dist = dir.join("dist");
    std::fs::create_dir_all(&dist)
        .map_err(|e| format!("failed to create '{}': {e}", dist.display()))?;
    let wasm_out = dist.join("plugin.wasm");
    std::fs::write(&wasm_out, &wasm)
        .map_err(|e| format!("failed to write '{}': {e}", wasm_out.display()))?;
    let manifest_out = dist.join("devosd-plugin.json");
    let pretty = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("failed to serialize manifest: {e}"))?
        + "\n";
    std::fs::write(&manifest_out, pretty)
        .map_err(|e| format!("failed to write '{}': {e}", manifest_out.display()))?;

    Ok(BuildOutput {
        wasm_path: wasm_out,
        manifest_path: manifest_out,
        manifest,
        wasm_size: wasm.len(),
    })
}

fn strip_verbatim(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        path.to_string()
    }
}

fn find_wasm_artifact(stdout: &str) -> Option<PathBuf> {
    let mut found = None;
    for line in stdout.lines() {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if message.get("reason").and_then(Value::as_str) != Some("compiler-artifact") {
            continue;
        }
        let is_cdylib = message
            .get("target")
            .and_then(|t| t.get("kind"))
            .and_then(Value::as_array)
            .is_some_and(|kinds| kinds.iter().any(|k| k.as_str() == Some("cdylib")));
        if !is_cdylib {
            continue;
        }
        if let Some(files) = message.get("filenames").and_then(Value::as_array) {
            for file in files {
                if let Some(path) = file.as_str() {
                    if path.ends_with(".wasm") {
                        found = Some(PathBuf::from(path));
                    }
                }
            }
        }
    }
    found
}

/// Extracts the embedded Manifest v2 JSON from a compiled plugin WASM module.
pub fn extract_manifest(wasm: &[u8]) -> Result<String, String> {
    let mut begins = Vec::new();
    let mut search_from = 0;
    while let Some(offset) = find_subslice(&wasm[search_from..], MANIFEST_BEGIN_MARKER) {
        let position = search_from + offset;
        begins.push(position);
        search_from = position + MANIFEST_BEGIN_MARKER.len();
    }
    if begins.is_empty() {
        return Err(
            "plugin.wasm does not contain an embedded DevOsd Manifest v2; build the plugin with #[devosd::plugin]".to_string(),
        );
    }
    if begins.len() > 1 {
        return Err("plugin.wasm contains multiple embedded DevOsd manifests".to_string());
    }
    let start = begins[0] + MANIFEST_BEGIN_MARKER.len();
    let end_offset = find_subslice(&wasm[start..], MANIFEST_END_MARKER)
        .ok_or_else(|| "embedded DevOsd manifest is not terminated".to_string())?;
    let bytes = &wasm[start..start + end_offset];
    String::from_utf8(bytes.to_vec())
        .map_err(|_| "embedded DevOsd manifest is not valid UTF-8".to_string())
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_manifest_between_markers() {
        let mut wasm = b"\0asm\x01\0\0\0".to_vec();
        wasm.extend_from_slice(MANIFEST_BEGIN_MARKER);
        wasm.extend_from_slice(br#"{"id":"x"}"#);
        wasm.extend_from_slice(MANIFEST_END_MARKER);
        wasm.extend_from_slice(b"tail");
        assert_eq!(extract_manifest(&wasm).unwrap(), r#"{"id":"x"}"#);
    }

    #[test]
    fn rejects_missing_or_truncated_manifest() {
        assert!(extract_manifest(b"\0asm\x01\0\0\0").unwrap_err().contains("does not contain"));
        let mut wasm = MANIFEST_BEGIN_MARKER.to_vec();
        wasm.extend_from_slice(b"{}");
        assert!(extract_manifest(&wasm).unwrap_err().contains("not terminated"));
    }
}
