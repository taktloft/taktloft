// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Keyboard commands for the panels. By default function keys: they don't depend on the
// keyboard layout and nothing in input.ts uses them; the user can change them in the settings
// (shortcuts.ts). Each panel has a letter with Ctrl+Shift too (Ctrl+Shift+M for the mixer, #962).
// A panel's key shows the panel and focuses it; pressed again, it hides the panel, wherever the
// focus is (Ctrl+F6 moves the focus to a shown panel).
// Ctrl+F6 and Ctrl+Shift+F6 cycle the focus through the score and the panels that are shown.

import type { AppStore } from "../app/store";
import { matchesCommand } from "../shortcuts";
import type { Dock } from "./dock";
import { panelDefinitions, SCORE_ID } from "./registry";
import { popoutKeyHandlers } from "../popoutkeys";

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

export interface ShortcutOptions {
  /** Shows or hides a panel (default: `dock.toggle`); `from` is where the key was pressed. */
  toggle?: (id: string, from: Element | null) => void;
}

/** Installs the panel shortcuts on the main window and every pop-out; returns the handler. */
export function installShortcuts(dock: Dock, app: AppStore, options: ShortcutOptions = {}): (event: KeyboardEvent) => void {
  const toggle = options.toggle ?? ((id: string, from: Element | null) => dock.toggle(id, from));
  const handle = (event: KeyboardEvent): void => {
    // The start page has no panels; a panel marked `global` (the settings) still opens.
    const landing = document.body.dataset.landing === "true";
    if (!landing && matchesCommand(event, "panelNext")) {
      event.preventDefault();
      focusCycle(dock, app, 1);
      return;
    }
    if (!landing && matchesCommand(event, "panelPrevious")) {
      event.preventDefault();
      focusCycle(dock, app, -1);
      return;
    }
    const def = panelDefinitions().find((d) => d.shortcut && (!landing || d.global) && matchesCommand(event, d.shortcut));
    if (!def) return;
    event.preventDefault();
    // A held key must not flicker.
    if (!event.repeat) toggle(def.id, event.target as Element | null);
  };
  window.addEventListener("keydown", handle);
  popoutKeyHandlers.push(handle);
  return handle;
}
