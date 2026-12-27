# Security model

DevOsd plugins are third-party code. The ABI v1 security model is defined in the canonical
specification:
[`docs/plugins.md` sections 3.5, 4 and 7](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md#7-security-model).
This page summarizes what plugins can and cannot do and what authors must respect.

## WASM sandbox

- Plugins are `wasm32-unknown-unknown` modules with **no WASI** and no ambient capabilities.
- They cannot read/write files, spawn processes, read environment variables, access the clock or
  open sockets directly.
- Only the three host functions in import module `devosd` are importable (`http_request`,
  `secret_get`, `log`). Imports from any other module reject the plugin at load time.
- Resource limits are enforced by the host: plugin memory 64 MiB, `devosd_fetch` wall time 30 s
  (including host calls), output JSON 64 KiB, input JSON 64 KiB, rows `min(maxRows, 64)`, text
  lengths 120 chars (summary/rows) and 240 chars (error), WASM code size 16 MiB.
- Traps, panics, timeouts and invalid output become the plugin error state for that refresh; they
  never crash the host or affect health alarms.
- Plugins cannot draw UI, change layout, add health alarms or modify other sections; the host
  renders all output as plain text rows/summary with fixed severities.

## HTTP allowlist

- `http_request` only connects to `https://<host>` on port 443 for exact hostnames listed in the
  plugin manifest `capabilities.http` (no wildcards, no ports, no paths in the allowlist, no
  userinfo in URLs).
- Redirects are not followed; 3xx responses are returned to the plugin as-is.
- Requests are bounded: 15 s timeout per request, 1 MiB request body, 2 MiB response body.
- Any other URL returns an error JSON (`not_allowed`, `invalid_request`, `timeout`, `too_large`,
  `network`).

## Secrets

- Secrets are declared per plugin in `capabilities.secrets`. Secret settings are declared in
  `#[devosd::plugin(...)]` with `secret(...)` and **must not have a `default`** (rejected by the
  macro and by manifest validation).
- Stored in **Windows Credential Manager** under the generic credential target
  `DevOsd:plugin:<id>:<name>` (username `<id>`, secret value as credential blob).
- Never written to `config.json`, logs, manifests or the `devosd_fetch` input JSON.
- Readable only through `secret_get(name)` for names declared in the manifest. Each plugin id has
  its own namespace; undeclared names return none and log a warning.
- Secret values are never passed to the plugin automatically; the plugin must fetch them itself.
- **Author rule:** never log secret values and never put them in row/summary/error text. The host
  never logs secrets, but plugin output is rendered in the OSD.

## Settings isolation

- Non-secret settings live in `%APPDATA%\DevOsd\config.json` under `plugins.<id>.settings`; secret
  fields are never stored there.
- Missing required settings cause a configuration error state; the plugin is not invoked.

## Trust warning and supply chain

- Plugins installed from GitHub are third-party code that has **not been reviewed by DevOsd**.
- Before installing, the installer shows the source URL, plugin id/version, author and declared
  capabilities (allowed HTTP hosts, secret names) plus a warning about unreviewed GitHub code.
- The manifest schema rejects unknown top-level and nested fields so typos cannot silently weaken
  capabilities (`additionalProperties: false`).
- The install validates the manifest against the schema, checks `version` SemVer and `apiVersion`
  compatibility with the host ABI (`1.0.0`), checks `plugin.wasm` magic/version, and requires a
  safe archive layout (single top-level directory, no absolute paths, drive letters, backslashes,
  `..` components or symlinks; size/entry limits).
- **No automatic updates, no remote plugin catalog and no signature verification in ABI v1.**
  Updates are explicit user re-installs from a URL; settings and secrets for an existing plugin
  id are kept on update.
- **Reproducibility:** `cargo devosd new` scaffolds an **unpinned** git SDK dependency
  (`git = "https://github.com/milanpasic92/dev-osd-plugin-sdk"` with no `tag`/`rev`). Cargo then
  resolves the latest commit on the default branch, so a fresh build or `cargo update` can pull
  newer SDK code without an explicit change. Before publishing, pin the SDK with `tag = "v..."`
  (once release tags exist) or `rev = "<full-commit-sha>"` (the only option today), commit
  `Cargo.lock`, and replace any local `path` dependency used during development. Tag the plugin
  release itself so users can install a pinned `/tree/<tag>` URL.
- The plugin `id` is the trust/namespace boundary (install directory, settings key, secret
  namespace). Never change `id` for an existing plugin.

## Author checklist

1. Request only the hosts and secrets you actually need in `capabilities`.
2. Never log or render secrets; keep error messages free of tokens.
3. Validate HTTP status codes and JSON shapes; handle `timeout`/`network`/`too_large` errors
   gracefully by returning a readable error section.
4. Keep `fetch` fast (30 s wall time includes host calls); avoid unbounded loops and huge
   allocations (64 MiB memory, 64 KiB output).
5. Use `https://` URLs on port 443 without userinfo, port or redirects assumptions.
6. Publish build outputs (`devosd-plugin.json` + `plugin.wasm`) from a reproducible build: pin
   the SDK dependency with `rev`/`tag` (the default scaffolded git dependency is unpinned; no SDK
   release tag exists yet), commit `Cargo.lock`, and tag plugin releases so users can pin
   `/tree/<tag>` URLs.
