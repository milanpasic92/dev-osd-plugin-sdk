# Security model

DevOsd plugins are third-party code in one of two runtimes (plugin model v2, host ABI 2.0.0):

- **`runtime: "wasm"`** — sandboxed WebAssembly module with declared capabilities.
- **`runtime: "web"`** — trusted local HTML/JS/CSS package in a locked-down WebView2 profile with
  **direct HTTPS internet access** and the `window.devosd` bridge.

The canonical security model is in the core contract:
[`docs/plugin-model-v2.md` §3.8, §4 and §7](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md#38-web-security-model-trust-warning-and-csp-guidance)
(author guide:
[`docs/plugins.md` §8](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md#8-security-model)).
This page summarizes what plugins can/cannot do and what authors must respect.

## WASM sandbox

- Plugins are `wasm32-unknown-unknown` modules with **no WASI** and no ambient capabilities.
- They cannot read/write files, spawn processes, read environment variables, access the clock or
  open sockets directly.
- Only the three host functions in import module `devosd` are importable (`http_request`,
  `secret_get`, `log`). Imports from any other module reject the plugin at load time.
- Host-enforced limits: plugin memory 64 MiB, WASM code size 16 MiB, `devosd_fetch` wall time
  30 s (including host calls), input/output JSON 64 KiB each, items `min(section.maxRows, 64)`,
  summary/item text 120 Unicode scalar values, item label 32, item value 120, error 240, stable id
  64 ASCII chars, `nextRefreshSeconds` clamped to 5–3600 s (default 60).
- Traps, panics, timeouts and invalid output become the plugin error state for that refresh; they
  never crash the host or affect health alarms.
- Plugins cannot draw UI, change layout, add health alarms or modify other sections; the host
  renders all output from the declarative `view` as host-owned text/rows with fixed palette tones
  (`tone`), optional host-owned highlight tint/accent (`highlight`), host-drawn change markers
  (`changed` / stable-id auto-detection). No HTML/markup is emitted by WASM plugins.

## WASM HTTP allowlist

- `http_request` only connects to `https://<host>` on port 443 for exact hostnames listed in the
  plugin manifest `capabilities.http` (no wildcards, no ports, no paths in the allowlist, no
  userinfo in URLs).
- Redirects are not followed; 3xx responses are returned to the plugin as-is.
- Requests are bounded: 15 s timeout per request (capped to the remaining 30 s fetch budget),
  1 MiB request body, 2 MiB response body; request JSON ≤ 2 MiB.
- Any other URL returns an error JSON (`not_allowed`, `invalid_request`, `timeout`, `too_large`,
  `network`).
- Web plugins have **no** `capabilities.http` allowlist; the field is rejected for `runtime:
  "web"`. They are trusted code with direct HTTPS access (see below).

## Web runtime (trusted code with direct internet access)

- **Trust model:** web plugins are trusted third-party HTML/JS/CSS packages. They may make direct
  internet requests from WebView2 (fetch/XHR/WebSocket/media/scripts/styles/images/iframes to
  HTTPS hosts) and there is **no host network allowlist or proxy**. The install trust warning is
  the boundary for this trust: it explicitly states the plugin is trusted local HTML/JS/WebView2
  code with direct internet access to arbitrary HTTPS hosts, no network allowlist, declared
  secrets/own storage access, and unreviewed third-party code. DevOsd does not review plugins.
- **Isolation:** each plugin id gets its own WebView2 environment and user-data folder
  (`%LOCALAPPDATA%\DevOsd\plugins\<id>\webview2\`); cookies, `localStorage` and cache are never
  shared between ids. Canonical persistent storage is the host bridge
  `%APPDATA%\DevOsd\plugin-data\<id>\storage.json`.
- **Stable virtual origin:** only `<plugin>/web` is mapped to `https://plugin.devosd.example/`
  (WebView2 virtual host mapping, `DENY_CORS`); never `file://` or string navigation for plugin
  content. The manifest and other files outside `web/` are never served. WASM plugins with a
  custom `settingsEntry` map the same optional `<plugin>/web` directory and open the same settings
  window.
- **WebView2 lockdown:** DevTools disabled in release (debug-only opt-in via
  `DEVOSD_WEB_PLUGIN_DEVTOOLS=1`), default context menus/script dialogs/status bar/zoom/host
  objects disabled, WebMessages enabled (bridge transport), built-in error page enabled, scripts
  enabled. Popups (`NewWindowRequested`) denied by default; top-level navigation locked to
  `about:blank` and the plugin origin; all WebView2 permissions denied except optional
  `AUTOPLAY` for panel media; downloads cancelled; fullscreen not granted OSD fullscreen.
  Subresource and network traffic to HTTPS hosts is allowed and must not be cancelled by a host
  `WebResourceRequested` handler (the only use is the defensive `Referer` fallback).
- **Bridge lockdown:** the injected `window.devosd` shim exists only on the plugin origin (main
  panel and separate settings page); no WebView2 host objects. Requests require exact source
  origin `https://plugin.devosd.example`, protocol `v: 1`, integer id, object args, 1 MiB request/
  response caps, strict op/arg validation; per-plugin storage quotas (64 KiB value / 1 MiB total);
  `secret.*` operations only for names declared in `capabilities.secrets`; undeclared → `denied`;
  a plugin can never address another plugin's storage or secrets. The same lockdown, bridge ops
  (including host-side `settings.get`/`settings.set`/`http.request`) and origin checks apply in
  the separate settings window (`settingsEntry`) for both web and wasm plugins.
- **CSP is plugin-owned.** The host never injects a CSP that blocks network/media (`connect-src
  'none'` and blocking `frame-src`/`media-src` are wrong for web plugins). Declare your own policy
  in the HTML `<meta>` tag and extend `connect-src`/`frame-src`/`img-src`/`media-src`/`script-src`
  for the hosts you use. A local-only policy is only an opt-in baseline for pages needing no
  network.
- **`open_external`:** optional host op; only `https://` URLs ≤ 2048 chars with no whitespace or
  control chars are opened in the system browser. Never use top-level navigation to external URLs.
- **Embedded media / Referer:** the host never strips `Referer` and passes no referrer-suppressing
  switches; the virtual origin gives a stable `Referer: https://plugin.devosd.example/...`. If you
  embed YouTube, set `origin=https://plugin.devosd.example` and
  `widget_referrer=https://plugin.devosd.example/` in the embed URL, allow the player hosts in
  CSP and avoid `no-referrer` meta policies; the host defensively adds `Referer` only when missing
  on `*youtube.com/*`, `*youtube-nocookie.com/*`, `*googlevideo.com/*` requests. Missing/wrong
  Referer causes YouTube **error 153**.
- **Background playback:** collapsing/hiding the OSD hides the WebView2 controller without
  destroying/reloading the page, and background browser flags keep media playing/timers running.
  Plugins that should pause when hidden must implement it themselves (`visibilitychange`/
  `document.hidden`); this may matter for third-party ToS (for example YouTube background
  playback policies) — surface the caveat in the plugin README/settings.

## Secrets

- Secrets are declared per plugin in `capabilities.secrets`. Secret settings are declared in
  `#[devosd::plugin(...)]` with `secret(...)` and **must not have a `default`** (rejected by the
  macro and manifest validation). Every secret-typed setting key must be listed in
  `capabilities.secrets` (the WASM macro adds it automatically; static web manifests must list it
  explicitly). Declaring extra secret names used only through the web bridge is allowed.
- Stored in **Windows Credential Manager** under the generic credential target
  `DevOsd:plugin:<id>:<name>` (username `<id>`, secret value as credential blob).
- Never written to `config.json`, logs, manifests or the WASM `devosd_fetch` input JSON.
- WASM reads them only through `secret_get(name)` for declared names; web pages only through
  `window.devosd.secret.get/set/delete` for declared names. Returned values are redacted from WASM
  `log` messages; web `secret.value` is returned only to the plugin page making the request. Each
  plugin id has its own namespace; undeclared names are denied/none and logged.
- Secret values are never passed to the plugin automatically; the plugin must fetch them itself.
- **Author rule:** never log secret values and never put them in output/`View`/DOM/log text. The
  host never logs secrets, but plugin output is rendered/displayed in the OSD/panel. Settings
  pages must not echo stored secret values; show "Configured / Not configured" only.

## Settings isolation

- Non-secret settings live in `%APPDATA%\DevOsd\config.json` under `plugins.<id>.settings`; secret
  fields are never stored there.
- Missing required settings cause a configuration error state; the WASM plugin is not invoked and
  the web panel shows an error.
- Web bridge storage lives separately in `%APPDATA%\DevOsd\plugin-data\<id>\storage.json`; it
  survives updates and is removed on uninstall.

## Trust warning and supply chain

- Plugins installed from GitHub are third-party code that has **not been reviewed by DevOsd**.
- Before installing, the installer shows source URL, plugin id/version/apiVersion, author,
  runtime, declared capabilities (`capabilities.secrets`; for WASM also `capabilities.http`) and
  a runtime-aware warning:
  - **WASM:** sandboxed WebAssembly with only the listed HTTPS hosts and declared secrets.
  - **Web:** trusted local HTML/JS/WebView2 code with **direct internet access to arbitrary HTTPS
    hosts** (remote scripts, media and iframes), no network allowlist, and access to declared
    secrets/its own storage.
- The manifest schema rejects unknown top-level and nested fields (`additionalProperties: false`)
  so typos cannot silently weaken capabilities; `capabilities.http` is rejected for web runtime.
- Install validation checks Manifest v2 against the schema, `version` SemVer, `apiVersion`
  compatibility with host ABI `2.0.0` (v1 rejected with `ABI v1 removed`), archive safety (single
  top-level directory or flat plugin root, no absolute paths, drive letters, backslashes, `..`
  components, hidden files under `web/`, symlinks; compressed archive ≤ 20 MiB, extracted plugin
  directory ≤ 50 MiB, ≤ 512 files, path ≤ 240 bytes), WASM magic/version/code size/imports/exports
  (plus optional `web/` settings assets when `settingsEntry` is declared) or web package rules
  (`web/index.html`, optional `settingsEntry`, web package ≤ 20 MiB, each web file ≤ 8 MiB, no
  traversal/symlinks/hidden paths under `web/`).
- **No automatic updates, no remote plugin catalog and no signature verification.** Updates are
  explicit manual re-installs from a URL (`Update`); settings, secrets and bridge storage for an
  existing plugin id are preserved; uninstall removes folder, registry entry, config settings,
  Credential Manager secrets and bridge storage.
- **Reproducibility (WASM):** `cargo devosd new` scaffolds an **unpinned** git SDK dependency
  (`git = "https://github.com/milanpasic92/dev-osd-plugin-sdk"` with no `tag`/`rev`). Before
  publishing, pin the SDK with `tag = "v..."` (once release tags exist) or `rev =
  "<full-commit-sha>"` (the only option today), commit `Cargo.lock`, and replace any local `path`
  dependency used during development. Tag the plugin release itself so users can install a pinned
  `/tree/<tag>` URL. Static web plugins have no build dependencies but should still tag releases.
- The plugin `id` is the trust/namespace boundary (install directory, settings key, secret
  namespace, storage directory, WebView2 profile). Never change `id` for an existing plugin.

## Author checklist

1. Choose the runtime deliberately: use `wasm` for data/OSD sections with a minimal capability
   surface; use `web` only when you need trusted HTML UI/media and accept direct internet access.
2. Request only the capabilities you need: WASM `http` hosts and `secrets`; web declared `secrets`
   plus a restrictive plugin-owned CSP matching your hosts. Reject unused secret names.
3. Never log or render secrets; keep error messages and settings pages free of tokens; never echo
   a stored secret value back into the DOM.
4. Validate HTTP status codes and JSON shapes; handle `timeout`/`network`/`too_large` errors
   gracefully by returning a readable error view/panel message.
5. WASM: keep `fetch` fast (30 s wall time includes host calls); avoid unbounded loops and huge
   allocations (64 MiB memory, 64 KiB input/output; items ≤ `maxRows`).
6. WASM: use `https://` URLs on port 443 without userinfo/port, no redirects assumptions; use stable
   item ids for change detection and `nextRefreshSeconds` for adaptive polling (5–3600).
7. Web: keep top-level navigation on the plugin origin; use `openExternal` for links; avoid
   remote scripts you do not need; make a separate `settingsEntry` page for API-key setup (also
   supported for WASM plugins; guide the user through key creation/restriction/testing and show
   only configured/not configured); handle embedded-media Referer/error 153 per contract §3.9.
8. Publish from a reproducible build (WASM: pin SDK `rev`/`tag`, commit `Cargo.lock`; web: static
   files only) and tag plugin releases so users can pin `/tree/<tag>` URLs.
