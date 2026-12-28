// SPDX-License-Identifier: MIT

//! Rust SDK for building [DevOsd](https://github.com/milanpasic92/dev-osd) plugins (WASM, ABI v1).
//!
//! Plugins are `wasm32-unknown-unknown` modules (no WASI) that export `memory`, `devosd_alloc`,
//! `devosd_free` and `devosd_fetch`, and import `http_request`, `secret_get` and `log` from the
//! host module `devosd`.
//!
//! The [`plugin`] attribute macro turns a plain Rust fetch function into a complete plugin: it
//! exports the ABI v1 symbols, embeds the plugin manifest (generated from the same Rust
//! attributes) into the module, builds a [`Context`] from the input JSON, runs the fetch function
//! and serializes/validates the output JSON.
//!
//! ```
//! extern crate dev_osd_plugin_sdk as devosd;
//! use devosd::{Context, Result, Section, Severity};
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
//! fn fetch(ctx: &Context) -> Result<Section> {
//!     let label = ctx.string("label").unwrap_or("Hello");
//!     Ok(Section::new().with_summary(format!("{label} from DevOsd"), Severity::Ok))
//! }
//! ```
//!
//! See the repository `docs/` directory for the author guide and the canonical contract in
//! <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md>.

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
pub use output::{Row, Section, Severity, Summary};
pub use settings::{SettingField, SettingOption, SettingType};

/// The `#[devosd::plugin]` attribute macro. See the crate-level docs and `docs/getting-started.md`.
pub use dev_osd_plugin_sdk_macros::plugin;

/// Plugin ABI version implemented by this SDK (host ABI version `1.0.0`).
pub const ABI_VERSION: &str = "1.0.0";

/// Hard cap on rows returned by a plugin (ABI v1).
pub const MAX_ROWS: usize = 64;
/// Maximum length of a summary or row text in Unicode scalar values.
pub const MAX_TEXT_CHARS: usize = 120;
/// Maximum length of an error message in Unicode scalar values.
pub const MAX_ERROR_CHARS: usize = 240;
/// Maximum output JSON size in bytes (64 KiB).
pub const MAX_OUTPUT_BYTES: usize = 65_536;
/// Maximum input JSON size in bytes (64 KiB).
pub const MAX_INPUT_BYTES: usize = 65_536;

/// Marker that precedes the embedded manifest JSON in the compiled WASM module.
pub const MANIFEST_BEGIN_MARKER: &[u8] = b"\0devosd:manifest:v1\0";
/// Marker that terminates the embedded manifest JSON in the compiled WASM module.
pub const MANIFEST_END_MARKER: &[u8] = b"\0devosd:manifest:end\0";

#[doc(hidden)]
pub mod __private {
    //! Items used by the `#[devosd::plugin]` macro expansion. Not a stable public API.

    pub use crate::abi::{alloc, free, read_buffer, write_buffer};
    pub use crate::private::run_fetch;
}
