# DevOsd plugin author documentation

Guides for writing, building, publishing and installing DevOsd plugins with the Rust SDK.

1. [Getting started](getting-started.md) — toolchain, CLI, scaffolding, writing `fetch`, building
   and publishing to GitHub.
2. [ABI reference](abi.md) — WASM module contract, exports, calling convention, input/output
   JSON, limits and versioning.
3. [Manifest reference](manifest.md) — `devosd-plugin.json` fields, settings schema and how the
   manifest is generated from Rust.
4. [Host functions and capabilities](host-functions.md) — `http_request`, `secret_get`, `log`,
   request/response formats and capability declarations.
5. [Security model](security.md) — WASM sandbox, HTTP allowlist, secrets, trust warning and
   supply chain.
6. [Troubleshooting](troubleshooting.md) — common build, validation and runtime issues.

The **canonical contract** is maintained in the DevOsd core repository:
<https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md>. These documents summarize and
link to it; if anything differs, the core specification and
[`spec/plugin.schema.json`](https://github.com/milanpasic92/dev-osd/blob/main/spec/plugin.schema.json)
win.
