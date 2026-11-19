// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Panels in their own windows. dockview opens the window (`popout.html`, same origin), moves
// the panel's DOM into it and docks the panel back when the window closes. What a Solid
// panel needs on top of that:
//  - Solid listens for click, input, keydown, ... on the document it was loaded in; a pop-out
//    has its own document, so the listeners are added there too (`delegateEvents`).
//  - The theme, the interface size and the global shortcuts are copied into the window.
// If the window can't open (blocked, or this platform can't), the panel floats instead.

import type { DockviewApi } from "dockview-core";
import { DelegatedEvents, delegateEvents } from "solid-js/web";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import type { Transport } from "../transport";
import type { Dock } from "./dock";
import { SCORE_ID } from "./registry";

/** Key handlers every pop-out window gets (global shortcuts, panel keys). */
export const popoutKeyHandlers: Array<(event: KeyboardEvent) => void> = [];

/** Whether this app can open panels in separate windows. */
export function canPopout(transport: Transport): boolean {
  // The desktop app can't yet (step 5 of the UI shell).
  return transport.name !== "tauri";
}

/** Gives a pop-out window the theme, size and listeners of the main window. */
export function prepareWindow(popup: Window, panelTitle: string): void {
  delegateEvents([...DelegatedEvents], popup.document);
  syncWindow(popup);
  popup.document.title = m.popoutTitle({ panel: panelTitle });
  for (const handler of popoutKeyHandlers) popup.addEventListener("keydown", handler);
}

/** Copies the theme and the interface size from the main window. */
export function syncWindow(popup: Window): void {
  const from = document.documentElement;
  const to = popup.document.documentElement;
  if (from.dataset.theme) to.dataset.theme = from.dataset.theme;
  to.lang = from.lang;
  to.style.setProperty("--ui-zoom", from.style.getPropertyValue("--ui-zoom") || "1");
}

/** For theme and interface size changes: every open pop-out follows. */
export function syncWindows(dock: Dock): void {
  for (const popout of dock.api.getPopouts()) syncWindow(popout.window);
}

const watched = new WeakSet<DockviewApi>();

/** Prepares each window that opens (also one that opens from a saved layout). */
export function watchPopouts(dock: Dock): void {
  const api = dock.api;
  if (watched.has(api)) return;
  watched.add(api);
  api.onDidAddPopoutGroup(({ window: popup, group }) => {
    prepareWindow(popup, group.activePanel?.title ?? m.title());
  });
}

export async function popoutPanel(dock: Dock, app: AppStore, id: string): Promise<void> {
  const panel = dock.api.getPanel(id);
  if (!panel || id === SCORE_ID) return;
  if (!canPopout(app.transport)) {
    dock.moveTo(id, "float");
    return;
  }
  const group = panel.group;
  if (group.api.location.type === "popout") return;
  let opened = false;
  try {
    opened = await dock.api.addPopoutGroup(group);
  } catch {
    opened = false;
  }
  if (!opened && panel.group.api.location.type === "grid") {
    app.actions.showMessage(m.popoutFailed());
    dock.moveTo(id, "float");
  }
}
