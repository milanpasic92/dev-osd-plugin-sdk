# Plugin templates

Two templates for the two DevOsd plugin runtimes (plugin model v2, host ABI 2.0.0):

- `templates/minimal/` — **WASM** plugin project template (`runtime: "wasm"`) used by
  `cargo devosd new` / `cargo devosd init`. The CLI embeds these files into the `cargo-devosd`
  binary and substitutes the placeholders:
  - `__PLUGIN_ID__` — lowercase kebab-case plugin id and crate name.
  - `__PLUGIN_NAME__` — human-readable display name.
  - `__AUTHOR__` — author handle (from the environment; edit before publishing).
  - `__HOMEPAGE__` — repository URL placeholder; edit before publishing.
  - `__SDK_DEPENDENCY__` — SDK dependency spec (`git = ...` by default, or a local `path = ...`
    when `--sdk-path` is passed).

  The template is excluded from the SDK Cargo workspace; it is not meant to be built in place
  (`cargo devosd new` scaffolds a standalone copy).

- `templates/web/` — **static web** plugin template (`runtime: "web"`): `devosd-plugin.json` +
  `web/index.html`, optional `web/settings.html` with `settingsEntry`, `app.js`/`settings.js`
  using `window.devosd`, `style.css` and `README.md`. No build step, Rust crate or dependencies;
  copy it into your repository and edit the metadata/pages. Also see the fuller working example
  in `examples/web-panel/`.

## SDK dependency pinning (reproducibility)

By default `cargo devosd new` writes an **unpinned** git dependency:

```toml
devosd = { package = "dev-osd-plugin-sdk", git = "https://github.com/milanpasic92/dev-osd-plugin-sdk" }
```

Without a `tag` or `rev`, Cargo resolves the git dependency to the latest commit on the default
branch, so a fresh build or `cargo update` can silently pick up a newer SDK. Before publishing a
plugin, pin the SDK to a release tag (or a full commit SHA) and commit `Cargo.lock`:

```toml
# release tag (once SDK tags exist)
devosd = { package = "dev-osd-plugin-sdk", git = "https://github.com/milanpasic92/dev-osd-plugin-sdk", tag = "v0.1.0" }
# or an exact commit (works today; no release tag exists yet)
devosd = { package = "dev-osd-plugin-sdk", git = "https://github.com/milanpasic92/dev-osd-plugin-sdk", rev = "<full-commit-sha>" }
```

During local SDK development pass `cargo devosd new <name> --sdk-path <sdk-checkout>` instead; make
sure the published `Cargo.toml` does not keep a machine-local `path` dependency. Static web
plugins have no SDK dependency to pin; still tag their repository (for example `/tree/v1.0.0`
install URLs).
