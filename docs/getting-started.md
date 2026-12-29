# Getting started

This guide takes you from a clean machine to a DevOsd plugin repository that DevOsd can install
from GitHub. **Plugin model v2** (host ABI `2.0.0`) has two runtimes:

- `runtime: "wasm"` — sandboxed `wasm32-unknown-unknown` module built with the Rust SDK; returns
  a declarative `view` refreshed on a host-driven timer.
- `runtime: "web"` — trusted static HTML/JS/CSS package served by DevOsd in WebView2 at
  `https://plugin.devosd.example/` (direct HTTPS internet access + the `window.devosd` bridge);
  **no build step**.

The runtime contract is the canonical
[plugin model v2 contract](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md)
(author guide:
[`docs/plugins.md`](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md)).

## 1. Prerequisites

- Windows (DevOsd is a Windows OSD; WASM plugins target `wasm32-unknown-unknown`).
- Rust **1.100.0** with the `wasm32-unknown-unknown` target (only needed for WASM plugins). The
  SDK repository and scaffolded WASM projects include a `rust-toolchain.toml` that pins both:

  ```powershell
  rustup toolchain install 1.100.0 --target wasm32-unknown-unknown
  ```

- No WASI target is needed or allowed: WASM plugins are plain `wasm32-unknown-unknown` modules
  and all I/O goes through the host functions `http_request`, `secret_get` and `log`.
- Microsoft Edge WebView2 Runtime on the machine only for **using** `runtime: "web"` plugins in
  DevOsd (normally preinstalled on Windows 10/11); building a static web package needs nothing.

## 2. Install the `cargo devosd` CLI

From a checkout of this repository:

```powershell
cargo install --path cli
```

Or directly from GitHub:

```powershell
cargo install --git https://github.com/milanpasic92/dev-osd-plugin-sdk --path cli
```

This installs the binary `cargo-devosd`, which Cargo invokes as `cargo devosd ...`. Check it:

```powershell
cargo devosd --help
cargo devosd --version
```

## 3. Choose and scaffold a plugin

### 3a. WASM plugin (`runtime: "wasm"`)

```powershell
cargo devosd new my-plugin
cd my-plugin
```

`cargo devosd new <name>` creates a project from `templates/minimal` and normalizes `<name>` to a
lowercase kebab-case plugin id. It writes:

```text
my-plugin/
  Cargo.toml            # crate-type = ["cdylib"], SDK dependency `devosd`
  src/lib.rs            # #[devosd::plugin] metadata + fetch() returning a v2 View/PluginOutput
  README.md             # step-by-step build/publish/install notes
  rust-toolchain.toml   # Rust 1.100.0 + wasm32-unknown-unknown
  .gitignore            # /target, /dist, /Cargo.lock
```

Use `cargo devosd init [DIR]` to scaffold into an existing empty directory instead.

By default the generated `Cargo.toml` depends on the SDK as an unpinned git dependency
(`git = "https://github.com/milanpasic92/dev-osd-plugin-sdk"`). When developing against a local
SDK checkout, pass:

```powershell
cargo devosd new my-plugin --sdk-path F:\projects\DevOsd-plugin-sdk
```

**Reproducibility — pin the SDK before publishing.** A git dependency without `tag` or `rev`
resolves to the latest commit on the default branch, so a fresh build or `cargo update` can pick
up a newer SDK without warning. There is no SDK release tag yet; pin an exact commit with `rev`
(or use `tag` once release tags exist) in the plugin's `Cargo.toml` and commit `Cargo.lock`:

```toml
# no release tag exists yet — pin an exact commit
devosd = { package = "dev-osd-plugin-sdk", git = "https://github.com/milanpasic92/dev-osd-plugin-sdk", rev = "<full-commit-sha>" }
# or, once tags are published:
# devosd = { package = "dev-osd-plugin-sdk", git = "https://github.com/milanpasic92/dev-osd-plugin-sdk", tag = "v0.1.0" }
```

The template contains a reminder comment above the dependency. Do not publish a machine-local
`path = ...` dependency from `--sdk-path` — convert it to a pinned `git` dependency first.

Before publishing, edit `author`, `homepage` and `license` in `src/lib.rs`. The scaffold sanitizes
the Git/system author name: `author` keeps spaces (e.g. `John Doe`), while the homepage GitHub
owner slug strips whitespace and characters outside `[A-Za-z0-9-]` (e.g.
`https://github.com/JohnDoe/my-plugin`).

### 3b. Web plugin (`runtime: "web"`, no build step)

Copy the static template (or the fuller working example) into a new folder and edit it:

```powershell
# template: devosd-plugin.json + web/index.html + optional web/settings.html + js/css + README
# example:  examples/web-panel/ (bridge storage/info/secret/log/openExternal + settings page)
```

`templates/web/` and `examples/web-panel/` are plain static packages (WASM plugins may also declare
the same optional `settingsEntry` with a `web/` settings assets directory; see §4):

```text
my-web-plugin/
  devosd-plugin.json      # runtime: "web", entry: "web/index.html",
                          # optional settingsEntry: "web/settings.html",
                          # capabilities: { secrets: [...] }, settings: [...],
                          # section: { title, height }
  web/
    index.html            # main panel served at https://plugin.devosd.example/index.html
    settings.html         # optional separate settings page (Open settings window)
    app.js, settings.js, style.css, ...  # static assets (regular files only)
```

Edit `id` (never change after release), `name`, `version`, `author`, `homepage` (`https://…`),
`section.title`/`height` (160–1200), declared `capabilities.secrets` and pages/scripts. Web
plugins use `window.devosd` for host capabilities: `info()`, `storage.get/set/remove`,
`secret.get/set/delete` (declared names only), `log`, optional `openExternal`. Direct HTTPS
`fetch`/XHR/media/iframes are allowed because web plugins are trusted code with no host network
allowlist; declare your own CSP in the HTML `<meta>` tag to match your hosts. There is no build
step and no Rust crate. See `templates/web/README.md` and `examples/web-panel/README.md`.

## 4. Write the fetch function (WASM)

Metadata, settings schema, section and capabilities all live in one Rust attribute on `fetch`:

```rust
use devosd::{Context, Item, PluginOutput, Result, Tone, View};

#[devosd::plugin(
    id = "my-plugin",
    name = "My Plugin",
    description = "Shows something useful in the OSD.",
    author = "your-handle",
    license = "MIT",
    homepage = "https://github.com/your-handle/my-plugin",
    api_version = "^2.0.0",
    section(title = "My Plugin", max_rows = 5),
    http = ["api.example.com"],
    settings = [
        secret(key = "api_token", label = "API token", required, placeholder = "token..."),
        string(key = "user", label = "User", default = "me"),
        select(
            key = "mode",
            label = "Mode",
            default = "short",
            options = [("short", "Short"), ("long", "Long")],
        ),
    ],
)]
fn fetch(ctx: &Context) -> Result<PluginOutput> {
    let user = ctx.string("user").unwrap_or("me");
    let mode = ctx.string("mode").unwrap_or("short");
    let Some(token) = ctx.secret_get("api_token") else {
        return Ok(PluginOutput::from_error("Missing API token"));
    };

    let request = devosd::HttpRequest::get(format!("https://api.example.com/users/{user}"))
        .header("Authorization", format!("Bearer {token}"));
    let response = ctx.http_request(&request)?;
    if !response.is_success() {
        return Ok(PluginOutput::from_error(format!("HTTP {}", response.status)));
    }
    let body = response.json()?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or(user);

    let view = View::new()
        .with_summary(format!("{name} ({mode})"), Tone::Ok)
        .with_item(
            Item::new("One item of text")
                .id("row-1")            // stable id → host auto change detection
                .label("LABEL")
                .value("value")
                .tone(Tone::Neutral)
                .highlight(devosd::Highlight::None),
        );
    Ok(PluginOutput::new(view).with_next_refresh_seconds(60)) // optional; host defaults/clamps
}
```

Key points:

- **Manifest v2 is generated from Rust** (`runtime: "wasm"`, `entry: "plugin.wasm"`,
  `apiVersion: "^2.0.0"`, `capabilities`, `settings`, `section: { title, maxRows }`, and optional
  `settingsEntry` from `settings_entry = "web/settings.html"`) and embedded in the WASM module; do
  not hand-write `devosd-plugin.json` for WASM plugins.
- **Settings** types: `string`, `secret`, `bool`, `number`, `select`, `multiselect`, `list`.
  Secret fields never have a `default` (compile error), are never passed in the fetch input JSON,
  and are read with `ctx.secret_get("key")`; every secret setting key is automatically added to
  `capabilities.secrets` (extra names can be declared with `secrets = [...]`).
- **`http` allowlist**: `http = ["api.example.com"]` lists exact lowercase hostnames. Requests to
  any other host (or non-HTTPS/port 443 with userinfo) fail with `not_allowed`. There is no
  network allowlist for `runtime: "web"` (web manifests reject `capabilities.http`).
- **v2 output**: return `Result<View>` (host default refresh interval 60 s), `Result<Vec<Section>>`
  (multi-section output) or `Result<PluginOutput>` with `.with_next_refresh_seconds(seconds)`
  (host clamps 5–3600). `View` has optional `summary` (`text`, `tone`, `changed`, `highlight`),
  up to `max_rows` `items` (`id`, `label`, `text`, `value`, `tone`, `changed`, `highlight`)
  and/or `error`. Item text is required (1–120 chars); stable `id` enables host auto change
  detection on label/text/value changes. Returning `Err(...)` becomes `view.error` (plugin error
  state). One deliberate SDK/host divergence on empty item text: the SDK normalizer silently drops
  items whose text is empty after normalization (an empty input string; whitespace/control chars
  normalize to spaces), whereas the host rejects a raw output containing an item with empty text
  as invalid output for that refresh — SDK-produced plugins therefore never emit that invalid
  item.
- **Multi-section output (`sections`)**: `PluginOutput::from_sections([...])` or
  `PluginOutput::new(view).with_sections([...])` emits 1–16 `Section`s (`Section::new(title)` +
  `.with_id()`, `.with_max_rows()`, `.with_collapsed(bool)`, `.with_summary()`, `.with_item()`,
  `.with_items()`, `.with_error()`). Exactly one of `view` or `sections` must be set (the builders
  enforce it; both/neither/empty/>16/empty title after normalization is invalid output and the SDK
  emits a `view.error` fallback so the host shows the error state). Each section has its own
  optional summary/items/error, `collapsed` (default `false`; sets the initial collapsed state of
  the clickable section header arrow `▾`/`▸`, non-boolean → `false`, the host remembers user
  toggles per section in the session and still shows errors), and `maxRows` (default manifest
  `section.maxRows`, clamped to 1–64), the same item limits as `view`, and its own change-tracking
  namespace (`section.id` when valid, otherwise title). The 64 KiB output cap is shared across all
  sections.
- **Dynamic settings (`settingsSchema`)**: `.with_settings_schema([...])` with
  `SettingField`/`SettingType`/`SettingOption` (alias `SelectOption`) and the same field rules as
  manifest `settings` (0–64 fields, unique keys, valid options/defaults, no secret default). When
  present in a successful refresh it replaces manifest `settings` in the Plugins settings UI;
  absent falls back to manifest `settings`; `[]` is valid (no fields). Manifest `settings` remain
  the bootstrap/fallback and the only schema used for host pre-invoke required validation; values
  are still stored under `plugins.<id>.settings` (secrets in Credential Manager). Dynamic secret
  field keys must be declared in manifest `capabilities.secrets` in advance (for WASM use
  `secrets = [...]` for keys not already manifest secret settings). Invalid schemas are rejected
  by the host/SDK as invalid output (error state).
- **Custom settings page (`settings_entry` / `settingsEntry`)**: WASM plugins may declare
  `settings_entry = "web/settings.html"` in `#[devosd::plugin(...)]` (optional; same
  `web/...html` path rules as web plugins; `entry` stays `plugin.wasm`). The Plugins tab then
  shows **Open settings** and hides the host flat settings form; the separate host-owned WebView2
  settings window serves the plugin's `web/` directory on `https://plugin.devosd.example/` and
  exposes the `window.devosd` bridge (`plugin.info`, `storage.*`, `secret.*`, `log`,
  `open_external`, plus host-side `settings.get`, `settings.set`, `http.request` enforced against
  manifest `capabilities.http`). Those bridge ops are host/WebView2 features — the Rust SDK only
  generates the manifest field and the `Section` types; there is no SDK Rust API for them. When
  `settingsEntry` is present, the WASM input `settings` object contains the stored non-secret
  settings from `plugins.<id>.settings` (missing → `{}`, 64 KiB input cap); without it the strict
  manifest-input behavior is unchanged.
- Non-secret settings are read with `ctx.string(key)`, `ctx.bool(key)`, `ctx.number(key)`,
  `ctx.string_list(key)`. The `examples/hello` plugin demonstrates multi-section output
  (`Section::with_collapsed`), a dynamic `settingsSchema` and the host settings flow.

## 5. Build and validate (WASM)

```powershell
cargo devosd build
```

`build` runs `cargo build --target wasm32-unknown-unknown --release`, extracts the embedded
Manifest v2 from the compiled WASM module, validates it against `schema/plugin.schema.json` plus
host ABI 2.0.0 rules, and writes:

```text
dist/plugin.wasm
dist/devosd-plugin.json
```

Validate any manifest (WASM or web) manually:

```powershell
cargo devosd validate dist/devosd-plugin.json
cargo devosd validate examples/web-panel/devosd-plugin.json
```

The CLI exits non-zero with clear messages on invalid manifests: unknown fields (including legacy
`refreshSeconds`), invalid/incompatible `apiVersion` (v1 rejected with `ABI v1 removed`),
duplicate setting keys/option values, secret fields with a `default`, secret keys not declared in
`capabilities.secrets`, select/multiselect defaults not in `options`, placeholder on a non-string/
secret field, runtime-specific `entry`/`capabilities`/`section` mistakes, invalid `settingsEntry`
paths (for both `wasm` and `web`, e.g. not `web/...html`, traversal/hidden segments, reserved
Windows names), invalid `id` and other schema violations.

## 6. Publish to GitHub

DevOsd installs plugins from a GitHub repository archive. **The plugin files must be at the
repository root**, not in `dist/`:

WASM:

```text
<repo>/
  devosd-plugin.json
  plugin.wasm
  web/                  # optional; only if manifest declares settingsEntry
    settings.html       # settings page + static assets (settings assets only)
  Cargo.toml
  src/lib.rs
  ...
```

Web:

```text
<repo>/
  devosd-plugin.json
  web/
    index.html
    settings.html       # optional (settingsEntry)
    ...                 # css/js/assets, regular files only, no hidden files
  README.md, LICENSE, ...
```

Recommended release flow for WASM:

Before tagging, pin the SDK dependency in `Cargo.toml` with `rev` (or `tag` once available) and
commit `Cargo.lock`, so rebuilding a published plugin is reproducible.

```powershell
# bump version in Cargo.toml, pin SDK dependency, then rebuild
cargo devosd build

# copy build outputs to the repo root
Copy-Item dist\devosd-plugin.json .\devosd-plugin.json
Copy-Item dist\plugin.wasm .\plugin.wasm

git add devosd-plugin.json plugin.wasm Cargo.toml src Cargo.lock
git commit -m "Release v1.0.0"
git tag v1.0.0
git push origin HEAD --tags
```

For web plugins commit `devosd-plugin.json` + `web/` (plus docs) and tag releases the same way
(no build artifacts). The plugin `id` in the manifest/`src/lib.rs` must never change after
release: it is the install directory name `%APPDATA%\DevOsd\plugins\<id>\`, secret namespace and
storage namespace.

## 7. Install in DevOsd

Per the canonical
[install flow](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md#3-install-preview-trust-update-and-remove):

1. In DevOsd, open **Settings → Plugins** and enter a GitHub URL:
   `https://github.com/<owner>/<repo>`, optionally with `.git`, a trailing `/`, or
   `/tree/<branch-or-tag>` (for example `https://github.com/you/my-plugin/tree/v1.0.0`).
2. Click **Preview install**. DevOsd downloads the GitHub codeload zip, safely extracts it, checks
   that the root contains `devosd-plugin.json` plus `plugin.wasm` (WASM) or `web/index.html`
   (web package), validates Manifest v2 against the schema, `version` SemVer and `apiVersion`
   compatibility with host ABI `2.0.0`, and validates the WASM module / web package and limits.
3. Review the runtime-aware trust warning:
   - WASM: source URL, plugin id/version, author, runtime `wasm`, sandboxed WebAssembly, exact
     allowed HTTP hosts and declared secrets; third-party code from GitHub not reviewed by DevOsd.
   - Web: source URL, plugin id/version, author, runtime `web`, and an explicit warning that it is
     **trusted local HTML/JS/WebView2 code with direct internet access to arbitrary HTTPS hosts**
     (remote scripts, media and iframes, no network allowlist) and can read/write declared secrets
     and its own storage; third-party code not reviewed by DevOsd.
4. Confirm install. Installed layout:

   ```text
   WASM: %APPDATA%\DevOsd\plugins\<id>\devosd-plugin.json + plugin.wasm (+ optional web\ settings assets)
   Web:  %APPDATA%\DevOsd\plugins\<id>\devosd-plugin.json + web\...
   ```

5. Configure non-secret settings in the plugin's generated settings form (stored in
   `%APPDATA%\DevOsd\config.json` under `plugins.<id>.settings`) and secrets in Windows Credential
   Manager (`DevOsd:plugin:<id>:<key>`). For plugins with `settingsEntry` — web plugins **or** wasm
   plugins that declare it — use **Open settings** in the Plugins tab to open the separate
   host-owned settings window (the main panel/OSD is not navigated away and the host hides its flat
   settings form for that plugin). The settings page can read/write stored settings and call
   allowlisted Notion-style APIs through the host bridge ops `settings.get`, `settings.set` and
   `http.request` (host/WebView2-side; the Rust SDK does not implement them); the host does not
   provide a built-in provider-specific API-key wizard, so the plugin's own settings page should
   guide key setup.

Updates are manual: rebuild/commit/tag the plugin repo, then use **Update** in DevOsd (or reinstall
from the URL). DevOsd preserves settings and secrets for the same `id`. There are no automatic
updates and no remote plugin catalog. Web plugins require Microsoft Edge WebView2 Runtime on the
machine; if it is missing the panel shows an error and the rest of the OSD keeps running.

## Next steps

- [Example `hello` WASM plugin](https://github.com/milanpasic92/dev-osd-plugin-sdk/tree/main/examples/hello)
- [Example `web-panel` static web plugin](https://github.com/milanpasic92/dev-osd-plugin-sdk/tree/main/examples/web-panel)
- [Web plugin template](https://github.com/milanpasic92/dev-osd-plugin-sdk/tree/main/templates/web)
- [ABI and output reference](abi.md)
- [Manifest reference](manifest.md)
- [Host functions and capabilities](host-functions.md)
- [Security model](security.md)
- [Troubleshooting](troubleshooting.md)
