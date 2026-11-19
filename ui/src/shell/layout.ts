// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Remembering the panel layout: written to localStorage whenever it changes, read when
// Taktloft starts. A saved layout that can't be used (another version, broken, or without the
// score) is dropped and the default layout is built instead. Pop-out windows are not opened
// again on start (a window opening by itself is a surprise, and a blocked one has nowhere to
// go): their panels come back as floating groups.

import type { DockviewApi, SerializedDockview } from "dockview-core";

export const LAYOUT_KEY = "layout";
/** Raised when the default layout changes in a way a saved one must not survive. */
export const LAYOUT_VERSION = 3;

interface SavedLayout {
  version: number;
  dock: SerializedDockview;
}

const FLOATING_FALLBACK = { left: 80, top: 80, width: 360, height: 420 };

/** Whether a layout is saved that an older version wrote (it is dropped, once). */
export function savedLayoutOutdated(): boolean {
  try {
    const text = localStorage.getItem(LAYOUT_KEY);
    return text !== null && (JSON.parse(text) as SavedLayout).version !== LAYOUT_VERSION;
  } catch {
    return false;
  }
}

export function clearSavedLayout(): void {
  try {
    localStorage.removeItem(LAYOUT_KEY);
  } catch {
    // Only a preference.
  }
}

/** Writes the layout 300 ms after the last change. `before` runs just before each write. */
export function saveLayoutOnChange(api: DockviewApi, before: () => void): void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const write = () => {
    before();
    try {
      const saved: SavedLayout = { version: LAYOUT_VERSION, dock: api.toJSON() };
      localStorage.setItem(LAYOUT_KEY, JSON.stringify(saved));
    } catch {
      // Only a preference.
    }
  };
  api.onDidLayoutChange(() => {
    clearTimeout(timer);
    timer = setTimeout(write, 300);
  });
}

/** Pop-out groups become floating groups: where they were, or a default place. */
function popoutsToFloating(data: SerializedDockview): SerializedDockview {
  const { popoutGroups, ...rest } = data;
  if (!popoutGroups || popoutGroups.length === 0) return rest;
  const floatingGroups = [...(rest.floatingGroups ?? [])];
  popoutGroups.forEach((popout, n) => {
    const box = popout.position;
    floatingGroups.push({
      ...(popout.data ? { data: popout.data } : {}),
      ...(popout.grid ? { grid: popout.grid } : {}),
      // The window's place on the screen means nothing inside the window: keep its size only.
      position: {
        left: FLOATING_FALLBACK.left + n * 24,
        top: FLOATING_FALLBACK.top + n * 24,
        width: box?.width ? Math.min(box.width, 600) : FLOATING_FALLBACK.width,
        height: box?.height ? Math.min(box.height, 600) : FLOATING_FALLBACK.height,
      },
    });
  });
  return { ...rest, floatingGroups };
}

/**
 * Loads the saved layout. Returns false when there is none or it can't be used; the caller
 * builds the default layout then. Panels whose id is no longer known are removed (`known` says
 * which are; unknown ones were created as placeholders and are listed in `placeholders`).
 */
export function restoreLayout(
  api: DockviewApi,
  known: (id: string) => boolean,
  placeholders: Set<string>,
): boolean {
  let saved: SavedLayout;
  try {
    const text = localStorage.getItem(LAYOUT_KEY);
    if (!text) return false;
    saved = JSON.parse(text) as SavedLayout;
  } catch {
    return false;
  }
  if (!saved || saved.version !== LAYOUT_VERSION || !saved.dock?.panels?.["score"]) return false;
  try {
    api.fromJSON(popoutsToFloating(saved.dock));
  } catch {
    clearSavedLayout();
    return false;
  }
  for (const panel of [...api.panels]) {
    if (placeholders.has(panel.id) || !known(panel.id)) api.removePanel(panel);
  }
  placeholders.clear();
  return api.getPanel("score") !== undefined;
}
