---
updated: 2026-11-20
area: tooling, platforms
---

# Dockable panels and pop-out windows (web UI in Tauri)

**Summary:** `dockview-core` (MIT, zero dependencies, vanilla TypeScript, 8.9.1 of 2026-11-17)
is the maintained library for VS Code-style docking: tabs, splits, drag-to-dock, JSON
layouts, floating groups and pop-out groups. Its pop-outs use `window.open` on a same-origin
page and keep the panels in the main window's JS context. Inside Tauri 2 that needs an
`on_new_window` handler. Real Tauri windows (`WebviewWindow`) don't share a JS heap and talk
through Rust events. Pop-outs work in the Linux app (WebKitGTK, checked 2026-11-20); WebView2
is unchecked.

**Used by:** `docs/PLAN.md` §17 ("Starting M2": panel layout)

**Related:** [tauri-webview](tauri-webview.md) (Tauri version, IPC, WebView2/WebKitGTK),
[ui-tooling](ui-tooling.md) (Solid, Vite), [guitar-pro-8-interface](guitar-pro-8-interface.md)

## Findings

- **npm registry** data, **verified** with curl on 2026-11-19:

  | Package | Latest | Date | Licence | Note |
  |---|---|---|---|---|
  | dockview-core | 8.9.1 | 2026-11-17 | MIT | vanilla TS, zero deps; 5.7 MB unpacked; no CSS (in `dockview`) |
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

- **Built in 8.9.1 (what we use), verified 2026-11-19 in the installed package and in
  Chromium:** `dockview-core` ships **no CSS**; the stylesheet is in the sibling package
  `dockview` 8.9.1 (`dist/styles/dockview.css`, 161 KB, re-exports the core; MIT). A theme
  class must define the whole `--dv-*` set (the built-in themes do; there is no
  `--dv-background-color`: the tokens are `--dv-group-view-background-color`,
  `--dv-tabs-and-actions-container-*`, `--dv-*-tab-*`, `--dv-separator-border`, ...). Free:
  floating groups, pop-out groups, edge groups, live-region announcements (messages are
  localisable), tab context menus with custom items. Options of the paid enterprise modules
  (`keyboardNavigation`, `layoutHistory`, `pinnedTabs`, `overflow.maxRows/search/mru`,
  `autoHideEdgeGroups`, `dockToEdgeGroups`, `dndCompass`, `smartGuides`) are not used; our
  keyboard access is the View menu and function keys.
- **Behaviour we rely on (own tests, Chromium, `ui/scripts/panels.mjs`):** a panel with
  `renderer: "always"` lives in an overlay outside its group's DOM, so a canvas in it is never
  re-parented when panels move; `group.locked = true` refuses drops onto the group's centre
  but still allows the four edges; `group.header.hidden = true` hides the tab strip; a layout
  `onDidAddPopoutGroup` hands over the `Window`. While a group is popped out, dockview keeps
  its old place in the grid as a **hidden, empty group** (`visible: false`), named in the
  serialized pop-out's `gridReferenceGroup`. Restored as is (or with the pop-out turned into a
  floating group, our first approach), that group comes back as an empty area; putting the
  pop-out's `views` into it and setting `visible: true` before `fromJSON` docks the panels where
  they were (`ui/src/shell/layout.ts`, since 2026-11-20).
- **Solid in a pop-out:** Solid's event delegation registers per document (`document.$$EVENTS`),
  so a pop-out needs `delegateEvents([...DelegatedEvents], popup.document)`, or no click or
  keydown reaches the panel. `instanceof HTMLInputElement` fails across windows (other realm);
  compare `tagName`. The theme attribute and `--ui-zoom` must be copied into the pop-out.
  **verified** 2026-11-19 (test clicks a track in a pop-out and the main window's state
  changes).
- **Bundle cost, own measurement 2026-11-19** (`vite build`, dockview 8.9.1 imported through
  `dockview-core` plus its CSS): JS 95.6 KB (32.1 KB gzip) -> 467.0 KB (122.0 KB gzip); CSS
  8.4 KB (2.3 KB gzip) -> 147.5 KB (13.3 KB gzip), including the new shell code. First page
  (demo song, Chromium with SwiftShader on a shared 4-core VM, median of 6): 353 ms before,
  386 ms after (+33 ms; noisy, spread about 30 ms).

- **Our Tauri side (step 5 of the UI shell, 2026-11-19; code written against tauri 2.12.5
  docs and source, the app builds and passes clippy, but could not be run here: no display):**
  the main window is built in `setup` from the config (`"create": false`, label `main`) so
  `on_new_window` can be attached; the handler allows only same-origin `.../popout.html`,
  builds `popout-N` with `window_features(features)` and `about:blank` (the opener's page
  loads the URL into it) and answers `Create`; any failure answers `Deny`, and dockview's
  `addPopoutGroup` then resolves `false` so the UI floats the panel. The main window's
  `CloseRequested` closes the `popout-*` windows. Because a page's `window.close()` may do
  nothing in a webview, the UI tells Rust (`close_popout`, matched by window title) when
  dockview lets go of a window (`onWillClosePopoutWindow`).
  **Linux (WebKitGTK 2.52.6), verified 2026-11-20** (own test under Xvfb, real mouse and keys,
  see [tauri-webview](tauri-webview.md)): the window opens at the panel's place and size, the
  opener's handle is scriptable (a fader dragged in the pop-out reaches the engine and the
  main window), Alt+F4 on the pop-out docks the panel back, Alt+F4 on the main window closes
  the pop-out and the app exits within 0.5 s. **Windows (WebView2): unverified.**

## Dead ends

- `dockview.dev/docs/licensing`: 404 (2026-11-19)

## Open questions

- Does a dockview pop-out through `on_new_window` keep `window.opener` (same JS heap) in
  WebView2? (WebKitGTK: yes, 2026-11-20.)

## Changelog

- 2026-11-20: pop-outs verified in the Linux app; dockview's hidden reference group and how
  we restore pop-outs into it (replaces "reload as floating groups")
- 2026-11-19: step 5: the Tauri pop-out design, unverified in the app
- 2026-11-19: step 1 of the UI shell: CSS lives in `dockview`, enterprise option list, the
  behaviour we rely on, Solid delegation in pop-outs, measured bundle size
- 2026-11-19: created for M2's modular panels (research by a subagent)
