// SPDX-License-Identifier: MIT

//! DevOsd plugin SDK (ABI v1) — placeholder crate.
//!
//! The plugin-facing API (settings/input types, output builder, host-function bindings and the
//! `devosd_fetch`/`devosd_alloc`/`devosd_free` export glue) will be added in WP6. Until then this
//! crate exists so the repository, license and package skeleton are in place.
//!
//! See <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md> for the ABI v1 contract.

/// Plugin ABI version implemented by this SDK.
pub const ABI_VERSION: &str = "1.0.0";
