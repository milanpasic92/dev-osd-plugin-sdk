// SPDX-License-Identifier: MIT

//! Plugin output types and JSON serialization (ABI v1, output JSON).

use crate::{MAX_ERROR_CHARS, MAX_ROWS, MAX_TEXT_CHARS};
use serde::{Deserialize, Serialize};

/// Severity palette understood by the DevOsd host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Green (`#98c379`).
    Ok,
    /// Yellow (`#e5c07b`).
    Warn,
    /// Red (`#e06c75`).
    Crit,
    /// Grey (`#abb2bf`). Default when no severity is given.
    #[default]
    Neutral,
}

impl Severity {
    /// Lowercase wire representation (`ok`, `warn`, `crit`, `neutral`).
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Ok => "ok",
            Severity::Warn => "warn",
            Severity::Crit => "crit",
            Severity::Neutral => "neutral",
        }
    }
}

/// Optional summary line rendered above the row scroll box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// Summary text (normalized to a single line, max 120 chars by the host).
    pub text: String,
    /// Severity color; defaults to [`Severity::Neutral`].
    #[serde(default)]
    pub severity: Severity,
}

impl Summary {
    /// Creates a neutral summary.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            severity: Severity::Neutral,
        }
    }

    /// Creates a summary with an explicit severity.
    pub fn with_severity(text: impl Into<String>, severity: Severity) -> Self {
        Self {
            text: text.into(),
            severity,
        }
    }
}

/// One row rendered in the plugin's OSD scroll box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// Row text (single line, max 120 chars by the host).
    pub text: String,
    /// Severity color; defaults to [`Severity::Neutral`].
    #[serde(default)]
    pub severity: Severity,
}

impl Row {
    /// Creates a neutral row.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            severity: Severity::Neutral,
        }
    }

    /// Creates a row with an explicit severity.
    pub fn with_severity(text: impl Into<String>, severity: Severity) -> Self {
        Self {
            text: text.into(),
            severity,
        }
    }
}

/// Plugin output: optional summary, rows and/or an error message.
///
/// Serializes to the ABI v1 output JSON:
/// `{ "summary"?: {...}, "rows"?: [...], "error"?: "..." }`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    /// Optional summary line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<Summary>,
    /// Rows rendered in the scroll box (capped at `min(section.maxRows, 64)`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Row>,
    /// Optional error message. When present and non-empty the host shows the error state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Section {
    /// Creates an empty section.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a section that reports an error message.
    pub fn from_error(message: impl Into<String>) -> Self {
        Self {
            error: Some(message.into()),
            ..Self::default()
        }
    }

    /// Sets the summary line.
    pub fn with_summary(mut self, text: impl Into<String>, severity: Severity) -> Self {
        self.summary = Some(Summary::with_severity(text, severity));
        self
    }

    /// Appends a row.
    pub fn with_row(mut self, text: impl Into<String>, severity: Severity) -> Self {
        self.rows.push(Row::with_severity(text, severity));
        self
    }

    /// Sets the error message.
    pub fn with_error(mut self, message: impl Into<String>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// Normalizes text (control characters to spaces, length limits) and truncates rows to
    /// `min(max_rows, 64)`.
    pub fn normalize(&mut self, max_rows: usize) {
        let limit = max_rows.min(MAX_ROWS);
        self.rows.truncate(limit);
        for row in &mut self.rows {
            row.text = normalize_text(&row.text, MAX_TEXT_CHARS);
        }
        if let Some(summary) = &mut self.summary {
            summary.text = normalize_text(&summary.text, MAX_TEXT_CHARS);
        }
        match &mut self.error {
            Some(error) => {
                let normalized = normalize_text(error, MAX_ERROR_CHARS);
                if normalized.is_empty() {
                    self.error = None;
                } else {
                    *error = normalized;
                }
            }
            None => {}
        }
    }

    /// Returns a normalized clone as compact output JSON.
    pub fn to_json(&self, max_rows: usize) -> String {
        let mut normalized = self.clone();
        normalized.normalize(max_rows);
        serde_json::to_string(&normalized)
            .unwrap_or_else(|_| r#"{"error":"failed to serialize plugin output"}"#.to_string())
    }
}

fn normalize_text(text: &str, max_chars: usize) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max_chars)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_summary_rows_and_error() {
        let section = Section::new()
            .with_summary("3 open tasks", Severity::Ok)
            .with_row("Fix tray menu", Severity::Warn)
            .with_row("Write docs", Severity::Neutral);
        let value: serde_json::Value = serde_json::from_str(&section.to_json(5)).unwrap();
        assert_eq!(value["summary"]["text"], "3 open tasks");
        assert_eq!(value["summary"]["severity"], "ok");
        assert_eq!(value["rows"][0]["severity"], "warn");
        assert_eq!(value["rows"][1]["severity"], "neutral");
        assert!(value.get("error").is_none());
    }

    #[test]
    fn severity_wire_names() {
        assert_eq!(serde_json::to_string(&Severity::Ok).unwrap(), "\"ok\"");
        assert_eq!(serde_json::to_string(&Severity::Warn).unwrap(), "\"warn\"");
        assert_eq!(serde_json::to_string(&Severity::Crit).unwrap(), "\"crit\"");
        assert_eq!(
            serde_json::to_string(&Severity::Neutral).unwrap(),
            "\"neutral\""
        );
        assert_eq!(Severity::default(), Severity::Neutral);
    }

    #[test]
    fn omits_empty_optional_fields() {
        let value: serde_json::Value =
            serde_json::from_str(&Section::new().to_json(3)).unwrap();
        assert_eq!(value, serde_json::json!({}));
        let err: serde_json::Value = serde_json::from_str(
            &Section::from_error("boom").to_json(3),
        )
        .unwrap();
        assert_eq!(err, serde_json::json!({ "error": "boom" }));
    }

    #[test]
    fn truncates_rows_and_text_limits() {
        let long = "x".repeat(200);
        let mut section = Section::new().with_summary(long.clone(), Severity::Neutral);
        for i in 0..100 {
            section.rows.push(Row::new(format!("row {i}\nnext")));
        }
        section.error = Some("e".repeat(300));
        let value: serde_json::Value = serde_json::from_str(&section.to_json(100)).unwrap();
        assert_eq!(value["rows"].as_array().unwrap().len(), 64);
        assert_eq!(
            value["summary"]["text"].as_str().unwrap().chars().count(),
            120
        );
        assert_eq!(value["rows"][0]["text"], "row 0 next");
        assert_eq!(value["error"].as_str().unwrap().chars().count(), 240);
    }

    #[test]
    fn respects_smaller_max_rows() {
        let mut section = Section::new();
        for i in 0..10 {
            section.rows.push(Row::new(format!("row {i}")));
        }
        let value: serde_json::Value = serde_json::from_str(&section.to_json(3)).unwrap();
        assert_eq!(value["rows"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn deserializes_with_default_severity() {
        let row: Row = serde_json::from_str(r#"{"text":"hello"}"#).unwrap();
        assert_eq!(row.severity, Severity::Neutral);
        let summary: Summary =
            serde_json::from_str(r#"{"text":"hi","severity":"crit"}"#).unwrap();
        assert_eq!(summary.severity, Severity::Crit);
    }
}
