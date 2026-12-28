// SPDX-License-Identifier: MIT

//! Manifest validation against the bundled JSON Schema plus ABI-specific rules that JSON Schema
//! cannot express (SemVer range parsing/compatibility, duplicate setting keys, clear error text
//! for common mistakes).

use crate::{ABI_VERSION, SCHEMA_JSON};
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
        check_refresh_seconds(refresh, errors);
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

fn check_refresh_seconds(refresh: &Value, errors: &mut Vec<String>) {
    const MIN: i64 = 10;
    if let Some(seconds) = refresh.as_i64() {
        if seconds < MIN {
            errors.push(format!("refreshSeconds must be >= 10 (got {seconds})"));
        }
        return;
    }
    if let Some(seconds) = refresh.as_u64() {
        if seconds < MIN as u64 {
            errors.push(format!("refreshSeconds must be >= 10 (got {seconds})"));
        }
        return;
    }
    if let Some(seconds) = refresh.as_f64() {
        if !seconds.is_finite() || seconds.fract() != 0.0 {
            errors.push(format!(
                "refreshSeconds must be an integer >= 10 (got {refresh})"
            ));
        } else if seconds < MIN as f64 {
            errors.push(format!("refreshSeconds must be >= 10 (got {seconds})"));
        }
        return;
    }
    errors.push(format!(
        "refreshSeconds must be an integer >= 10 (got {refresh})"
    ));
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

        m["refreshSeconds"] = json!(5.0);
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("refreshSeconds must be >= 10")));

        m["refreshSeconds"] = json!(12.5);
        let errs = validate_manifest(&m).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.contains("refreshSeconds must be an integer")));
    }

    #[test]
    fn accepts_integral_refresh_seconds_json_numbers() {
        let mut m = valid_manifest();
        m["refreshSeconds"] = json!(10.0);
        validate_manifest(&m).unwrap();

        let mut m = valid_manifest();
        m["refreshSeconds"] = json!(u64::MAX);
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
