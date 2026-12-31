# Manifest reference (`devosd-plugin.json`, v2)

Canonical schema:
[`spec/plugin.schema.json`](https://github.com/milanpasic92/dev-osd/blob/main/spec/plugin.schema.json)
(draft 2020-12). This repository keeps a verbatim copy at
[`schema/plugin.schema.json`](../schema/plugin.schema.json) that the CLI uses for validation.
Canonical field documentation:
[`docs/plugin-model-v2.md` §2](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugin-model-v2.md#2-manifest-v2-devosd-pluginjson)
and the author guide
[`docs/plugins.md`](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md).

Manifest v2 supports two runtimes: `runtime: "wasm"` (`devosd-plugin.json` + `plugin.wasm`) and
`runtime: "web"` (`devosd-plugin.json` + static `web/` package). For **WASM** plugins the manifest
is **generated from Rust code** by `#[devosd::plugin(...)]` and extracted from the compiled WASM
module by `cargo devosd build` — do not hand-edit `dist/devosd-plugin.json`. For **web** plugins
the static manifest is written/copied by hand (see `templates/web/` and `examples/web-panel/`).
Unknown top-level and nested fields are rejected (`additionalProperties: false` at every object
level); ABI v1 manifests (`apiVersion` matching `1.x`, missing `runtime`, legacy `refreshSeconds`)
are rejected.

## Top-level fields

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | Stable lowercase kebab-case id (`^[a-z0-9]+(?:-[a-z0-9]+)*$`, 1–64 chars). Install directory name, secret namespace and storage namespace; must never change for a plugin. |
| `name` | string | yes | Display name (1–80 chars). |
| `version` | string | yes | Plugin version, SemVer 2.0.0 (from `CARGO_PKG_VERSION` for WASM macro). |
| `apiVersion` | string | yes | SemVer range of the host plugin ABI the plugin requires (e.g. `^2.0.0`). Host checks compatibility with ABI `2.0.0`; ABI v1 is removed. |
| `description` | string | yes | Short description (1–500 chars). |
| `author` | string | yes | Author name/handle (1–100 chars). |
| `license` | string | yes | SPDX identifier/expression (e.g. `MIT`, 1–100 chars). |
| `homepage` | string | yes | `https://…` homepage or repository URL (max 300 chars, no whitespace). |
| `runtime` | string | yes | `"wasm"` or `"web"`. |
| `entry` | string | yes | `"plugin.wasm"` for `wasm`; `"web/index.html"` for `web`. Any other value is rejected. |
| `settingsEntry` | string | no | Optional separate settings page for **both** `web` and `wasm`: relative path under `web/` ending in `.html` (e.g. `"web/settings.html"`), no traversal/hidden/empty segments, ASCII path chars, ≤ 240 UTF-8 bytes, no Windows-reserved names or trailing dot/space, must be a regular file and differ from `entry` (for web `entry` is `"web/index.html"`, so that path is rejected; for WASM `entry` stays `"plugin.wasm"` and the package may include an optional `web/` directory with settings assets). Enables **Open settings** and a separate host-owned WebView2 settings window. When present, the Plugins tab shows **Open settings** and does not render the host flat settings form for that plugin. |
| `capabilities` | object | yes | Runtime-specific: `wasm` = `{ "http": [hostnames], "secrets": [names] }` (both arrays required, may be empty); `web` = `{ "secrets": [names] }` only (`http` rejected). |
| `settings` | array | no | Ordered setting field definitions (default `[]`); keys must be unique. Bootstrap/fallback settings UI schema — a WASM plugin's dynamic runtime `settingsSchema` output replaces it as the effective settings form (see below). |
| `section` | object | yes | Runtime-specific: `wasm` = `{ "title": string, "maxRows": integer 1–64 }`; `web` = `{ "title": string, "height": integer 160–1200 }`. For WASM, `section` also supplies the default `maxRows` fallback for `view` and for `sections[]` entries without an effective `maxRows`. |

Manifest `refreshSeconds` was removed in plugin model v2 (the WASM output returns
`nextRefreshSeconds`; host default 60 s, clamped 5–3600 s). It is rejected as an unknown field
with a clear CLI validation message.

## Capabilities

WASM:

```json
"capabilities": {
  "http": ["api.notion.com"],
  "secrets": ["api_token"]
}
```

Web:

```json
"capabilities": {
  "secrets": ["api_token"]
}
```

- `http` (**WASM only**): exact lowercase hostnames only (no scheme, port, path or wildcard; max
  253 chars). `http_request` only allows `https://<host>` on port 443 for listed hosts. Rejected
  for `runtime: "web"` because web plugins are trusted code with direct HTTPS internet access (no
  host network allowlist; disclosed in the install trust warning).
- `secrets` (both runtimes): allowed secret names (`^[a-z0-9][a-z0-9_-]*$`, max 64 chars). Only
  declared names can be read/written with WASM `secret_get` or web `secret.*` bridge ops; every
  `settings` field with `"type": "secret"` must have its `key` listed here (extra declared secret
  names not referenced by a setting are allowed).

In the WASM macro, `http = ["api.example.com"]` sets `capabilities.http`; secret setting keys are
automatically added to `capabilities.secrets`; use `secrets = [...]` for additional declared
names (for example secrets managed only via the web bridge in a web plugin).

## Settings schema

`settings` is an ordered array rendered by the host Plugins settings UI for both runtimes. Each
field has:

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `key` | string | yes | Unique setting key (`^[a-z0-9][a-z0-9_-]*$`, 1–64 chars). |
| `label` | string | yes | UI label (1–120 chars). |
| `type` | string | yes | One of `string`, `secret`, `bool`, `number`, `select`, `multiselect`, `list`. |
| `required` | boolean | no | If true, the host requires a non-missing value before running/refreshing the plugin (default `false`). |
| `default` | any | no | Must match the field type (string for `string`/`select`, boolean for `bool`, number for `number`, string array for `multiselect`/`list`). **Forbidden for `secret`** — validation rejects it. Select/multiselect defaults must be declared option values (unique for multiselect). |
| `options` | array | yes for `select`/`multiselect`, forbidden otherwise | Non-empty array of `{ "value": string, "label": string }` (both 1–120 chars, values unique). |
| `description` | string | no | Helper text shown under the field (max 500 chars). |
| `placeholder` | string | no | Placeholder for `string`/`secret` inputs only (max 120 chars; rejected for other types). |

Field semantics:

- `string`: single-line text. Empty string counts as missing.
- `secret`: secret value; never passed in the plugin input JSON, never stored in `config.json` or
  logs; stored in Windows Credential Manager under `DevOsd:plugin:<id>:<key>` and read/written
  with WASM `secret_get(name)` or web `secret.get/set/delete`. Missing credential counts as
  missing.
- `bool`: true/false (default `false`).
- `number`: finite JSON number (`f64`).
- `select`: one string from `options[].value`.
- `multiselect`: duplicate-free array of strings, each from `options[].value`.
- `list`: free-form array of strings.

Non-secret settings (with defaults applied) are persisted under `plugins.<id>.settings` in
`%APPDATA%\DevOsd\config.json`. If a required field (secret or not) is missing, the host does not
invoke the plugin and shows a configuration error in its section (WASM) or panel (web). Web plugin
bridge storage (`%APPDATA%\DevOsd\plugin-data\<id>\storage.json`) is separate from the settings
form.

### Custom settings page (`settingsEntry`, both runtimes)

A `web` **or** `wasm` plugin may declare `settingsEntry` (for example `"web/settings.html"`). The
Plugins tab then shows **Open settings**, which opens a separate host-owned WebView2 window on the
plugin virtual origin `https://plugin.devosd.example/` mapped to `<plugin>/web` (same per-plugin
profile, bridge shim/origin checks and lockdown as a web panel). The main flow is unchanged for
WASM (`entry` is still `"plugin.wasm"` and the host-drawn OSD sections come from `devosd_fetch`)
and the package may include an optional `web/` directory containing only the settings page assets.
When `settingsEntry` is present the host does not render its flat settings form for that plugin;
`settings` may still hold bootstrap fields (for example a required `secret` such as an API token,
used for host pre-invoke validation).

The settings page uses the `window.devosd` bridge (`plugin.info`, `storage.*`, `secret.*`, `log`,
`open_external`) plus the host-side `settings.get`, `settings.set` and `http.request` ops that are
provided by the host/WebView2 bridge for settings pages (the Rust SDK does not implement a bridge
runtime; it only emits the manifest `settingsEntry` field and `Section.collapsed` output). See
[Host functions](host-functions.md) and [`abi.md`](abi.md).

### Manifest `settings` vs dynamic `settingsSchema` (WASM)

For WASM plugins the manifest `settings` array is the **bootstrap/fallback** settings schema:

- Host pre-invoke validation (before calling `devosd_fetch`) uses manifest `settings` +
  `capabilities.secrets` only, so a required manifest setting (for example a secret API token)
  blocks refresh until configured.
- A successful refresh may return a `settingsSchema` array in the output JSON with the identical
  field shape/rules as manifest `settings` (see [`abi.md`](abi.md)). When present it becomes the
  **effective settings form schema** and replaces the manifest `settings` array in the Plugins
  settings UI. When absent/null it falls back to manifest `settings`; an explicit `[]` means no
  fields; if a later successful refresh omits it, the form falls back to manifest `settings`.
- Dynamic fields do not block invoking the plugin (the plugin handles missing dynamic values and
  reports via view/section error). Values are still stored flat under `plugins.<id>.settings`
  keyed by field `key`; secrets still use Credential Manager `DevOsd:plugin:<id>:<key>`.
- **Secret fields in dynamic schemas must still be declared in manifest
  `capabilities.secrets` in advance.** For WASM, use `secrets = [...]` on `#[devosd::plugin]` for a
  dynamic secret key that is not already a manifest secret setting (the macro auto-adds manifest
  secret setting keys to `capabilities.secrets`). An invalid dynamic schema or a dynamic secret
  field key not declared in `capabilities.secrets` is invalid output → plugin error state for that
  refresh.
- Manifest schema (`schema/plugin.schema.json`) is unchanged: these are additive runtime output
  fields, not new manifest fields.

## Section

WASM (`runtime: "wasm"`):

```json
"section": { "title": "Notion", "maxRows": 5 }
```

- `title`: rendered by the host as `--- <title> ---` (1–64 chars).
- `maxRows`: default and fallback row cap `1–64` for `view.items` and for `sections[]` entries
  that do not return an effective `maxRows`. A plugin may return `view` (single section) or
  `sections` (1–16 sections, each with optional `title`/`maxRows`/`collapsed` override; see
  [`abi.md`](abi.md)). `Section.collapsed` (optional boolean, default `false`) sets the initial
  collapsed state of a section header; the host remembers user toggles per section for the
  session.

Web (`runtime: "web"`):

```json
"section": { "title": "YouTube", "height": 480 }
```

- `title`: panel/section header label (1–64 chars).
- `height`: requested logical panel height in the OSD expanded layout (160–1200); the host clamps
  the actual panel height to available space and never shrinks the window below its normal
  minimum. The page owns its own internal scrolling.

## Declaring WASM settings in Rust

```rust
settings = [
    secret(key = "api_token", label = "API token", required, placeholder = "ntn_...", description = "..."),
    string(key = "database_id", label = "Database ID", required, default = "abc"),
    bool(key = "include_done", label = "Include completed tasks", default = false),
    number(key = "max_tasks", label = "Maximum tasks", default = 5),
    select(
        key = "status_filter",
        label = "Status",
        default = "open",
        options = [("open", "Open only"), ("all", "All")],
    ),
    multiselect(
        key = "visible_properties",
        label = "Visible properties",
        default = ["due", "priority"],
        options = [("due", "Due date"), ("priority", "Priority"), ("project", "Project")],
    ),
    list(key = "ignored_tags", label = "Ignored tags", default = ["archived"]),
],
```

Attribute reference (`#[devosd::plugin(...)]` for WASM plugins):

- Required metadata: `id`, `name`, `description`, `author`, `license`, `homepage`, `section(title = "...", max_rows = N)`.
- `api_version = "..."` defaults to `^2.0.0`.
- `settings_entry = "web/settings.html"`: optional custom settings page for the WASM plugin
  (manifest `settingsEntry`). Same `web/...html` path rules as web plugins; compile-checked.
- `http = [...]`, `secrets = [...]`: capability lists (exact lowercase hostnames / secret names).
- Entry kinds: `string(...)`, `secret(...)`, `bool(...)`, `number(...)`, `select(...)`,
  `multiselect(...)`, `list(...)`.
- Common setting keys: `key = "..."` (required), `label = "..."` (required), `required` (flag, or
  `required = true/false`), `description = "..."`, `placeholder = "..."` (string/secret only).
- `default = ...`: string for `string`/`select`, bool for `bool`, number for `number`,
  `["...", ...]` for `multiselect`/`list`. **Not allowed for `secret`** (compile error). For
  `select`/`multiselect`, the default must be declared option values (compile error otherwise).
- `options = [("value", "label"), ...]`: required and non-empty for `select`/`multiselect`,
  forbidden for other types; values must be unique.
- The macro emits `runtime: "wasm"`, `entry: "plugin.wasm"`, optional `settingsEntry` (only when
  `settings_entry = "..."` is given) and `section: { title, maxRows }` (no `refreshSeconds`).

Compile-time checks in the macro/shared validation: id pattern, name/description/author/license/
homepage lengths and homepage `https://`, setting key pattern and uniqueness, label/description/
placeholder/option lengths and placeholder type rule, duplicate option values, option/default
membership, `secret` default forbidden, section title/maxRows range, hostname and secret name
patterns, duplicate capabilities, and `settings_entry` path rules (under `web/`, `.html`, ≤ 240
bytes, no traversal/hidden/empty segments, ASCII path characters, no trailing dot/space, no
reserved Windows names, and differing from `entry` (`"plugin.wasm"` for the wasm macro, so
`web/index.html` is only rejected for web manifests whose entry is `web/index.html`)).

Validation by `cargo devosd validate` / `cargo devosd build` adds host-level checks on top of the
JSON Schema: `apiVersion` must parse as a node-semver range and match ABI `2.0.0` (v1 ranges are
rejected with `(ABI v1 removed)`), `version` must be valid SemVer, settings keys must be unique,
secret fields must not have a default and their keys must be declared in `capabilities.secrets`,
option values must be unique, select/multiselect defaults must belong to options, `refreshSeconds`
is rejected with a legacy message, capability names must not contain duplicates, and
`settingsEntry` path rules are enforced (same shared validator as the macro). The same validator
accepts web-runtime manifests (schema enforces `entry: "web/index.html"`,
`capabilities.http` rejected, `section.height`) and now accepts optional `settingsEntry` for WASM
as well as web.

## Example (generated `examples/hello/dist/devosd-plugin.json`)

```json
{
  "apiVersion": "^2.0.0",
  "author": "milanpasic92",
  "capabilities": {
    "http": ["api.github.com"],
    "secrets": ["api_token"]
  },
  "description": "Example DevOsd plugin that fetches a GitHub profile or repository list using a secret API token.",
  "entry": "plugin.wasm",
  "homepage": "https://github.com/milanpasic92/dev-osd-plugin-sdk",
  "id": "hello",
  "license": "MIT",
  "name": "Hello DevOsd",
  "runtime": "wasm",
  "section": { "maxRows": 6, "title": "Hello DevOsd" },
  "settings": [
    {
      "description": "Personal access token; stored in Windows Credential Manager, never in config.json.",
      "key": "api_token",
      "label": "GitHub API token",
      "placeholder": "ghp_...",
      "required": true,
      "type": "secret"
    },
    {
      "default": "octocat",
      "description": "User whose profile or repositories are shown.",
      "key": "username",
      "label": "GitHub username",
      "placeholder": "e.g. octocat",
      "required": false,
      "type": "string"
    },
    {
      "default": "profile",
      "description": "What to display in the OSD section.",
      "key": "view",
      "label": "View",
      "options": [
        { "label": "Profile summary", "value": "profile" },
        { "label": "Public repositories", "value": "repos" }
      ],
      "required": false,
      "type": "select"
    }
  ],
  "version": "1.0.0"
}
```

(The CLI writes the same data pretty-printed with keys sorted.)

## Example web manifest (`examples/web-panel/devosd-plugin.json`)

```json
{
  "id": "web-panel",
  "name": "Web Panel Example",
  "version": "1.0.0",
  "apiVersion": "^2.0.0",
  "description": "Static WebView2 panel example: host bridge storage, a declared secret, a separate settings page and open_external.",
  "author": "milanpasic92",
  "license": "MIT",
  "homepage": "https://github.com/milanpasic92/dev-osd-plugin-sdk",
  "runtime": "web",
  "entry": "web/index.html",
  "settingsEntry": "web/settings.html",
  "capabilities": { "secrets": ["demo_token"] },
  "settings": [
    {
      "key": "greeting",
      "label": "Greeting",
      "type": "string",
      "required": false,
      "default": "Hello from a web plugin"
    }
  ],
  "section": { "title": "Web Panel", "height": 420 }
}
```

Packaged web layout: `devosd-plugin.json` + `web/index.html` (+ optional `web/settings.html` and
other static assets under `web/`). Only regular files under `web/` are mapped and served on
`https://plugin.devosd.example/`; the manifest is never served to the page.

Packaged WASM layout with `settingsEntry`: `devosd-plugin.json` + `plugin.wasm` (+ optional `web/`
directory with the settings page and its static assets only, subject to the existing package
size/file limits). The same `web/...html` `settingsEntry` rules apply; `entry` remains
`"plugin.wasm"`. See [Getting started](getting-started.md#6-publish-to-github).
