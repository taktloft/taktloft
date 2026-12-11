---
updated: 2026-12-11
area: tooling, platforms
---

# Dockable panels and pop-out windows (web UI in Tauri)

**Summary:** `dockview-core` (MIT, zero dependencies, vanilla TypeScript, 8.9.1 of 2026-11-17)
is the maintained library for VS Code-style docking: tabs, splits, drag-to-dock, JSON
layouts, floating groups and pop-out groups. Its pop-outs use `window.open` on a same-origin
page and keep the panels in the main window's JS context. Inside Tauri 2 that needs an
`on_new_window` handler. Real Tauri windows (`WebviewWindow`) don't share a JS heap and talk
through Rust events. Pop-outs work in the Linux app (WebKitGTK, checked 2026-11-20) and the
Windows app (WebView2, 2026-11-26). On Windows, Tauri's file-drop handler must be off for any
HTML5 drag to land (see "Windows" below).

**Used by:** `docs/PLAN.md` §1 (modular panels, 2026-11-19)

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

- **Our Tauri side (step 5 of the UI shell, 2026-11-19, tauri 2.12.5; run on Linux and Windows
  since):** the main window is built in `setup` from the config (`"create": false`, label `main`) so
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
  the pop-out and the app exits within 0.5 s.
  **Windows (WebView2, Edge 158, Windows 11), verified 2026-11-26** (own test: the release app
  with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port`, layout read over CDP,
  real OS mouse drags with `SetCursorPos`/`mouse_event`): pop-outs open, keep `window.opener`
  (same JS heap: the main window's script reads the pop-out's dockview groups).

- **Windows: Tauri's drop handler blocks every HTML5 drag (#105).** wry 0.57.2
  (`src/webview2/drag_drop.rs`, read 2026-11-26) revokes WebView2's own drop target on the
  webview's child windows and registers one that answers `DROPEFFECT_NONE` to anything without
  file paths and never forwards to the page; it also sets `AllowExternalDrop(false)`. So with
  the default `dragDropEnabled: true` no dockview drop lands: no docking, splits or tear-off
  (reported by the owner on Windows, 2026-11-26). Tauri's config schema says the same:
  "Disabling it is required to use HTML5 drag and drop on the frontend on Windows".
  **verified** (source, and the drags work once it's off). Fix in `apps/desktop`:
  `disable_drag_drop_handler()` on Windows only (main window and pop-outs); Linux keeps the
  handler, its drags were not affected.
  - Without the handler the page loses file paths of dropped files. WebView2's
    `chrome.webview.postMessageWithAdditionalObjects(msg, files)` hands disk-backed `File`s to
    the host, where `ICoreWebView2WebMessageReceivedEventArgs2::AdditionalObjects` gives
    `ICoreWebView2File::Path`. A `File` not on disk is refused ("additional File object is not
    a file on the disk"); Playwright's `setInputFiles` over CDP sends bytes, raw CDP
    `DOM.setFileInputFiles` gives a disk file. Tauri's IPC also uses `WebMessageReceived`
    (`window.ipc.postMessage`); a second handler there works, and Tauri answers our plain
    string only with a `console.error`. **verified** 2026-11-26 (webview2-com 0.39.1 bindings;
    a file posted this way opened in the app).
  - WebView2 sets `dropEffect` at `dragend` to `move` when another app under the pointer took
    the drop: dockview adds empty `text/plain` to every drag, and VS Code accepted it. A tear-off
    can't rely on `dropEffect === "none"`; we decide by "not dropped by dockview and released
    outside the window", and add our own type first (`onWillDragPanel` fires before dockview's
    `setData`) so dockview adds no text. **verified** 2026-11-26.
  - `dragend` fires on the dragged tab; when the drop moved the panel, dockview rebuilt the tab
    and the event no longer reaches the document. A watcher on the document then stays and fires
    at the next drag's end (three windows from one tear-off). Listen on the tab too and keep one
    watcher. **verified** 2026-11-26 in WebView2; Chromium likely the same (unchecked).
  - HTML5 drags between the main window and a pop-out work in WebView2 once the handler is off:
    a tab dropped into a pop-out joins as a tab, near its edge it splits. **verified**
    2026-11-26.

- **Drag and drop and resizing in 8.9.1 (#98, #105), read in the installed package's source and
  checked in Chromium with real mouse drags (`ui/scripts/docking.mjs`), verified 2026-11-26:**
  - `onWillShowOverlay` and `onWillDrop` carry `kind` (`tab`, `header_space`, `content`,
    `edge` = the whole dock's outer edge), `position` (`center`/`left`/...), the target `group`
    and `getData()` (`viewId`, `groupId`, `panelId`; `panelId` null when a whole group is
    dragged by its empty tab strip). `preventDefault()` on the first hides the overlay, on the
    second cancels the drop; dockview moves the panel synchronously right after `onWillDrop`.
  - Some overlays are drawn as an "anchored" element (`.dv-drop-target-anchor`), not inside the
    target as `.dv-drop-target-selection`; tests must look for both.
  - When a column or row goes away, the splitview shares its room **equally** among the views
    left (the left area grew from 220 to 616 px); `group.api.setSize({width|height})` after the
    move restores the areas (two passes, the score absorbs the rest).
  - The sashes have `z-index: 99` with no stacking context around the dock: menus of the title
    bar (z-index 10) opened under them. `isolation: isolate` on the dock's container fixes it.
  - There is no handle where two sashes meet; dispatching a `pointerdown` on each sash at the
    junction makes each splitview follow the pointer (they listen on the document), so one drag
    resizes both. Sashes: `.dv-split-view-container.dv-horizontal > .dv-sash-container >
    .dv-sash` move left/right.
  - **But nested splits fight (verified 2026-11-26, #98 reopened):** `Splitview.layout()`
    re-applies the proportions saved at the last `saveProportions()` (end of the splitview's
    own sash drag), so every time the outer splitview lays out the inner one, the inner split
    goes back to its drag-start sizes. The sashes' `pointermove`/`pointerup` listeners run in
    the order the drags started: with the inner one first, the inner drag is undone on every
    move; on release the outer drag ends first and fires layout events while the inner one still
    holds the old proportions, so any layout then (`api.layout(w, h, true)` reproduces it)
    makes the inner split jump back. Fix in `ui/src/shell/corners.ts`: start the outer sash
    first and call `saveProportions()` on each splitview at the junction after every move and
    in the capture phase of `pointerup`. The splitviews are internals:
    `api.component.gridview.root` (and `api.component._popoutWindowService.entries[].gridview`
    for pop-outs) are trees of nodes with `splitview` (`.sashes[].container` is the sash
    element) and `children`.
  - `addPopoutGroup` takes a panel (only it goes) or a group, and `{ position: {left, top,
    width, height} }` for the window's screen box.
  - Panel drag data is a JS singleton (`LocalSelectionTransfer`); a dockview pop-out shares the
    main window's JS heap, so a drop in the pop-out reads the drag that started in the main
    window. Checked by starting a real drag in the main window and dispatching the drop half
    in the pop-out's document (Playwright can't move one mouse across two windows).
  - Tear-off: dockview has no "dropped outside the window" event; a `dragend` with no drop and
    coordinates outside the window (or after a `dragleave` with `relatedTarget === null`, where
    `dragend` reports 0,0) is our signal.
  - **unverified:** whether `window.open` from `dragend` is still allowed by pop-up blockers
    after a long drag in a browser (Chromium's user activation lasts a few seconds), and whether
    WebKitGTK delivers HTML5 drag events between two windows of the app (WebView2 does, see
    above); if the window is refused, the panel floats in the main window.
  - Playwright with Chromium: the first mouse moves of an HTML5 drag only start it; a short
    extra move over the target is needed before the overlay appears.

- **How the areas nest (#522), read in the installed 8.9.1 source and checked in Chromium
  (`ui/scripts/areas.mjs`), verified 2026-12-11:**
  - The dock is a tree of splits; `addPanel({ position: { referenceGroup: score, direction } })`
    splits the score's own cell, so **the area opened last is the innermost** (smallest): the
    nesting follows the history of opening and closing, which is what looked arbitrary.
    Adding the areas outermost first gives any nesting wanted (`defaultLayout`).
  - `api.addGroup({ direction })` **without a reference** goes to the outer edge of the whole
    dock (`orthogonalize`: wraps the root in a split of the other orientation if needed, then adds
    at the first or last place). `group.api.moveTo({ group: target, position: "center" })`
    moves all panels (active tab kept, panel components not re-created) into it and removes the
    old group; `moveTo({ group: other, position: "bottom" | "right" })` moves the group itself
    (same object) beside another. Together: an area can be moved outside all others without
    `fromJSON` (which re-creates every panel). `ui/src/shell/arrange.ts` re-docks the wrong
    areas innermost first, so the outermost ends up outside.
  - Which area is outside which can be read from the boxes on screen, without touching the
    tree: of a side area and a top or bottom one, the outer one's box covers the other's extent
    (`areas.ts`, `misplaced`). The order (outermost first, default bottom, left, right, top) is
    saved with the layout as `areas` beside dockview's JSON; `fromJSON` ignores the extra key.

## Dead ends

- `dockview.dev/docs/licensing`: 404 (2026-11-19)

## Open questions

- Do HTML5 drags between the main window and a pop-out reach the other window in WebKitGTK
  (tear-off and drop into a window in the Linux app)? WebView2: yes (2026-11-26).

## Changelog

- 2026-12-11: how the areas nest and how to move an area to the outer edge (#522)
- 2026-11-26: Windows (#105): Tauri's drop handler blocks HTML5 drags, file paths through
  WebView2 messages, `dropEffect` and detached-tab pitfalls; pop-outs and cross-window drags
  verified in WebView2 (open questions on WebView2 answered)
- 2026-11-26: corner resizing: nested splitviews restore their saved proportions; the fix and
  where dockview keeps its splitviews (#98 reopened)
- 2026-11-26: drag-and-drop rules, corner resizing, tear-off and cross-window drops (#98, #105)

- 2026-11-20: pop-outs verified in the Linux app; dockview's hidden reference group and how
  we restore pop-outs into it (replaces "reload as floating groups")
- 2026-11-19: step 5: the Tauri pop-out design (verified in the apps since)
- 2026-11-19: step 1 of the UI shell: CSS lives in `dockview`, enterprise option list, the
  behaviour we rely on, Solid delegation in pop-outs, measured bundle size
- 2026-11-19: created for M2's modular panels (research by a subagent)
