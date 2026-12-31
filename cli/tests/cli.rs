// SPDX-License-Identifier: MIT

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_cargo-devosd")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("cli crate lives under repo root")
        .to_path_buf()
}

fn run_in(dir: &Path, args: &[&str]) -> Output {
    run_in_env(dir, args, &[])
}

fn run_in_env(dir: &Path, args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new(bin());
    command.args(args).current_dir(dir);
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("failed to run cargo-devosd")
}

fn valid_manifest() -> Value {
    json!({
        "id": "demo",
        "name": "Demo",
        "version": "1.0.0",
        "apiVersion": "^2.0.0",
        "description": "Demo plugin",
        "author": "tester",
        "license": "MIT",
        "homepage": "https://example.com/demo",
        "runtime": "wasm",
        "entry": "plugin.wasm",
        "capabilities": { "http": ["api.example.com"], "secrets": ["api_token"] },
        "settings": [
            { "key": "api_token", "label": "Token", "type": "secret", "required": true },
            { "key": "user", "label": "User", "type": "string", "default": "me" }
        ],
        "section": { "title": "Demo", "maxRows": 5 }
    })
}

#[test]
fn help_and_version() {
    let dir = repo_root();
    let out = run_in(&dir, &["--help"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("cargo devosd build"));
    assert!(text.contains("cargo devosd validate"));
    assert!(text.contains("cargo devosd new"));

    // Cargo passes the subcommand name as the first argument to external subcommands.
    let out = run_in(&dir, &["devosd", "--help"]);
    assert!(out.status.success());

    let out = run_in(&dir, &["--version"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("cargo-devosd"));
}

#[test]
fn validate_accepts_valid_manifest() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("manifest.json");
    std::fs::write(&path, serde_json::to_string_pretty(&valid_manifest()).unwrap()).unwrap();
    let out = run_in(temp.path(), &["validate", path.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("manifest is valid"));
}

#[test]
fn validate_rejects_invalid_manifests_with_clear_errors() {
    let temp = tempfile::tempdir().unwrap();
    let cases: Vec<(&str, Box<dyn Fn(&mut Value)>, &str)> = vec![
        (
            "invalid apiVersion",
            Box::new(|m| m["apiVersion"] = json!("not-a-range")),
            "apiVersion 'not-a-range' is not a valid SemVer range",
        ),
        (
            "incompatible apiVersion",
            Box::new(|m| m["apiVersion"] = json!("^1.0.0")),
            "not compatible with DevOsd plugin ABI 2.0.0",
        ),
        (
            "secret with default",
            Box::new(|m| m["settings"][0]["default"] = json!("nope")),
            "secret fields must not have a default",
        ),
        (
            "legacy refreshSeconds",
            Box::new(|m| m["refreshSeconds"] = json!(60)),
            "refreshSeconds is not supported in Manifest v2",
        ),
        (
            "web http capability",
            Box::new(|m| {
                m["runtime"] = json!("web");
                m["entry"] = json!("web/index.html");
                m["section"] = json!({ "title": "Demo", "height": 480 });
            }),
            "http",
        ),
        (
            "duplicate setting key",
            Box::new(|m| m["settings"][1]["key"] = json!("api_token")),
            "duplicate setting key 'api_token'",
        ),
        (
            "unknown field",
            Box::new(|m| m["mystery"] = json!(true)),
            "mystery",
        ),
        (
            "bad id",
            Box::new(|m| m["id"] = json!("Bad_Id")),
            "id",
        ),
        (
            "invalid wasm settingsEntry",
            Box::new(|m| m["settingsEntry"] = json!("web/../settings.html")),
            "settingsEntry",
        ),
    ];
    for (name, mutate, expected) in cases {
        let mut manifest = valid_manifest();
        mutate(&mut manifest);
        let path = temp.path().join(format!(
            "{}.json",
            name.replace([' ', '/'], "_")
        ));
        std::fs::write(&path, serde_json::to_string_pretty(&manifest).unwrap()).unwrap();
        let out = run_in(temp.path(), &["validate", path.to_str().unwrap()]);
        assert!(!out.status.success(), "case '{name}' should fail validation");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(expected),
            "case '{name}': expected stderr to contain {expected:?}, got:\n{stderr}"
        );
    }
}

#[test]
fn validate_accepts_valid_web_manifest() {
    let temp = tempfile::tempdir().unwrap();
    let manifest = json!({
        "id": "web-demo",
        "name": "Web Demo",
        "version": "1.0.0",
        "apiVersion": "^2.0.0",
        "description": "Web plugin",
        "author": "tester",
        "license": "MIT",
        "homepage": "https://example.com/web-demo",
        "runtime": "web",
        "entry": "web/index.html",
        "settingsEntry": "web/settings.html",
        "capabilities": { "secrets": ["api_token"] },
        "settings": [
            { "key": "api_token", "label": "Token", "type": "secret", "required": true }
        ],
        "section": { "title": "Web Demo", "height": 480 }
    });
    let path = temp.path().join("web-manifest.json");
    std::fs::write(&path, serde_json::to_string_pretty(&manifest).unwrap()).unwrap();
    let out = run_in(temp.path(), &["validate", path.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn validate_accepts_wasm_manifest_with_settings_entry() {
    let temp = tempfile::tempdir().unwrap();
    let manifest = json!({
        "id": "wasm-demo",
        "name": "WASM Demo",
        "version": "1.0.0",
        "apiVersion": "^2.0.0",
        "description": "WASM plugin with custom settings page",
        "author": "tester",
        "license": "MIT",
        "homepage": "https://example.com/wasm-demo",
        "runtime": "wasm",
        "entry": "plugin.wasm",
        "settingsEntry": "web/settings.html",
        "capabilities": { "http": ["api.example.com"], "secrets": ["api_token"] },
        "settings": [
            { "key": "api_token", "label": "Token", "type": "secret", "required": true }
        ],
        "section": { "title": "WASM Demo", "maxRows": 5 }
    });
    let path = temp.path().join("wasm-settings-manifest.json");
    std::fs::write(&path, serde_json::to_string_pretty(&manifest).unwrap()).unwrap();
    let out = run_in(temp.path(), &["validate", path.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn validate_rejects_duplicate_json_object_keys() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("duplicate-key.json");
    let text = serde_json::to_string_pretty(&valid_manifest()).unwrap();
    let duplicate = text.replacen('{', "{\n  \"id\": \"duplicate\",", 1);
    std::fs::write(&path, duplicate).unwrap();
    let out = run_in(temp.path(), &["validate", path.to_str().unwrap()]);
    assert!(!out.status.success(), "duplicate key manifest must be rejected");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("duplicate JSON key 'id'"),
        "unexpected stderr:\n{stderr}"
    );
}

#[test]
fn builds_hello_example() {
    let example = repo_root().join("examples").join("hello");
    let out = run_in(
        &repo_root(),
        &["build", "--path", example.to_str().unwrap()],
    );
    assert!(
        out.status.success(),
        "build failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let wasm = std::fs::read(example.join("dist").join("plugin.wasm")).unwrap();
    assert!(wasm.len() > 8);
    assert_eq!(&wasm[..4], b"\0asm");
    assert_eq!(&wasm[4..8], &[1, 0, 0, 0]);

    let manifest_path = example.join("dist").join("devosd-plugin.json");
    let text = std::fs::read_to_string(&manifest_path).unwrap();
    let manifest = cargo_devosd::validate::validate_manifest_str(&text).unwrap();
    assert_eq!(manifest["id"], "hello");
    assert_eq!(manifest["runtime"], "wasm");
    assert_eq!(manifest["entry"], "plugin.wasm");
    assert_eq!(manifest["apiVersion"], "^2.0.0");
    assert!(manifest.get("refreshSeconds").is_none());
    assert!(manifest.get("settingsEntry").is_none());
    assert_eq!(
        manifest["capabilities"]["http"],
        json!(["api.github.com"])
    );
    assert_eq!(
        manifest["capabilities"]["secrets"],
        json!(["api_token"])
    );
    assert_eq!(
        manifest["section"],
        json!({ "title": "Hello DevOsd", "maxRows": 6 })
    );
    let settings = manifest["settings"].as_array().unwrap();
    let types: Vec<&str> = settings
        .iter()
        .map(|s| s["type"].as_str().unwrap())
        .collect();
    assert!(types.contains(&"secret"));
    assert!(types.contains(&"string"));
    assert!(types.contains(&"select"));
    let secret = settings
        .iter()
        .find(|s| s["type"] == "secret")
        .expect("secret setting");
    assert!(secret.get("default").is_none());

    // The CLI's own validate subcommand accepts the generated manifest.
    let out = run_in(&repo_root(), &["validate", manifest_path.to_str().unwrap()]);
    assert!(out.status.success());
}

#[test]
fn build_rejects_invalid_api_version_range_from_plugin() {
    let temp = tempfile::tempdir().unwrap();
    let sdk = repo_root();
    let out = run_in(
        temp.path(),
        &["new", "bad-api", "--sdk-path", sdk.to_str().unwrap()],
    );
    assert!(
        out.status.success(),
        "new failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let project = temp.path().join("bad-api");
    let lib_path = project.join("src").join("lib.rs");
    let original = std::fs::read_to_string(&lib_path).unwrap();
    assert!(original.contains("api_version = \"^2.0.0\""));
    std::fs::write(
        &lib_path,
        original.replace("api_version = \"^2.0.0\"", "api_version = \"not-a-range\""),
    )
    .unwrap();

    let out = run_in(
        temp.path(),
        &["build", "--path", project.to_str().unwrap()],
    );
    assert!(!out.status.success(), "build should reject invalid apiVersion");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("apiVersion 'not-a-range' is not a valid SemVer range"),
        "unexpected stderr:\n{stderr}"
    );
    assert!(
        !project.join("dist").join("devosd-plugin.json").exists(),
        "invalid plugin must not be published to dist/"
    );
}

#[test]
fn scaffolds_and_builds_new_plugin() {
    let temp = tempfile::tempdir().unwrap();
    let sdk = repo_root();
    let out = run_in_env(
        temp.path(),
        &[
            "new",
            "test-plugin",
            "--sdk-path",
            sdk.to_str().unwrap(),
        ],
        &[("GIT_AUTHOR_NAME", "John Doe"), ("USERNAME", "jdoe")],
    );
    assert!(
        out.status.success(),
        "new failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let project = temp.path().join("test-plugin");
    assert!(project.join("Cargo.toml").is_file());
    assert!(project.join("src").join("lib.rs").is_file());
    assert!(project.join("README.md").is_file());
    assert!(project.join("rust-toolchain.toml").is_file());
    let cargo_toml = std::fs::read_to_string(project.join("Cargo.toml")).unwrap();
    assert!(cargo_toml.contains("dev-osd-plugin-sdk"));
    assert!(!cargo_toml.contains("__PLUGIN_ID__"));
    assert!(!cargo_toml.contains("__SDK_DEPENDENCY__"));
    let lib_rs = std::fs::read_to_string(project.join("src").join("lib.rs")).unwrap();
    assert!(!lib_rs.contains("__PLUGIN_"));

    let out = run_in(
        temp.path(),
        &["build", "--path", project.to_str().unwrap()],
    );
    assert!(
        out.status.success(),
        "build failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let wasm = std::fs::read(project.join("dist").join("plugin.wasm")).unwrap();
    assert_eq!(&wasm[..4], b"\0asm");
    let manifest_text =
        std::fs::read_to_string(project.join("dist").join("devosd-plugin.json")).unwrap();
    let manifest = cargo_devosd::validate::validate_manifest_str(&manifest_text).unwrap();
    assert_eq!(manifest["id"], "test-plugin");
    assert_eq!(manifest["author"], "John Doe");
    assert_eq!(manifest["runtime"], "wasm");
    assert_eq!(manifest["apiVersion"], "^2.0.0");
    assert_eq!(
        manifest["homepage"],
        "https://github.com/JohnDoe/test-plugin"
    );
    assert_eq!(manifest["settings"][0]["key"], "greeting");

    // Scaffolding into a non-empty directory is refused.
    let out = run_in(
        temp.path(),
        &[
            "init",
            project.to_str().unwrap(),
            "--sdk-path",
            sdk.to_str().unwrap(),
        ],
    );
    assert!(!out.status.success());
}
