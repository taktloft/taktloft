// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Taktloft is an app, not a web page (#101): the webview's own context menu (Back, Reload,
// Save as, Print, Inspect, …) and its browser keys (reload, print, find, history, back and
// forward, page zoom) do nothing useful in it and can lose the user's view. The desktop app
// switches the browser keys off where the webview allows it (WebView2:
// `AreBrowserAcceleratorKeysEnabled`, apps/desktop); this guard does the rest, and makes the
// browser (tools/devserver) behave the same.
//
// It only calls `preventDefault`, never `stopPropagation`: Taktloft's own handlers still see
// every key (Ctrl+D duplicates, Ctrl+W closes the song, F7 switches the layout, …), so no
// shortcut of keymap.json is ever lost. The devtools keys (F12, Ctrl+Shift+I/J/C) are left
// alone: release builds have no devtools (Tauri enables them in debug builds only).

/** Text fields keep the context menu (Cut, Copy, Paste, spelling). */
function editable(target: EventTarget | null): boolean {
  const element = target as Element | null;
  if (!element?.closest) return false;
  return element.closest("input, textarea, select, [contenteditable]:not([contenteditable='false'])") !== null;
}

/** Browser keys without Ctrl: reload, find next, caret browsing, the browser keys of some
 *  keyboards. */
const PLAIN = new Set(["F3", "F5", "F7", "BrowserBack", "BrowserForward", "BrowserRefresh", "BrowserSearch", "BrowserHome", "BrowserFavorites", "BrowserStop"]);

/** With Ctrl (Shift or not), by the produced character (lower case) or the physical key:
 *  reload, print, find, view source, history, downloads, bookmarks, new window or tab, save
 *  page, open file, page zoom, clear browsing data. */
const WITH_CTRL = new Set(["r", "p", "f", "g", "u", "h", "j", "b", "d", "n", "t", "s", "o", "+", "=", "-", "0", "F5", "Delete"]);
const WITH_CTRL_CODE = new Set(["KeyR", "KeyP", "KeyF", "KeyG", "KeyU", "KeyH", "KeyJ", "KeyB", "KeyD", "KeyN", "KeyT", "KeyS", "KeyO"]);

/** Whether a key event would make the webview do something a browser does. */
export function isBrowserKey(event: KeyboardEvent): boolean {
  // AltGr types characters: never a browser key.
  if (event.getModifierState("AltGraph")) return false;
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  const ctrl = event.ctrlKey || event.metaKey;
  if (event.altKey && !ctrl) return key === "ArrowLeft" || key === "ArrowRight" || key === "Home";
  if (event.altKey) return false;
  if (!ctrl) return PLAIN.has(key);
  // Ctrl+Shift+Delete clears browsing data; plain Ctrl+Delete deletes a bar or a word.
  if (key === "Delete") return event.shiftKey;
  // Ctrl+Shift+J opens the devtools' console (see above).
  if (key === "j" && event.shiftKey) return false;
  return WITH_CTRL.has(key) || WITH_CTRL_CODE.has(event.code);
}

function onKey(event: KeyboardEvent): void {
  if (isBrowserKey(event)) event.preventDefault();
}

function onContextMenu(event: MouseEvent): void {
  if (!editable(event.target)) event.preventDefault();
}

/** The mouse's back and forward buttons (3 and 4) navigate in a browser. */
function onMouseButton(event: MouseEvent): void {
  if (event.button === 3 || event.button === 4) event.preventDefault();
}

/** Ctrl+wheel (and a touchpad pinch, which arrives as one) zooms the page; the score and the
 *  automation lanes zoom themselves and still get the event. */
function onWheel(event: WheelEvent): void {
  if (event.ctrlKey) event.preventDefault();
}

/** Installs the guard on a window (the main window and every pop-out). Capture listeners on
 *  the window: they run first, whatever stops the event later. */
export function installBrowserGuard(win: Window): void {
  win.addEventListener("keydown", onKey, true);
  win.addEventListener("contextmenu", onContextMenu, true);
  win.addEventListener("mousedown", onMouseButton, true);
  win.addEventListener("mouseup", onMouseButton, true);
  win.addEventListener("auxclick", onMouseButton, true);
  win.addEventListener("wheel", onWheel, { capture: true, passive: false });
}

installBrowserGuard(window);
