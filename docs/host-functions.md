# Host functions and capabilities

Plugins have no filesystem, environment, process, clock or socket access. All I/O goes through
the three host imports in WASM import module `devosd`; imports from any other module are rejected
at load time. Canonical reference:
[`docs/plugins.md` section 4](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md#4-host-functions-wasm-import-module-devosd).

## String convention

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

## `http_request`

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
  Any other URL returns an error JSON.
- Limits: per-request timeout 15 s; response body max 2 MiB.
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
    .header("User-Agent", "My-Plugin/1.0")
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

## `secret_get`

```text
secret_get(name_ptr: i32, name_len: i32) -> i64
```

- `name` is the secret name (UTF-8, max 64 bytes). Only names declared in manifest
  `capabilities.secrets` are readable; an undeclared name returns `0` (`none`) and is logged as a
  warning in the plugin log buffer.
- Returns the secret value as packed UTF-8, or `0` when the secret is not set.
- Backing store: Windows Credential Manager target `DevOsd:plugin:<id>:<name>`. Secret values are
  never placed in `config.json`, logs, manifests or the `devosd_fetch` input.

SDK wrapper: `devosd::secret_get(name)` / `ctx.secret_get(name)` returning `Option<String>`.
Secret setting keys are included in `capabilities.secrets` automatically when declared with
`secret(key = "...", ...)`; list additional names via `secrets = [...]`.

**Never log secret values** and never include them in `Section` rows/summary/error.

## `log`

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

## Capabilities summary

| Capability | Manifest field | Granted behavior |
| --- | --- | --- |
| HTTP allowlist | `capabilities.http` | `https://<host>:443` requests to exact listed hostnames only; no redirects; 15 s timeout; 2 MiB response cap. |
| Secrets | `capabilities.secrets` | `secret_get` returns values only for listed names, from `DevOsd:plugin:<id>:<name>` in Windows Credential Manager. |

Anything not listed in the manifest is denied. There is no filesystem, network socket, process,
environment, clock or WASI access beyond these functions.

## Native builds and tests

On non-WASM targets (native `cargo test`), the SDK provides shims: `http_request` returns no
response (wrapped as an error), `secret_get` returns `None` and `log` is a no-op. Plugin logic
can still be unit-tested by calling the fetch logic with a `Context` built from JSON; host
interactions only work inside the WASM host.
