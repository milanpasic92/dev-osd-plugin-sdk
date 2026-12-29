// SPDX-License-Identifier: MIT

//! Integration tests for the `#[devosd::plugin]` macro: Manifest v2 generation from Rust
//! attributes, all seven setting types, embedded marker bytes and the generated WASM v2 glue.

extern crate dev_osd_plugin_sdk as devosd;

use devosd::{
    Context, Highlight, Item, PluginOutput, Result, Section, SelectOption, SettingField,
    SettingType, Summary, Tone, View,
};
use serde_json::Value;

#[devosd::plugin(
    id = "macro-test",
    name = "Macro Test Plugin",
    description = "Tests Manifest v2 generation from Rust attributes.",
    author = "tester",
    license = "MIT",
    homepage = "https://github.com/tester/macro-test",
    api_version = "^2.0.0",
    section(title = "Macro Test", max_rows = 5),
    http = ["api.example.com"],
    settings_entry = "web/settings.html",
    settings = [
        secret(
            key = "api_token",
            label = "API token",
            required = true,
            description = "Secret value",
            placeholder = "token...",
        ),
        string(
            key = "name",
            label = "Name",
            default = "Ada",
            description = "Display name",
            placeholder = "e.g. Ada",
        ),
        bool(key = "enabled", label = "Enabled", default = true),
        number(key = "count", label = "Count", default = 3),
        select(
            key = "mode",
            label = "Mode",
            default = "open",
            options = [("open", "Open only"), ("all", "All")],
        ),
        multiselect(
            key = "fields",
            label = "Fields",
            default = ["due", "priority"],
            options = [("due", "Due date"), ("priority", "Priority")],
        ),
        list(key = "tags", label = "Tags", default = ["archived"]),
    ],
)]
fn fetch(ctx: &Context) -> Result<PluginOutput> {
    let name = ctx.string("name").unwrap_or("nobody");
    if name == "fail" {
        return Err("requested failure".into());
    }
    if name == "sections" {
        return Ok(PluginOutput::from_sections([
            Section::new("Profile")
                .with_id("profile")
                .with_collapsed(true)
                .with_summary("dynamic output", Tone::Ok)
                .with_item(Item::new("row one").id("row-1")),
            Section::new("More")
                .with_max_rows(2)
                .with_items((0..4).map(|i| Item::new(format!("more {i}")))),
        ])
        .with_settings_schema([
            SettingField::new("name", "Name", SettingType::String).with_default("Ada"),
            SettingField::new("mode", "Mode", SettingType::Select)
                .with_option("open", "Open")
                .with_option("all", "All")
                .with_default("open"),
            SettingField::new("days", "Days", SettingType::Multiselect)
                .with_options(vec![SelectOption::new("mon", "Monday")])
                .with_default(serde_json::json!(["mon"])),
        ])
        .with_next_refresh_seconds(15));
    }
    let mut view = View::new().with_summary_item(
        Summary::with_tone(format!("name={name}"), Tone::Ok)
            .changed(true)
            .highlight(Highlight::Warn),
    );
    if name == "many" {
        for index in 0..7 {
            view = view.with_item(Item::new(format!("item {index}")));
        }
        return Ok(PluginOutput::new(view));
    }
    if ctx.bool("enabled").unwrap_or(false) {
        view = view.with_item(
            Item::new(format!(
                "count={} mode={} fields={}",
                ctx.number("count").unwrap_or(0.0),
                ctx.string("mode").unwrap_or("?"),
                ctx.string_list("fields").join("+")
            ))
            .id("status")
            .label("INFO")
            .value("v2")
            .tone(Tone::Warn)
            .highlight(Highlight::Ok),
        );
    }
    Ok(PluginOutput::new(view).with_next_refresh_seconds(30))
}

mod tests {
    use super::*;

    #[test]
    fn manifest_metadata_and_settings_schema() {
        let manifest: Value = serde_json::from_str(DEVOSD_MANIFEST_JSON).unwrap();
        assert_eq!(manifest["id"], "macro-test");
        assert_eq!(manifest["name"], "Macro Test Plugin");
        assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(manifest["apiVersion"], "^2.0.0");
        assert_eq!(manifest["description"], "Tests Manifest v2 generation from Rust attributes.");
        assert_eq!(manifest["author"], "tester");
        assert_eq!(manifest["license"], "MIT");
        assert_eq!(manifest["homepage"], "https://github.com/tester/macro-test");
        assert_eq!(manifest["runtime"], "wasm");
        assert_eq!(manifest["entry"], "plugin.wasm");
        assert!(manifest.get("refreshSeconds").is_none());
        assert_eq!(manifest["settingsEntry"], "web/settings.html");
        assert_eq!(manifest["capabilities"]["http"], serde_json::json!(["api.example.com"]));
        assert_eq!(
            manifest["capabilities"]["secrets"],
            serde_json::json!(["api_token"])
        );
        assert_eq!(
            manifest["section"],
            serde_json::json!({ "title": "Macro Test", "maxRows": 5 })
        );

        let settings = manifest["settings"].as_array().unwrap();
        assert_eq!(settings.len(), 7);
        let types: Vec<&str> = settings
            .iter()
            .map(|s| s["type"].as_str().unwrap())
            .collect();
        assert_eq!(
            types,
            [
                "secret",
                "string",
                "bool",
                "number",
                "select",
                "multiselect",
                "list"
            ]
        );
        // Secret field: required, no default, placeholder/description kept.
        assert_eq!(settings[0]["key"], "api_token");
        assert_eq!(settings[0]["required"], true);
        assert!(settings[0].get("default").is_none());
        assert_eq!(settings[0]["placeholder"], "token...");
        assert_eq!(settings[0]["description"], "Secret value");
        // Non-secret defaults and options.
        assert_eq!(settings[1]["default"], "Ada");
        assert_eq!(settings[2]["default"], true);
        assert_eq!(settings[3]["default"], 3);
        assert_eq!(settings[4]["default"], "open");
        assert_eq!(settings[4]["options"][1]["value"], "all");
        assert_eq!(settings[5]["default"], serde_json::json!(["due", "priority"]));
        assert_eq!(settings[5]["options"][0]["label"], "Due date");
        assert_eq!(settings[6]["default"], serde_json::json!(["archived"]));
        assert!(settings[6].get("options").is_none());
        assert!(settings[6].get("placeholder").is_none());
    }

    #[test]
    fn manifest_is_embedded_between_markers_in_module_data() {
        let embedded = &__DEVOSD_MANIFEST_EMBED;
        let begin = devosd::MANIFEST_BEGIN_MARKER;
        let end = devosd::MANIFEST_END_MARKER;
        assert!(embedded.starts_with(begin));
        assert!(embedded.ends_with(end));
        let json = &embedded[begin.len()..embedded.len() - end.len()];
        assert_eq!(std::str::from_utf8(json).unwrap(), DEVOSD_MANIFEST_JSON);
        // Sanity: manifest JSON contains no NUL bytes (markers are unambiguous).
        assert!(!json.contains(&0));
    }

    #[test]
    fn abi_fetch_glue_roundtrips_input_and_v2_output() {
        let input = br#"{"settings":{"name":"Grace","enabled":true,"count":7,"mode":"all","fields":["due","priority"],"tags":["x"]}}"#;
        let input_ptr = __devosd_alloc_export(input.len() as i32);
        assert_ne!(input_ptr, 0);
        assert!(unsafe { devosd::__private::write_buffer(input_ptr, 0, input) });
        let out_ptr = __devosd_fetch_export(input_ptr, input.len() as i32);
        __devosd_free_export(input_ptr, input.len() as i32);
        assert_ne!(out_ptr, 0);

        let json = read_output(out_ptr);
        let value: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["nextRefreshSeconds"], 30);
        assert_eq!(value["view"]["summary"]["text"], "name=Grace");
        assert_eq!(value["view"]["summary"]["tone"], "ok");
        assert_eq!(value["view"]["summary"]["changed"], true);
        assert_eq!(value["view"]["summary"]["highlight"], "warn");
        assert_eq!(value["view"]["items"][0]["id"], "status");
        assert_eq!(value["view"]["items"][0]["label"], "INFO");
        assert_eq!(
            value["view"]["items"][0]["text"],
            "count=7 mode=all fields=due+priority"
        );
        assert_eq!(value["view"]["items"][0]["value"], "v2");
        assert_eq!(value["view"]["items"][0]["tone"], "warn");
        assert_eq!(value["view"]["items"][0]["highlight"], "ok");
        assert_eq!(value["view"]["items"][0]["changed"], false);
        assert!(value["view"].get("error").is_none());
    }

    #[test]
    fn abi_fetch_glue_emits_sections_and_dynamic_settings_schema() {
        let input = br#"{"settings":{"name":"sections"}}"#;
        let input_ptr = __devosd_alloc_export(input.len() as i32);
        assert!(unsafe { devosd::__private::write_buffer(input_ptr, 0, input) });
        let out_ptr = __devosd_fetch_export(input_ptr, input.len() as i32);
        __devosd_free_export(input_ptr, input.len() as i32);
        let value: Value = serde_json::from_str(&read_output(out_ptr)).unwrap();
        assert_eq!(value["nextRefreshSeconds"], 15);
        assert!(value.get("view").is_none());
        let sections = value["sections"].as_array().unwrap();
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0]["id"], "profile");
        assert_eq!(sections[0]["title"], "Profile");
        assert_eq!(sections[0]["collapsed"], true);
        assert_eq!(sections[0]["summary"]["text"], "dynamic output");
        assert_eq!(sections[0]["items"][0]["id"], "row-1");
        assert_eq!(sections[1]["maxRows"], 2);
        assert_eq!(sections[1]["collapsed"], false);
        assert_eq!(sections[1]["items"].as_array().unwrap().len(), 2);
        let schema = value["settingsSchema"].as_array().unwrap();
        assert_eq!(schema.len(), 3);
        assert_eq!(schema[1]["type"], "select");
        assert_eq!(schema[1]["options"][1]["value"], "all");
        assert_eq!(schema[2]["default"], serde_json::json!(["mon"]));
    }

    #[test]
    fn abi_fetch_turns_errors_and_bad_input_into_view_error_json() {
        let input = br#"{"settings":{"name":"fail"}}"#;
        let input_ptr = __devosd_alloc_export(input.len() as i32);
        assert!(unsafe { devosd::__private::write_buffer(input_ptr, 0, input) });
        let out_ptr = __devosd_fetch_export(input_ptr, input.len() as i32);
        __devosd_free_export(input_ptr, input.len() as i32);
        let value: Value = serde_json::from_str(&read_output(out_ptr)).unwrap();
        assert_eq!(value["view"]["error"], "requested failure");
        assert!(value.get("error").is_none());

        let out_ptr = __devosd_fetch_export(0, 0);
        assert_ne!(out_ptr, 0);
        let value: Value = serde_json::from_str(&read_output(out_ptr)).unwrap();
        assert!(value["view"]["error"]
            .as_str()
            .unwrap()
            .contains("missing plugin input"));
    }

    #[test]
    fn output_normalization_is_applied_by_macro_glue() {
        // `max_rows = 5`: first seven items from a view are truncated to five.
        let input = br#"{"settings":{"name":"many","enabled":true}}"#;
        let input_ptr = __devosd_alloc_export(input.len() as i32);
        assert!(unsafe { devosd::__private::write_buffer(input_ptr, 0, input) });
        let out_ptr = __devosd_fetch_export(input_ptr, input.len() as i32);
        __devosd_free_export(input_ptr, input.len() as i32);
        let value: Value = serde_json::from_str(&read_output(out_ptr)).unwrap();
        let items = value["view"]["items"].as_array().unwrap();
        assert_eq!(items.len(), 5);
        assert_eq!(items[4]["text"], "item 4");
        assert!(value.get("nextRefreshSeconds").is_none());
    }

    #[test]
    fn alloc_and_free_edge_cases() {
        assert_eq!(__devosd_alloc_export(0), 0);
        assert_eq!(__devosd_alloc_export(-1), 0);
        __devosd_free_export(0, 10);
    }

    fn read_output(ptr: i32) -> String {
        let len_bytes = unsafe { devosd::__private::read_buffer(ptr, 0, 4) }.unwrap();
        let len = u32::from_le_bytes([
            len_bytes[0],
            len_bytes[1],
            len_bytes[2],
            len_bytes[3],
        ]) as usize;
        let bytes = unsafe { devosd::__private::read_buffer(ptr, 4, len) }.unwrap();
        __devosd_free_export(ptr, (4 + len) as i32);
        String::from_utf8(bytes).unwrap()
    }
}
