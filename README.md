# dev-osd-plugin-sdk

Rust SDK for building [DevOsd](https://github.com/milanpasic92/dev-osd) plugins (WASM, ABI v1).

Status: **skeleton**. The plugin runtime, SDK implementation and examples land in later work
packages. The authoritative contract is the DevOsd plugin specification:

- Specification: <https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md>
- Manifest schema: <https://github.com/milanpasic92/dev-osd/blob/main/spec/plugin.schema.json>

## Layout

| Path | Purpose |
| --- | --- |
| `Cargo.toml` | SDK crate (`dev-osd-plugin-sdk`, edition 2024, MIT). |
| `src/lib.rs` | Placeholder for the plugin fetch trait, output types and host-function bindings. |
| `templates/` | Plugin project templates (`cdylib`, `wasm32-unknown-unknown`, no WASI). |
| `examples/` | Example plugins (e.g. Notion). |

## Plugin contract (summary)

- Build target: `wasm32-unknown-unknown`, `crate-type = ["cdylib"]`, **no WASI**.
- Exports: `memory`, `devosd_alloc`, `devosd_free`, `devosd_fetch`.
- Host imports (module `devosd`): `http_request`, `secret_get`, `log`.
- Output: JSON `{ "summary"?, "rows"?, "error"? }`, hard cap 64 rows, 120 chars per line,
  64 KiB output.

## License

MIT — see [LICENSE](LICENSE). Copyright (c) 2026 milanpasic92.
