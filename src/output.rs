// SPDX-License-Identifier: MIT

//! Plugin output types and JSON serialization (plugin model v2, WASM v2 output).
//!
//! The host expects `{ "nextRefreshSeconds"?, "view": { "summary"?, "items"?, "error"? } }`.
//! See `docs/abi.md` and the canonical contract `docs/plugin-model-v2.md` §4.3.

use crate::{
    MAX_ERROR_CHARS, MAX_ID_CHARS, MAX_ITEMS, MAX_LABEL_CHARS, MAX_REFRESH_SECONDS,
    MAX_TEXT_CHARS, MAX_VALUE_CHARS, MIN_REFRESH_SECONDS,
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
        let mut seen_ids = BTreeSet::new();
        let mut out = Vec::with_capacity(self.items.len().min(limit));
        for item in self.items.drain(..) {
            if out.len() >= limit {
                break;
            }
            let mut item = item;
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
        self.items = out;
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

/// Complete WASM v2 plugin output: optional `nextRefreshSeconds` plus [`View`].
///
/// Serializes to contract §4.3 output JSON:
/// `{ "nextRefreshSeconds"?: integer, "view": { "summary"?, "items"?, "error"? } }`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginOutput {
    /// Seconds until the next scheduled refresh (host clamps to `5..=3600`; omitted → 60).
    #[serde(
        rename = "nextRefreshSeconds",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub next_refresh_seconds: Option<u64>,
    /// Host-rendered declarative view.
    pub view: View,
}

impl PluginOutput {
    /// Creates output for one view with the default host refresh interval (60 s).
    pub fn new(view: View) -> Self {
        Self {
            next_refresh_seconds: None,
            view,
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

    /// Replaces the view.
    pub fn with_view(mut self, view: View) -> Self {
        self.view = view;
        self
    }

    /// Normalizes the refresh interval, view text, ids, items and error to contract §4.3 limits.
    pub fn normalize(&mut self, max_rows: usize) {
        if let Some(seconds) = self.next_refresh_seconds {
            self.next_refresh_seconds = Some(seconds.clamp(MIN_REFRESH_SECONDS, MAX_REFRESH_SECONDS));
        }
        self.view.normalize(max_rows);
    }

    /// Returns a normalized clone as compact output JSON.
    pub fn to_json(&self, max_rows: usize) -> String {
        let mut normalized = self.clone();
        normalized.normalize(max_rows);
        serde_json::to_string(&normalized)
            .unwrap_or_else(|_| r#"{"view":{"error":"failed to serialize plugin output"}}"#.to_string())
    }
}

impl From<View> for PluginOutput {
    fn from(view: View) -> Self {
        Self::new(view)
    }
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
}
