// SPDX-License-Identifier: MIT

//! Rust SDK for building [DevOsd](https://github.com/milanpasic92/dev-osd) plugins (WASM,
//! plugin model v2 / host ABI 2.0.0).
//!
//! Plugins are `wasm32-unknown-unknown` modules (no WASI) that export `memory`, `devosd_alloc`,
//! `devosd_free` and `devosd_fetch`, and import `http_request`, `secret_get` and `log` from the
//! host module `devosd`.
//!
//! The [`plugin`] attribute macro turns a plain Rust fetch function into a complete plugin: it
//! exports the ABI v2 symbols, embeds the Manifest v2 JSON (generated from the same Rust
//! attributes) into the module, builds a [`Context`] from the input JSON, runs the fetch function
//! and serializes/validates the v2 output JSON (`{ nextRefreshSeconds?, view | sections,
//! settingsSchema? }`).
//!
//! ```
//! extern crate dev_osd_plugin_sdk as devosd;
//! use devosd::{Context, Item, PluginOutput, Result, Tone, View};
//!
//! #[devosd::plugin(
//!     id = "example",
//!     name = "Example",
//!     description = "Minimal example plugin.",
//!     author = "you",
//!     license = "MIT",
//!     homepage = "https://github.com/you/example",
//!     section(title = "Example", max_rows = 3),
//!     settings = [
//!         string(key = "label", label = "Label", default = "Hello"),
//!     ],
//! )]
//! fn fetch(ctx: &Context) -> Result<PluginOutput> {
//!     let label = ctx.string("label").unwrap_or("Hello");
//!     Ok(PluginOutput::new(
//!         View::new()
//!             .with_summary(format!("{label} from DevOsd"), Tone::Ok)
//!             .with_item(Item::new("Edit src/lib.rs to build your plugin.")),
//!     ))
//! }
//! ```
//!
//! Web plugins (`runtime: "web"`) are static HTML/JS/CSS packages built from the web template in
//! `templates/web/` and examples in `examples/web-panel/`; see `docs/` and the canonical contract
//! <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md>.

#![forbid(unsafe_op_in_unsafe_fn)]

extern crate self as devosd;

mod abi;
mod context;
mod error;
mod host;
mod output;
mod private;
mod settings;

pub use context::Context;
pub use error::{Error, Result};
pub use host::{
    http_request, log, secret_get, HttpRequest, HttpResponse, LogLevel,
};
pub use output::{
    is_valid_item_id, Highlight, Item, PluginOutput, Section, Summary, Tone, View,
};
pub use settings::{SelectOption, SettingField, SettingOption, SettingType};

/// The `#[devosd::plugin]` attribute macro. See the crate-level docs and `docs/getting-started.md`.
pub use dev_osd_plugin_sdk_macros::plugin;

/// Plugin ABI version implemented by this SDK (host plugin ABI `2.0.0`).
pub const ABI_VERSION: &str = "2.0.0";

/// Hard cap on `view.items` and `sections[].items` returned by a plugin (contract §4.3).
pub const MAX_ITEMS: usize = 64;
/// Maximum number of sections in a multi-section output (ABI 2.x additive).
pub const MAX_SECTIONS: usize = 16;
/// Maximum length of a section title in Unicode scalar values (ABI 2.x additive).
pub const MAX_SECTION_TITLE_CHARS: usize = 64;
/// Maximum number of fields in a dynamic `settingsSchema` (ABI 2.x additive).
pub const MAX_SETTINGS_FIELDS: usize = 64;
/// Maximum length of a summary or item text in Unicode scalar values.
pub const MAX_TEXT_CHARS: usize = 120;
/// Maximum length of an item label in Unicode scalar values.
pub const MAX_LABEL_CHARS: usize = 32;
/// Maximum length of an item value in Unicode scalar values.
pub const MAX_VALUE_CHARS: usize = 120;
/// Maximum length of an error message in Unicode scalar values.
pub const MAX_ERROR_CHARS: usize = 240;
/// Maximum length of a stable item id in ASCII bytes.
pub const MAX_ID_CHARS: usize = 64;
/// Default host refresh interval in seconds when `nextRefreshSeconds` is omitted.
pub const DEFAULT_REFRESH_SECONDS: u64 = 60;
/// Minimum host-clamped refresh interval in seconds.
pub const MIN_REFRESH_SECONDS: u64 = 5;
/// Maximum host-clamped refresh interval in seconds.
pub const MAX_REFRESH_SECONDS: u64 = 3600;
/// Maximum output JSON size in bytes (64 KiB).
pub const MAX_OUTPUT_BYTES: usize = 65_536;
/// Maximum input JSON size in bytes (64 KiB).
pub const MAX_INPUT_BYTES: usize = 65_536;

/// Marker that precedes the embedded Manifest v2 JSON in the compiled WASM module.
pub const MANIFEST_BEGIN_MARKER: &[u8] = b"\0devosd:manifest:v2\0";
/// Marker that terminates the embedded Manifest v2 JSON in the compiled WASM module.
pub const MANIFEST_END_MARKER: &[u8] = b"\0devosd:manifest:end\0";

#[doc(hidden)]
pub mod __private {
    //! Items used by the `#[devosd::plugin]` macro expansion. Not a stable public API.

    pub use crate::abi::{alloc, free, read_buffer, write_buffer};
    pub use crate::private::run_fetch;
}
