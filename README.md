# dev-osd-plugin-sdk

Rust SDK, `cargo devosd` CLI, WASM and web templates and examples for building
[DevOsd](https://github.com/milanpasic92/dev-osd) plugins with **plugin model v2** (host ABI
`2.0.0`): sandboxed WASM plugins (`runtime: "wasm"`) and trusted static WebView2 web plugins
(`runtime: "web"`).

The authoritative contract is maintained in the DevOsd core repository:

- Canonical contract (Manifest v2, WebView2 web runtime/bridge, WASM v2): <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md>
- Plugin author guide: <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md>
- Manifest JSON Schema: <https://github.com/milanpasic92/dev-osd/blob/main/spec/plugin.schema.json>
  (verbatim copy in [`schema/plugin.schema.json`](schema/plugin.schema.json); the canonical copy
  lives in the core repo)

ABI v1 is removed: manifests must use `apiVersion` matching `2.0.0` (e.g. `^2.0.0`), declare
`runtime: "wasm" | "web"` and the runtime-specific `entry`/`section`/`capabilities`.

## Quickstart — WASM plugin (`runtime: "wasm"`)

```powershell
# Rust 1.100.0 + WASM target (pinned by rust-toolchain.toml)
rustup toolchain install 1.100.0 --target wasm32-unknown-unknown

# Install the CLI (from this repo, or from GitHub)
cargo install --path cli
# cargo install --git https://github.com/milanpasic92/dev-osd-plugin-sdk --path cli

# Scaffold a WASM plugin and build it
cargo devosd new my-plugin
cd my-plugin
cargo devosd build
# -> dist/plugin.wasm + dist/devosd-plugin.json (validated against schema/plugin.schema.json)
```

`cargo devosd new my-plugin --sdk-path <path-to-this-repo>` scaffolds with a local path
dependency instead of the GitHub git dependency.

## Quickstart — web plugin (`runtime: "web"`)

Web plugins are static HTML/JS/CSS packages served by DevOsd at
`https://plugin.devosd.example/` in WebView2; **no build step** or Rust crate is required.

- Copy [`templates/web/`](templates/web/) into your repository and edit `devosd-plugin.json` +
  `web/` pages.
- Or start from the fuller working example [`examples/web-panel/`](examples/web-panel/) (bridge
  storage, `window.devosd.info`, declared secret, separate `web/settings.html` page opened by
  **Open settings**, CSP example, `openExternal`).
- Validate the manifest: `cargo devosd validate examples/web-panel/devosd-plugin.json`.
- A complete real-world web plugin with API-key onboarding and embedded media lives at
  `https://github.com/milanpasic92/dev-osd-plugin-youtube`.

Web plugins are **trusted code with direct HTTPS internet access** (no host network allowlist);
the DevOsd install trust warning discloses this. Use the `window.devosd` bridge for host
capabilities (`storage.*`, declared `secret.*`, `info`, `log`, optional `openExternal`), keep CSP
plugin-owned, and provide a separate settings page via manifest `settingsEntry` for options/API
keys. See [docs/host-functions.md](docs/host-functions.md) and [docs/security.md](docs/security.md).

`settingsEntry` is also supported for `runtime: "wasm"` manifests (`settings_entry =
"web/settings.html"` in `#[devosd::plugin(...)]`): the package gains an optional `web/` settings
assets directory, `entry` stays `plugin.wasm`, and the Plugins tab opens the separate settings
window with the `window.devosd` bridge (`settings.get`, `settings.set`, `http.request` are
host/WebView2-side; the Rust SDK only emits the manifest field and `Section.collapsed`).

## Layout

| Path | Purpose |
| --- | --- |
| `Cargo.toml`, `src/` | SDK crate `dev-osd-plugin-sdk` (MIT): v2 output types (`PluginOutput`, `View`, `Section`, `Summary`, `Item`, `Tone`, `Highlight`, dynamic `SettingField`/`SettingType`/`SettingOption`), `Context`, host wrappers, `#[devosd::plugin]` macro re-export, Manifest v2 embedding and WASM v2 exports. |
| `macros/` | Proc-macro crate `dev-osd-plugin-sdk-macros` implementing `#[devosd::plugin]` (metadata, settings schema, Manifest v2 generation, WASM v2 glue). |
| `manifest/` | Internal shared Manifest v2 settings types + validation used by the SDK and macro. |
| `cli/` | `cargo devosd` CLI (`cargo-devosd`): `build`, `validate` (WASM + web manifests), `new`, `init`. |
| `schema/plugin.schema.json` | Verbatim copy of the canonical Manifest v2 schema from the core repo; embedded by the CLI. |
| `templates/minimal/` | WASM plugin project template used by `cargo devosd new` / `init`. |
| `templates/web/` | Static web plugin template (`devosd-plugin.json` + `web/`). |
| `examples/hello/` | WASM example: HTTP + secret/string/select settings, multi-section output (including `Section::with_collapsed`) and dynamic `settingsSchema`. |
| `examples/web-panel/` | Static web example: bridge storage/secret/log/openExternal + separate settings page. |
| `docs/` | Author documentation: getting started, ABI, manifest, host functions/bridge, security, troubleshooting. |
| `rust-toolchain.toml` | Pins Rust 1.100.0 and the `wasm32-unknown-unknown` target. |

## Documentation

- [Getting started](docs/getting-started.md) — WASM and web plugin workflows
- [ABI and output reference](docs/abi.md) — WASM v2 module/input/output/view/limits/versioning
- [Manifest reference](docs/manifest.md) — Manifest v2 for WASM and web plugins
- [Host functions and capabilities](docs/host-functions.md) — WASM imports + web `window.devosd` bridge
- [Security model](docs/security.md) — sandbox, trusted web runtime, secrets, CSP, trust warning
- [Troubleshooting](docs/troubleshooting.md) — common build, validation and runtime issues

## Plugin contract (summary)

- **WASM (`runtime: "wasm"`):** `wasm32-unknown-unknown`, `crate-type = ["cdylib"]`, no WASI;
  exports `memory`, `devosd_alloc`, `devosd_free`, `devosd_fetch`; imports (module `devosd` only)
  `http_request`, `secret_get`, `log`. Manifest `devosd-plugin.json` is generated from
  `#[devosd::plugin(...)]` attributes, embedded in the WASM module and extracted/validated by
  `cargo devosd build` (optional `settings_entry = "web/settings.html"` adds `settingsEntry` and
  an optional `web/` settings assets directory). Output JSON `{ "nextRefreshSeconds"?, "view":
  {...} }` (single section) or `{ "nextRefreshSeconds"?, "sections": [...], "settingsSchema"?: [...]
  }` (ABI 2.x additive: 1–16 sections with optional `collapsed` boolean, dynamic settings form
  replacing manifest `settings` UI; manifest settings stay bootstrap/fallback), with host-clamped
  refresh interval (default 60 s, 5–3600 s), stable item `id` auto change detection (namespaced
  per section), `tone`/`highlight`/`changed` markers; items capped at `min(section.maxRows, 64)`,
  section title 64, text 120/label 32/value 120/error 240, 0–64 settings fields, output/input
  64 KiB, code 16 MiB, memory 64 MiB, fetch 30 s.
- **Web (`runtime: "web"`):** static `web/` package (`entry: "web/index.html"`, optional
  `settingsEntry` e.g. `"web/settings.html"`), Manifest v2 with `capabilities.secrets` only
  (`http` rejected), `section: { title, height }`; no build step; served at
  `https://plugin.devosd.example/` with direct HTTPS internet access and the `window.devosd`
  bridge; requires Microsoft Edge WebView2 Runtime on the user's machine.
- Published plugin repositories must have `devosd-plugin.json` and `plugin.wasm` (WASM) or
  `devosd-plugin.json` + `web/` (web) at the repo root (see the core specification for the GitHub
  install flow).

## Development

```powershell
$env:CARGO_TARGET_DIR = 'E:\cargo-target-devosd-sdk'
cargo test --workspace
cargo devosd build --path examples/hello                  # WASM example (after building/installing CLI)
cargo devosd validate examples/hello/dist/devosd-plugin.json
cargo devosd validate examples/web-panel/devosd-plugin.json
```

## License

MIT — see [LICENSE](LICENSE). Copyright (c) 2026 milanpasic92.
