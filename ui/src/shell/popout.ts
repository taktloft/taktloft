// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Panels in their own windows. dockview opens the window (`popout.html`, same origin), moves
// the panel's DOM into it and docks the panel back when the window closes. What a Solid
// panel needs on top of that:
//  - Solid listens for click, input, keydown, ... on the document it was loaded in; a pop-out
//    has its own document, so the listeners are added there too (`delegateEvents`).
//  - The theme, the interface size and the global shortcuts are copied into the window.
// If the window can't open (blocked, or this platform can't), the panel floats instead.

import type { DockviewApi, DockviewGroupPanel } from "dockview-core";
import { DelegatedEvents, delegateEvents } from "solid-js/web";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { installBrowserGuard } from "../browserkeys";
import { installKeyFix } from "../keyfix";
import { refuseFileDrops } from "../bridge/filedrops";
import type { Transport } from "../bridge/transport";
import type { Dock } from "./docktypes";
import { popoutCaptureHandlers, popoutKeyHandlers } from "../popoutkeys";
import { SCORE_ID } from "./registry";
import { asError } from "../messagestack";
import { messagesOf } from "../messagestackview";

/** Whether this app can open panels in separate windows. */
export function canPopout(_transport: Transport): boolean {
  // The browser opens a window with `window.open`; the desktop app answers that with a new
  // webview window (apps/desktop `popout_window`). Where the platform refuses, the panel
  // floats instead (`popoutPanel` below).
  return true;
}

/** Tells the desktop app to close the native window of a pop-out dockview lets go of: the
 *  page's own `window.close()` may be a no-op in a desktop webview. */
function closeNative(popup: Window): void {
  const tauri = (window as unknown as { __TAURI__?: { core?: { invoke: (cmd: string, args: object) => Promise<unknown> } } })
    .__TAURI__;
  if (!tauri?.core) return;
  void tauri.core.invoke("close_popout", { title: popup.document.title }).catch(() => undefined);
}

/** Gives a pop-out window the theme, size and listeners of the main window. */
export function prepareWindow(popup: Window, panelTitle: string): void {
  messagesOf(popup.document);
  installKeyFix(popup);
  installBrowserGuard(popup);
  refuseFileDrops(popup);
  delegateEvents([...DelegatedEvents], popup.document);
  syncWindow(popup);
  popup.document.title = m.popoutTitle({ panel: panelTitle });
  for (const handler of popoutKeyHandlers) popup.addEventListener("keydown", handler);
  for (const handler of popoutCaptureHandlers) {
    popup.addEventListener("keydown", handler, true);
    popup.addEventListener("keyup", handler, true);
  }
}

/** Copies the theme (its colour tokens), the layout and the interface size from the main
 *  window. */
export function syncWindow(popup: Window): void {
  const from = document.documentElement;
  const to = popup.document.documentElement;
  if (from.dataset.theme) to.dataset.theme = from.dataset.theme;
  to.lang = from.lang;
  // Every custom property the main window sets on its root: the colours of theme.ts and
  // --ui-zoom.
  for (let k = 0; k < from.style.length; k++) {
    const name = from.style.item(k);
    if (name.startsWith("--")) to.style.setProperty(name, from.style.getPropertyValue(name));
  }
  to.style.colorScheme = from.style.colorScheme;
  // The paper theme's light score view (theme.ts) is a style rule, not a root property.
  const paper = from.ownerDocument.getElementById("paper-theme")?.textContent ?? "";
  let style = popup.document.getElementById("paper-theme");
  if (!style) {
    style = popup.document.createElement("style");
    style.id = "paper-theme";
    popup.document.head.append(style);
  }
  style.textContent = paper;
  if (!to.style.getPropertyValue("--ui-zoom")) to.style.setProperty("--ui-zoom", "1");
}

/** For theme and interface size changes: every open pop-out follows. */
export function syncWindows(dock: Dock): void {
  for (const popout of dock.api.getPopouts()) syncWindow(popout.window);
}

const watched = new WeakSet<DockviewApi>();

/** The pop-out windows that are open. */
const openWindows = new Set<Window>();

/**
 * Resolves at the next frame of any window of the app that draws, or after `fallbackMs` if
 * none does. For work that must go on while the main window is minimised or covered (owner
 * check of M02, issue #248): such a window gets no animation frames, so a loop paced by its
 * `requestAnimationFrame` stops, even while a pop-out window (the mixer and its meters) is on
 * screen.
 */
export function nextFrameOfAnyWindow(fallbackMs = 100): Promise<void> {
  return new Promise((resolve) => {
    const frames: Array<[Window, number]> = [];
    let timer: ReturnType<typeof setTimeout> | undefined;
    const done = () => {
      clearTimeout(timer);
      for (const [win, id] of frames) if (!win.closed) win.cancelAnimationFrame(id);
      resolve();
    };
    for (const win of [window, ...openWindows]) {
      if (!win.closed) frames.push([win, win.requestAnimationFrame(done)]);
    }
    timer = setTimeout(done, fallbackMs);
  });
}

/** Prepares each window that opens (also one that opens from a saved layout). */
export function watchPopouts(dock: Dock): void {
  const api = dock.api;
  if (watched.has(api)) return;
  watched.add(api);
  api.onDidAddPopoutGroup(({ window: popup, group }) => {
    openWindows.add(popup);
    prepareWindow(popup, group.activePanel?.title ?? m.title());
  });
  api.onWillClosePopoutWindow(({ window: popup }) => {
    openWindows.delete(popup);
    closeNative(popup);
  });
}

/** The size of a new window for a panel torn off with the mouse: the size it had, within
 *  reason. */
function tornOffBox(group: DockviewGroupPanel, at: { x: number; y: number }) {
  const rect = group.element.getBoundingClientRect();
  const width = Math.round(Math.min(Math.max(rect.width, 320), 900));
  const height = Math.round(Math.min(Math.max(rect.height, 240), 700));
  // The pointer near the window's top left corner, on its tab strip.
  return { left: Math.round(at.x - 40), top: Math.round(at.y - 12), width, height };
}

/**
 * Opens a panel in a window of its own: only this panel, its tabbed neighbours stay. With
 * `at` (a point on the screen, from dragging the tab out of the window) the window opens
 * there; with `wholeGroup`, the panel's tabbed neighbours go along (a dragged tab strip).
 */
export async function popoutPanel(
  dock: Dock,
  app: AppStore,
  id: string,
  at?: { x: number; y: number },
  wholeGroup = false,
): Promise<void> {
  const panel = dock.api.getPanel(id);
  if (!panel || id === SCORE_ID) return;
  if (!canPopout(app.transport)) {
    dock.moveTo(id, "float");
    return;
  }
  const group = panel.group;
  const doc = group.element.ownerDocument;
  const alone = dock.api.groups.filter((g) => g.api.location.type === "popout" && g.element.ownerDocument === doc);
  // Already alone in a window of its own.
  if (group.api.location.type === "popout" && alone.length === 1 && (wholeGroup || group.panels.length === 1)) return;
  const item = wholeGroup ? group : panel;
  let opened = false;
  try {
    opened = await dock.api.addPopoutGroup(item, at ? { position: tornOffBox(group, at) } : undefined);
  } catch {
    opened = false;
  }
  if (!opened && panel.api.location.type !== "popout") {
    app.actions.showMessage(m.popoutFailed(), asError);
    dock.moveTo(id, "float");
  }
}
