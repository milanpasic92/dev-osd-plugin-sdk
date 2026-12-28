# Manifest reference (`devosd-plugin.json`)

Canonical schema:
[`spec/plugin.schema.json`](https://github.com/milanpasic92/dev-osd/blob/main/spec/plugin.schema.json)
(draft 2020-12). This repository keeps a verbatim copy at
[`schema/plugin.schema.json`](../schema/plugin.schema.json) that the CLI uses for validation.
Canonical field documentation:
[`docs/plugins.md` section 2](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md#2-manifest-devosd-pluginjson).

The manifest is **generated from Rust code** by `#[devosd::plugin(...)]` and extracted from the
compiled WASM module by `cargo devosd build`; do not hand-edit `dist/devosd-plugin.json`. Unknown
top-level and nested fields are rejected (`additionalProperties: false`).

## Top-level fields

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `id` | string | yes | Stable lowercase kebab-case id (`^[a-z0-9]+(?:-[a-z0-9]+)*$`, 1–64 chars). Install directory name and secret namespace; must never change for a plugin. |
| `name` | string | yes | Display name (1–80 chars). |
| `version` | string | yes | Plugin version, SemVer 2.0.0 (from `CARGO_PKG_VERSION`). |
| `apiVersion` | string | yes | SemVer range of the ABI the plugin requires (e.g. `^1.0.0`). Host checks compatibility with ABI `1.0.0`. |
| `description` | string | yes | Short description (1–500 chars). |
| `author` | string | yes | Author name/handle (1–100 chars). |
| `license` | string | yes | SPDX identifier/expression (e.g. `MIT`). |
| `homepage` | string | yes | `https://…` homepage or repository URL (max 300 chars). |
| `entry` | string | yes | WASM entry file; must be `"plugin.wasm"` in ABI v1. |
| `refreshSeconds` | integer | no | Poll interval in seconds; default `60`, minimum `10`. Values below 10 are rejected (never clamped). |
| `capabilities` | object | yes | `{ "http": [hostnames...], "secrets": [names...] }` — both arrays required (may be empty). |
| `settings` | array | no | Ordered setting field definitions (default `[]`); keys must be unique. |
| `section` | object | yes | `{ "title": string, "maxRows": integer }` — OSD section title and row limit (1–64). |

## Capabilities

```json
"capabilities": {
  "http": ["api.notion.com"],
  "secrets": ["api_token"]
}
```

- `http`: exact lowercase hostnames only (no scheme, port, path or wildcard). The host only
  allows `https://<host>` on port 443 for listed hosts.
- `secrets`: allowed secret names (`^[a-z0-9][a-z0-9_-]*$`, max 64 chars). Only declared names can
  be read with `secret_get`; any other name returns none.

In Rust, `http = ["api.example.com"]` sets `capabilities.http`. Secret setting keys are
automatically added to `capabilities.secrets`; use `secrets = [...]` for additional names.

## Settings schema

`settings` is an ordered array. Each field has:

| Field | Type | Required | Meaning |
| --- | --- | --- | --- |
| `key` | string | yes | Unique setting key (`^[a-z0-9][a-z0-9_-]*$`, 1–64 chars). |
| `label` | string | yes | UI label (1–120 chars). |
| `type` | string | yes | One of `string`, `secret`, `bool`, `number`, `select`, `multiselect`, `list`. |
| `required` | boolean | no | If true, the host requires a value before invoking the plugin (default `false`). |
| `default` | any | no | Must match the field type. **Forbidden for `secret`** — validation rejects it. |
| `options` | array | yes for `select`/`multiselect`, forbidden otherwise | Non-empty array of `{ "value": string, "label": string }`. |
| `description` | string | no | Helper text shown under the field (max 500 chars). |
| `placeholder` | string | no | Placeholder for text/secret inputs (max 120 chars). |

Field semantics:

- `string`: single-line text.
- `secret`: secret value; never passed in the plugin input JSON, never stored in `config.json`
  or logs; stored in Windows Credential Manager under `DevOsd:plugin:<id>:<key>` and read with
  `secret_get(name)`.
- `bool`: true/false.
- `number`: JSON number (`f64`).
- `select`: one string from `options[].value`.
- `multiselect`: array of strings, each from `options[].value`.
- `list`: free-form array of strings.

Non-secret settings (with defaults applied) are stored under `plugins.<id>.settings` in
`%APPDATA%\DevOsd\config.json`. If a required field (secret or not) is missing, the host does not
invoke the plugin and shows a configuration error in the section.

## Section

```json
"section": { "title": "Notion", "maxRows": 5 }
```

- `title`: rendered by the host as `--- <title> ---`.
- `maxRows`: maximum rows returned/rendered (1–64; hard cap 64).

## Declaring settings in Rust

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

Attribute reference:

- Entry kinds: `string(...)`, `secret(...)`, `bool(...)`, `number(...)`, `select(...)`,
  `multiselect(...)`, `list(...)`.
- Common keys: `key = "..."` (required), `label = "..."` (required), `required` (flag, or
  `required = true/false`), `description = "..."`, `placeholder = "..."`.
- `default = ...`: string for `string`/`select`, bool for `bool`, number for `number`,
  `["...", ...]` for `multiselect`/`list`. **Not allowed for `secret`** (compile error). For
  `select`, the default must be one of the option values (compile error otherwise).
- `options = [("value", "label"), ...]`: required and non-empty for `select`/`multiselect`,
  forbidden for other types.

Compile-time checks in the macro: id pattern, name/description/author/license/homepage lengths
and homepage `https://`, setting key pattern and uniqueness, label/description/placeholder/option
lengths, `refreshSeconds >= 10`, section title/maxRows range, hostname and secret name patterns,
duplicate capabilities.

Validation by `cargo devosd validate` / `cargo devosd build` adds host-level checks on top of the
JSON Schema: `apiVersion` must parse as a node-semver range and match ABI `1.0.0`, `version` must
be valid SemVer, settings keys must be unique, secret fields must not have a default,
`refreshSeconds` must be an integer >= 10, and capabilities must not contain duplicates.

## Example (generated `examples/hello/dist/devosd-plugin.json`)

```json
{
  "apiVersion": "^1.0.0",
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
  "refreshSeconds": 60,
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
