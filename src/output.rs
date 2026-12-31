// SPDX-License-Identifier: MIT

//! Plugin output types and JSON serialization (plugin model v2, WASM v2 output).
//!
//! The host expects `{ "nextRefreshSeconds"?, "view": { "summary"?, "items"?, "error"? } }`.
//! See `docs/abi.md` and the canonical contract `docs/plugin-model-v2.md` §4.3.

use crate::settings::SettingField;
use crate::{
    MAX_ERROR_CHARS, MAX_ID_CHARS, MAX_ITEMS, MAX_LABEL_CHARS, MAX_REFRESH_SECONDS,
    MAX_SECTIONS, MAX_SECTION_TITLE_CHARS, MAX_SETTINGS_FIELDS, MAX_TEXT_CHARS, MAX_VALUE_CHARS,
    MIN_REFRESH_SECONDS,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Host palette tone understood by the OSD (`neutral|ok|warn|crit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    /// Green (`#98c379`).
    Ok,
    /// Yellow (`#e5c07b`).
    Warn,
    /// Red (`#e06c75`).
    Crit,
    /// Grey (`#abb2bf`). Default when no tone is given.
    #[default]
    Neutral,
}

impl Tone {
    /// Lowercase wire representation (`neutral`, `ok`, `warn`, `crit`).
    pub fn as_str(self) -> &'static str {
        match self {
            Tone::Ok => "ok",
            Tone::Warn => "warn",
            Tone::Crit => "crit",
            Tone::Neutral => "neutral",
        }
    }
}

/// Host-owned highlight tint (`none|ok|warn|crit`). Independent from [`Tone`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Highlight {
    /// No highlight.
    #[default]
    None,
    /// Ok tint/accent.
    Ok,
    /// Warn tint/accent.
    Warn,
    /// Crit tint/accent.
    Crit,
}

impl Highlight {
    /// Lowercase wire representation (`none`, `ok`, `warn`, `crit`).
    pub fn as_str(self) -> &'static str {
        match self {
            Highlight::None => "none",
            Highlight::Ok => "ok",
            Highlight::Warn => "warn",
            Highlight::Crit => "crit",
        }
    }
}

/// Optional summary line rendered above the item scroll box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// Summary text (normalized to one line, max 120 Unicode scalar values by the host).
    pub text: String,
    /// Text color; defaults to [`Tone::Neutral`].
    #[serde(default)]
    pub tone: Tone,
    /// Forces the host's change marker for this refresh.
    #[serde(default)]
    pub changed: bool,
    /// Host-owned row/summary highlight; defaults to [`Highlight::None`].
    #[serde(default)]
    pub highlight: Highlight,
}

impl Summary {
    /// Creates a neutral summary.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tone: Tone::Neutral,
            changed: false,
            highlight: Highlight::None,
        }
    }

    /// Creates a summary with an explicit tone.
    pub fn with_tone(text: impl Into<String>, tone: Tone) -> Self {
        Self::new(text).tone(tone)
    }

    /// Sets the tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the forced change marker.
    pub fn changed(mut self, changed: bool) -> Self {
        self.changed = changed;
        self
    }

    /// Sets the highlight.
    pub fn highlight(mut self, highlight: Highlight) -> Self {
        self.highlight = highlight;
        self
    }
}

/// One item rendered in the plugin's OSD scroll box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// Stable 1..64 `[A-Za-z0-9._-]` id enabling host auto change detection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Optional label (max 32 Unicode scalar values).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Item text (required, single line, max 120 Unicode scalar values).
    pub text: String,
    /// Optional value (max 120 Unicode scalar values).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Text color; defaults to [`Tone::Neutral`].
    #[serde(default)]
    pub tone: Tone,
    /// Forces the host's change marker for this refresh (auto-enabled for stable ids whose
    /// label/text/value changed since the previous successful refresh).
    #[serde(default)]
    pub changed: bool,
    /// Host-owned row highlight; defaults to [`Highlight::None`].
    #[serde(default)]
    pub highlight: Highlight,
}

impl Item {
    /// Creates a neutral item with the required text.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: None,
            label: None,
            text: text.into(),
            value: None,
            tone: Tone::Neutral,
            changed: false,
            highlight: Highlight::None,
        }
    }

    /// Sets the stable item id.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets the label.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the value.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Sets the tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the forced change marker.
    pub fn changed(mut self, changed: bool) -> Self {
        self.changed = changed;
        self
    }

    /// Sets the highlight.
    pub fn highlight(mut self, highlight: Highlight) -> Self {
        self.highlight = highlight;
        self
    }
}

/// Declarative host-rendered view: optional summary, items and/or error message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    /// Optional summary line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Summary>,
    /// Items rendered in the scroll box (capped at `min(section.maxRows, 64)`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
    /// Optional error message. When present and non-empty the host shows the error state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl View {
    /// Creates an empty view.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a view that reports an error message.
    pub fn from_error(message: impl Into<String>) -> Self {
        Self {
            error: Some(message.into()),
            ..Self::default()
        }
    }

    /// Sets a summary line with the given tone.
    pub fn with_summary(mut self, text: impl Into<String>, tone: Tone) -> Self {
        self.summary = Some(Summary::with_tone(text, tone));
        self
    }

    /// Sets a full summary value (tone/changed/highlight).
    pub fn with_summary_item(mut self, summary: Summary) -> Self {
        self.summary = Some(summary);
        self
    }

    /// Appends an item.
    pub fn with_item(mut self, item: Item) -> Self {
        self.items.push(item);
        self
    }

    /// Appends several items.
    pub fn with_items(mut self, items: impl IntoIterator<Item = Item>) -> Self {
        self.items.extend(items);
        self
    }

    /// Sets the error message.
    pub fn with_error(mut self, message: impl Into<String>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// Normalizes text (control characters to spaces, length limits), stable ids, items to
    /// `min(max_rows, 64)` and the error limit, matching contract §4.3.
    pub fn normalize(&mut self, max_rows: usize) {
        let limit = max_rows.min(MAX_ITEMS);
        self.items = normalize_items(std::mem::take(&mut self.items), limit);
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
}

/// One section of the multi-section v2 output (`sections`), rendered by the host as its own OSD
/// section (`--- <title> ---`).
///
/// Field limits and normalization mirror [`View`] (contract §4.3 / ABI 2.x additive). `id` (when
/// valid) is the stable change-tracking namespace (`section.id` + item id); otherwise the section
/// `title` is used. Sections may be given an explicit `max_rows` (clamped to `1..=64`; zero is
/// ignored and falls back to the manifest `section.maxRows`). Optional `collapsed` requests the
/// initial collapsed state (default `false`; non-boolean wire values normalize to `false`); the
/// host renders a clickable header arrow and remembers user toggles per section for the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    /// Optional stable section id (1..64 `[A-Za-z0-9._-]`; change-tracking namespace).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Section title rendered as `--- <title> ---` (1..64 Unicode scalar values).
    pub title: String,
    /// Optional per-section row cap (1..64; omitted → manifest `section.maxRows`).
    #[serde(
        rename = "maxRows",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub max_rows: Option<u32>,
    /// Initial collapsed state (default `false`; non-boolean wire values deserialize as `false`).
    /// The host remembers the user's header toggle per section across refreshes in the session.
    #[serde(default, deserialize_with = "deserialize_collapsed")]
    pub collapsed: bool,
    /// Optional summary line above this section's scroll box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Summary>,
    /// Items rendered in this section's scroll box (capped at `min(maxRows, 64)`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
    /// Optional section error message (max 240 chars). Non-empty after trim → the host renders
    /// this section's error state and ignores its summary/items for this refresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Section {
    /// Creates an empty section with the required title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: None,
            title: title.into(),
            max_rows: None,
            collapsed: false,
            summary: None,
            items: Vec::new(),
            error: None,
        }
    }

    /// Creates a section that reports an error message.
    pub fn from_error(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            error: Some(message.into()),
            ..Self::new(title)
        }
    }

    /// Sets the stable section id.
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets the per-section maximum row count (normalized/clamped to 1..=64).
    pub fn with_max_rows(mut self, max_rows: u32) -> Self {
        self.max_rows = Some(max_rows);
        self
    }

    /// Sets whether this section starts collapsed (`collapsed: true` hides its summary, items
    /// and scroll box behind the clickable header until expanded; visible errors still render).
    pub fn with_collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Sets a summary line with the given tone.
    pub fn with_summary(mut self, text: impl Into<String>, tone: Tone) -> Self {
        self.summary = Some(Summary::with_tone(text, tone));
        self
    }

    /// Sets a full summary value (tone/changed/highlight).
    pub fn with_summary_item(mut self, summary: Summary) -> Self {
        self.summary = Some(summary);
        self
    }

    /// Appends an item.
    pub fn with_item(mut self, item: Item) -> Self {
        self.items.push(item);
        self
    }

    /// Appends several items.
    pub fn with_items(mut self, items: impl IntoIterator<Item = Item>) -> Self {
        self.items.extend(items);
        self
    }

    /// Sets the section error message.
    pub fn with_error(mut self, message: impl Into<String>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// Normalizes the section title, id, `maxRows`, summary, items and error.
    ///
    /// `default_max_rows` is the manifest `section.maxRows` fallback used when `max_rows` is
    /// absent or zero (both capped at 64). Returns an error if the title is empty after
    /// normalization.
    pub fn normalize(&mut self, default_max_rows: usize) -> Result<(), String> {
        self.title = normalize_text(&self.title, MAX_SECTION_TITLE_CHARS);
        if self.title.is_empty() {
            return Err("section title must not be empty".to_string());
        }
        self.id = match self.id.take() {
            Some(id) if is_valid_item_id(&id) => Some(id),
            _ => None,
        };
        self.max_rows = match self.max_rows {
            Some(0) => None,
            Some(rows) if rows > MAX_ITEMS as u32 => Some(MAX_ITEMS as u32),
            other => other,
        };
        let limit = self
            .max_rows
            .map(|rows| (rows as usize).min(MAX_ITEMS))
            .unwrap_or(default_max_rows)
            .min(MAX_ITEMS);
        if let Some(summary) = &mut self.summary {
            summary.text = normalize_text(&summary.text, MAX_TEXT_CHARS);
        }
        self.items = normalize_items(std::mem::take(&mut self.items), limit);
        self.error = match self.error.take() {
            Some(error) => {
                let normalized = normalize_text(&error, MAX_ERROR_CHARS);
                if normalized.trim().is_empty() {
                    None
                } else {
                    Some(normalized)
                }
            }
            None => None,
        };
        Ok(())
    }
}

/// Complete WASM v2 plugin output.
///
/// ABI 2.x additive extension of contract §4.3:
/// - `nextRefreshSeconds` (unchanged, host clamps `5..=3600`, default 60);
/// - exactly one of `view` (single section, unchanged) or `sections` (1..=16 sections);
/// - optional `settingsSchema` (0..=64 field definitions matching the manifest `settings` shape),
///   which when present replaces the manifest `settings` form as the effective settings UI.
///
/// The Rust fields are [`Option`]s; the builders [`PluginOutput::new`] / [`PluginOutput::with_view`]
/// choose `view`, while [`PluginOutput::from_sections`] / [`PluginOutput::with_sections`] choose
/// `sections` exclusively. [`PluginOutput::to_json`] normalizes and validates the output; invalid
/// output (both/neither of `view`/`sections`, empty or >16 sections, empty section title, invalid
/// `sections` or `settingsSchema`) is replaced with a valid `{"view":{"error":"..."}}` error
/// output (preserving the clamped `nextRefreshSeconds`) so the host shows the plugin error state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginOutput {
    /// Seconds until the next scheduled refresh (host clamps to `5..=3600`; omitted → 60).
    #[serde(
        rename = "nextRefreshSeconds",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub next_refresh_seconds: Option<u64>,
    /// Host-rendered declarative single-section view (mutually exclusive with `sections`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<View>,
    /// Host-rendered multi-section output (1..=16 sections; mutually exclusive with `view`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sections: Option<Vec<Section>>,
    /// Optional dynamic settings schema (0..=64 fields, manifest `settings` shape). When present
    /// in a successful refresh it replaces the manifest `settings` UI for this plugin; absent
    /// falls back to manifest `settings`.
    #[serde(
        rename = "settingsSchema",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub settings_schema: Option<Vec<SettingField>>,
}

impl Default for PluginOutput {
    fn default() -> Self {
        Self::new(View::new())
    }
}

impl PluginOutput {
    /// Creates output for one view with the default host refresh interval (60 s).
    pub fn new(view: View) -> Self {
        Self {
            next_refresh_seconds: None,
            view: Some(view),
            sections: None,
            settings_schema: None,
        }
    }

    /// Creates output for multiple sections with the default host refresh interval (60 s).
    pub fn from_sections(sections: impl IntoIterator<Item = Section>) -> Self {
        Self {
            next_refresh_seconds: None,
            view: None,
            sections: Some(sections.into_iter().collect()),
            settings_schema: None,
        }
    }

    /// Creates error output (`view.error`) with the default host refresh interval.
    pub fn from_error(message: impl Into<String>) -> Self {
        Self::new(View::from_error(message))
    }

    /// Sets `nextRefreshSeconds` (clamped to `5..=3600` during normalization/serialization).
    pub fn with_next_refresh_seconds(mut self, seconds: u64) -> Self {
        self.next_refresh_seconds = Some(seconds);
        self
    }

    /// Replaces the output with a single-section view (clears `sections`).
    pub fn with_view(mut self, view: View) -> Self {
        self.view = Some(view);
        self.sections = None;
        self
    }

    /// Replaces the output with multiple sections (clears `view`).
    pub fn with_sections(mut self, sections: impl IntoIterator<Item = Section>) -> Self {
        self.view = None;
        self.sections = Some(sections.into_iter().collect());
        self
    }

    /// Sets the dynamic `settingsSchema` (replaces any existing schema; `[]` is valid).
    pub fn with_settings_schema(
        mut self,
        schema: impl IntoIterator<Item = SettingField>,
    ) -> Self {
        self.settings_schema = Some(schema.into_iter().collect());
        self
    }

    /// Normalizes and validates the output to the ABI 2.x contract limits.
    ///
    /// Clamps `nextRefreshSeconds`, normalizes the selected `view` or `sections`, and validates
    /// `settingsSchema`. Returns `Err` for invalid output (both/neither `view`/`sections`, empty
    /// or >16 sections, empty section title after normalization, or invalid/duplicate settings
    /// fields); [`PluginOutput::to_json`] turns that into a valid error view.
    pub fn normalize(&mut self, max_rows: usize) -> Result<(), String> {
        if let Some(seconds) = self.next_refresh_seconds {
            self.next_refresh_seconds = Some(seconds.clamp(MIN_REFRESH_SECONDS, MAX_REFRESH_SECONDS));
        }
        match (self.view.is_some(), self.sections.is_some()) {
            (true, true) => {
                return Err("output must contain exactly one of view or sections, not both"
                    .to_string());
            }
            (false, false) => {
                return Err("output must contain exactly one of view or sections".to_string());
            }
            (true, false) => {
                if let Some(view) = &mut self.view {
                    view.normalize(max_rows);
                }
            }
            (false, true) => {
                let sections = self
                    .sections
                    .as_mut()
                    .expect("checked sections presence above");
                if sections.is_empty() {
                    return Err(format!("sections must contain 1-{MAX_SECTIONS} entries"));
                }
                if sections.len() > MAX_SECTIONS {
                    return Err(format!("sections must contain 1-{MAX_SECTIONS} entries"));
                }
                for section in sections {
                    section.normalize(max_rows)?;
                }
            }
        }
        if let Some(schema) = &self.settings_schema {
            validate_settings_schema(schema)?;
        }
        Ok(())
    }

    /// Returns a normalized, validated clone as compact output JSON.
    ///
    /// Invalid output is replaced with a valid error view
    /// (`{"view":{"error":"invalid plugin output: ..."}}`, preserving the clamped
    /// `nextRefreshSeconds`) so the host renders the plugin error state instead of rejecting the
    /// output.
    pub fn to_json(&self, max_rows: usize) -> String {
        let mut normalized = self.clone();
        match normalized.normalize(max_rows) {
            Ok(()) => serde_json::to_string(&normalized)
                .unwrap_or_else(|_| SERIALIZE_ERROR_JSON.to_string()),
            Err(message) => {
                let mut fallback =
                    PluginOutput::new(View::from_error(format!("invalid plugin output: {message}")));
                fallback.next_refresh_seconds = normalized.next_refresh_seconds;
                let _ = fallback.normalize(max_rows);
                serde_json::to_string(&fallback)
                    .unwrap_or_else(|_| SERIALIZE_ERROR_JSON.to_string())
            }
        }
    }
}

impl From<View> for PluginOutput {
    fn from(view: View) -> Self {
        Self::new(view)
    }
}

impl From<Vec<Section>> for PluginOutput {
    fn from(sections: Vec<Section>) -> Self {
        Self::from_sections(sections)
    }
}

const SERIALIZE_ERROR_JSON: &str = r#"{"view":{"error":"failed to serialize plugin output"}}"#;

fn validate_settings_schema(schema: &[SettingField]) -> Result<(), String> {
    if schema.len() > MAX_SETTINGS_FIELDS {
        return Err(format!(
            "settingsSchema must contain at most {MAX_SETTINGS_FIELDS} fields"
        ));
    }
    let mut keys = BTreeSet::new();
    for field in schema {
        field.validate()?;
        if !keys.insert(field.key.as_str()) {
            return Err(format!("duplicate settingsSchema key '{}'", field.key));
        }
    }
    Ok(())
}

fn deserialize_collapsed<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value.as_bool().unwrap_or(false))
}

fn normalize_items(items: impl IntoIterator<Item = Item>, limit: usize) -> Vec<Item> {
    let limit = limit.min(MAX_ITEMS);
    let mut seen_ids = BTreeSet::new();
    let mut out = Vec::with_capacity(limit);
    for mut item in items {
        if out.len() >= limit {
            break;
        }
        item.text = normalize_text(&item.text, MAX_TEXT_CHARS);
        if item.text.is_empty() {
            continue;
        }
        item.label = item
            .label
            .as_deref()
            .map(|label| normalize_text(label, MAX_LABEL_CHARS));
        item.value = item
            .value
            .as_deref()
            .map(|value| normalize_text(value, MAX_VALUE_CHARS));
        item.id = match item.id {
            Some(id) if is_valid_item_id(&id) && seen_ids.insert(id.clone()) => Some(id),
            _ => None,
        };
        out.push(item);
    }
    out
}

/// Valid stable item id: 1..64 ASCII bytes matching `[A-Za-z0-9._-]` (contract §4.3).
pub fn is_valid_item_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_CHARS
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn normalize_text(text: &str, max_chars: usize) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
                ' '
            } else {
                c
            }
        })
        .take(max_chars)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SelectOption, SettingType};

    #[test]
    fn serializes_v2_view_and_next_refresh_seconds() {
        let output = PluginOutput::new(
            View::new()
                .with_summary_item(
                    Summary::with_tone("3 open tasks", Tone::Ok)
                        .changed(true)
                        .highlight(Highlight::Warn),
                )
                .with_item(
                    Item::new("Fix tray menu")
                        .id("task-123")
                        .label("DUE")
                        .value("Fri")
                        .tone(Tone::Warn)
                        .changed(true)
                        .highlight(Highlight::Crit),
                )
                .with_item(Item::new("Write plugin docs").id("task-124")),
        )
        .with_next_refresh_seconds(45);
        let value: serde_json::Value = serde_json::from_str(&output.to_json(5)).unwrap();
        assert_eq!(value["nextRefreshSeconds"], 45);
        assert_eq!(value["view"]["summary"]["text"], "3 open tasks");
        assert_eq!(value["view"]["summary"]["tone"], "ok");
        assert_eq!(value["view"]["summary"]["changed"], true);
        assert_eq!(value["view"]["summary"]["highlight"], "warn");
        assert_eq!(value["view"]["items"][0]["id"], "task-123");
        assert_eq!(value["view"]["items"][0]["label"], "DUE");
        assert_eq!(value["view"]["items"][0]["text"], "Fix tray menu");
        assert_eq!(value["view"]["items"][0]["value"], "Fri");
        assert_eq!(value["view"]["items"][0]["tone"], "warn");
        assert_eq!(value["view"]["items"][0]["changed"], true);
        assert_eq!(value["view"]["items"][0]["highlight"], "crit");
        assert_eq!(value["view"]["items"][1]["tone"], "neutral");
        assert!(value["view"].get("error").is_none());
    }

    #[test]
    fn wire_names_and_defaults() {
        assert_eq!(serde_json::to_string(&Tone::Ok).unwrap(), "\"ok\"");
        assert_eq!(serde_json::to_string(&Tone::Warn).unwrap(), "\"warn\"");
        assert_eq!(serde_json::to_string(&Tone::Crit).unwrap(), "\"crit\"");
        assert_eq!(serde_json::to_string(&Tone::Neutral).unwrap(), "\"neutral\"");
        assert_eq!(Tone::default(), Tone::Neutral);
        assert_eq!(serde_json::to_string(&Highlight::None).unwrap(), "\"none\"");
        assert_eq!(Highlight::default(), Highlight::None);
        let item: Item =
            serde_json::from_str(r#"{"text":"hello"}"#).unwrap();
        assert_eq!(item.tone, Tone::Neutral);
        assert_eq!(item.changed, false);
        assert_eq!(item.highlight, Highlight::None);
        let summary: Summary =
            serde_json::from_str(r#"{"text":"hi","tone":"crit","highlight":"warn"}"#).unwrap();
        assert_eq!(summary.tone, Tone::Crit);
        assert_eq!(summary.highlight, Highlight::Warn);
    }

    #[test]
    fn omits_empty_optional_fields_and_serializes_error_view() {
        let value: serde_json::Value =
            serde_json::from_str(&PluginOutput::new(View::new()).to_json(3)).unwrap();
        assert_eq!(value, serde_json::json!({ "view": {} }));
        let err: serde_json::Value = serde_json::from_str(
            &PluginOutput::from_error("boom").to_json(3),
        )
        .unwrap();
        assert_eq!(err, serde_json::json!({ "view": { "error": "boom" } }));
    }

    #[test]
    fn truncates_items_and_text_limits() {
        let long = "x".repeat(200);
        let mut view = View::new().with_summary(long.clone(), Tone::Neutral);
        for i in 0..100 {
            view.items.push(Item::new(format!("item {i}\nnext")));
        }
        view.error = Some("e".repeat(300));
        let mut output = PluginOutput::new(view).with_next_refresh_seconds(99999);
        let value: serde_json::Value = serde_json::from_str(&output.to_json(100)).unwrap();
        assert_eq!(value["nextRefreshSeconds"], 3600);
        assert_eq!(value["view"]["items"].as_array().unwrap().len(), 64);
        assert_eq!(
            value["view"]["summary"]["text"].as_str().unwrap().chars().count(),
            120
        );
        assert_eq!(value["view"]["items"][0]["text"], "item 0 next");
        assert_eq!(value["view"]["error"].as_str().unwrap().chars().count(), 240);

        output = PluginOutput::new(View::new()).with_next_refresh_seconds(1);
        let value: serde_json::Value = serde_json::from_str(&output.to_json(3)).unwrap();
        assert_eq!(value["nextRefreshSeconds"], 5);
    }

    #[test]
    fn respects_smaller_max_rows_and_drops_empty_text() {
        let mut view = View::from_error("");
        for i in 0..10 {
            view.items.push(Item::new(format!("item {i}")));
        }
        view.items.insert(0, Item::new(""));
        let value: serde_json::Value =
            serde_json::from_str(&PluginOutput::new(view).to_json(3)).unwrap();
        assert_eq!(value["view"]["items"].as_array().unwrap().len(), 3);
        assert_eq!(value["view"]["items"][0]["text"], "item 0");
        assert!(value["view"].get("error").is_none());
    }

    #[test]
    fn normalizes_stable_ids_and_label_value_limits() {
        let mut view = View::new()
            .with_item(Item::new("a").id("ok-1").label("L".repeat(40)).value("V".repeat(150)))
            .with_item(Item::new("b").id("ok-1"))
            .with_item(Item::new("c").id("bad id"))
            .with_item(Item::new("d").id("x".repeat(65)));
        view.normalize(10);
        assert_eq!(view.items[0].id.as_deref(), Some("ok-1"));
        assert_eq!(view.items[0].label.as_deref().unwrap().chars().count(), 32);
        assert_eq!(view.items[0].value.as_deref().unwrap().chars().count(), 120);
        assert_eq!(view.items[1].id, None);
        assert_eq!(view.items[2].id, None);
        assert_eq!(view.items[3].id, None);
    }

    fn setting_field(key: &str, ty: SettingType) -> SettingField {
        SettingField::new(key, format!("Label {key}"), ty)
    }

    #[test]
    fn serializes_sections_and_settings_schema_wire_names() {
        let output = PluginOutput::from_sections([
            Section::new("Open tasks")
                .with_id("open")
                .with_max_rows(3)
                .with_collapsed(true)
                .with_summary("2 open", Tone::Ok)
                .with_item(Item::new("Fix tray").id("task-1")),
            Section::from_error("Blocked", "API unreachable"),
        ])
        .with_settings_schema([
            setting_field("api_token", SettingType::Secret)
                .required()
                .with_placeholder("token"),
            setting_field("mode", SettingType::Select)
                .with_default("a")
                .with_options(vec![
                    SelectOption::new("a", "A"),
                    SelectOption::new("b", "B"),
                ]),
        ])
        .with_next_refresh_seconds(45);
        let value: serde_json::Value = serde_json::from_str(&output.to_json(5)).unwrap();
        assert!(value.get("view").is_none());
        assert_eq!(value["nextRefreshSeconds"], 45);
        assert_eq!(value["sections"][0]["id"], "open");
        assert_eq!(value["sections"][0]["title"], "Open tasks");
        assert_eq!(value["sections"][0]["maxRows"], 3);
        assert_eq!(value["sections"][0]["collapsed"], true);
        assert_eq!(value["sections"][0]["summary"]["tone"], "ok");
        assert_eq!(value["sections"][0]["items"][0]["id"], "task-1");
        assert!(value["sections"][0].get("error").is_none());
        assert_eq!(value["sections"][1]["error"], "API unreachable");
        assert_eq!(value["sections"][1]["collapsed"], false);
        assert!(value["sections"][1].get("items").is_none());
        assert_eq!(value["settingsSchema"][0]["key"], "api_token");
        assert_eq!(value["settingsSchema"][0]["type"], "secret");
        assert_eq!(value["settingsSchema"][0]["required"], true);
        assert_eq!(value["settingsSchema"][0]["placeholder"], "token");
        assert_eq!(value["settingsSchema"][1]["default"], "a");
        assert_eq!(value["settingsSchema"][1]["options"][1]["label"], "B");
        assert_eq!(
            value["settingsSchema"][1]["required"], false,
            "required defaults to false and serializes"
        );
    }

    #[test]
    fn section_collapsed_wire_default_and_non_bool_normalization() {
        let default_section: Section = serde_json::from_str(r#"{"title":"Hidden"}"#).unwrap();
        assert!(!default_section.collapsed);
        let collapsed: Section =
            serde_json::from_str(r#"{"title":"Hidden","collapsed":true}"#).unwrap();
        assert!(collapsed.collapsed);
        let explicitly_open: Section =
            serde_json::from_str(r#"{"title":"Open","collapsed":false}"#).unwrap();
        assert!(!explicitly_open.collapsed);
        for raw in [
            r#"{"title":"Bad","collapsed":"yes"}"#,
            r#"{"title":"Bad","collapsed":1}"#,
            r#"{"title":"Bad","collapsed":null}"#,
            r#"{"title":"Bad","collapsed":{}}"#,
        ] {
            let section: Section = serde_json::from_str(raw).unwrap();
            assert!(!section.collapsed, "{raw} must normalize to false");
        }

        let value: serde_json::Value = serde_json::from_str(
            &PluginOutput::from_sections([
                Section::new("Collapsed").with_collapsed(true),
                Section::new("Expanded"),
            ])
            .to_json(5),
        )
        .unwrap();
        assert_eq!(value["sections"][0]["collapsed"], true);
        assert_eq!(value["sections"][1]["collapsed"], false);
    }

    #[test]
    fn explicit_empty_settings_schema_is_valid() {
        let output = PluginOutput::new(View::new()).with_settings_schema(Vec::new());
        let value: serde_json::Value = serde_json::from_str(&output.to_json(5)).unwrap();
        assert_eq!(value["settingsSchema"], serde_json::json!([]));
    }

    #[test]
    fn exactly_one_of_view_or_sections_is_enforced() {
        let mut both = PluginOutput::new(View::new());
        both.sections = Some(vec![Section::new("Other")]);
        both.next_refresh_seconds = Some(99999);
        let value: serde_json::Value = serde_json::from_str(&both.to_json(5)).unwrap();
        assert_eq!(value["nextRefreshSeconds"], 3600);
        assert!(value["view"]["error"].as_str().unwrap().contains("exactly one of view or sections"));
        assert!(value.get("sections").is_none());

        let mut neither = PluginOutput::default();
        neither.view = None;
        let value: serde_json::Value = serde_json::from_str(&neither.to_json(5)).unwrap();
        assert!(value["view"]["error"]
            .as_str()
            .unwrap()
            .contains("exactly one of view or sections"));

        let empty = PluginOutput::from_sections(Vec::new());
        let value: serde_json::Value = serde_json::from_str(&empty.to_json(5)).unwrap();
        assert!(value["view"]["error"].as_str().unwrap().contains("1-16"));

        let too_many = PluginOutput::from_sections((0..17).map(|i| Section::new(format!("S{i}"))));
        let value: serde_json::Value = serde_json::from_str(&too_many.to_json(5)).unwrap();
        assert!(value["view"]["error"].as_str().unwrap().contains("1-16"));

        let sixteen = PluginOutput::from_sections((0..16).map(|i| Section::new(format!("S{i}"))));
        let value: serde_json::Value = serde_json::from_str(&sixteen.to_json(5)).unwrap();
        assert_eq!(value["sections"].as_array().unwrap().len(), 16);
        assert!(value.get("view").is_none());
    }

    fn assert_error_output(output: &PluginOutput, needle: &str) -> serde_json::Value {
        let value: serde_json::Value = serde_json::from_str(&output.to_json(5)).unwrap();
        let error = value["view"]["error"].as_str().unwrap_or("");
        assert!(error.contains(needle), "error {error:?} missing {needle:?}");
        assert!(value.get("sections").is_none());
        assert!(value.get("settingsSchema").is_none());
        value
    }

    #[test]
    fn normalizes_sections_title_max_rows_error_items_and_id() {
        let long_title = format!("{}\nnext", "t".repeat(80));
        let mut section = Section::new(long_title)
            .with_id("bad id")
            .with_max_rows(0)
            .with_summary("s".repeat(200), Tone::Warn)
            .with_error("   ");
        for i in 0..10 {
            section.items.push(Item::new(format!("item {i}\nline")).id("dup").label("L".repeat(40)));
        }
        section.items.insert(0, Item::new(""));
        // Zero maxRows is ignored -> falls back to default max_rows (3), capped at 64.
        let output = PluginOutput::from_sections([section.clone()]);
        let value: serde_json::Value = serde_json::from_str(&output.to_json(3)).unwrap();
        let section_json = &value["sections"][0];
        assert_eq!(section_json["title"], "t".repeat(64));
        assert!(section_json.get("id").is_none());
        assert!(section_json.get("maxRows").is_none());
        assert_eq!(section_json["summary"]["text"].as_str().unwrap().chars().count(), 120);
        assert!(section_json.get("error").is_none());
        assert_eq!(section_json["items"].as_array().unwrap().len(), 3);
        assert_eq!(section_json["items"][0]["text"], "item 0 line");
        assert_eq!(section_json["items"][0]["label"].as_str().unwrap().chars().count(), 32);
        assert_eq!(section_json["items"][0]["id"], "dup");
        assert!(section_json["items"][1]["id"].is_null());
        assert!(section_json["items"][2]["id"].is_null());

        // Explicit maxRows caps items and >64 clamps to 64; per-section error truncates at 240.
        let mut clamped = Section::new("Clamped")
            .with_id("ok-id")
            .with_max_rows(999)
            .with_error("e".repeat(300));
        for i in 0..70 {
            clamped.items.push(Item::new(format!("row {i}")));
        }
        let value: serde_json::Value =
            serde_json::from_str(&PluginOutput::from_sections([clamped]).to_json(5)).unwrap();
        let section_json = &value["sections"][0];
        assert_eq!(section_json["maxRows"], 64);
        assert_eq!(section_json["items"].as_array().unwrap().len(), 64);
        assert_eq!(section_json["id"], "ok-id");
        assert_eq!(section_json["error"].as_str().unwrap().chars().count(), 240);

        let mut small = Section::new("Small").with_max_rows(4);
        for i in 0..10 {
            small.items.push(Item::new(format!("row {i}")));
        }
        let value: serde_json::Value =
            serde_json::from_str(&PluginOutput::from_sections([small]).to_json(64)).unwrap();
        assert_eq!(value["sections"][0]["items"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn rejects_section_with_empty_title_after_normalization() {
        let output = PluginOutput::from_sections([Section::new("").with_item(Item::new("x"))]);
        assert_error_output(&output, "section title must not be empty");
        let output = PluginOutput::from_sections([Section::new("   ")]);
        let value: serde_json::Value = serde_json::from_str(&output.to_json(5)).unwrap();
        assert_eq!(value["sections"][0]["title"], "   ");
    }

    #[test]
    fn settings_schema_accepts_all_types_and_serializes() {
        let schema = vec![
            SettingField::new("name", "Name", SettingType::String)
                .with_default("me")
                .with_description("desc")
                .with_placeholder("e.g."),
            SettingField::new("token", "Token", SettingType::Secret).required(),
            SettingField::new("enabled", "Enabled", SettingType::Bool).with_default(true),
            SettingField::new("count", "Count", SettingType::Number).with_default(2.5),
            SettingField::new("mode", "Mode", SettingType::Select)
                .with_default("a")
                .with_option("a", "A")
                .with_option("b", "B"),
            SettingField::new("fields", "Fields", SettingType::Multiselect)
                .with_default(serde_json::json!(["a", "b"]))
                .with_options(vec![SelectOption::new("a", "A"), SelectOption::new("b", "B")]),
            SettingField::new("tags", "Tags", SettingType::List)
                .with_default(serde_json::json!(["x"])),
        ];
        let output = PluginOutput::new(View::new()).with_settings_schema(schema);
        let value: serde_json::Value = serde_json::from_str(&output.to_json(5)).unwrap();
        let types: Vec<&str> = value["settingsSchema"]
            .as_array()
            .unwrap()
            .iter()
            .map(|field| field["type"].as_str().unwrap())
            .collect();
        assert_eq!(
            types,
            ["string", "secret", "bool", "number", "select", "multiselect", "list"]
        );
        assert_eq!(value["settingsSchema"][1]["required"], true);
        assert_eq!(value["settingsSchema"][4]["options"][0]["value"], "a");
    }

    #[test]
    fn settings_schema_invalid_fields_fall_back_to_error_output() {
        let invalid_schema = [
            vec![
                setting_field("same", SettingType::String),
                setting_field("same", SettingType::Bool),
            ],
            vec![setting_field("Bad", SettingType::String)],
            vec![setting_field("n", SettingType::Number).with_default("text")],
            vec![SettingField::new("token", "Token", SettingType::Secret).with_default("x")],
            vec![SettingField::new("s", "S", SettingType::Select)],
            vec![
                SettingField::new("s", "S", SettingType::Select)
                    .with_default("closed")
                    .with_options(vec![SelectOption::new("open", "Open")]),
            ],
            vec![
                SettingField::new("s", "S", SettingType::Select)
                    .with_option("a", "A")
                    .with_option("a", "B"),
            ],
            vec![
                setting_field("s", SettingType::String)
                    .with_options(vec![SelectOption::new("a", "A")]),
            ],
            vec![setting_field("b", SettingType::Bool).with_placeholder("nope")],
            vec![setting_field("s", SettingType::String).with_description("d".repeat(501))],
            vec![
                SettingField::new("m", "M", SettingType::Multiselect)
                    .with_default(serde_json::json!(["a", "a"]))
                    .with_options(vec![SelectOption::new("a", "A")]),
            ],
            (0..65)
                .map(|i| setting_field(&format!("k{i}"), SettingType::String))
                .collect(),
        ];
        for schema in invalid_schema {
            let output = PluginOutput::new(View::new()).with_settings_schema(schema);
            assert_error_output(&output, "invalid plugin output:");
        }
    }

    #[test]
    fn settings_schema_deserializes_optional_required_default_false() {
        let value: Vec<SettingField> = serde_json::from_str(
            r#"[{"key":"name","label":"Name","type":"string"}]"#,
        )
        .unwrap();
        assert!(!value[0].required);
        assert_eq!(value[0].ty, SettingType::String);
    }
}
