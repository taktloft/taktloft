---
updated: 2026-11-19
area: tooling, platforms
---

# Dockable panels and pop-out windows (web UI in Tauri)

**Summary:** `dockview-core` (MIT, zero dependencies, vanilla TypeScript, 8.9.1 of 2026-11-17)
is the maintained library for VS Code-style docking: tabs, splits, drag-to-dock, JSON
layouts, floating groups and pop-out groups. Its pop-outs use `window.open` on a same-origin
page and keep the panels in the main window's JS context. Inside Tauri 2 that needs an
`on_new_window` handler. Real Tauri windows (`WebviewWindow`) don't share a JS heap and talk
through Rust events.

**Used by:** `docs/PLAN.md` §17 ("Starting M2": panel layout)

**Related:** [tauri-webview](tauri-webview.md) (Tauri version, IPC, WebView2/WebKitGTK),
[ui-tooling](ui-tooling.md) (Solid, Vite), [guitar-pro-8-interface](guitar-pro-8-interface.md)

## Findings

- **npm registry** data, **verified** with curl on 2026-11-19:

  | Package | Latest | Date | Licence | Note |
  |---|---|---|---|---|
  | dockview-core | 8.9.1 | 2026-11-17 | MIT | vanilla TS, zero deps; 5.7 MB unpacked |
  | golden-layout | 2.6.0 | 2022-09-26 | MIT | no release in four years |
  | @lumino/widgets | 2.10.0 | 2026-10-08 | BSD-3-Clause | 11 Lumino deps; no OS-window pop-out known |
  | flexlayout-react | 0.11.2 | 2026-11-16 | MIT | React |
  | split.js | 1.6.5 | 2022-01-07 | MIT | splits only |
  | dockview-solid | 4.2.7 | 2025-05-20 | MIT | unofficial, lags the core |
- **dockview** features: `toJSON`/`fromJSON`, floating groups, and
  `addPopoutGroup(group, { popoutUrl })`. The pop-out loads a same-origin page (default
  `/popout.html`; custom schemes such as `tauri://localhost` are allowed) and copies the
  page's stylesheets. It resolves `false` when the window is blocked. The repository says
  "everything is MIT except `dockview-enterprise`" (keyboard navigation is an Enterprise
  feature). Its docs warn that `window.close()` may not close a native Tauri/Electron
  window; use `onWillClosePopoutWindow`. **verified**:
  [overview](https://dockview.dev/docs/core/overview),
  [popout groups](https://dockview.dev/docs/core/groups/popoutGroups), 2026-11-19
- **Tauri 2 windows:** `new WebviewWindow(label, { url })` from JS needs the capability
  `core:webview:allow-create-webview-window`, which is not in `core:webview:default`. On
  Windows, building a window inside a synchronous command deadlocks: use async commands.
  **verified**:
  [JS API](https://v2.tauri.app/reference/javascript/api/namespacewebviewwindow/),
  [docs.rs WebviewWindowBuilder](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindowBuilder.html),
  2026-11-19
- **`window.open` in Tauri 2:** `WebviewWindowBuilder::on_new_window` is called for it and can
  return `NewWindowResponse::Create { window }` or deny. **verified** (docs.rs, 2026-11-19).
  Behaviour without a handler is undocumented. Since 2.11 the handler runs on the main
  thread on Windows. **reported**: release notes via search, 2026-11-19
- Separate windows share state only through Tauri events and commands.
  `BroadcastChannel` across Tauri windows in WebKitGTK and WebView2 has no source.
  **unverified**

## Dead ends

- `dockview.dev/docs/licensing`: 404 (2026-11-19)

## Open questions

- Does a dockview pop-out through `on_new_window` keep `window.opener` (same JS heap) in
  WebView2 and WebKitGTK? Test on both.

## Changelog

- 2026-11-19: created for M2's modular panels (research by a subagent)
