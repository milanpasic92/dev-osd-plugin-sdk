# DevOsd plugin author documentation

Guides for writing, building, publishing and installing DevOsd plugins (plugin model v2, host ABI
`2.0.0`) with the Rust SDK, `cargo devosd` CLI, and static web plugin template/examples.

1. [Getting started](getting-started.md) — toolchain, CLI, scaffolding, WASM `fetch`/v2 output
   (`view`, `sections`, `settingsSchema`), static web plugins, building/validating and publishing
   to GitHub.
2. [ABI and output reference](abi.md) — WASM v2 module contract, exports, calling convention,
   input/output JSON (`view`/`sections` including `collapsed`, `settingsSchema`,
   `nextRefreshSeconds`), limits and versioning.
3. [Manifest reference](manifest.md) — Manifest v2 `devosd-plugin.json` fields for WASM and web
   (including `settingsEntry` for both runtimes), settings schema, `section`, `Section.collapsed`
   rendering note, capabilities and how the manifest is generated from Rust.
4. [Host functions and capabilities](host-functions.md) — WASM `http_request`, `secret_get`,
   `log` and the web `window.devosd` bridge (`info`, `storage.*`, declared `secret.*`, `log`,
   optional `open_external`, host-side settings-page `settings.get`/`settings.set`/`http.request`).
5. [Security model](security.md) — WASM sandbox, trusted web runtime/direct internet, CSP,
   secrets, trust warning and supply chain.
6. [Troubleshooting](troubleshooting.md) — common build, validation, WASM and web runtime issues.

The **canonical contract** is maintained in the DevOsd core repository:

- <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md>
- Author guide: <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md>
- Schema: <https://github.com/milanpasic92/dev-osd/blob/main/spec/plugin.schema.json>

These documents summarize and link to it; if anything differs, the core contract and schema win.
ABI v1 is removed.
