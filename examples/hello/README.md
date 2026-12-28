# Example: hello — DevOsd WASM plugin (plugin model v2)

Example WASM v2 plugin (host ABI 2.0.0) showing:

- an HTTP call through the host `http_request` function (`GET https://api.github.com/...`),
- a `secret` setting `api_token` (read with `ctx.secret_get`, never present in input JSON),
- `string` (`username`) and `select` (`view`: profile / repos) settings,
- declarative v2 output: `PluginOutput` with `nextRefreshSeconds`, `View` summary, stable-id
  `Item`s with `label`/`text`/`value`, tones and a highlight marker.

## Build

From the SDK repository root (after installing the CLI with `cargo install --path cli`):

```powershell
cargo devosd build --path examples/hello
```

Outputs (git-ignored under `dist/`):

- `examples/hello/dist/devosd-plugin.json`
- `examples/hello/dist/plugin.wasm`

Validate the generated Manifest v2:

```powershell
cargo devosd validate examples/hello/dist/devosd-plugin.json
```

The manifest declares `runtime: "wasm"`, `entry: "plugin.wasm"`,
`capabilities.http = ["api.github.com"]`, `capabilities.secrets = ["api_token"]` and
`section: { title, maxRows }`, generated from the `#[devosd::plugin]` attributes in
`src/lib.rs` and validated against `schema/plugin.schema.json` (host ABI 2.0.0).

## Live install

Publish the root `devosd-plugin.json` + `plugin.wasm` (copy them out of `dist/`) to a GitHub
repository and install it from DevOsd → Settings → Plugins → Preview install (runtime `wasm`,
sandboxed WebAssembly with the `api.github.com` allowlist and declared secret). Updates are manual
re-installs; the host preserves settings and secrets for id `hello`.

See `examples/web-panel/` for a static web plugin (`runtime: "web"`, no build step).
