# ABI and output reference (WASM v2)

This page summarizes the WASM v2 ABI implemented by the SDK (plugin model v2, host ABI `2.0.0`).
The canonical source is the core repository:
[`docs/plugin-model-v2.md` section 4](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md#4-wasm-v2-runtime).
If the two ever differ, the core contract wins. Web plugins (`runtime: "web"`) do not use this
WASM ABI; see [Manifest reference](manifest.md) and [Host functions](host-functions.md) for the
WebView2/web bridge runtime.

## Module requirements

- Target: `wasm32-unknown-unknown`, **no WASI** (`wasm32-wasip1`/`wasm32-wasi` are not used).
- Crate type: `crate-type = ["cdylib"]`.
- Exported linear memory named `memory` (≤ 64 MiB = 1024 pages).
- The only allowed imports are module `devosd`: `http_request`, `secret_get`, `log`. Any other
  import rejects the plugin at load time.
- `wasm` magic `\0asm`, version 1; code size limit 16 MiB (rejected at install/load); no `start`
  function.

## Required exports

| Export | Signature | Purpose |
| --- | --- | --- |
| `memory` | linear memory | Shared address space for host ↔ plugin buffers. |
| `devosd_alloc` | `(len: i32) -> i32` | Allocate `len` bytes; returns pointer, or `0` on failure (`len <= 0` returns `0`). |
| `devosd_free` | `(ptr: i32, len: i32)` | Free a buffer previously returned by `devosd_alloc` or `devosd_fetch`. `ptr == 0` is a no-op. |
| `devosd_fetch` | `(input_ptr: i32, input_len: i32) -> i32` | Run one refresh cycle; return pointer to a length-prefixed output buffer or `0` on failure. |

`#[devosd::plugin]` generates all of these exports. Plugin authors write only
`fn fetch(ctx: &Context) -> Result<...>` (returning a `View`, `PluginOutput` or anything that
converts into `PluginOutput`) and never touch raw WASM glue.

## `devosd_fetch` calling convention

1. The host serializes the input JSON as compact UTF-8, calls `devosd_alloc(input_len)`, writes
   the bytes into plugin memory, then calls `devosd_fetch(input_ptr, input_len)`.
2. The plugin reads the input JSON, runs its logic (calling host functions as needed), allocates
   an output buffer in its own linear memory with layout:

   ```text
   offset 0..4      u32 little-endian byte length L of the JSON payload
   offset 4..4+L    UTF-8 bytes of the output JSON
   ```

   and returns the pointer to offset 0, or `0` on failure.
3. The host validates `out_ptr + 4 + L` is within `memory` bounds and `L <= 65536` (64 KiB),
   reads the JSON, then calls `devosd_free(out_ptr, 4 + L)` and `devosd_free(input_ptr, input_len)`.
4. Invalid UTF-8, invalid JSON, oversized output, traps, timeouts or memory exhaustion put the
   plugin in the error state for that refresh; the host never crashes.

## Input JSON

```json
{
  "settings": {
    "database_id": "abc123",
    "assignee": "me",
    "include_done": false,
    "max_tasks": 5,
    "status_filter": "open",
    "visible_properties": ["due", "priority"],
    "ignored_tags": ["archived"]
  }
}
```

- `settings` is an object keyed by setting `key` containing **non-secret** settings only, with
  defaults applied for missing optional fields. It is always present (`"settings": {}` when the
  plugin has no non-secret fields).
- `secret` fields are never included; read them with `secret_get(name)`.
- Input JSON is capped at 64 KiB (oversized input is a configuration error and the plugin is not
  invoked).

## Output JSON (`view` + `nextRefreshSeconds`)

```json
{
  "nextRefreshSeconds": 45,
  "view": {
    "summary": {
      "text": "3 open tasks",
      "tone": "ok",
      "changed": true,
      "highlight": "warn"
    },
    "items": [
      {
        "id": "task-123",
        "label": "DUE",
        "text": "Fix tray menu",
        "value": "Fri",
        "tone": "warn",
        "changed": true,
        "highlight": "crit"
      },
      { "id": "task-124", "text": "Write plugin docs", "tone": "neutral" }
    ]
  }
}
```

Shape:

```text
Output = {
  "nextRefreshSeconds"?: integer,        // optional; default 60; host clamps to 5..=3600
  "view": View                          // required object
}
View = {
  "summary"?: { "text": string, "tone"?: Tone, "changed"?: boolean, "highlight"?: Highlight },
  "items"?: [ Item ],
  "error"?: string
}
Item = {
  "id"?: string,                         // stable 1..64, [A-Za-z0-9._-]; enables auto change detection
  "label"?: string,                      // 0..32 Unicode scalar values
  "text": string,                        // required, 1..120 Unicode scalar values
  "value"?: string,                      // 0..120 Unicode scalar values
  "tone"?: "neutral" | "ok" | "warn" | "crit",
  "changed"?: boolean,                   // default false
  "highlight"?: "none" | "ok" | "warn" | "crit"   // default "none"
}
Tone = "neutral" | "ok" | "warn" | "crit"
Highlight = "none" | "ok" | "warn" | "crit"
```

Host rules (contract §4.3):

- `nextRefreshSeconds`: optional integer; missing → 60. The host **clamps** to `5..=3600`
  (`max(5, min(3600, value))`); out-of-range values are never rejected. Each refresh may change
  the interval; non-integer/wrong-type values are invalid output. A settings change or
  `Refresh now` triggers an immediate refresh which may return a new interval.
- `view` is generic host-rendered declarative data — no HTML, layout directives, colors, scripts,
  fonts or arbitrary widgets. The host renders `--- <section.title> ---`, an optional `summary`
  line above the scroll box, and up to `min(section.maxRows, 64)` `items` in the standard
  scroll box (item order preserved).
- `label`, `text`, `value` are plain text; the host normalizes newlines/control characters (and
  U+2028/U+2029) to spaces and truncates at the limits above. An item whose text is empty after
  normalization is invalid output. Unknown output fields are ignored.
- `view.error`: if present and non-empty (max 240 chars), the host renders the plugin error state
  with that message and ignores `summary`/`items` for that refresh; `nextRefreshSeconds` is still
  honored. Empty string or absent means no error.
- `tone` drives text color: `neutral` grey `#abb2bf`, `ok` green `#98c379`, `warn` yellow
  `#e5c07b`, `crit` red `#e06c75`. Missing/invalid tone → `neutral`.
- **Change markers:** `changed: true` on a summary or item forces the host's change marker for
  that refresh. For items with a stable `id`, the host also remembers the previous successful
  refresh's `label`/`text`/`value` for that `id` and marks the item changed automatically when
  any of them changes (even if `changed` is false/omitted). A new `id` is not marked unless
  `changed: true`; invalid or duplicate ids disable auto-detection for that item (first
  occurrence wins); items without an `id` never auto-detect. Errors/invalid refreshes keep the
  previous successful snapshot.
- **Highlight:** `highlight` (default `none`) draws a host-owned tinted background with a
  matching left accent (`ok`/`warn`/`crit`); `none` draws no highlight. `tone` and `highlight` are
  independent.

### SDK types (`dev_osd_plugin_sdk`)

- `PluginOutput { next_refresh_seconds: Option<u64>, view: View }` serializes to the top-level
  output JSON. `PluginOutput::new(view)` (omits `nextRefreshSeconds` → host default 60),
  `PluginOutput::from_error(msg)`, `.with_next_refresh_seconds(seconds)`, `.with_view(view)`.
- `View { summary: Option<Summary>, items: Vec<Item>, error: Option<String> }` with builders
  `with_summary(text, Tone)`, `with_summary_item(Summary)`, `with_item(Item)`,
  `with_items(...)`, `with_error(...)`, `from_error(...)`.
- `Summary { text, tone, changed, highlight }` (`Summary::new(text)`, `with_tone(text, tone)`,
  builders `.tone()`, `.changed(bool)`, `.highlight(Highlight)`).
- `Item { id, label, text, value, tone, changed, highlight }` (`Item::new(text)`, builders
  `.id()`, `.label()`, `.value()`, `.tone()`, `.changed(bool)`, `.highlight(Highlight)`).
- `Tone::{Neutral, Ok, Warn, Crit}` (default `Neutral`), `Highlight::{None, Ok, Warn, Crit}`
  (default `None`). Wire names lowercase.
- `fetch` may return `Result<View>` (converted to `PluginOutput` with default interval) or
  `Result<PluginOutput>` when setting `nextRefreshSeconds`.
- Before serializing, the SDK normalizes control chars/newlines to spaces, truncates
  text/label/value/error to 120/32/120/240 scalar values, drops items with empty text after
  normalization, keeps stable ids only if valid/unique (first wins, invalid/duplicate → `None`),
  caps items to `min(maxRows, 64)` and clamps `nextRefreshSeconds` to `5..=3600`. `Err(...)`
  from `fetch` becomes `{"view":{"error":"..."}}`. Output JSON over 64 KiB is replaced with a
  v2 error view.

## Limits and validation

| Limit | Value | Host behavior |
| --- | --- | --- |
| `nextRefreshSeconds` | optional integer (default 60) | Clamped to `5..=3600`, never rejected for range; non-integer/wrong type → invalid output. |
| Items (`view.items`) | `min(section.maxRows, 64)` | Excess items discarded without validation; hard cap 64. |
| Summary/item text | 120 Unicode scalar values | Truncated at a char boundary; control chars/newlines normalized. |
| Item label / value | 32 / 120 Unicode scalar values | Truncated; control chars/newlines normalized. |
| Stable item `id` | 1..64 ASCII `[A-Za-z0-9._-]` | Invalid or duplicate ids disable auto change detection (first wins). |
| Error text | 240 Unicode scalar values | Truncated. |
| Output JSON bytes | 65,536 (64 KiB) | Larger output → plugin error state. |
| Input JSON bytes | 65,536 (64 KiB) | Larger input → configuration error state. |
| Plugin memory | 64 MiB | Exceeding → plugin error state. |
| `devosd_fetch` wall time | 30 s (including host calls) | Exceeding → plugin error state and instance terminated. |
| WASM code size | 16 MiB | Rejected at install/load. |

## Versioning

- `version` is SemVer 2.0.0 (plugin version shown to users; from `CARGO_PKG_VERSION` in the SDK
  macro).
- `apiVersion` is a SemVer **range** checked by the host against its plugin ABI version (`2.0.0`
  for plugin model v2). The SDK defaults `api_version` to `^2.0.0`. Supported range syntax
  (node-semver style): exact/partial versions (`2`, `2.0`, `2.0.0`), comparators
  (`=`, `>`, `>=`, `<`, `<=`), caret (`^2.0.0`), tilde (`~2.0.0`), wildcards (`*`, `2.x`),
  whitespace = AND, `||` = OR.
- Incompatible plugins are rejected at install and load with a clear error, e.g.
  `Plugin 'notion' requires DevOsd plugin API ^1.0.0, host provides 2.0.0 (ABI v1 removed)`.
- Additive compatible changes keep the `2.x` ABI; breaking changes bump the host ABI major
  (`3.0.0`).

## SDK manifest embedding (implementation detail)

`#[devosd::plugin]` generates the Manifest v2 JSON from its attributes and embeds it verbatim in
the compiled WASM data segment between the markers `\0devosd:manifest:v2\0` and
`\0devosd:manifest:end\0`. `cargo devosd build` extracts that JSON from the compiled
`plugin.wasm` and writes `dist/devosd-plugin.json`, so the manifest cannot drift from the Rust
metadata. The markers are not part of the host ABI; the host only uses the manifest file from the
plugin package.
