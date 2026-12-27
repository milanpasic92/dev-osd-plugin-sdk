# ABI reference (v1)

This page summarizes the ABI v1 WASM contract implemented by the SDK. The canonical source is
the core repository:
[`docs/plugins.md` section 3](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md#3-abi-v1--wasm-contract).
If the two ever differ, the core specification wins.

## Module requirements

- Target: `wasm32-unknown-unknown`, **no WASI** (`wasm32-wasip1`/`wasm32-wasi` are not used).
- Crate type: `crate-type = ["cdylib"]`.
- Exported linear memory named `memory`.
- The only allowed imports are module `devosd`: `http_request`, `secret_get`, `log`. Any other
  import rejects the plugin at load time.
- `wasm` magic `\0asm`, version 1; code size limit 16 MiB (rejected at install/load).

## Required exports

| Export | Signature | Purpose |
| --- | --- | --- |
| `memory` | linear memory | Shared address space for host ↔ plugin buffers. |
| `devosd_alloc` | `(len: i32) -> i32` | Allocate `len` bytes; returns pointer, or `0` on failure (`len <= 0` returns `0`). |
| `devosd_free` | `(ptr: i32, len: i32)` | Free a buffer of `len` bytes returned by `devosd_alloc` or `devosd_fetch`. `ptr == 0` is a no-op. |
| `devosd_fetch` | `(input_ptr: i32, input_len: i32) -> i32` | Run one refresh cycle. |

`#[devosd::plugin]` generates all of these exports. Plugin authors write only
`fn fetch(ctx: &Context) -> Result<Section>` and never touch raw WASM glue.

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
- Input JSON is capped at 64 KiB.

## Output JSON

```json
{
  "summary": { "text": "3 open tasks", "severity": "ok" },
  "rows": [
    { "text": "Fix tray menu  due Fri", "severity": "warn" },
    { "text": "Write plugin docs", "severity": "neutral" }
  ]
}
```

Shape:

```text
{
  "summary"?: { "text": string, "severity"?: "ok" | "warn" | "crit" | "neutral" },
  "rows"?:    [ { "text": string, "severity"?: "ok" | "warn" | "crit" | "neutral" } ],
  "error"?:   string
}
```

- `severity` defaults to `neutral`; palette: `ok` green `#98c379`, `warn` yellow `#e5c07b`,
  `crit` red `#e06c75`, `neutral` grey `#abb2bf`.
- Row text must be single-line; the host replaces newlines/control chars with spaces and
  truncates.
- If `error` is present and non-empty, the host renders the plugin error state with that message
  instead of rows/summary.
- Unknown fields in the output are ignored by the host; invalid severity strings are treated as
  `neutral`.

In the SDK, `Section` (with `Summary`, `Row`, `Severity`) serializes to this JSON. Before
serializing, the SDK normalizes text (control chars to spaces), truncates summary/row text to 120
chars, error text to 240 chars, rows to `min(maxRows, 64)`, and replaces oversized output with an
error JSON.

## Limits and validation

| Limit | Value | Host behavior |
| --- | --- | --- |
| Rows | `min(section.maxRows, 64)` | Extra rows discarded; hard cap 64. |
| Summary/row text | 120 Unicode scalar values | Truncated at a char boundary; control chars/newlines normalized. |
| Error text | 240 Unicode scalar values | Truncated. |
| Output JSON bytes | 65,536 (64 KiB) | Larger output → plugin error state. |
| Input JSON bytes | 65,536 (64 KiB) | Larger input → configuration error state. |
| Plugin memory | 64 MiB | Exceeding → plugin error state. |
| `devosd_fetch` wall time | 30 s (including host calls) | Exceeding → plugin error state and instance terminated. |
| WASM code size | 16 MiB | Rejected at install/load. |

## Versioning

- `version` is SemVer 2.0.0 (plugin version shown to users).
- `apiVersion` is a SemVer **range** checked by the host against its plugin ABI version (`1.0.0`
  for ABI v1). The SDK defaults `api_version` to `^1.0.0`. Supported range syntax (node-semver
  style): exact/partial versions (`1`, `1.0`, `1.0.0`), comparators (`=`, `>`, `>=`, `<`, `<=`),
  caret (`^1.0.0`), tilde (`~1.0.0`), wildcards (`*`, `1.x`), whitespace = AND, `||` = OR.
- Incompatible plugins are rejected at install and load with a clear error, e.g.
  `Plugin 'notion' requires DevOsd plugin API ^2.0.0, host provides 1.0.0`.
- Breaking ABI changes bump the host ABI major; additive compatible changes bump minor/patch and
  keep `^1.0.0` plugins compatible.

## SDK manifest embedding (implementation detail)

`#[devosd::plugin]` generates the manifest JSON from its attributes and embeds it verbatim in the
compiled WASM data segment between the markers `\0devosd:manifest:v1\0` and
`\0devosd:manifest:end\0`. `cargo devosd build` extracts that JSON from the compiled
`plugin.wasm` and writes `dist/devosd-plugin.json`, so the manifest cannot drift from the Rust
metadata. The markers are not part of the host ABI; the host only uses the manifest file from the
plugin package.
