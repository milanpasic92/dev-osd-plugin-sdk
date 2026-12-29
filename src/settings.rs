// SPDX-License-Identifier: MIT

//! Settings schema types. Plugin authors normally declare settings inside
//! `#[devosd::plugin(settings = [ ... ])]`; the macro generates the Manifest v2 JSON. The types
//! here mirror the manifest schema for documentation, tooling and tests.
//!
//! The types and validation logic are shared with the proc macro through the internal
//! `dev-osd-plugin-sdk-manifest` crate so compile-time checks and [`SettingField::validate`]
//! enforce exactly the same rules.
//!
//! The same types are also used by [`crate::PluginOutput::settings_schema`] (serialized as
//! `settingsSchema`) for dynamic runtime settings schemas.

pub use dev_osd_plugin_sdk_manifest::{SettingField, SettingOption, SettingType};

/// Alias for [`SettingOption`] (one `{ value, label }` option of a `select`/`multiselect` field).
pub type SelectOption = SettingOption;
