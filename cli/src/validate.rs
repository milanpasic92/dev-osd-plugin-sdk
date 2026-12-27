// SPDX-License-Identifier: MIT

//! Manifest validation against the bundled JSON Schema plus ABI-specific rules that JSON Schema
//! cannot express (SemVer range parsing/compatibility, duplicate setting keys, clear error text
//! for common mistakes).

use crate::{ABI_VERSION, SCHEMA_JSON};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::OnceLock;

static SCHEMA_VALUE: OnceLock<Value> = OnceLock::new();

fn schema_value() -> &'static Value {
    SCHEMA_VALUE.get_or_init(|| {
        serde_json::from_str(SCHEMA_JSON).expect("bundled plugin.schema.json is valid JSON")
    })
}

/// Parses and validates a manifest JSON string.
pub fn validate_manifest_str(text: &str) -> Result<Value, Vec<String>> {
    // Tolerate a UTF-8 BOM (e.g. files saved by Windows PowerShell).
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let value: Value = serde_json::from_str(text)
        .map_err(|e| vec![format!("invalid JSON: {e}")])?;
    validate_manifest(&value)?;
    Ok(value)
}

/// Validates a parsed manifest value against the schema and ABI-specific rules.
pub fn validate_manifest(value: &Value) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    abi_checks(value, &mut errors);
    schema_checks(value, &mut errors);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn abi_checks(value: &Value, errors: &mut Vec<String>) {
    let Some(object) = value.as_object() else {
        errors.push("manifest must be a JSON object".to_string());
        return;
    };

    match object.get("apiVersion").and_then(Value::as_str) {
        Some(api_version) => match node_semver::Range::parse(api_version) {
            Err(err) => errors.push(format!(
                "apiVersion '{api_version}' is not a valid SemVer range: {err}"
            )),
            Ok(range) => match node_semver::Version::parse(ABI_VERSION) {
                Ok(host) => {
                    if !range.satisfies(&host) {
                        errors.push(format!(
                            "apiVersion '{api_version}' is not compatible with DevOsd plugin ABI {ABI_VERSION}"
                        ));
                    }
                }
                Err(err) => errors.push(format!("internal error parsing host ABI version: {err}")),
            },
        },
        None if !object.contains_key("apiVersion") => {
            errors.push("apiVersion is required (e.g. \"^1.0.0\")".to_string());
        }
        None => errors.push("apiVersion must be a string".to_string()),
    }

    if let Some(version) = object.get("version") {
        match version.as_str() {
            Some(text) => {
                if let Err(err) = node_semver::Version::parse(text) {
                    errors.push(format!(
                        "version '{text}' is not valid SemVer 2.0.0: {err}"
                    ));
                }
            }
            None => errors.push("version must be a string".to_string()),
        }
    }

    if let Some(refresh) = object.get("refreshSeconds") {
        match refresh.as_i64() {
            Some(seconds) if seconds < 10 => {
                errors.push(format!(
                    "refreshSeconds must be >= 10 (got {seconds})"
                ));
            }
            Some(_) => {}
            None => errors.push(format!(
                "refreshSeconds must be an integer >= 10 (got {refresh})"
            )),
        }
    }

    if let Some(settings) = object.get("settings") {
        if let Some(items) = settings.as_array() {
            let mut seen = HashSet::new();
            for item in items {
                if let Some(field) = item.as_object() {
                    let key = field.get("key").and_then(Value::as_str);
                    if let Some(key) = key {
                        if !seen.insert(key.to_string()) {
                            errors.push(format!("duplicate setting key '{key}'"));
                        }
                    }
                    if field.get("type").and_then(Value::as_str) == Some("secret")
                        && field.contains_key("default")
                    {
                        errors.push(format!(
                            "setting '{}': secret fields must not have a default",
                            key.unwrap_or("<unknown>")
                        ));
                    }
                }
            }
        }
    }

    if let Some(capabilities) = object.get("capabilities").and_then(Value::as_object) {
        for name in ["http", "secrets"] {
            if let Some(items) = capabilities.get(name).and_then(Value::as_array) {
                let mut seen = HashSet::new();
                for item in items {
                    if let Some(text) = item.as_str() {
                        if !seen.insert(text.to_string()) {
                            errors.push(format!("duplicate capability in capabilities.{name}: '{text}'"));
                        }
                    }
                }
            }
        }
    }
}

fn schema_checks(value: &Value, errors: &mut Vec<String>) {
    let schema = schema_value();
    let validator = match jsonschema::validator_for(schema) {
        Ok(validator) => validator,
        Err(err) => {
            errors.push(format!("internal error: bundled schema is invalid: {err}"));
            return;
        }
    };
    for error in validator.iter_errors(value) {
        let path = error.instance_path().to_string();
        if path.is_empty() {
            errors.push(error.to_string());
        } else {
            errors.push(format!("{error} (at {path})"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid_manifest() -> Value {
        json!({
            "id": "demo",
            "name": "Demo",
            "version": "1.0.0",
            "apiVersion": "^1.0.0",
            "description": "Demo plugin",
            "author": "tester",
            "license": "MIT",
            "homepage": "https://example.com/demo",
            "entry": "plugin.wasm",
            "refreshSeconds": 60,
            "capabilities": { "http": ["api.example.com"], "secrets": ["api_token"] },
            "settings": [
                { "key": "api_token", "label": "Token", "type": "secret", "required": true },
                { "key": "user", "label": "User", "type": "string", "default": "me" }
            ],
            "section": { "title": "Demo", "maxRows": 5 }
        })
    }

    #[test]
    fn accepts_valid_manifest() {
        validate_manifest(&valid_manifest()).unwrap();
    }

    #[test]
    fn accepts_manifest_with_utf8_bom() {
        let text = format!("\u{feff}{}", valid_manifest());
        validate_manifest_str(&text).unwrap();
    }

    #[test]
    fn rejects_invalid_api_version() {
        let mut m = valid_manifest();
        m["apiVersion"] = json!("not-a-range");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("not a valid SemVer range")));
    }

    #[test]
    fn rejects_incompatible_api_version() {
        let mut m = valid_manifest();
        m["apiVersion"] = json!("^2.0.0");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("not compatible")));
    }

    #[test]
    fn rejects_secret_default() {
        let mut m = valid_manifest();
        m["settings"][0]["default"] = json!("oops");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.contains("secret fields must not have a default")));
    }

    #[test]
    fn rejects_low_or_non_integer_refresh_seconds() {
        let mut m = valid_manifest();
        m["refreshSeconds"] = json!(5);
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("refreshSeconds must be >= 10")));

        m["refreshSeconds"] = json!(12.5);
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.contains("refreshSeconds must be an integer")));
    }

    #[test]
    fn rejects_duplicate_setting_keys() {
        let mut m = valid_manifest();
        m["settings"][1]["key"] = json!("api_token");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.contains("duplicate setting key 'api_token'")));
    }

    #[test]
    fn rejects_unknown_field_and_bad_id() {
        let mut m = valid_manifest();
        m["unexpected"] = json!(true);
        m["id"] = json!("Bad_ID");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("unexpected")));
        assert!(errs.iter().any(|e| e.contains("id")));
    }
}
