// SPDX-License-Identifier: MIT

//! Plugin execution context: non-secret settings and wrappers for host functions.

use crate::{http_request, log, secret_get, Error, HttpRequest, HttpResponse, LogLevel, Result};
use serde_json::{Map, Value};

/// Context passed to the plugin fetch function.
///
/// Holds the non-secret settings from the input JSON (`{"settings": {...}}`) and exposes
/// wrappers for the host functions `http_request`, `secret_get` and `log`.
#[derive(Debug, Clone, Default)]
pub struct Context {
    settings: Map<String, Value>,
}

impl Context {
    /// Builds a context from the ABI v1 input JSON (`{"settings": {...}}`).
    pub fn from_input_json(input: &str) -> Result<Self> {
        let value: Value = serde_json::from_str(input)?;
        let object = value
            .as_object()
            .ok_or_else(|| Error::Message("input JSON must be an object".to_string()))?;
        let settings = match object.get("settings") {
            Some(Value::Object(settings)) => settings.clone(),
            Some(_) => {
                return Err(Error::Message(
                    "input JSON 'settings' must be an object".to_string(),
                ));
            }
            None => Map::new(),
        };
        Ok(Self { settings })
    }

    /// Builds a context directly from a settings map (useful in tests and on native targets).
    pub fn from_settings(settings: Map<String, Value>) -> Self {
        Self { settings }
    }

    /// Returns all non-secret settings.
    pub fn settings(&self) -> &Map<String, Value> {
        &self.settings
    }

    /// Returns the raw JSON value for a setting key, if present.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.settings.get(key)
    }

    /// Returns `true` if the setting key is present.
    pub fn has(&self, key: &str) -> bool {
        self.settings.contains_key(key)
    }

    /// Returns a string/select setting value.
    pub fn string(&self, key: &str) -> Option<&str> {
        self.settings.get(key).and_then(Value::as_str)
    }

    /// Returns a bool setting value.
    pub fn bool(&self, key: &str) -> Option<bool> {
        self.settings.get(key).and_then(Value::as_bool)
    }

    /// Returns a number setting value as `f64`.
    pub fn number(&self, key: &str) -> Option<f64> {
        self.settings.get(key).and_then(Value::as_f64)
    }

    /// Returns a multiselect/list setting value (empty vec when missing or not a string array).
    pub fn string_list(&self, key: &str) -> Vec<String> {
        self.settings
            .get(key)
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Sends an HTTP request via the host `http_request` function.
    pub fn http_request(&self, request: &HttpRequest) -> Result<HttpResponse> {
        http_request(request)
    }

    /// Reads a secret via the host `secret_get` function.
    pub fn secret_get(&self, name: &str) -> Option<String> {
        secret_get(name)
    }

    /// Logs a message via the host `log` function.
    pub fn log(&self, level: LogLevel, message: &str) {
        log(level, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_setting_types_from_input_json() {
        let input = r#"{
            "settings": {
                "username": "octocat",
                "include_forks": false,
                "max_items": 5,
                "mode": "compact",
                "fields": ["name", "stars"],
                "tags": ["a"]
            }
        }"#;
        let ctx = Context::from_input_json(input).unwrap();
        assert_eq!(ctx.string("username"), Some("octocat"));
        assert_eq!(ctx.bool("include_forks"), Some(false));
        assert_eq!(ctx.number("max_items"), Some(5.0));
        assert_eq!(ctx.string("mode"), Some("compact"));
        assert_eq!(ctx.string_list("fields"), vec!["name", "stars"]);
        assert_eq!(ctx.string_list("tags"), vec!["a"]);
        assert!(!ctx.has("api_token"));
        assert_eq!(ctx.string("api_token"), None);
        assert_eq!(ctx.number("username"), None);
        assert!(ctx.string_list("missing").is_empty());
    }

    #[test]
    fn empty_and_missing_settings() {
        assert!(Context::from_input_json(r#"{"settings":{}}"#)
            .unwrap()
            .settings()
            .is_empty());
        assert!(Context::from_input_json(r#"{}"#)
            .unwrap()
            .settings()
            .is_empty());
        assert!(Context::from_input_json(r#"{"settings":[]}"#).is_err());
        assert!(Context::from_input_json("[]").is_err());
        assert!(Context::from_input_json("not json").is_err());
    }
}
