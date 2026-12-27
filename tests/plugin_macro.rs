// SPDX-License-Identifier: MIT

//! Integration tests for the `#[devosd::plugin]` macro: manifest generation from Rust
//! attributes, all seven setting types, embedded marker bytes and the generated ABI v1 glue.

extern crate dev_osd_plugin_sdk as devosd;

use devosd::{Context, Result, Section, Severity};
use serde_json::Value;

#[devosd::plugin(
    id = "macro-test",
    name = "Macro Test Plugin",
    description = "Tests manifest generation from Rust attributes.",
    author = "tester",
    license = "MIT",
    homepage = "https://github.com/tester/macro-test",
    api_version = "^1.0.0",
    refresh_seconds = 30,
    section(title = "Macro Test", max_rows = 5),
    http = ["api.example.com"],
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
fn fetch(ctx: &Context) -> Result<Section> {
    let name = ctx.string("name").unwrap_or("nobody");
    if name == "fail" {
        return Err("requested failure".into());
    }
    let mut section = Section::new().with_summary(format!("name={name}"), Severity::Ok);
    if ctx.bool("enabled").unwrap_or(false) {
        section = section.with_row(
            format!(
                "count={} mode={} fields={}",
                ctx.number("count").unwrap_or(0.0),
                ctx.string("mode").unwrap_or("?"),
                ctx.string_list("fields").join("+")
            ),
            Severity::Warn,
        );
    }
    Ok(section)
}

mod tests {
    use super::*;

    #[test]
    fn manifest_metadata_and_settings_schema() {
        let manifest: Value = serde_json::from_str(DEVOSD_MANIFEST_JSON).unwrap();
        assert_eq!(manifest["id"], "macro-test");
        assert_eq!(manifest["name"], "Macro Test Plugin");
        assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(manifest["apiVersion"], "^1.0.0");
        assert_eq!(manifest["description"], "Tests manifest generation from Rust attributes.");
        assert_eq!(manifest["author"], "tester");
        assert_eq!(manifest["license"], "MIT");
        assert_eq!(manifest["homepage"], "https://github.com/tester/macro-test");
        assert_eq!(manifest["entry"], "plugin.wasm");
        assert_eq!(manifest["refreshSeconds"], 30);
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
    fn abi_fetch_glue_roundtrips_input_and_output() {
        let input = br#"{"settings":{"name":"Grace","enabled":true,"count":7,"mode":"all","fields":["due","priority"],"tags":["x"]}}"#;
        let input_ptr = __devosd_alloc_export(input.len() as i32);
        assert_ne!(input_ptr, 0);
        assert!(unsafe { devosd::__private::write_buffer(input_ptr, 0, input) });
        let out_ptr = __devosd_fetch_export(input_ptr, input.len() as i32);
        __devosd_free_export(input_ptr, input.len() as i32);
        assert_ne!(out_ptr, 0);

        let json = read_output(out_ptr);
        let value: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["summary"]["text"], "name=Grace");
        assert_eq!(value["summary"]["severity"], "ok");
        assert_eq!(value["rows"][0]["text"], "count=7 mode=all fields=due+priority");
        assert_eq!(value["rows"][0]["severity"], "warn");
    }

    #[test]
    fn abi_fetch_turns_errors_and_bad_input_into_error_json() {
        let input = br#"{"settings":{"name":"fail"}}"#;
        let input_ptr = __devosd_alloc_export(input.len() as i32);
        assert!(unsafe { devosd::__private::write_buffer(input_ptr, 0, input) });
        let out_ptr = __devosd_fetch_export(input_ptr, input.len() as i32);
        __devosd_free_export(input_ptr, input.len() as i32);
        let value: Value = serde_json::from_str(&read_output(out_ptr)).unwrap();
        assert_eq!(value["error"], "requested failure");

        let out_ptr = __devosd_fetch_export(0, 0);
        assert_ne!(out_ptr, 0);
        let value: Value = serde_json::from_str(&read_output(out_ptr)).unwrap();
        assert!(value["error"].as_str().unwrap().contains("missing plugin input"));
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
