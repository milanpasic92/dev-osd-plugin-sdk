// SPDX-License-Identifier: MIT

//! Shared Manifest v2 settings types and validation.
//!
//! This crate is an implementation detail shared by the SDK crate (which re-exports the types)
//! and the `#[devosd::plugin]` proc macro, so compile-time validation and the public
//! [`SettingField::validate`] helper enforce exactly the same rules.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Supported setting field types (plugin model v2 Manifest v2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingType {
    /// Single-line text.
    String,
    /// Secret value (Credential Manager; never in input JSON).
    Secret,
    /// Boolean toggle.
    Bool,
    /// JSON number (`f64`).
    Number,
    /// One value from `options`.
    Select,
    /// Array of values from `options`.
    Multiselect,
    /// Free-form array of strings.
    List,
}

impl SettingType {
    /// Wire name (`string`, `secret`, `bool`, `number`, `select`, `multiselect`, `list`).
    pub fn as_str(self) -> &'static str {
        match self {
            SettingType::String => "string",
            SettingType::Secret => "secret",
            SettingType::Bool => "bool",
            SettingType::Number => "number",
            SettingType::Select => "select",
            SettingType::Multiselect => "multiselect",
            SettingType::List => "list",
        }
    }
}

/// One allowed option of a `select` or `multiselect` field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingOption {
    /// Stored value.
    pub value: String,
    /// UI label.
    pub label: String,
}

impl SettingOption {
    /// Creates an option.
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// A settings field definition in the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingField {
    /// Stable setting key (unique in the manifest).
    pub key: String,
    /// UI label.
    pub label: String,
    /// Field type.
    #[serde(rename = "type")]
    pub ty: SettingType,
    /// Whether the host requires a value before invoking the plugin.
    #[serde(default)]
    pub required: bool,
    /// Default value (must match the field type; forbidden for `secret`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    /// Options (required for `select`/`multiselect`, forbidden otherwise).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<SettingOption>>,
    /// Helper text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Placeholder for text/secret inputs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
}

impl SettingField {
    /// Creates a field with the minimum required information.
    pub fn new(key: impl Into<String>, label: impl Into<String>, ty: SettingType) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            ty,
            required: false,
            default: None,
            options: None,
            description: None,
            placeholder: None,
        }
    }

    /// Marks the field as required.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    /// Sets the default value.
    pub fn with_default(mut self, value: impl Into<Value>) -> Self {
        self.default = Some(value.into());
        self
    }

    /// Sets select/multiselect options, replacing any existing list.
    pub fn with_options(mut self, options: Vec<SettingOption>) -> Self {
        self.options = Some(options);
        self
    }

    /// Appends one option (for `select`/`multiselect` fields).
    pub fn with_option(mut self, value: impl Into<String>, label: impl Into<String>) -> Self {
        self.options
            .get_or_insert_with(Vec::new)
            .push(SettingOption::new(value, label));
        self
    }

    /// Sets the helper description.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the input placeholder.
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Validates the field against the manifest rules.
    ///
    /// This is the single validation implementation used both at runtime/SDK level and by the
    /// `#[devosd::plugin]` macro at compile time.
    pub fn validate(&self) -> Result<(), String> {
        if self.key.is_empty() || self.key.chars().count() > 64 || !is_setting_key(&self.key) {
            return Err(format!(
                "setting '{}': key must match ^[a-z0-9][a-z0-9_-]*$ and be 1-64 chars",
                self.key
            ));
        }
        if self.label.is_empty() || self.label.chars().count() > 120 {
            return Err(format!(
                "setting '{}': label must be 1-120 chars",
                self.key
            ));
        }
        if let Some(description) = &self.description {
            if description.chars().count() > 500 {
                return Err(format!(
                    "setting '{}': description must be at most 500 characters",
                    self.key
                ));
            }
        }
        if let Some(placeholder) = &self.placeholder {
            if placeholder.chars().count() > 120 {
                return Err(format!(
                    "setting '{}': placeholder must be at most 120 characters",
                    self.key
                ));
            }
            if !matches!(self.ty, SettingType::String | SettingType::Secret) {
                return Err(format!(
                    "setting '{}': placeholder is only allowed for string/secret fields",
                    self.key
                ));
            }
        }
        if self.ty == SettingType::Secret && self.default.is_some() {
            return Err(format!(
                "setting '{}': secret fields must not have a default",
                self.key
            ));
        }
        let expects_options = matches!(self.ty, SettingType::Select | SettingType::Multiselect);
        match (&self.options, expects_options) {
            (None, true) => {
                return Err(format!(
                    "setting '{}': {} fields require non-empty options",
                    self.key,
                    self.ty.as_str()
                ));
            }
            (Some(options), true) if options.is_empty() => {
                return Err(format!(
                    "setting '{}': {} fields require non-empty options",
                    self.key,
                    self.ty.as_str()
                ));
            }
            (Some(_), false) => {
                return Err(format!(
                    "setting '{}': options are only allowed for select/multiselect fields",
                    self.key
                ));
            }
            _ => {}
        }
        if let Some(options) = &self.options {
            let mut seen_values = std::collections::BTreeSet::new();
            for option in options {
                let value_len = option.value.chars().count();
                let label_len = option.label.chars().count();
                if value_len == 0
                    || value_len > 120
                    || label_len == 0
                    || label_len > 120
                {
                    return Err(format!(
                        "setting '{}': option value and label must be 1-120 characters",
                        self.key
                    ));
                }
                if !seen_values.insert(option.value.as_str()) {
                    return Err(format!(
                        "setting '{}': duplicate option value '{}'",
                        self.key, option.value
                    ));
                }
            }
        }
        if let Some(default) = &self.default {
            let type_ok = match self.ty {
                SettingType::String | SettingType::Select => default.is_string(),
                SettingType::Bool => default.is_boolean(),
                SettingType::Number => default.is_number(),
                SettingType::Multiselect | SettingType::List => default
                    .as_array()
                    .is_some_and(|items| items.iter().all(Value::is_string)),
                SettingType::Secret => false,
            };
            if !type_ok {
                return Err(format!(
                    "setting '{}': default value does not match type {}",
                    self.key,
                    self.ty.as_str()
                ));
            }
            let option_values: Vec<&str> = self
                .options
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .map(|option| option.value.as_str())
                .collect();
            match self.ty {
                SettingType::Select => {
                    let value = default.as_str().expect("string default checked above");
                    if !option_values.contains(&value) {
                        return Err(format!(
                            "setting '{}': default '{}' is not one of the select options",
                            self.key, value
                        ));
                    }
                }
                SettingType::Multiselect => {
                    let mut seen = std::collections::BTreeSet::new();
                    for item in default
                        .as_array()
                        .expect("array default checked above")
                    {
                        let value = item.as_str().expect("string array items checked above");
                        if !option_values.contains(&value) {
                            return Err(format!(
                                "setting '{}': default '{}' is not one of the multiselect options",
                                self.key, value
                            ));
                        }
                        if !seen.insert(value) {
                            return Err(format!(
                                "setting '{}': default contains duplicate value '{}'",
                                self.key, value
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Maximum length of a manifest `settingsEntry` relative path in UTF-8 bytes.
pub const MAX_SETTINGS_ENTRY_BYTES: usize = 240;

/// Validates a manifest `settingsEntry` path against the shared Manifest v2 rules (both runtimes).
///
/// `entry` is the manifest entry file (`"plugin.wasm"` for wasm, `"web/index.html"` for web).
/// Rules mirror the host validator and `schema/plugin.schema.json`: relative path under `web/`,
/// ending in `.html`, at most 240 UTF-8 bytes, ASCII path characters, no traversal/empty/hidden
/// or Windows-reserved segments, no trailing dot/space, no backslash, NUL or colon, and differing
/// from `entry`.
pub fn validate_settings_entry(text: &str, entry: &str) -> Result<(), String> {
    if text.is_empty() {
        return Err(String::from("manifest 'settingsEntry' must not be empty"));
    }
    if text.len() > MAX_SETTINGS_ENTRY_BYTES {
        return Err(format!(
            "manifest 'settingsEntry' path exceeds {MAX_SETTINGS_ENTRY_BYTES} bytes (got {} bytes)",
            text.len()
        ));
    }
    if text.contains('\0') {
        return Err(String::from("manifest 'settingsEntry' must not contain NUL"));
    }
    if text.contains('\\') {
        return Err(String::from(
            "manifest 'settingsEntry' must use '/' separators (no backslashes)",
        ));
    }
    if !text.starts_with("web/") {
        return Err(format!(
            "manifest 'settingsEntry' must be a path under \"web/\" (got {text:?})"
        ));
    }
    if !text.ends_with(".html") {
        return Err(format!(
            "manifest 'settingsEntry' must end in .html (got {text:?})"
        ));
    }
    if text == entry {
        return Err(String::from(
            "manifest 'settingsEntry' must differ from 'entry'",
        ));
    }
    for segment in text.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(format!(
                "manifest 'settingsEntry' {text:?} contains a traversal or empty path segment"
            ));
        }
        if segment.starts_with('.') {
            return Err(format!(
                "manifest 'settingsEntry' {text:?} contains a hidden path segment"
            ));
        }
        if segment.ends_with('.') || segment.ends_with(' ') {
            return Err(format!(
                "manifest 'settingsEntry' {text:?} contains a segment with a trailing dot or space"
            ));
        }
        if segment.contains(':') {
            return Err(format!(
                "manifest 'settingsEntry' {text:?} must not contain a drive or colon"
            ));
        }
        if segment.chars().any(|ch| {
            !ch.is_ascii()
                || ch.is_control()
                || matches!(ch, '<' | '>' | '"' | '|' | '?' | '*')
        }) {
            return Err(format!(
                "manifest 'settingsEntry' {text:?} contains invalid path characters"
            ));
        }
        if is_reserved_windows_name(segment) {
            return Err(format!(
                "manifest 'settingsEntry' {text:?} uses a reserved Windows device name"
            ));
        }
    }
    Ok(())
}

fn is_reserved_windows_name(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or(component);
    let upper = stem.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit()
            && upper.as_bytes()[3] != b'0')
}

fn is_setting_key(value: &str) -> bool {
    let mut chars = value.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_all_seven_setting_types() {
        let fields = vec![
            SettingField::new("name", "Name", SettingType::String)
                .required()
                .with_default("me")
                .with_description("Your name")
                .with_placeholder("e.g. Ada"),
            SettingField::new("token", "Token", SettingType::Secret)
                .required()
                .with_placeholder("secret"),
            SettingField::new("enabled", "Enabled", SettingType::Bool).with_default(false),
            SettingField::new("limit", "Limit", SettingType::Number).with_default(5),
            SettingField::new("mode", "Mode", SettingType::Select)
                .with_default("a")
                .with_options(vec![
                    SettingOption::new("a", "Option A"),
                    SettingOption::new("b", "Option B"),
                ]),
            SettingField::new("fields", "Fields", SettingType::Multiselect)
                .with_default(json!(["a"]))
                .with_options(vec![
                    SettingOption::new("a", "A"),
                    SettingOption::new("b", "B"),
                ]),
            SettingField::new("tags", "Tags", SettingType::List).with_default(json!(["x"])),
        ];
        for field in &fields {
            field.validate().unwrap();
        }
        let value = serde_json::to_value(&fields).unwrap();
        let types: Vec<&str> = value
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["type"].as_str().unwrap())
            .collect();
        assert_eq!(
            types,
            [
                "string",
                "secret",
                "bool",
                "number",
                "select",
                "multiselect",
                "list"
            ]
        );
        assert_eq!(value[0]["default"], json!("me"));
        assert_eq!(value[1]["required"], json!(true));
        assert!(value[1].get("default").is_none());
        assert_eq!(value[2]["default"], json!(false));
        assert_eq!(value[3]["default"], json!(5));
        assert_eq!(value[4]["options"][1]["label"], json!("Option B"));
        assert_eq!(value[5]["default"], json!(["a"]));
        assert_eq!(value[6]["default"], json!(["x"]));
    }

    #[test]
    fn secret_with_default_is_rejected() {
        let field =
            SettingField::new("token", "Token", SettingType::Secret).with_default("oops");
        let err = field.validate().unwrap_err();
        assert!(err.contains("secret fields must not have a default"));
    }

    #[test]
    fn rejects_mismatched_default_and_bad_options() {
        let field = SettingField::new("n", "N", SettingType::Number).with_default("x");
        assert!(field
            .validate()
            .unwrap_err()
            .contains("default value does not match"));
        let field = SettingField::new("s", "S", SettingType::Select);
        assert!(field
            .validate()
            .unwrap_err()
            .contains("require non-empty options"));
        let field = SettingField::new("s", "S", SettingType::String)
            .with_options(vec![SettingOption::new("a", "A")]);
        assert!(field.validate().unwrap_err().contains("only allowed"));
    }

    #[test]
    fn enforces_option_lengths_and_default_membership() {
        let long = "x".repeat(121);
        let field = SettingField::new("mode", "Mode", SettingType::Select)
            .with_default("a")
            .with_options(vec![SettingOption::new(long, "A")]);
        assert_eq!(
            field.validate().unwrap_err(),
            "setting 'mode': option value and label must be 1-120 characters"
        );

        let field = SettingField::new("mode", "Mode", SettingType::Select)
            .with_default("closed")
            .with_options(vec![SettingOption::new("open", "Open")]);
        assert_eq!(
            field.validate().unwrap_err(),
            "setting 'mode': default 'closed' is not one of the select options"
        );

        let field = SettingField::new("fields", "Fields", SettingType::Multiselect)
            .with_default(json!(["due", "missing"]))
            .with_options(vec![
                SettingOption::new("due", "Due"),
                SettingOption::new("priority", "Priority"),
            ]);
        assert_eq!(
            field.validate().unwrap_err(),
            "setting 'fields': default 'missing' is not one of the multiselect options"
        );
    }

    #[test]
    fn validates_settings_entry_paths_for_both_runtimes() {
        validate_settings_entry("web/settings.html", "web/index.html").unwrap();
        validate_settings_entry("web/settings.html", "plugin.wasm").unwrap();
        validate_settings_entry("web/pages/settings.html", "web/index.html").unwrap();
        validate_settings_entry("web/a.b-c_d.html", "plugin.wasm").unwrap();
        validate_settings_entry("web/index.html", "plugin.wasm").unwrap();
        assert!(
            validate_settings_entry("web/index.html", "web/index.html")
                .unwrap_err()
                .contains("must differ from 'entry'")
        );

        for (path, needle) in [
            ("", "must not be empty"),
            ("web/settings.htm", "must end in .html"),
            ("settings.html", "path under \"web/\""),
            ("web/../settings.html", "traversal"),
            ("web//settings.html", "traversal or empty"),
            ("web/.hidden.html", "hidden path segment"),
            ("web/sub/.hidden/settings.html", "hidden path segment"),
            ("web/settings /page.html", "trailing dot or space"),
            ("web/settings./page.html", "trailing dot or space"),
            ("web/settings.html.", "must end in .html"),
            ("web/CON.html", "reserved Windows device name"),
            ("web/com1/settings.html", "reserved Windows device name"),
            ("web/a:b.html", "must not contain a drive or colon"),
            ("web\\settings.html", "no backslashes"),
            ("web/set<t>.html", "invalid path characters"),
            ("web/settingsé.html", "invalid path characters"),
        ] {
            let err = validate_settings_entry(path, "plugin.wasm").unwrap_err();
            assert!(
                err.contains(needle),
                "path {path:?}: error {err:?} missing {needle:?}"
            );
        }

        let long = format!("web/{}.html", "a".repeat(232));
        assert!(long.len() > MAX_SETTINGS_ENTRY_BYTES);
        assert!(validate_settings_entry(&long, "plugin.wasm")
            .unwrap_err()
            .contains("exceeds"));
        let nul = "web/a\0.html";
        assert!(validate_settings_entry(nul, "plugin.wasm")
            .unwrap_err()
            .contains("NUL"));
    }

    #[test]
    fn enforces_description_placeholder_and_label_limits() {
        let field = SettingField::new("name", "Name", SettingType::String)
            .with_description("d".repeat(501));
        assert!(field.validate().unwrap_err().contains("description"));
        let field = SettingField::new("name", "Name", SettingType::String)
            .with_placeholder("p".repeat(121));
        assert!(field.validate().unwrap_err().contains("placeholder"));
        let field = SettingField::new("enabled", "Enabled", SettingType::Bool)
            .with_placeholder("nope");
        assert!(field.validate().unwrap_err().contains("only allowed"));
        let field = SettingField::new("mode", "Mode", SettingType::Select)
            .with_options(vec![
                SettingOption::new("a", "A"),
                SettingOption::new("a", "B"),
            ]);
        assert!(field.validate().unwrap_err().contains("duplicate option value"));
        let field = SettingField::new("name", "n".repeat(121), SettingType::String);
        assert!(field.validate().unwrap_err().contains("label"));
        let field = SettingField::new("Bad", "Name", SettingType::String);
        assert!(field.validate().unwrap_err().contains("key"));
    }
}
