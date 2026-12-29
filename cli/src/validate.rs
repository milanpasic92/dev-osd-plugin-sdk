// SPDX-License-Identifier: MIT

//! Manifest validation against the bundled Manifest v2 JSON Schema (plugin model v2) plus rules
//! that JSON Schema cannot express (SemVer range parsing/compatibility with host ABI 2.0.0,
//! duplicate setting keys/option values, secret setting keys declared in `capabilities.secrets`
//! and select/multiselect default membership).

use crate::{ABI_VERSION, SCHEMA_JSON};
use dev_osd_plugin_sdk_manifest::validate_settings_entry;
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::fmt;
use std::sync::OnceLock;

static SCHEMA_VALUE: OnceLock<Value> = OnceLock::new();

fn schema_value() -> &'static Value {
    SCHEMA_VALUE.get_or_init(|| {
        serde_json::from_str(SCHEMA_JSON).expect("bundled plugin.schema.json is valid JSON")
    })
}

struct UniqueValue(Value);

impl<'de> Deserialize<'de> for UniqueValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(UniqueValueVisitor)
    }
}

struct UniqueValueVisitor;

impl<'de> Visitor<'de> for UniqueValueVisitor {
    type Value = UniqueValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value without duplicate object keys")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Bool(value)))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Number(value.into())))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Number(value.into())))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        serde_json::Number::from_f64(value)
            .map(|number| UniqueValue(Value::Number(number)))
            .ok_or_else(|| de::Error::custom("invalid non-finite JSON number"))
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::String(value.to_owned())))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::String(value)))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Null))
    }

    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Null))
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element::<UniqueValue>()? {
            items.push(item.0);
        }
        Ok(UniqueValue(Value::Array(items)))
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut object = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if object.contains_key(&key) {
                return Err(de::Error::custom(format!("duplicate JSON key '{key}'")));
            }
            let value = map.next_value::<UniqueValue>()?;
            object.insert(key, value.0);
        }
        Ok(UniqueValue(Value::Object(object)))
    }
}

/// Parses and validates a manifest JSON string.
pub fn validate_manifest_str(text: &str) -> Result<Value, Vec<String>> {
    // Tolerate a UTF-8 BOM (e.g. files saved by Windows PowerShell).
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let UniqueValue(value) = serde_json::from_str::<UniqueValue>(text)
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
                        let mut message = format!(
                            "apiVersion '{api_version}' is not compatible with DevOsd plugin ABI {ABI_VERSION}"
                        );
                        if let Ok(v1) = node_semver::Version::parse("1.0.0") {
                            if range.satisfies(&v1) {
                                message.push_str(" (ABI v1 removed)");
                            }
                        }
                        errors.push(message);
                    }
                }
                Err(err) => errors.push(format!("internal error parsing host ABI version: {err}")),
            },
        },
        None if !object.contains_key("apiVersion") => {
            errors.push("apiVersion is required (e.g. \"^2.0.0\")".to_string());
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

    if object.contains_key("refreshSeconds") {
        errors.push(String::from(
            "refreshSeconds is not supported in Manifest v2; return nextRefreshSeconds from devosd_fetch instead",
        ));
    }

    if let (Some(Value::String(path)), Some(Value::String(entry))) =
        (object.get("settingsEntry"), object.get("entry"))
    {
        if let Err(message) = validate_settings_entry(path, entry) {
            errors.push(message);
        }
    }

    let declared_secrets: Vec<&str> = object
        .get("capabilities")
        .and_then(Value::as_object)
        .and_then(|capabilities| capabilities.get("secrets"))
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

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
                    let field_type = field.get("type").and_then(Value::as_str);
                    if field_type == Some("secret") {
                        if field.contains_key("default") {
                            errors.push(format!(
                                "setting '{}': secret fields must not have a default",
                                key.unwrap_or("<unknown>")
                            ));
                        }
                        if let Some(key) = key {
                            if !declared_secrets.iter().any(|name| *name == key) {
                                errors.push(format!(
                                    "setting '{key}': secret key must be declared in capabilities.secrets"
                                ));
                            }
                        }
                    }
                    let mut option_values: Vec<&str> = Vec::new();
                    if let Some(options) = field.get("options").and_then(Value::as_array) {
                        let mut seen_options = HashSet::new();
                        for option in options {
                            if let Some(value) = option.get("value").and_then(Value::as_str) {
                                if !seen_options.insert(value.to_string()) {
                                    errors.push(format!(
                                        "setting '{}': duplicate option value '{value}'",
                                        key.unwrap_or("<unknown>")
                                    ));
                                }
                                option_values.push(value);
                            }
                        }
                    }
                    if let Some(default) = field.get("default") {
                        match field_type {
                            Some("select") => {
                                if let Some(text) = default.as_str() {
                                    if !option_values.iter().any(|value| *value == text) {
                                        errors.push(format!(
                                            "setting '{}': default '{text}' is not one of the select options",
                                            key.unwrap_or("<unknown>")
                                        ));
                                    }
                                }
                            }
                            Some("multiselect") => {
                                let mut seen_defaults = HashSet::new();
                                if let Some(values) = default.as_array() {
                                    for item in values {
                                        if let Some(text) = item.as_str() {
                                            if !option_values.iter().any(|value| *value == text) {
                                                errors.push(format!(
                                                    "setting '{}': default '{text}' is not one of the multiselect options",
                                                    key.unwrap_or("<unknown>")
                                                ));
                                            }
                                            if !seen_defaults.insert(text.to_string()) {
                                                errors.push(format!(
                                                    "setting '{}': default contains duplicate value '{text}'",
                                                    key.unwrap_or("<unknown>")
                                                ));
                                            }
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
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

    fn valid_web_manifest() -> Value {
        json!({
            "id": "web-demo",
            "name": "Web Demo",
            "version": "1.0.0",
            "apiVersion": "^2.0.0",
            "description": "Web demo plugin",
            "author": "tester",
            "license": "MIT",
            "homepage": "https://example.com/web-demo",
            "runtime": "web",
            "entry": "web/index.html",
            "settingsEntry": "web/settings.html",
            "capabilities": { "secrets": ["api_token"] },
            "settings": [
                { "key": "api_token", "label": "Token", "type": "secret", "required": true },
                {
                    "key": "mode",
                    "label": "Mode",
                    "type": "select",
                    "default": "a",
                    "options": [
                        { "value": "a", "label": "Option A" },
                        { "value": "b", "label": "Option B" }
                    ]
                }
            ],
            "section": { "title": "Web Demo", "height": 480 }
        })
    }

    #[test]
    fn accepts_valid_manifest() {
        validate_manifest(&valid_manifest()).unwrap();
    }

    #[test]
    fn accepts_valid_web_manifest() {
        validate_manifest(&valid_web_manifest()).unwrap();
    }

    #[test]
    fn accepts_wasm_manifest_with_settings_entry() {
        let mut m = valid_manifest();
        m["settingsEntry"] = json!("web/settings.html");
        validate_manifest(&m).unwrap();

        m["settingsEntry"] = json!("web/nested/settings.html");
        validate_manifest(&m).unwrap();

        // For wasm, entry stays "plugin.wasm", so web/index.html differs from entry and is
        // allowed by the schema (only the web runtime's entry is web/index.html).
        m["settingsEntry"] = json!("web/index.html");
        validate_manifest(&m).unwrap();

        m["settingsEntry"] = json!("web/CON.html");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.contains("reserved Windows device name")));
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
    fn rejects_incompatible_api_version_including_removed_v1() {
        let mut m = valid_manifest();
        m["apiVersion"] = json!("^1.0.0");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.contains("not compatible with DevOsd plugin ABI 2.0.0")));
        assert!(errs.iter().any(|e| e.contains("ABI v1 removed")));

        let mut m = valid_manifest();
        m["apiVersion"] = json!(">=3.0.0");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("not compatible")));
    }

    #[test]
    fn rejects_legacy_refresh_seconds_with_a_clear_message() {
        let mut m = valid_manifest();
        m["refreshSeconds"] = json!(60);
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.contains("refreshSeconds is not supported in Manifest v2")));
        assert!(errs
            .iter()
            .any(|e| e.contains("additional properties") || e.contains("refreshSeconds")));
    }

    #[test]
    fn rejects_runtime_specific_manifest_mistakes() {
        let mut m = valid_manifest();
        m.as_object_mut().unwrap().remove("runtime");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("runtime")));

        let mut m = valid_web_manifest();
        m["capabilities"]["http"] = json!(["api.example.com"]);
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("http")));

        let mut m = valid_web_manifest();
        m["section"] = json!({ "title": "Web Demo", "maxRows": 5 });
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("height") || e.contains("maxRows")));

        let mut m = valid_manifest();
        m["settingsEntry"] = json!("web/settings.html");
        validate_manifest(&m).unwrap();

        let mut m = valid_manifest();
        m["settingsEntry"] = json!("web/../settings.html");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("settingsEntry")));

        let mut m = valid_web_manifest();
        m["settingsEntry"] = json!("web/pages/settings.html");
        validate_manifest(&m).unwrap();
    }

    #[test]
    fn rejects_secret_default_and_undeclared_secret_key() {
        let mut m = valid_manifest();
        m["settings"][0]["default"] = json!("oops");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.contains("secret fields must not have a default")));

        let mut m = valid_manifest();
        m["settings"][1] = json!({ "key": "other_secret", "label": "Other", "type": "secret" });
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.contains("must be declared in capabilities.secrets")));
    }

    #[test]
    fn rejects_bad_options_defaults_and_placeholder() {
        let mut m = valid_web_manifest();
        m["settings"][1]["options"] = json!([
            { "value": "a", "label": "A" },
            { "value": "a", "label": "Duplicate A" }
        ]);
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("duplicate option value")));

        let mut m = valid_web_manifest();
        m["settings"][1]["default"] = json!("closed");
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.contains("not one of the select options")));

        let mut m = valid_manifest();
        m["settings"][1] = json!({
            "key": "count",
            "label": "Count",
            "type": "number",
            "default": 5.0,
            "placeholder": "nope"
        });
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("placeholder") || e.contains("additional")));

        let mut m = valid_manifest();
        m["settings"][1] = json!({ "key": "count", "label": "Count", "type": "number", "default": 5.0 });
        validate_manifest(&m).unwrap();
    }

    #[test]
    fn rejects_duplicate_json_object_keys() {
        let text = serde_json::to_string_pretty(&valid_manifest()).unwrap();
        let duplicate = text.replacen('{', "{\n  \"id\": \"duplicate\",", 1);
        let errs = validate_manifest_str(&duplicate).unwrap_err();
        assert!(
            errs.iter().any(|e| e.contains("duplicate JSON key 'id'")),
            "unexpected errors: {errs:?}"
        );

        let nested = r#"{"id":"demo","capabilities":{"http":[],"http":[],"secrets":[]}}"#;
        let errs = validate_manifest_str(nested).unwrap_err();
        assert!(
            errs.iter().any(|e| e.contains("duplicate JSON key 'http'")),
            "unexpected errors: {errs:?}"
        );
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
