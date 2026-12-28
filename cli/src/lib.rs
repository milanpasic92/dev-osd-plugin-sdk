// SPDX-License-Identifier: MIT

//! `cargo devosd`: build, validate and scaffold DevOsd plugins (plugin model v2, host ABI 2.0.0).

pub mod build;
pub mod scaffold;
pub mod validate;

/// The manifest JSON Schema bundled into the CLI (copy of the canonical core schema; see
/// `schema/README.md`).
pub const SCHEMA_JSON: &str = include_str!("../../schema/plugin.schema.json");

/// The plugin ABI version provided by DevOsd for plugin model v2.
pub const ABI_VERSION: &str = "2.0.0";

/// Marker preceding the embedded manifest JSON in a plugin WASM module (must match the SDK).
pub const MANIFEST_BEGIN_MARKER: &[u8] = b"\0devosd:manifest:v2\0";
/// Marker terminating the embedded manifest JSON in a plugin WASM module.
pub const MANIFEST_END_MARKER: &[u8] = b"\0devosd:manifest:end\0";
