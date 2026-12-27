# Plugin templates

`templates/minimal` is the plugin project template used by `cargo devosd new` / `cargo devosd init`.
The CLI embeds these files into the `cargo-devosd` binary and substitutes the placeholders:

- `__PLUGIN_ID__` — lowercase kebab-case plugin id and crate name.
- `__PLUGIN_NAME__` — human-readable display name.
- `__AUTHOR__` — author handle (from the environment; edit before publishing).
- `__HOMEPAGE__` — repository URL placeholder; edit before publishing.
- `__SDK_DEPENDENCY__` — SDK dependency spec (`git = ...` by default, or a local `path = ...`
  when `--sdk-path` is passed).

The template is excluded from the SDK Cargo workspace; it is not meant to be built in place.
