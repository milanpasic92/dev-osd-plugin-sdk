# Example: web-panel — DevOsd static web plugin (plugin model v2)

A complete static `runtime: "web"` plugin package (host ABI 2.0.0, **no build step**):

- `devosd-plugin.json` — Manifest v2: `runtime: "web"`, `entry: "web/index.html"`,
  `section: { title: "Web Panel", height: 420 }`, declared secret `demo_token`, one non-secret
  `greeting` setting, and `settingsEntry: "web/settings.html"`.
- `web/index.html` + `web/app.js` + `web/style.css` — main panel served at
  `https://plugin.devosd.example/index.html`; uses only `window.devosd` bridge operations:
  `info`, `storage.get/set/remove`, `secret.get`, `log`, and optional `openExternal`. It has a
  plugin-owned local-only CSP example (no network needed) and never navigates the top-level page
  to external URLs.
- `web/settings.html` + `web/settings.js` — separate settings page opened from DevOsd →
  Settings → Plugins → **Open settings** (never inside the main panel, never an in-page modal).
  Shows/manages the declared secret `demo_token` without ever echoing the stored value, shows the
  `plugin.info().settings` snapshot, and closes only its own window.
- `web/style.css` — shared dark OSD palette styling.

## Validate and install

From a checkout of the SDK repo, validate the manifest with the bundled schema / CLI:

```powershell
cargo devosd validate examples/web-panel/devosd-plugin.json
# or from the core repo:
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\validate-manifests.ps1
```

Publish `devosd-plugin.json` + the whole `web/` directory at the root of a GitHub repository, then
in DevOsd open **Settings → Plugins**, paste the URL, **Preview install**, review the web trust
warning (trusted local HTML/JS/WebView2 code with direct internet access to arbitrary HTTPS hosts,
no network allowlist; declared secrets and own storage), and confirm.

## Notes

- Web plugins need the Microsoft Edge WebView2 Runtime (preinstalled on Windows 10/11). Direct
  network requests (fetch/XHR/WebSocket/media/scripts/styles/iframes to HTTPS hosts) are allowed
  by policy; if your plugin needs network, extend your own CSP (`connect-src`/`frame-src`/
  `img-src`/`media-src`/`script-src`) to include the hosts you use. The host must not be assumed
  to inject a permissive CSP or a network proxy.
- `localStorage` is per-plugin WebView2 profile; canonical persistent plugin state should use the
  bridge `window.devosd.storage.*` (`%APPDATA%\DevOsd\plugin-data\<id>\storage.json`).
- Secret writes (`secret.set`/`delete`) are allowed only for names declared in
  `capabilities.secrets`.
- This file/package has no runtime dependencies and is checked by the SDK repo's static checks
  (JSON parse, JS syntax); live WebView2/bridge behavior is verified inside DevOsd.
