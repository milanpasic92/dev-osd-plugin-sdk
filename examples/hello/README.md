# hello — DevOsd example plugin

Example ABI v1 plugin showing:

- an HTTP call through the host `http_request` function (`GET https://api.github.com/...`),
- a `secret` setting `api_token` (read with `ctx.secret_get`, never present in input JSON),
- `string` (`username`) and `select` (`view`: profile / repos) settings.

## Build

From the SDK repository root (after installing the CLI with `cargo install --path cli`):

```powershell
cargo devosd build --path examples/hello
```

Outputs:

- `examples/hello/dist/devosd-plugin.json`
- `examples/hello/dist/plugin.wasm`

Validate the generated manifest:

```powershell
cargo devosd validate examples/hello/dist/devosd-plugin.json
```

The manifest declares `capabilities.http = ["api.github.com"]` and
`capabilities.secrets = ["api_token"]`, generated from the `#[devosd::plugin]` attributes in
`src/lib.rs`.

## Live install

Installing this plugin from a GitHub URL into the DevOsd host requires the plugin installer
(WP4) and settings UI (WP9); that end-to-end manual check is pending those work packages. The
build/validation path is covered by `cargo test` in the CLI crate.
