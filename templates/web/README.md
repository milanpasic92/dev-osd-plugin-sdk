# Web plugin template (`runtime: "web"`)

Minimal static DevOsd web plugin package (plugin model v2, host ABI 2.0.0). There is **no build
step**, no Rust crate and no npm dependencies: copy this directory to your plugin repository,
edit the metadata and pages, and commit the files at the repository root.

## Files

```text
devosd-plugin.json      Manifest v2 (runtime "web", entry "web/index.html",
                        optional settingsEntry "web/settings.html", capabilities.secrets, settings, section.height)
web/index.html          Main OSD panel served at https://plugin.devosd.example/index.html
web/app.js              window.devosd bridge usage (info, storage.*, secret.get, log)
web/settings.html       Optional separate settings page (opened by Plugins -> Open settings)
web/settings.js         secret.get/set/delete on the settings page
web/style.css           Shared OSD palette styles
```

## Before publishing

1. Change `id` (lowercase kebab-case; install directory, secret and storage namespace — never
   change it after release), `name`, `version`, `author`, `homepage` (must be `https://…`),
   `section.title`/`section.height` (160–1200) and `description` in `devosd-plugin.json`.
2. Keep every secret name used by `window.devosd.secret.*` in `capabilities.secrets`. Remove
   `settingsEntry` and `web/settings.html`/`settings.js` if you do not need a separate settings page.
3. Extend your own CSP `<meta http-equiv="Content-Security-Policy">` in the HTML if the plugin
   loads remote scripts/styles/images/media, makes fetch/XHR/WebSocket calls (`connect-src`), or
   embeds iframes (`frame-src`). Web plugins are trusted code with direct HTTPS internet access
   and no host network allowlist; do not use `connect-src 'none'` when you need network.
4. Use bridge `storage.*` for canonical persistent state (`%APPDATA%\DevOsd\plugin-data\<id>\storage.json`);
   `localStorage` is per-plugin WebView2 profile only. Never log or render secrets.
5. Validate the manifest with the SDK CLI or schema:

   ```powershell
   cargo devosd validate devosd-plugin.json
   ```

## Install in DevOsd

Publish `devosd-plugin.json` + `web/` at the root of a GitHub repository (for example
`https://github.com/<owner>/<id>`), then in DevOsd open **Settings → Plugins**, paste the URL,
**Preview install**, review the web trust warning (trusted local HTML/JS/WebView2 code with direct
internet access to arbitrary HTTPS hosts, no network allowlist; declared secrets/own storage),
and confirm. Requires the Microsoft Edge WebView2 Runtime (normally preinstalled on Windows
10/11). Updates are manual re-installs; settings and secrets for the same `id` are preserved.

See the SDK `docs/` (manifest, ABI, host functions/bridge, security) and the core canonical
contract `docs/plugin-model-v2.md` / author guide `docs/plugins.md` in
`https://github.com/milanpasic92/dev-osd`.
