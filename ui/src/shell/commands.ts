// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Keyboard commands for the panels. Function keys only: they don't depend on the keyboard
// layout and nothing in input.ts uses them. A panel's key (F8 for the mixer, ...) shows the
// panel and focuses it; pressed again while it has the focus, it hides the panel and the
// focus goes back to the score. Ctrl+F6 and Ctrl+Shift+F6 cycle the focus through the score
// and the panels that are shown.

import type { AppStore } from "../app/store";
import type { Dock } from "./dock";
import { panelDefinitions, SCORE_ID } from "./registry";
import { popoutKeyHandlers } from "./popout";

/** Moves the focus to the next (1) or previous (-1) place: the score, then the shown panels. */
export function focusCycle(dock: Dock, app: AppStore, direction: 1 | -1): void {
  // In the order of the registry (left, right, bottom, top), not of when they were shown.
  const ids = [SCORE_ID, ...panelDefinitions().map((d) => d.id).filter((id) => dock.isVisible(id))];
  const at = ids.findIndex((id) => {
    const element = dock.elementOf(id);
    return element?.contains(element.ownerDocument.activeElement) ?? false;
  });
  const next = ids[(Math.max(at, 0) + direction + ids.length) % ids.length];
  if (next === SCORE_ID) app.actions.focusScore();
  else dock.focusPanel(next);
}

/** Installs the panel shortcuts on the main window and every pop-out; returns the handler. */
export function installShortcuts(dock: Dock, app: AppStore): (event: KeyboardEvent) => void {
  const handle = (event: KeyboardEvent): void => {
    // The start page has no panels.
    if (document.body.dataset.landing === "true") return;
    if (event.altKey || event.metaKey || event.getModifierState("AltGraph")) return;
    if (event.key === "F6" && event.ctrlKey) {
      event.preventDefault();
      focusCycle(dock, app, event.shiftKey ? -1 : 1);
      return;
    }
    if (event.ctrlKey || event.shiftKey) return;
    const def = panelDefinitions().find((d) => d.shortcut === event.key);
    if (!def) return;
    event.preventDefault();
    dock.toggle(def.id);
  };
  window.addEventListener("keydown", handle);
  popoutKeyHandlers.push(handle);
  return handle;
}
