# Examples

Example DevOsd plugins for plugin model v2 (host ABI 2.0.0).

| Example | Runtime | Description |
| --- | --- | --- |
| [`hello`](hello/) | `wasm` | HTTP request via `http_request` (`api.github.com`) with `secret`, `string` and `select` settings, returning multi-section v2 `sections` output (including a section started collapsed via `Section::with_collapsed`) plus a dynamic `settingsSchema` and `nextRefreshSeconds`. Build with `cargo devosd build --path examples/hello`. |
| [`web-panel`](web-panel/) | `web` | Complete static web plugin (`devosd-plugin.json` + `web/`): no build step; `window.devosd` bridge storage/info/secret/log/`openExternal`, separate `web/settings.html` settings page (`settingsEntry`), plugin-owned CSP example. Validate manifest with `cargo devosd validate examples/web-panel/devosd-plugin.json`. |

The Notion plugin referenced by the core specification is a separate repository
(`milanpasic92/dev-osd-plugin-notion`); the complete real-world web plugin with API-key setup and
embedded YouTube playback is `https://github.com/milanpasic92/dev-osd-plugin-youtube`.
