# Troubleshooting

## Toolchain / target (WASM plugins)

**`error[E0463]: can't find crate for std` / `target wasm32-unknown-unknown not found`**

Install the target for Rust 1.100.0 (also pinned in `rust-toolchain.toml`):

```powershell
rustup toolchain install 1.100.0 --target wasm32-unknown-unknown
rustup target list --installed --toolchain 1.100.0
```

**`rustc` version mismatch**

Both this repo and scaffolded/template projects contain a `rust-toolchain.toml` pinning
`channel = "1.100.0"` and `targets = ["wasm32-unknown-unknown"]`. Run commands inside the project
directory so the toolchain file is picked up; verify with `rustc --version`. Static web plugins
do not need Rust at all.

## CLI

**`'cargo' is not recognized ...` / `error: no such command: devosd`**

The binary is named `cargo-devosd` and must be on `PATH` in Cargo's bin directory
(`%USERPROFILE%\.cargo\bin`). Install with:

```powershell
cargo install --path cli
# or
cargo install --git https://github.com/milanpasic92/dev-osd-plugin-sdk --path cli
```

**`error: no Cargo.toml found in ...`**

Run `cargo devosd build` inside the WASM plugin crate or pass `--path <plugin-dir>`. Web plugins
are static and have no build step.

**Scaffold uses GitHub git dependency and cannot fetch**

Use a local SDK checkout while developing:

```powershell
cargo devosd new my-plugin --sdk-path <path-to-sdk-repo>
```

## Build and manifest validation

**`plugin.wasm does not contain an embedded DevOsd Manifest v2`**

The crate does not use `#[devosd::plugin]` (or the macro output is not linked). Every WASM plugin
entry point must be annotated with `#[devosd::plugin(...)]`; the manifest is generated from its
attributes and embedded between the `\0devosd:manifest:v2\0`/`\0devosd:manifest:end\0` markers.
Static web plugins do not embed a manifest — validate `devosd-plugin.json` directly.

**`generated manifest is invalid: ...` / `error: invalid manifest`**

The CLI lists every validation error. Common cases (Manifest v2, host ABI `2.0.0`):

- `apiVersion '...' is not a valid SemVer range` — use a node-semver range like `^2.0.0`.
- `apiVersion '^1.0.0' is not compatible with DevOsd plugin ABI 2.0.0 (ABI v1 removed)` — ABI v1
  is removed; update to `^2.0.0` and the v2 output/manifest fields.
- `refreshSeconds is not supported in Manifest v2; return nextRefreshSeconds from devosd_fetch
  instead` — remove `refreshSeconds` from the manifest (and `refresh_seconds` from the Rust
  attribute; it is rejected as an unknown attribute). Return `nextRefreshSeconds` in the WASM
  output (`PluginOutput::with_next_refresh_seconds`), clamped 5–3600 s, default 60.
- `secret fields must not have a default` — remove `default` from `secret(...)`; rejected at
  compile time by the macro too.
- `secret key must be declared in capabilities.secrets` — declare the secret setting key in
  `capabilities.secrets` (the WASM macro adds secret setting keys automatically; static web
  manifests must list them).
- `duplicate setting key 'x'` / `duplicate option value 'x'` — keys/option values must be unique.
- `default 'x' is not one of the select options` / `multiselect options` — defaults must be
  declared option values (and multiselect defaults duplicate-free).
- `placeholder is only allowed for string/secret fields` — remove `placeholder` from bool/number/
  select/multiselect/list fields.
- `unknown field` — check for typos; the schema rejects additional properties, including inside
  `capabilities`, `settings[]`, `options[]`, `section` and `settingsEntry`.
- runtime-specific mistakes: `runtime` missing; WASM requires `entry: "plugin.wasm"`,
  `capabilities.{http,secrets}`, `section.{title,maxRows}`, and may include optional
  `settingsEntry: "web/<...>.html"`; web requires `entry: "web/index.html"`,
  `capabilities.secrets` only (`capabilities.http` rejected), `section.{title,height}` (160–1200),
  and optionally `settingsEntry: "web/<...>.html"`. For both runtimes `settingsEntry` must be
  relative under `web/`, end in `.html`, contain no traversal/hidden/empty segments (ASCII path
  chars, ≤ 240 bytes, no reserved Windows names or trailing dot/space), and differ from `entry`
  (`web/index.html` for web; `plugin.wasm` for wasm).
- `id` must match `^[a-z0-9]+(?:-[a-z0-9]+)*$` (lowercase kebab-case, 1–64 chars); `homepage`
  must start with `https://` without whitespace; `version` must be valid SemVer 2.0.0.
- `select`/`multiselect` need non-empty `options`; other types must not have `options`.
- `options` values/labels, `label`, `description(max 500)`, `placeholder(max 120)`, section title,
  etc. exceed their max lengths.
- `apiVersion`/`version` must be strings; `section.maxRows`/`height` must be an integer in range.

You can validate any manifest directly:

```powershell
cargo devosd validate dist/devosd-plugin.json
cargo devosd validate examples/web-panel/devosd-plugin.json
```

Or with the JSON Schema via Node (optional):

```powershell
npx --yes ajv-cli@5 validate --spec=draft2020 -s schema/plugin.schema.json -d dist/devosd-plugin.json
```

**`cargo build failed with exit code: 101 ... current package believes it's in a workspace`**

Plugin projects generated by `cargo devosd new` are standalone (they include an empty `[workspace]`
table). If you manually placed a plugin inside another Cargo workspace, add an empty `[workspace]`
to its `Cargo.toml` or exclude it from the parent workspace.

**`cargo build succeeded but no cdylib .wasm artifact was found`**

Set `crate-type = ["cdylib"]` under `[lib]` in the plugin's `Cargo.toml` (the template already
does this).

## WASM runtime

**HTTP errors**

`http_request` returns `Error::Host` with one of:

- `not_allowed` — URL host is not in manifest `capabilities.http`, or not `https://` port 443,
  or contains userinfo. Add the exact lowercase hostname to `http = [...]` in
  `#[devosd::plugin]`.
- `invalid_request` — malformed request JSON, method/URL/header/body limit issue.
- `timeout` — the 15 s per-request timeout (or remaining fetch budget) elapsed.
- `too_large` — request body > 1 MiB or response body > 2 MiB.
- `network` — DNS/TLS/connection failure.

Redirects are not followed: a 3xx status is returned as a normal response, so handle it yourself.

**`secret_get` returns `None`**

- The name is not listed in `capabilities.secrets` (secret setting keys are added automatically;
  extra names need `secrets = [...]`).
- The secret has not been configured in DevOsd settings (it is stored in Windows Credential
  Manager as `DevOsd:plugin:<id>:<name>`).
- The name is empty or longer than 64 bytes.

**Output is truncated, items are missing, or refresh interval is not what I returned**

- The host normalizes summary/item/label/value/error text (control chars/newlines → spaces) and
  truncates to 120/120/32/120/240 Unicode scalar values; items are capped at
  `min(section.maxRows, 64)`; output/input JSON > 64 KiB puts the plugin in error state (SDK
  replaces oversized output with a v2 error view).
- `nextRefreshSeconds` is optional, defaults to 60 and is **clamped** to `5..=3600` (out-of-range
  values are not rejected); non-integer values are invalid output. The SDK clamps/serializes it
  through `PluginOutput::with_next_refresh_seconds`.
- Invalid or duplicate item `id` values disable auto change detection (first valid occurrence
  wins); stable ids only auto-mark changed when `label`/`text`/`value` changes since the previous
  successful refresh. Invalid/missing tone → `neutral`, highlight → `none`, changed → `false`,
  `Section.collapsed` non-boolean → `false`.
- An item with empty text after normalization, or missing required `text`, is invalid output (the
  host shows an error state). `view.error` non-empty ignores `summary`/`items` for that refresh
  but `nextRefreshSeconds` is still honored.

**Native unit tests see no HTTP response / no secrets**

Host imports only exist inside the DevOsd WASM host. On native targets the SDK shims return no
response/`None` and `log` is a no-op. Test pure logic by constructing `Context` from input JSON
(`Context::from_input_json` or `Context::from_settings`); test the WASM ABI with
`cargo devosd build` and the host. Output normalization/serialization can be tested directly via
`PluginOutput::to_json` / `View::normalize`.

## Web runtime

**Panel shows `WebView2 Runtime not found` / nothing renders**

DevOsd needs Microsoft Edge WebView2 Runtime installed on the machine (normally preinstalled on
Windows 10/11; repair/reinstall it from Microsoft if missing). The rest of the OSD and WASM
plugins keep running; the panel shows host-drawn error lines.

**`window.devosd` is undefined or bridge calls reject**

- Pages must be loaded from the plugin origin `https://plugin.devosd.example/` inside DevOsd; in a
  normal browser there is no injected shim (add a dev-only mock if you test locally, never
  persist real secrets there).
- Every manifest/manifest-declared secret used with `secret.*` must be in `capabilities.secrets`;
  undeclared names reject with `denied`.
- Requests need the protocol envelope (`window.devosd.*` handles it); rejecting with `denied` can
  also mean a non-local origin/document or disabled bridge. `unsupported_op` for `openExternal`
  means the host does not implement the optional `open_external` op.

**Web page network requests blocked**

The host does not block network or inject a restrictive CSP, but your own HTML `<meta
http-equiv="Content-Security-Policy">` may. Extend `connect-src` for fetch/XHR/WebSocket hosts,
`frame-src` for iframes, `img-src`/`media-src`/`script-src`/`style-src` as needed. Do not use
`connect-src 'none'` if the plugin needs network. `file://` and top-level navigation to external
origins are not allowed; use bridge `openExternal` (or allowed popups) for external links.

**Embedded YouTube shows error 153 / player blocked**

Error 153 means the embedded player's requests lack a valid HTTP `Referer`. Use the standard embed
URL with `origin=https://plugin.devosd.example` and
`widget_referrer=https://plugin.devosd.example/` (URL-encoded), allow YouTube hosts in your CSP,
avoid `<meta name="referrer" content="no-referrer">`, and rely on the host default Referer plus its
defensive `Referer` fallback (never strip it). Also set `meta name="referrer"
content="strict-origin-when-cross-origin"`.

**Settings page does not open / Open settings hidden**

`settingsEntry` is optional for **both** runtimes (`web` and `wasm`); it must be a valid
`web/<name>.html` path (nested paths allowed) that exists as a regular file under `web/`, differs
from `entry` (`web/index.html` for web; `plugin.wasm` for wasm), and the plugin must be enabled. Web plugins without it use the
host's panel + generated settings form; WASM plugins without it use the generated manifest
`settings` form and never show Open settings. With `settingsEntry`, the Plugins tab shows **Open
settings** and hides the host flat settings form; a settings page is a separate host-owned window
on the same plugin origin/profile/bridge (it never navigates the main panel/OSD). Settings pages
can call `settings.get`, `settings.set` and `http.request` through the host bridge (host-side
features; the Rust SDK does not implement them); `http.request` requires the host to be in
`capabilities.http` (WASM runtime).

**`localStorage` is empty after reinstall / profile data shared?**

Each plugin id has its own WebView2 user-data folder under `%LOCALAPPDATA%\DevOsd\plugins\<id>\
webview2\`; plugins never share `localStorage`/cookies/cache. Canonical persistent state should
use bridge `storage.*` (`%APPDATA%\DevOsd\plugin-data\<id>\storage.json`), which survives updates
and is removed on uninstall.

## Installing from GitHub in DevOsd

The plugin repository root must contain `devosd-plugin.json` + `plugin.wasm` (WASM) or
`devosd-plugin.json` + `web/index.html` (web package; copy them out of `dist/` for WASM before
committing). The URL must be `https://github.com/<owner>/<repo>` (optionally `.git`, trailing `/`,
or `/tree/<ref>`); other hosts, `/blob/...`, query strings and fragments are rejected. Invalid
archives (traversal/symlinks/oversized), invalid manifests, incompatible apiVersion (v1 rejected
with `ABI v1 removed`), invalid WASM or invalid web packages are rejected with a clear error and
leave existing installs untouched. Web plugins show the direct-internet trust warning; WASM shows
the sandbox/HTTP allowlist/secrets warning. Updates are manual; uninstall removes the plugin
folder, config settings, Credential Manager secrets and bridge storage.
