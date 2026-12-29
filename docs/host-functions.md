# Host functions and capabilities

DevOsd has two plugin runtimes with different host surfaces:

- **WASM (`runtime: "wasm"`)**: no filesystem, environment, process, clock or socket access. All
  I/O goes through the three host imports in WASM import module `devosd`; imports from any other
  module are rejected at load time. Canonical reference:
  [`docs/plugin-model-v2.md` §4.4](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md#44-host-functions-wasm-import-module-devosd).
- **Web (`runtime: "web"`)**: trusted static HTML/JS in WebView2 on
  `https://plugin.devosd.example/` with **direct HTTPS internet access** (no host network
  allowlist; `capabilities.http` is rejected for web) plus the injected `window.devosd` bridge for
  host capabilities. Canonical reference:
  [`docs/plugin-model-v2.md` §3.5–3.7](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md#35-host-injected-bridge-shim-windowdevosd).

## WASM string convention

- String arguments **into** host functions are `(ptr: i32, len: i32)` pointing to UTF-8 bytes in
  plugin linear memory (not NUL-terminated).
- String results **from** host functions are returned as a single `i64`:

  ```text
  packed = (ptr as u32 as u64) | ((len as u32 as u64) << 32)
  ptr = (packed & 0xFFFF_FFFF) as i32
  len = (packed >> 32) as i32
  packed == 0  -> no value / none
  ```

  The host allocates the result inside plugin memory via the plugin's exported
  `devosd_alloc(len)` and copies the bytes there. The plugin must release it with
  `devosd_free(ptr, len)` after use. The SDK wrappers do this automatically.

## `http_request` (WASM only)

```text
http_request(req_ptr: i32, req_len: i32) -> i64
```

Request JSON:

```json
{
  "method": "GET",
  "url": "https://api.notion.com/v1/databases/abc/query",
  "headers": {
    "Authorization": "Bearer ...",
    "Notion-Version": "2022-06-28"
  },
  "body": "{\"page_size\":5}"
}
```

- `method` defaults to `GET`; allowed: `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`.
- `headers` (object of string values) and `body` (string, max 1 MiB) are optional. Host-controlled
  transport headers (`Host`, `Content-Length`, `Connection`) are ignored.
- **Allowlist**: `url` must be `https://` to a host listed in manifest `capabilities.http`
  (port 443, no userinfo). Redirects are **not** followed; 3xx responses are returned as-is.
  Any other URL returns an error JSON. Web plugins do not use this function/allowlist.
- Limits: per-request timeout 15 s (capped to the remaining 30 s fetch budget); response body max
  2 MiB; request JSON max 2 MiB.
- Response JSON (or `0` on host allocation failure):

  ```json
  {
    "status": 200,
    "headers": { "content-type": "application/json; charset=utf-8" },
    "body": "{\"...\"}"
  }
  ```

  Header names are lowercase; duplicate headers are joined with `", "`. The body is decoded as
  UTF-8 (invalid sequences replaced with U+FFFD).
- Error JSON: `{ "error": "<code>", "message": "..." }` with code `not_allowed`,
  `invalid_request`, `timeout`, `too_large` or `network`.

SDK wrapper:

```rust
use devosd::{HttpRequest, LogLevel};

let request = HttpRequest::get("https://api.github.com/users/octocat")
    .header("User-Agent", "My-Plugin/2.0")
    .header("Authorization", format!("Bearer {token}"));
match ctx.http_request(&request) {
    Ok(response) if response.is_success() => {
        let json = response.json()?;
        // ...
    }
    Ok(response) => { /* non-2xx status: decide how to report */ }
    Err(error) => ctx.log(LogLevel::Warn, &format!("request failed: {error}")),
}
```

The free function `devosd::http_request(&request)` is equivalent to `ctx.http_request(&request)`.

## `secret_get` (WASM only)

```text
secret_get(name_ptr: i32, name_len: i32) -> i64
```

- `name` is the secret name (UTF-8, max 64 bytes). Only names declared in manifest
  `capabilities.secrets` are readable; an undeclared name returns `0` (`none`) and is logged as a
  warning in the plugin log buffer.
- Returns the secret value as packed UTF-8, or `0` when the secret is not set.
- Backing store: Windows Credential Manager target `DevOsd:plugin:<id>:<name>`. Secret values are
  never placed in `config.json`, logs, manifests or the `devosd_fetch` input. Values returned by
  `secret_get` are redacted (`[redacted]`) from subsequent `log` messages during that fetch.
- Empty or > 64-byte names return `0`.

SDK wrapper: `devosd::secret_get(name)` / `ctx.secret_get(name)` returning `Option<String>`.
Secret setting keys are included in `capabilities.secrets` automatically when declared with
`secret(key = "...", ...)`; list additional names via `secrets = [...]`.

**Never log secret values** and never include them in `View` summary/items/error text.

## `log` (WASM only)

```text
log(level: i32, msg_ptr: i32, msg_len: i32) -> ()
```

- `level`: `0` = debug, `1` = info, `2` = warn, `3` = error (other values clamp to `1`).
- `msg`: UTF-8 (max 512 bytes; host truncates at a char boundary).
- Messages go to a bounded per-plugin log ring buffer (last 256 entries) shown in plugin
  diagnostics/settings; the host never writes plugin logs into `config.json` or the OSD health
  bar.

SDK wrapper: `devosd::log(LogLevel::Warn, "message")` / `ctx.log(LogLevel::Warn, "message")`,
with `LogLevel::{Debug, Info, Warn, Error}`.

## Web bridge (`window.devosd`)

Before page scripts run, the host injects a `window.devosd` shim on the plugin origin
`https://plugin.devosd.example` (the main OSD panel, and a separate `settingsEntry` settings
window for `web` plugins or `wasm` plugins that declare `settingsEntry`). There are no WebView2
host objects; methods send JSON requests over `window.chrome.webview.postMessage` (protocol
`v: 1`, request/response ≤ 1 MiB, 10 s client timeout, origin-checked by the host) and return
promises. Error rejections carry `.code` (one of the bridge error codes) and `.message`. The
`settings.get`, `settings.set` and `http.request` ops below are host/WebView2 bridge features for
settings pages; the Rust SDK does not implement a bridge runtime and only generates the manifest
`settingsEntry` field, the `Section.collapsed` output type and the WASM host-function wrappers.

```js
window.devosd = {
  invoke(op, args),                 // Promise<result> — raw op dispatch
  info(),                           // Promise<{ id, name, version, origin, hostVersion, pluginApi, settings }>
  storage: {
    get(key),                       // Promise<{ value: any | null }>
    set(key, value),                // Promise<{ stored: true }>
    remove(key)                     // Promise<{ removed: boolean }>
  },
  secret: {
    get(name),                      // Promise<{ value: string | null }>
    set(name, value),               // Promise<{ stored: true }>
    delete(name)                    // Promise<{ deleted: true }>
  },
  log(level, message),              // Promise<{ logged: true }>
  openExternal(url)                 // Promise<{ opened: true }> (optional host op)
};
```

| Op | Args | Result / notes |
| --- | --- | --- |
| `plugin.info` | `{}` | `{ id, name, version, origin, hostVersion, pluginApi: "2.0.0", settings }`; `origin` is `https://plugin.devosd.example`; `settings` is the non-secret settings snapshot with defaults applied (secrets omitted). |
| `storage.get` | `{ "key": string }` | `{ "value": <any JSON value or null> }`. |
| `storage.set` | `{ "key": string, "value": any }` | `{ "stored": true }`; key 1–128 chars `[A-Za-z0-9._-]`, serialized value ≤ 64 KiB, total store ≤ 1 MiB; persisted atomically to `%APPDATA%\DevOsd\plugin-data\<id>\storage.json`. |
| `storage.remove` | `{ "key": string }` | `{ "removed": boolean }` (idempotent). |
| `secret.get` | `{ "name": string }` | `{ "value": string or null }`; name must be declared in `capabilities.secrets` (`denied` otherwise); Credential Manager target `DevOsd:plugin:<id>:<name>`. |
| `secret.set` | `{ "name": string, "value": string }` | `{ "stored": true }`; declared name; value 1–2560 UTF-8 bytes; never logged/displayed by host. On a settings page, triggers an immediate WASM worker refresh/recheck so required secrets take effect. |
| `secret.delete` | `{ "name": string }` | `{ "deleted": true }`; declared name; deleting missing succeeds. On a settings page, triggers an immediate WASM worker refresh/recheck. |
| `log` | `{ "level"?: "debug"|"info"|"warn"|"error", "message": string }` | `{ "logged": true }`; level defaults to `info`; message truncated at 512 UTF-8 bytes; bounded per-plugin ring buffer. |
| `open_external` | `{ "url": string }` | `{ "opened": true }`; optional op: only `https://` URLs ≤ 2048 chars with no whitespace/control chars open in the system browser; missing impl → `unsupported_op`; failure → `open_external_failed`. |
| `settings.get` | `{}` | Settings pages only: `{ "settings": { ...non-secret stored settings... } }` from `config.json` `plugins.<id>.settings` (no secrets). |
| `settings.set` | `{ "settings": { "key": value, ... } }` | Settings pages only: validates the object (keys `^[a-z0-9][a-z0-9_-]*$` 1–64 unique, JSON-compatible values, total JSON ≤ 16 KiB; supplied keys are set/replaced, omitted keys preserved, `null` removes the key), atomically persists `config.json` via the existing config save path (never touches secrets or other plugins), updates in-memory/runtime settings and triggers an immediate WASM worker refresh/reload with the new settings; returns `{ "ok": true }` or `{ "error": "..." }`. Errors leave state unchanged. |
| `http.request` | `{ "method": string, "url": string, "headers"?: object, "body"?: string }` | Settings pages only: same semantics/allowlist/limits as WASM `http_request` enforced against manifest `capabilities.http` (`https://` on port 443, allowlisted host only, `GET`/`POST`/`PUT`/`PATCH`/`DELETE`/`HEAD`, 15 s timeout, request ≤ 1 MiB, response ≤ 2 MiB, no redirects); returns `{ "status", "headers", "body" }` or `{ "error", "message" }` with the same error codes (`not_allowed`, `invalid_request`, `timeout`, `too_large`, `network`). Lets settings pages call allowlisted APIs (for example `api.notion.com`) without CORS. |

Settings-page ops are available from the separate `settingsEntry` window for both runtimes
(including WASM plugins with `settingsEntry`); `secret.set`/`secret.delete` trigger an immediate
WASM worker refresh/recheck and secret values are never placed in logs or config. Changing stored
settings via `settings.set` also triggers an immediate WASM refresh/reload.

Wire example:

```json
{ "v": 1, "id": 17, "op": "storage.get", "args": { "key": "counter" } }
```

```json
{ "v": 1, "id": 17, "ok": true, "result": { "value": 42 } }
```

Error codes: `invalid_request`, `unknown_op`, `invalid_args`, `denied`,
`storage_quota_exceeded`, `storage_io_error`, `secret_error`, `unsupported_op`,
`open_external_failed`. Requests are accepted only when WebView2 reports source origin exactly
`https://plugin.devosd.example`. A plugin can never address another plugin's storage or secrets.

Minimal page usage:

```js
const info = await window.devosd.info();
const { value } = await window.devosd.storage.get('counter');
await window.devosd.storage.set('counter', (typeof value === 'number' ? value : 0) + 1);
const token = await window.devosd.secret.get('api_token'); // null when unset
await window.devosd.log('info', `loaded ${info.id} ${info.version}`);
```

Web plugins may also use direct HTTPS network requests (`fetch`/XHR/WebSocket/media/scripts/
iframes) — there is no host allowlist or proxy; declare a plugin-owned CSP that allows the hosts
you use. For embedded media like YouTube, use the origin/widget_referrer embed parameters and
allow the player hosts in CSP; the host never strips `Referer` and defensively adds
`Referer: https://plugin.devosd.example/` only when missing (see canonical §3.9; error 153 occurs
when embedding requests lack a valid Referer).

## Capabilities summary

| Capability | Manifest field | Granted behavior |
| --- | --- | --- |
| HTTP allowlist (WASM only) | `capabilities.http` | `http_request` allows `https://<host>:443` to exact listed hostnames only; no redirects; 15 s timeout; 2 MiB response cap. Rejected on web manifests. |
| Web direct internet | none (trusted runtime) | WebView2 page may fetch/XHR/WebSocket/load remote scripts/media/iframes over HTTPS from arbitrary hosts; install trust warning discloses direct internet access. Host-owned CSP injection must not block network; plugin owns its CSP. |
| Secrets (both) | `capabilities.secrets` | WASM `secret_get` / web `secret.get/set/delete` only for listed names, from/to `DevOsd:plugin:<id>:<name>` in Windows Credential Manager. Every secret-typed `settings` key must appear here. |
| Web storage | none (bridge) | Per-plugin bridge storage in `%APPDATA%\DevOsd\plugin-data\<id>\storage.json`; quotas 64 KiB/value and 1 MiB total. |
| Custom settings page (both) | `settingsEntry` + bridge `settings.get`/`settings.set`/`http.request` | Optional separate host-owned settings window (web or wasm); `settings.set` persists non-secret `plugins.<id>.settings` atomically (≤ 16 KiB) and triggers refresh; `http.request` uses the manifest `capabilities.http` allowlist/limits. Host/WebView2 side only, not an SDK Rust API. |

Anything not listed in the manifest is denied. WASM has no filesystem, network socket, process,
environment, clock or WASI access beyond these functions; web pages are locked down in WebView2
(no DevTools/context menus/script dialogs/host objects in release, popups/permissions/downloads
denied, top-level navigation locked to the plugin origin) while still having direct HTTPS network
access.

## Native builds and tests

On non-WASM targets (native `cargo test`), the SDK provides shims: `http_request` returns no
response (wrapped as an error), `secret_get` returns `None` and `log` is a no-op. Plugin logic
can still be unit-tested by calling the fetch logic with a `Context` built from JSON; host
interactions only work inside the DevOsd WASM host. Web pages are static JS/HTML; syntax-check
them with `node --check` and validate the manifest with `cargo devosd validate`.
