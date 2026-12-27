// SPDX-License-Identifier: MIT

//! Settings schema types. Plugin authors normally declare settings inside
//! `#[devosd::plugin(settings = [ ... ])]`; the macro generates the manifest JSON. The types
//! here mirror the manifest schema for documentation, tooling and tests.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Supported setting field types (ABI v1 manifest).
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingField {
    /// Stable setting key (unique in the manifest).
    pub key: String,
    /// UI label.
    pub label: String,
    /// Field type.
    #[serde(rename = "type")]
    pub ty: SettingType,
    /// Whether the host requires a value before invoking the plugin.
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

    /// Sets select/multiselect options.
    pub fn with_options(mut self, options: Vec<SettingOption>) -> Self {
        self.options = Some(options);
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

    /// Validates the field against the manifest rules that can be checked locally.
    pub fn validate(&self) -> Result<(), String> {
        if self.key.is_empty()
            || self.key.len() > 64
            || !is_setting_key(&self.key)
        {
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
        }
        Ok(())
    }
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
        let field = SettingField::new("token", "Token", SettingType::Secret)
            .with_default("oops");
        let err = field.validate().unwrap_err();
        assert!(err.contains("secret fields must not have a default"));
    }

    #[test]
    fn rejects_mismatched_default_and_bad_options() {
        let field = SettingField::new("n", "N", SettingType::Number).with_default("x");
        assert!(field.validate().unwrap_err().contains("default value does not match"));
        let field = SettingField::new("s", "S", SettingType::Select);
        assert!(field.validate().unwrap_err().contains("require non-empty options"));
        let field = SettingField::new("s", "S", SettingType::String)
            .with_options(vec![SettingOption::new("a", "A")]);
        assert!(field.validate().unwrap_err().contains("only allowed"));
    }
}
