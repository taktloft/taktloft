// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Remembering the panel layout: written to localStorage whenever it changes, read when
// Taktloft starts. A saved layout that can't be used (another version, broken, or without the
// score) is dropped and the default layout is built instead. Pop-out windows are not opened
// again on start (a window opening by itself is a surprise, and a blocked one has nowhere to
// go): their panels come back where they were docked before they went into a window, as when
// the window is closed; a floating group if that place is gone.

import type { DockviewApi, SerializedDockview, SerializedGridObject } from "dockview-core";

/** dockview's layout and, beside it, how the areas around the score nest (areas.ts, #522);
 *  a layout written before that has no `areas`: the default nesting. */
export type DockLayout = SerializedDockview & { areas?: readonly string[] };

export const LAYOUT_KEY = "layout";
/** Raised when the default layout changes in a way a saved one must not survive. */
export const LAYOUT_VERSION = 4;

interface SavedLayout {
  version: number;
  dock: DockLayout;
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

/**
 * Writes the layout 300 ms after the last change. `before` runs just before each write; `layout`
 * is what is written. Returns the function that asks for a write (for a change dockview doesn't
 * report, such as the nesting of the areas).
 */
export function saveLayoutOnChange(api: DockviewApi, before: () => void, layout: () => DockLayout): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const write = () => {
    before();
    try {
      const saved: SavedLayout = { version: LAYOUT_VERSION, dock: layout() };
      localStorage.setItem(LAYOUT_KEY, JSON.stringify(saved));
    } catch {
      // Only a preference.
    }
  };
  const later = () => {
    clearTimeout(timer);
    timer = setTimeout(write, 300);
  };
  api.onDidLayoutChange(later);
  return later;
}

type GridNode = SerializedGridObject<{ id: string; views: string[]; activeView?: string }>;

/** The leaf of the grid holding group `id`. */
function findLeaf(node: GridNode, id: string): GridNode | undefined {
  if (node.type === "leaf") return (node.data as { id: string }).id === id ? node : undefined;
  for (const child of node.data as GridNode[]) {
    const found = findLeaf(child, id);
    if (found) return found;
  }
  return undefined;
}

type SerializedPopout = NonNullable<SerializedDockview["popoutGroups"]>[number];
type GroupData = { id: string; views: string[]; activeView?: string };

/** The leaves of a grid, in order. */
function leaves(node: GridNode): GroupData[] {
  if (node.type === "leaf") return [node.data as GroupData];
  return (node.data as GridNode[]).flatMap(leaves);
}

/** All panels of a window as one group of tabs: a window can hold up to four groups (#105). */
function popoutPanels(popout: SerializedPopout): GroupData | undefined {
  if (popout.data) return { ...popout.data, views: [...popout.data.views] };
  const groups = popout.grid ? leaves(popout.grid.root as GridNode) : [];
  if (groups.length === 0) return undefined;
  return { id: groups[0].id, views: groups.flatMap((g) => g.views), activeView: groups[0].activeView };
}

/**
 * Pop-out groups go back into the main window. While a panel is in a window, dockview keeps
 * its old place in the grid (`gridReferenceGroup`; a hidden, empty group if the whole group
 * went); the panels return there, as when the window closes, as tabs. Without that place (an
 * older layout), they float. Without this, the hidden group would come back as an empty area
 * next to the score.
 */
function returnPopouts(data: SerializedDockview): SerializedDockview {
  const { popoutGroups, ...rest } = data;
  if (!popoutGroups || popoutGroups.length === 0) return rest;
  // A copy: the saved layout stays as it was.
  const grid = structuredClone(rest.grid);
  const floatingGroups = [...(rest.floatingGroups ?? [])];
  const unplaced = popoutGroups.filter((popout) => {
    const panels = popoutPanels(popout);
    if (!panels) return false;
    const leaf = popout.gridReferenceGroup ? findLeaf(grid.root as GridNode, popout.gridReferenceGroup) : undefined;
    const group = leaf?.data as { views: string[]; activeView?: string } | undefined;
    if (!leaf || !group) return true;
    // Its old place may hold other panels (only the one panel went into the window): a tab there.
    group.views = [...group.views, ...panels.views.filter((id) => !group.views.includes(id))];
    group.activeView = panels.activeView ?? group.activeView;
    leaf.visible = true;
    return false;
  });
  unplaced.forEach((popout, n) => {
    const box = popout.position;
    const panels = popoutPanels(popout)!;
    floatingGroups.push({
      data: panels,
      // The window's place on the screen means nothing inside the window: keep its size only.
      position: {
        left: FLOATING_FALLBACK.left + n * 24,
        top: FLOATING_FALLBACK.top + n * 24,
        width: box?.width ? Math.min(box.width, 600) : FLOATING_FALLBACK.width,
        height: box?.height ? Math.min(box.height, 600) : FLOATING_FALLBACK.height,
      },
    });
  });
  return { ...rest, grid, floatingGroups };
}

/** The saved layout of the window, or null if there is none or it can't be used. */
function loadSaved(): DockLayout | null {
  try {
    const text = localStorage.getItem(LAYOUT_KEY);
    if (!text) return null;
    const saved = JSON.parse(text) as SavedLayout;
    return saved && saved.version === LAYOUT_VERSION && saved.dock?.panels?.["score"] ? saved.dock : null;
  } catch {
    return null;
  }
}

/**
 * Puts a serialized layout (the saved one, a personal default, a song's) into the dock.
 * Panels whose id is no longer known are removed (`known` says which are; unknown ones were
 * created as placeholders and are listed in `placeholders`). The serialized layout carries
 * the titles of the language it was saved in: `titleOf` gives each panel's title in the
 * current one (#694). False when it can't be used (the dock is empty then and the caller
 * builds a layout).
 */
export function restoreFrom(
  api: DockviewApi,
  dock: SerializedDockview,
  known: (id: string) => boolean,
  placeholders: Set<string>,
  titleOf: (id: string) => string | undefined,
): boolean {
  if (!dock?.panels?.["score"]) return false;
  try {
    api.fromJSON(returnPopouts(dock));
  } catch {
    return false;
  }
  for (const panel of [...api.panels]) {
    if (placeholders.has(panel.id) || !known(panel.id)) api.removePanel(panel);
    else {
      const title = titleOf(panel.id);
      if (title !== undefined && panel.title !== title) panel.api.setTitle(title);
    }
  }
  placeholders.clear();
  return api.getPanel("score") !== undefined;
}

/**
 * Loads the saved layout and returns it. Returns null when there is none or it can't be used;
 * the caller builds the default layout then.
 */
export function restoreLayout(
  api: DockviewApi,
  known: (id: string) => boolean,
  placeholders: Set<string>,
  titleOf: (id: string) => string | undefined,
): DockLayout | null {
  const saved = loadSaved();
  if (!saved) return null;
  if (restoreFrom(api, saved, known, placeholders, titleOf)) return saved;
  clearSavedLayout();
  return null;
}

/**
 * What a layout arranges, without any size: the groups with their panels in order, how the
 * grid splits, and the floating groups. Two layouts with the same structure look alike but for
 * the widths and heights, so switching between them needs no rebuilding.
 */
export function layoutStructure(dock: DockLayout): string {
  const walk = (node: GridNode): unknown => {
    if (node.type === "leaf") {
      const group = node.data as GroupData;
      return ["l", group.views, group.activeView ?? null, (node as { visible?: boolean }).visible !== false];
    }
    return ["b", (node.data as GridNode[]).map(walk)];
  };
  return JSON.stringify([
    dock.areas ?? null,
    dock.grid.orientation,
    walk(dock.grid.root as GridNode),
    (dock.floatingGroups ?? []).map((g) => g.data?.views ?? []),
    (dock.popoutGroups ?? []).map((g) => popoutPanels(g)?.views ?? []),
  ]);
}

/**
 * The focus layout hides every docked group but the score's; a layout saved while it is on
 * must not carry that over (the layout mode is a choice of its own). Shows the groups that
 * hold panels again, in `dock` itself.
 */
export function showPanelGroups(dock: SerializedDockview): void {
  const visit = (node: GridNode): void => {
    if (node.type === "leaf") {
      if ((node.data as GroupData).views.length > 0) (node as { visible?: boolean }).visible = true;
      return;
    }
    (node.data as GridNode[]).forEach(visit);
  };
  visit(dock.grid.root as GridNode);
}
