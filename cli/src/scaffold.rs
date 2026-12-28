// SPDX-License-Identifier: MIT

//! `cargo devosd new` / `cargo devosd init`: scaffold a WASM plugin project from
//! `templates/minimal` (embedded into the CLI binary so installed binaries work anywhere). Static
//! web plugins use `templates/web/` instead and need no build step.

use std::path::{Path, PathBuf};

const TEMPLATE_FILES: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        include_str!("../../templates/minimal/Cargo.toml"),
    ),
    (
        "src/lib.rs",
        include_str!("../../templates/minimal/src/lib.rs"),
    ),
    ("README.md", include_str!("../../templates/minimal/README.md")),
    (
        ".gitignore",
        include_str!("../../templates/minimal/.gitignore"),
    ),
    (
        "rust-toolchain.toml",
        include_str!("../../templates/minimal/rust-toolchain.toml"),
    ),
];

/// Options for scaffolding a plugin project.
#[derive(Debug, Clone)]
pub struct ScaffoldOptions {
    /// Target directory (created by `new`, must be empty/non-existent for `init`).
    pub dir: PathBuf,
    /// Requested plugin name (normalized to lowercase kebab-case).
    pub name: String,
    /// Optional local path to the SDK repository instead of the GitHub git dependency.
    pub sdk_path: Option<PathBuf>,
    /// Create the target directory (true for `new`, false for `init` into an existing dir).
    pub create_dir: bool,
}

/// Validates and normalizes a plugin name to lowercase kebab-case.
pub fn normalize_plugin_id(input: &str) -> Result<String, String> {
    let normalized: String = input
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c
            } else {
                '-'
            }
        })
        .collect();
    let id: String = normalized
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if id.is_empty() || id.len() > 64 {
        return Err(format!(
            "invalid plugin name '{input}': must produce a 1-64 char lowercase kebab-case id"
        ));
    }
    Ok(id)
}

fn display_name(id: &str) -> String {
    id.split('-')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    first.to_ascii_uppercase().to_string() + chars.as_str()
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn sdk_dependency(sdk_path: Option<&Path>) -> Result<String, String> {
    match sdk_path {
        Some(path) => {
            let absolute = if path.is_absolute() {
                path.to_path_buf()
            } else {
                std::env::current_dir()
                    .map_err(|e| format!("failed to get current directory: {e}"))?
                    .join(path)
            };
            let absolute = absolute
                .canonicalize()
                .map_err(|e| format!("SDK path '{}' not found: {e}", path.display()))?;
            let raw = absolute.to_string_lossy().replace('\\', "/");
            let rendered = if let Some(rest) = raw.strip_prefix("//?/UNC/") {
                format!("//{rest}")
            } else if let Some(rest) = raw.strip_prefix("//?/") {
                rest.to_string()
            } else {
                raw
            };
            Ok(format!(
                "{{ package = \"dev-osd-plugin-sdk\", path = \"{}\" }}",
                rendered.replace('"', "\\\"")
            ))
        }
        None => Ok(
            "{ package = \"dev-osd-plugin-sdk\", git = \"https://github.com/milanpasic92/dev-osd-plugin-sdk\" }"
                .to_string(),
        ),
    }
}

fn clean_display_author(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '"' | '\\') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let truncated: String = collapsed.chars().take(100).collect();
    truncated.trim_end().to_string()
}

fn clean_github_owner(raw: &str) -> String {
    let slug: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(39)
        .collect();
    slug.trim_matches('-').to_string()
}

fn author_and_owner(git_author: Option<&str>, username: Option<&str>) -> (String, String) {
    let mut author = clean_display_author(git_author.unwrap_or(""));
    if author.is_empty() {
        author = clean_display_author(username.unwrap_or(""));
    }
    if author.is_empty() {
        author = "your-name".to_string();
    }

    let mut owner = clean_github_owner(git_author.unwrap_or(""));
    if owner.is_empty() {
        owner = clean_github_owner(username.unwrap_or(""));
    }
    if owner.is_empty() {
        owner = "your-handle".to_string();
    }

    (author, owner)
}

/// Creates the plugin project files.
pub fn scaffold(options: &ScaffoldOptions) -> Result<Vec<PathBuf>, String> {
    let id = normalize_plugin_id(&options.name)?;
    let dir = &options.dir;

    if dir.exists() && dir.read_dir().map_err(|e| format!("failed to read '{}': {e}", dir.display()))?.next().is_some() {
        return Err(format!(
            "target directory '{}' already exists and is not empty",
            dir.display()
        ));
    }
    if !options.create_dir && dir.exists() {
        let is_empty = dir
            .read_dir()
            .map_err(|e| format!("failed to read '{}': {e}", dir.display()))?
            .next()
            .is_none();
        if !is_empty {
            return Err(format!(
                "target directory '{}' is not empty",
                dir.display()
            ));
        }
    }
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("failed to create '{}': {e}", dir.display()))?;

    let git_author = std::env::var("GIT_AUTHOR_NAME").ok();
    let username = std::env::var("USERNAME")
        .ok()
        .or_else(|| std::env::var("USER").ok());
    let (author, owner) = author_and_owner(git_author.as_deref(), username.as_deref());
    let plugin_name = display_name(&id);
    let homepage = format!("https://github.com/{owner}/{id}");
    let sdk_dep = sdk_dependency(options.sdk_path.as_deref())?;

    let replacements: [(&str, &str); 5] = [
        ("__PLUGIN_ID__", &id),
        ("__PLUGIN_NAME__", &plugin_name),
        ("__AUTHOR__", &author),
        ("__HOMEPAGE__", &homepage),
        ("__SDK_DEPENDENCY__", &sdk_dep),
    ];

    let mut written = Vec::new();
    for (relative, template) in TEMPLATE_FILES {
        let mut content = template.to_string();
        for (placeholder, value) in replacements {
            content = content.replace(placeholder, value);
        }
        let path = dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create '{}': {e}", parent.display()))?;
        }
        std::fs::write(&path, content)
            .map_err(|e| format!("failed to write '{}': {e}", path.display()))?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_names_to_kebab_case() {
        assert_eq!(normalize_plugin_id("My_Plugin").unwrap(), "my-plugin");
        assert_eq!(normalize_plugin_id("  hello world ").unwrap(), "hello-world");
        assert_eq!(normalize_plugin_id("already-kebab").unwrap(), "already-kebab");
        assert!(normalize_plugin_id("!!!").is_err());
        assert!(normalize_plugin_id("").is_err());
    }

    #[test]
    fn sanitizes_author_and_github_owner_for_homepage() {
        assert_eq!(
            author_and_owner(Some("John Doe"), Some("jdoe")),
            ("John Doe".to_string(), "JohnDoe".to_string())
        );
        assert_eq!(
            author_and_owner(Some("  John\t\nDoe  "), None),
            ("John Doe".to_string(), "JohnDoe".to_string())
        );
        assert_eq!(
            author_and_owner(Some("Jo\"hn\\Doe\nX"), None),
            ("Jo hn Doe X".to_string(), "JohnDoeX".to_string())
        );
        assert_eq!(
            author_and_owner(Some("!!!"), Some("fallback-user")),
            ("!!!".to_string(), "fallback-user".to_string())
        );
        assert_eq!(
            author_and_owner(None, Some("fallback-user")),
            ("fallback-user".to_string(), "fallback-user".to_string())
        );
        assert_eq!(
            author_and_owner(Some(""), Some("")),
            ("your-name".to_string(), "your-handle".to_string())
        );
    }
}
