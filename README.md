# dev-osd-plugin-sdk

Rust SDK, `cargo devosd` CLI, template and examples for building
[DevOsd](https://github.com/milanpasic92/dev-osd) plugins (WASM, ABI v1).

The authoritative contract is the DevOsd plugin specification in the core repository:

- Specification (ABI v1, manifest, host functions, install flow): <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md>
- Manifest JSON Schema: <https://github.com/milanpasic92/dev-osd/blob/main/spec/plugin.schema.json>
  (verbatim copy in [`schema/plugin.schema.json`](schema/plugin.schema.json); the canonical copy
  lives in the core repo)

## Quickstart

```powershell
# Rust 1.100.0 + WASM target (pinned by rust-toolchain.toml)
rustup toolchain install 1.100.0 --target wasm32-unknown-unknown

# Install the CLI (from this repo, or from GitHub)
cargo install --path cli
# cargo install --git https://github.com/milanpasic92/dev-osd-plugin-sdk --path cli

# Scaffold a plugin and build it
cargo devosd new my-plugin
cd my-plugin
cargo devosd build
# -> dist/plugin.wasm + dist/devosd-plugin.json (validated against schema/plugin.schema.json)
```

`cargo devosd new my-plugin --sdk-path <path-to-this-repo>` scaffolds with a local path
dependency instead of the GitHub git dependency.

## Layout

| Path | Purpose |
| --- | --- |
| `Cargo.toml`, `src/` | SDK crate `dev-osd-plugin-sdk` (MIT): types, `Context`, host wrappers, `#[devosd::plugin]` macro re-export, manifest embedding and ABI v1 exports. |
| `macros/` | Proc-macro crate `dev-osd-plugin-sdk-macros` implementing `#[devosd::plugin]` (metadata, settings schema, manifest generation, ABI glue). |
| `cli/` | `cargo devosd` CLI (`cargo-devosd`): `build`, `validate`, `new`, `init`. |
| `schema/plugin.schema.json` | Verbatim copy of the canonical manifest schema from the core repo; embedded by the CLI. |
| `templates/minimal/` | Plugin project template used by `cargo devosd new` / `init`. |
| `examples/hello/` | HTTP example plugin with `secret`, `string` and `select` settings. |
| `docs/` | Author documentation: getting started, ABI reference, manifest reference, host functions, security model, troubleshooting. |
| `rust-toolchain.toml` | Pins Rust 1.100.0 and the `wasm32-unknown-unknown` target. |

## Documentation

- [Getting started](docs/getting-started.md)
- [ABI reference](docs/abi.md)
- [Manifest reference](docs/manifest.md)
- [Host functions and capabilities](docs/host-functions.md)
- [Security model](docs/security.md)
- [Troubleshooting](docs/troubleshooting.md)

## Plugin contract (summary)

- Target `wasm32-unknown-unknown`, `crate-type = ["cdylib"]`, **no WASI**.
- Exports: `memory`, `devosd_alloc`, `devosd_free`, `devosd_fetch`.
- Imports (module `devosd` only): `http_request`, `secret_get`, `log`.
- Manifest `devosd-plugin.json` is generated from `#[devosd::plugin(...)]` Rust attributes and
  embedded in the WASM module; `cargo devosd build` extracts and validates it.
- Output JSON `{ "summary"?, "rows"?, "error"? }`, hard cap 64 rows, 120 chars per line, 64 KiB
  output.
- Published plugin repositories must have `devosd-plugin.json` and `plugin.wasm` at the repo
  root (see the core specification for the GitHub install flow).

## Development

```powershell
$env:CARGO_TARGET_DIR = 'E:\cargo-target-devosd-sdk'
cargo test --workspace
cargo devosd build --path examples/hello   # after building/installing the CLI
```

## License

MIT — see [LICENSE](LICENSE). Copyright (c) 2026 milanpasic92.
