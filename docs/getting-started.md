# Getting started

This guide takes you from a clean machine to a plugin repository that DevOsd can install from
GitHub. The runtime contract is the canonical
[plugin specification](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md).

## 1. Prerequisites

- Windows (DevOsd is a Windows OSD; plugins target `wasm32-unknown-unknown`).
- Rust **1.100.0** with the `wasm32-unknown-unknown` target. The SDK repository and the scaffolded
  project include a `rust-toolchain.toml` that pins both:

  ```powershell
  rustup toolchain install 1.100.0 --target wasm32-unknown-unknown
  ```

- No WASI target is needed or allowed: plugins are plain `wasm32-unknown-unknown` modules and all
  I/O goes through the host functions `http_request`, `secret_get` and `log`.

## 2. Install the `cargo devosd` CLI

From a checkout of this repository:

```powershell
cargo install --path cli
```

Or directly from GitHub:

```powershell
cargo install --git https://github.com/milanpasic92/dev-osd-plugin-sdk --path cli
```

This installs the binary `cargo-devosd`, which Cargo invokes as `cargo devosd ...`. Check it:

```powershell
cargo devosd --help
cargo devosd --version
```

## 3. Scaffold a plugin

```powershell
cargo devosd new my-plugin
cd my-plugin
```

`cargo devosd new <name>` creates a project from `templates/minimal` and normalizes `<name>` to a
lowercase kebab-case plugin id. It writes:

```text
my-plugin/
  Cargo.toml            # crate-type = ["cdylib"], SDK dependency `devosd`
  src/lib.rs            # #[devosd::plugin] metadata + fetch()
  README.md             # step-by-step publish/install notes
  rust-toolchain.toml   # Rust 1.100.0 + wasm32-unknown-unknown
  .gitignore
```

Use `cargo devosd init [DIR]` to scaffold into an existing empty directory instead.

By default the generated `Cargo.toml` depends on the SDK as an unpinned git dependency
(`git = "https://github.com/milanpasic92/dev-osd-plugin-sdk"`). When developing against a local
SDK checkout, pass:

```powershell
cargo devosd new my-plugin --sdk-path F:\projects\DevOsd-plugin-sdk
```

**Reproducibility — pin the SDK before publishing.** A git dependency without `tag` or `rev`
resolves to the latest commit on the default branch, so a fresh build or `cargo update` can pick
up a newer SDK without warning. There is no SDK release tag yet; pin an exact commit with `rev`
(or use `tag` once release tags exist) in the plugin's `Cargo.toml` and commit `Cargo.lock`:

```toml
# no release tag exists yet — pin an exact commit
devosd = { package = "dev-osd-plugin-sdk", git = "https://github.com/milanpasic92/dev-osd-plugin-sdk", rev = "<full-commit-sha>" }
# or, once tags are published:
# devosd = { package = "dev-osd-plugin-sdk", git = "https://github.com/milanpasic92/dev-osd-plugin-sdk", tag = "v0.1.0" }
```

The template contains a reminder comment above the dependency. Do not publish a machine-local
`path = ...` dependency from `--sdk-path` — convert it to a pinned `git` dependency first.

Before publishing, edit `author`, `homepage` and `license` in `src/lib.rs`. The scaffold sanitizes
the Git/system author name: `author` keeps spaces (e.g. `John Doe`), while the homepage GitHub
owner slug strips whitespace and characters outside `[A-Za-z0-9-]` (e.g.
`https://github.com/JohnDoe/my-plugin`).

## 4. Write the fetch function

Metadata, settings schema, section and capabilities all live in one Rust attribute on `fetch`:

```rust
use devosd::{Context, Result, Section, Severity};

#[devosd::plugin(
    id = "my-plugin",
    name = "My Plugin",
    description = "Shows something useful in the OSD.",
    author = "your-handle",
    license = "MIT",
    homepage = "https://github.com/your-handle/my-plugin",
    api_version = "^1.0.0",
    refresh_seconds = 60,
    section(title = "My Plugin", max_rows = 5),
    http = ["api.example.com"],
    settings = [
        secret(key = "api_token", label = "API token", required, placeholder = "token..."),
        string(key = "user", label = "User", default = "me"),
        select(
            key = "mode",
            label = "Mode",
            default = "short",
            options = [("short", "Short"), ("long", "Long")],
        ),
    ],
)]
fn fetch(ctx: &Context) -> Result<Section> {
    let user = ctx.string("user").unwrap_or("me");
    let mode = ctx.string("mode").unwrap_or("short");
    let Some(token) = ctx.secret_get("api_token") else {
        return Ok(Section::from_error("Missing API token"));
    };

    let request = devosd::HttpRequest::get(format!("https://api.example.com/users/{user}"))
        .header("Authorization", format!("Bearer {token}"));
    let response = ctx.http_request(&request)?;
    if !response.is_success() {
        return Ok(Section::from_error(format!("HTTP {}", response.status)));
    }
    let body = response.json()?;
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or(user);

    Ok(Section::new()
        .with_summary(format!("{name} ({mode})"), Severity::Ok)
        .with_row("One row of text", Severity::Neutral))
}
```

Key points:

- **Settings are declared in Rust** inside `settings = [ ... ]`; the manifest JSON is generated
  from them (single source of truth) and `cargo devosd build` embeds it in the WASM module.
  Supported types: `string`, `secret`, `bool`, `number`, `select`, `multiselect`, `list`.
- **Secret fields never have a `default`** and are never passed in the fetch input JSON. Read
  them with `ctx.secret_get("key")`; every secret setting key is automatically added to
  `capabilities.secrets` (you can also list extra names in `secrets = [...]`).
- **`http` allowlist**: `http = ["api.example.com"]` lists exact lowercase hostnames. Requests to
  any other host fail with a host error (`not_allowed`).
- **Output**: return `Ok(Section)` with optional `summary`, `rows` and `error`. Row text must be
  single-line; the host truncates at 120 Unicode scalar values, renders at most
  `min(maxRows, 64)` rows and enforces the 64 KiB output limit. Returning `Err(...)` produces
  the plugin error state with your message.
- Non-secret settings are read with `ctx.string(key)`, `ctx.bool(key)`, `ctx.number(key)`,
  `ctx.string_list(key)`.

## 5. Build

```powershell
cargo devosd build
```

`build` runs `cargo build --target wasm32-unknown-unknown --release`, extracts the manifest
embedded by `#[devosd::plugin]` from the compiled WASM module, validates it against
`schema/plugin.schema.json` plus ABI rules, and writes:

```text
dist/plugin.wasm
dist/devosd-plugin.json
```

You can validate any manifest manually:

```powershell
cargo devosd validate dist/devosd-plugin.json
```

The CLI exits non-zero with a clear message on invalid manifests: invalid/incompatible
`apiVersion` SemVer range, duplicate setting keys, `refreshSeconds` < 10 or non-integer, secret
fields with a `default`, unknown fields, invalid `id` and other schema violations.

## 6. Publish to GitHub

DevOsd installs plugins from a GitHub repository archive. **The plugin files must be at the
repository root**, not in `dist/`:

```text
<repo>/
  devosd-plugin.json
  plugin.wasm
  Cargo.toml
  src/lib.rs
  ...
```

Recommended flow for a release:

Before tagging, pin the SDK dependency in `Cargo.toml` with `rev` (or `tag` once available) and
commit `Cargo.lock`, so rebuilding a published plugin is reproducible.

```powershell
# bump version in Cargo.toml, pin SDK dependency, then rebuild
cargo devosd build

# copy build outputs to the repo root
Copy-Item dist\devosd-plugin.json .\devosd-plugin.json
Copy-Item dist\plugin.wasm .\plugin.wasm

git add devosd-plugin.json plugin.wasm Cargo.toml src
git commit -m "Release v1.0.0"
git tag v1.0.0
git push origin HEAD --tags
```

The plugin `id` in `src/lib.rs` must never change after release: it is the install directory name
`%APPDATA%\DevOsd\plugins\<id>\` and the secret namespace.

## 7. Install in DevOsd

Per the canonical [install flow](https://github.com/milanpasic92/dev-osd/blob/main/docs/plugins.md#installing-from-github-format):

1. In DevOsd, open the plugin installer and enter a GitHub URL:
   `https://github.com/<owner>/<repo>`, optionally with `.git`, a trailing `/`, or
   `/tree/<branch-or-tag>` (for example `https://github.com/you/my-plugin/tree/v1.0.0`).
2. DevOsd downloads the GitHub codeload zip, safely extracts it, checks that the root contains
   `devosd-plugin.json` and the entry `plugin.wasm`, validates the manifest against the schema
   and ABI compatibility (`1.0.0`), and checks the WASM magic `\0asm` (version 1).
3. Review the trust warning (source URL, plugin id/version, author, allowed HTTP hosts and secret
   names) before confirming.
4. Open the plugin's settings, fill in non-secret settings and secrets (stored in Windows
   Credential Manager under `DevOsd:plugin:<id>:<key>`), and enable the plugin.

Installed layout:

```text
%APPDATA%\DevOsd\plugins\<id>\
  devosd-plugin.json
  plugin.wasm
```

Updates are manual: rebuild, update the root files and tag, then re-install from the URL. There
are no automatic updates and no plugin catalog in ABI v1.

> Note: the DevOsd plugin installer UI and settings UI are implemented in separate core work
> packages. On this branch the build/validation path is fully working; the end-to-end
> "install from GitHub URL inside DevOsd" check is pending those packages.

## Next steps

- [Example `hello` plugin](https://github.com/milanpasic92/dev-osd-plugin-sdk/tree/main/examples/hello)
- [Manifest reference](manifest.md)
- [Host functions and capabilities](host-functions.md)
- [Security model](security.md)
