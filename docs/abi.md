# ABI and output reference (WASM v2)

This page summarizes the WASM v2 ABI implemented by the SDK (plugin model v2, host ABI `2.0.0`).
The canonical source is the core repository:
[`docs/plugin-model-v2.md` section 4](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md#4-wasm-v2-runtime).
If the two ever differ, the core contract wins. Web plugins (`runtime: "web"`) do not use this
WASM ABI; see [Manifest reference](manifest.md) and [Host functions](host-functions.md) for the
WebView2/web bridge runtime.

**ABI 2.x additive extensions:** multi-section output (`sections`), collapsible sections
(`Section.collapsed`) and dynamic settings (`settingsSchema`) are additive to WASM v2 output JSON.
Host ABI version stays `2.0.0`, manifest `apiVersion: "^2.0.0"` stays valid, and existing
`view`-only plugins keep working unchanged.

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
- When the WASM manifest declares `settingsEntry` (custom settings page, see
  [Manifest reference](manifest.md)), the `settings` object contains the plugin's stored
  non-secret settings object from `plugins.<id>.settings` (all keys written through the host bridge
  `settings.set`, plus defaults/validation of manifest-declared fields; missing stored settings →
  `{}`) instead of only the strict manifest field set. Plugins without `settingsEntry` keep the
  existing strict manifest-input behavior. Secrets remain accessible only via `secret_get`.

## Output JSON (`view` or `sections`, `settingsSchema`, `nextRefreshSeconds`)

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
  "view"?: View,                         // single-section form (unchanged)
  "sections"?: [ Section ],              // multi-section form (1..=16 entries)
  "settingsSchema"?: [ SettingField ]    // dynamic settings form (0..=64 fields)
}
// Exactly one of "view" or "sections" must be present. "sections" must be non-empty (1..=16).
View = {
  "summary"?: { "text": string, "tone"?: Tone, "changed"?: boolean, "highlight"?: Highlight },
  "items"?: [ Item ],
  "error"?: string
}
Section = {
  "id"?: string,                         // optional stable id 1..64, [A-Za-z0-9._-]
  "title": string,                       // required, 1..64 Unicode scalar values
  "maxRows"?: integer,                   // optional 1..=64; default = manifest section.maxRows
  "collapsed"?: boolean,                 // optional; default false (initial collapsed state)
  "summary"?: { "text": string, "tone"?: Tone, "changed"?: boolean, "highlight"?: Highlight },
  "items"?: [ Item ],                    // same Item shape/limits as view
  "error"?: string                       // max 240 chars; non-empty after trim => section error state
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
SettingField = {                          // identical shape/rules to manifest settings (§2.3)
  "key": string,                         // ^[a-z0-9][a-z0-9_-]*$, 1..64, unique in schema
  "label": string,                       // 1..120
  "type": "string" | "secret" | "bool" | "number" | "select" | "multiselect" | "list",
  "required"?: boolean,                  // default false
  "default"?: any,                       // matches type; forbidden for secret; select/multiselect in options
  "options"?: [ { "value": string, "label": string } ],  // select/multiselect only, non-empty, unique values
  "description"?: string,                // max 500
  "placeholder"?: string                 // max 120; string/secret only
}
Tone = "neutral" | "ok" | "warn" | "crit"
Highlight = "none" | "ok" | "warn" | "crit"
```

Multi-section example:

```json
{
  "nextRefreshSeconds": 45,
  "sections": [
    {
      "id": "tasks",
      "title": "Tasks",
      "maxRows": 5,
      "collapsed": true,
      "summary": { "text": "2 open tasks", "tone": "ok" },
      "items": [{ "id": "task-123", "text": "Fix tray menu", "value": "Fri" }]
    },
    {
      "title": "Messages",
      "error": "Notion API unreachable"
    }
  ],
  "settingsSchema": [
    {
      "key": "api_token",
      "label": "Notion integration token",
      "type": "secret",
      "required": true,
      "placeholder": "ntn_..."
    },
    {
      "key": "status_filter",
      "label": "Status",
      "type": "select",
      "default": "open",
      "options": [
        { "value": "open", "label": "Open only" },
        { "value": "all", "label": "All" }
      ]
    }
  ]
}
```

Output rules (contract §4.3 + ABI 2.x additive extensions):

- `nextRefreshSeconds`: optional integer; missing → 60. The host **clamps** to `5..=3600`
  (`max(5, min(3600, value))`); out-of-range values are never rejected. Each refresh may change
  the interval; non-integer/wrong-type values are invalid output. A settings change or
  `Refresh now` triggers an immediate refresh which may return a new interval. It is still
  honored when a section reports an error.
- **Exactly one of `view` or `sections`** must be present. `sections` must be a non-empty array of
  1..=16 sections. Both present, neither present, an empty array or more than 16 sections is
  invalid output → the host puts the plugin in error state for that refresh (never crashes).
- `view` is generic host-rendered declarative data — no HTML, layout directives, colors, scripts,
  fonts or arbitrary widgets. The host renders `--- <section.title> ---`, an optional `summary`
  line above the scroll box, and up to `min(section.maxRows, 64)` `items` in the standard
  scroll box (item order preserved).
- `sections` render in array order as separate OSD sections at the existing plugin sections
  position, each with its own `--- <title> ---` header, optional `summary`, its own scroll box
  capped by its `maxRows`, and optional error line. Section titles need no uniqueness. The
  manifest `section { title, maxRows }` remains required for WASM and supplies the default
  `maxRows` fallback for `view` and for sections without an effective `maxRows`.
  - `title` is normalized like text (control chars/newlines → spaces) and truncated to 64
    Unicode scalar values; empty after normalization → invalid output.
  - `maxRows` absent, non-integer or `<= 0` is ignored → default manifest `section.maxRows`;
    values `> 64` clamp to `64`. Effective item cap is `min(maxRows, 64)` (or the manifest
    default when absent).
  - `id` is optional; valid ids are 1..64 chars matching `[A-Za-z0-9._-]` (same as item ids).
    Invalid ids are ignored. Duplicate section ids are allowed (titles need no uniqueness) but
    share the same change-tracking namespace.
  - Per-section `error` is truncated to 240 chars; non-empty after trim → the host renders that
    section's error state (title + error message) and ignores its `summary`/`items` for that
    refresh, while other sections and `nextRefreshSeconds` still render/honor normally.
  - Per-section `summary`/`items` have the same shape, normalization, limits, ordering, stable-id
    auto change tracking (first-wins duplicate ids) and error handling as `view`.
  - `collapsed` is optional (default `false`; non-boolean → `false`) and sets the initial collapsed
    state on first render. Every host-rendered plugin section header (single `view` section uses
    the manifest title; `sections` use each section title) is clickable with a small arrow
    (`▾` expanded / `▸` collapsed) next to `--- <title> ---`; clicking toggles that section for
    the session. Collapsed hides the section's summary, items and scroll box while keeping the
    compact header; expanded restores them. A non-empty section/view `error` is still rendered as
    an error line even when collapsed (with the arrow usable). The host remembers the user's
    toggle per section (key: plugin id + sectionKey + occurrence index) across refreshes in the
    session; new section keys use the output default. Budget/change tracking is unaffected.
- `label`, `text`, `value` (and section titles/errors) are plain text; the host normalizes
  newlines/control characters (and U+2028/U+2029) to spaces and truncates at the limits above.
  An item whose text is empty after normalization is invalid output (the SDK drops it instead).
  Unknown output fields are ignored.
- `view.error`: if present and non-empty (max 240 chars), the host renders the plugin error state
  with that message and ignores `summary`/`items` for that refresh; `nextRefreshSeconds` is still
  honored. Empty string or absent means no error.
- **Change-tracking namespace:** the host's previous-successful-refresh tracker (per item
  `label`/`text`/`value`) is keyed by `sectionKey + itemId`, where `sectionKey` is `section.id`
  when valid, otherwise the normalized section `title`; single `view` uses `sectionKey = ""`.
  A section error does not clear/reset its tracker; the tracker updates only on successful item
  views. `changed: true` / `highlight` work per item/summary inside each section.
- `tone` drives text color: `neutral` grey `#abb2bf`, `ok` green `#98c379`, `warn` yellow
  `#e5c07b`, `crit` red `#e06c75`. Missing/invalid tone → `neutral`.
- **Change markers:** `changed: true` on a summary or item forces the host's change marker for
  that refresh. For items with a stable `id`, the host also remembers the previous successful
  refresh's `label`/`text`/`value` for that `id` (within the section namespace) and marks the
  item changed automatically when any of them changes (even if `changed` is false/omitted). A new
  `id` is not marked unless `changed: true`; invalid or duplicate ids disable auto-detection for
  that item (first occurrence wins); items without an `id` never auto-detect. Errors/invalid
  refreshes keep the previous successful snapshot.
- **Highlight:** `highlight` (default `none`) draws a host-owned tinted background with a
  matching left accent (`ok`/`warn`/`crit`); `none` draws no highlight. `tone` and `highlight` are
  independent.
- **`settingsSchema` (dynamic settings form, ABI 2.x additive):** optional array of 0..=64 fields
  with the **identical shape and validation rules** as manifest `settings` (§2.3): `key` pattern
  `^[a-z0-9][a-z0-9_-]*$` 1..64 and unique across the array, `label` 1..120, `type` one of
  `string|secret|bool|number|select|multiselect|list`, optional `required` (default `false`),
  `default` matching the type and (for `select`/`multiselect`) present in `options` /
  unique; `default` forbidden for `secret`; `options` non-empty with unique `{value,label}` for
  `select`/`multiselect` only; `description` ≤ 500; `placeholder` ≤ 120 for `string`/`secret`
  only.
  - When present in a successful refresh, `settingsSchema` becomes the plugin's **effective
    settings form schema**, replacing the manifest `settings` array in the Plugins settings UI.
    When absent/`null`, the effective schema falls back to manifest `settings`. An explicit empty
    array `[]` means the plugin exposes no fields (valid). If a later successful refresh omits
    `settingsSchema`, the effective schema falls back to manifest `settings` again.
  - Host pre-invoke required-field validation (before `devosd_fetch`) continues to use **manifest
    `settings` + `capabilities.secrets` only**; dynamic fields never block invoking the plugin
    (the plugin handles missing dynamic values itself and reports via view/section error).
  - Values are still stored flat under `config.json plugins.<id>.settings` keyed by field `key`;
    secrets live in Windows Credential Manager `DevOsd:plugin:<id>:<key>` and never in
    config/logs. Dynamic schema does not change storage format.
  - Every dynamic `secret` field key must be declared in manifest `capabilities.secrets` in
    advance (for WASM, list it in `secrets = [...]` on `#[devosd::plugin]` if it is not already a
    manifest secret setting; the macro auto-declares manifest secret setting keys). The host
    rejects a dynamic secret field whose key is undeclared. Plugins must not log secret values.
  - Invalid `settingsSchema` (non-array, >64 fields, duplicate/invalid keys, unknown type,
    invalid options/default, secret default, length violations, undeclared secret key) is invalid
    output → plugin error state for that refresh (never crashes host).
  - Output JSON total cap remains 64 KiB (schema + sections + view share it).

### SDK types (`dev_osd_plugin_sdk`)

- `PluginOutput { next_refresh_seconds: Option<u64>, view: Option<View>, sections: Option<Vec<Section>>, settings_schema: Option<Vec<SettingField>> }`
  serializes to the top-level output JSON (`nextRefreshSeconds`, `view` or `sections`,
  `settingsSchema`). `PluginOutput::new(view)` (omits `nextRefreshSeconds` → host default 60),
  `PluginOutput::from_error(msg)`, `.with_next_refresh_seconds(seconds)`, `.with_view(view)`
  (clears `sections`), `PluginOutput::from_sections(sections)` / `.with_sections(sections)`
  (clears `view`), `.with_settings_schema(fields)` (an empty Vec is valid).
- `View { summary: Option<Summary>, items: Vec<Item>, error: Option<String> }` with builders
  `with_summary(text, Tone)`, `with_summary_item(Summary)`, `with_item(Item)`,
  `with_items(...)`, `with_error(...)`, `from_error(...)`.
- `Section { id, title, max_rows, collapsed, summary, items, error }` (`maxRows` on the wire,
  `collapsed` serialized as a boolean defaulting to `false`) with `Section::new(title)`,
  `Section::from_error(title, message)` and builders `.with_id(id)`, `.with_max_rows(rows)`,
  `.with_collapsed(bool)`, `.with_summary(text, Tone)`, `.with_summary_item(Summary)`,
  `.with_item(Item)`, `.with_items(...)`, `.with_error(message)`.
- `SettingField`, `SettingType`, `SettingOption` (alias `SelectOption`) mirror the manifest
  `settings` shape (re-exported from the shared manifest crate): `SettingField::new(key, label,
  type)`, `.required()`, `.with_default(value)`, `.with_options(vec![...])`,
  `.with_option(value, label)`, `.with_description(...)`, `.with_placeholder(...)`,
  `SettingOption::new(value, label)`; `SettingField::validate()` enforces the contract §2.3
  rules. Serialized fields use the manifest wire names (`key`, `label`, `type`, `required`,
  `default`, `options`, `description`, `placeholder`); `settingsSchema` is camelCase.
- `Summary { text, tone, changed, highlight }` (`Summary::new(text)`, `with_tone(text, tone)`,
  builders `.tone()`, `.changed(bool)`, `.highlight(Highlight)`).
- `Item { id, label, text, value, tone, changed, highlight }` (`Item::new(text)`, builders
  `.id()`, `.label()`, `.value()`, `.tone()`, `.changed(bool)`, `.highlight(Highlight)`).
- `Tone::{Neutral, Ok, Warn, Crit}` (default `Neutral`), `Highlight::{None, Ok, Warn, Crit}`
  (default `None`). Wire names lowercase.
- `fetch` may return `Result<View>` (converted to `PluginOutput` with default interval),
  `Result<Vec<Section>>` (converted to sections output) or `Result<PluginOutput>` when choosing
  sections / setting `nextRefreshSeconds` / returning a `settingsSchema`.
- Before serializing, the SDK normalizes control chars/newlines to spaces, truncates
  text/label/value/error/title to 120/32/120/240/64 scalar values, drops items with empty text
  after normalization, keeps stable item ids only if valid/unique (first wins, invalid/duplicate
  → `None`), drops invalid section ids, normalizes `Section.collapsed` to `false` when a
  non-boolean wire value is deserialized, caps items to `min(maxRows, 64)` (per section, using the
  section's `maxRows` when effective or the default `max_rows`), ignores `maxRows` zero/absent
  (falls back to the default) and clamps `> 64` to `64`, clears a section error that is empty
  after trim, and clamps `nextRefreshSeconds` to `5..=3600`.
- WASM custom settings pages: manifest `settingsEntry` and the `settings.get`/`settings.set`/
  `http.request` bridge ops used by the separate settings page are host/WebView2-bridge features
  (see [Manifest reference](manifest.md) and [Host functions](host-functions.md)); the Rust SDK
  only generates the manifest `settingsEntry` field (via `settings_entry = "web/settings.html"`)
  and the `Section.collapsed` output type. No SDK Rust API wraps the settings-page bridge ops.
- SDK output validation is deterministic and keeps the emitted JSON valid: `PluginOutput::to_json`
  replaces invalid output — both/neither `view`/`sections`, empty or >16 `sections`, empty
  section title after normalization, or an invalid/duplicate-key `settingsSchema` (field rules
  above) — with a valid error output `{"view":{"error":"invalid plugin output: ..."}}` (preserving
  the clamped `nextRefreshSeconds`), so the host shows the plugin error state. `Err(...)` from
  `fetch` becomes `{"view":{"error":"..."}}`. Output JSON over 64 KiB is replaced with a v2 error
  view. (The SDK does not know the manifest capabilities at runtime, so dynamic secret-key
  declaration against `capabilities.secrets` is enforced by the host.)

## Limits and validation

| Limit | Value | Host behavior |
| --- | --- | --- |
| `nextRefreshSeconds` | optional integer (default 60) | Clamped to `5..=3600`, never rejected for range; non-integer/wrong type → invalid output. |
| `view` / `sections` | exactly one of the two | Both/neither → invalid output (plugin error state). |
| `sections` count | 1..=16 | Empty or >16 → invalid output. |
| Section `title` | 1..64 Unicode scalar values | Normalized/truncated at a char boundary; empty after normalization → invalid output. |
| Section `id` | optional 1..64 ASCII `[A-Za-z0-9._-]` | Invalid ignored; change-tracking namespace (`id` else `title`). |
| Section `maxRows` | optional integer (1..=64) | Absent/non-integer/`<= 0` → manifest `section.maxRows`; `> 64` clamps to 64. |
| Section `collapsed` | optional boolean (default `false`) | Non-boolean → `false`; initial collapsed state; host remembers user toggles per section across refreshes. |
| Items (`view.items`, `sections[].items`) | `min(maxRows, 64)` (per section) | Excess items discarded without validation; hard cap 64. |
| Summary/item text | 120 Unicode scalar values | Truncated at a char boundary; control chars/newlines normalized. |
| Item label / value | 32 / 120 Unicode scalar values | Truncated; control chars/newlines normalized. |
| Stable item `id` | 1..64 ASCII `[A-Za-z0-9._-]` | Invalid or duplicate ids disable auto change detection (first wins). |
| Error text (`view.error`, `sections[].error`) | 240 Unicode scalar values | Truncated; section error non-empty after trim renders that section's error state. |
| `settingsSchema` | 0..=64 fields; manifest §2.3 field rules | Invalid schema (duplicate/invalid key, bad type/options/default, secret default, length, undeclared secret key at host) → invalid output. |
| Output JSON bytes | 65,536 (64 KiB) | Larger output → plugin error state (shared by view/sections/settingsSchema). |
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
