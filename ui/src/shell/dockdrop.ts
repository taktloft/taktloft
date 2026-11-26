// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Where a dragged panel may go (#105). dockview lets a panel be dropped anywhere; Taktloft
// keeps the workspace in a fixed shape around the score:
//  - the score: its four edges dock the panel at that side of the score (into the area that is
//    already there, as a tab); nothing on its centre;
//  - an area at the left or right of the score: a tab, or a split above or below a panel, up
//    to two panels stacked;
//  - an area at the top or bottom: a tab, or a split beside a panel, up to two side by side;
//  - a separate window: a tab, or a split on any side, up to two by two;
//  - a floating panel: a tab only;
//  - dockview's own drop zones at the outer edges of the whole workspace: none (they would make
//    rows and columns past the areas).
// A drop that isn't allowed shows no overlay and does nothing. A panel dragged out of its
// window, and not dropped into another of Taktloft's windows, opens in a separate window of its
// own, where it was dropped.

import type { DockviewApi, DockviewGroupPanel, Position } from "dockview-core";
import type { DockEdge } from "./registry";

/** The data type of a dragged panel. */
const PANEL_TYPE = "application/x-taktloft-panel";

/** Panels at most in one area beside the score, and per row or column of a window. */
export const AREA_LIMIT = 2;

export type DropKind = "tab" | "header_space" | "content" | "edge";

export interface DropSource {
  /** dockview's id of the dock the drag comes from (another dock's drags are not ours). */
  viewId: string;
  groupId: string;
  /** null: the whole group is dragged (by the empty space of its tab strip). */
  panelId: string | null;
}

export interface DropRules {
  api: DockviewApi;
  scoreGroup(): DockviewGroupPanel | undefined;
  /** Which edge of the score a group in the main window's grid is at. */
  edgeOf(group: DockviewGroupPanel): DockEdge | null;
}

type Rect = { left: number; right: number; top: number; bottom: number };

const rectOf = (group: DockviewGroupPanel): Rect => group.element.getBoundingClientRect();
/** Whether two spans share more than a few pixels. */
const overlaps = (a0: number, a1: number, b0: number, b1: number) => Math.min(a1, b1) - Math.max(a0, b0) > 4;

/** The group a drag leaves empty (it disappears when the drop moves its last panel away). */
function vanishing(rules: DropRules, source: DropSource): DockviewGroupPanel | undefined {
  const group = rules.api.getGroup(source.groupId) as DockviewGroupPanel | undefined;
  if (!group) return undefined;
  return source.panelId === null || group.panels.length <= 1 ? group : undefined;
}

/** The groups shown in the main window's grid at one edge of the score. */
export function areaGroups(rules: DropRules, edge: DockEdge, except?: DockviewGroupPanel): DockviewGroupPanel[] {
  return rules.api.groups.filter(
    (g) => g !== except && g.api.location.type === "grid" && g.api.isVisible && rules.edgeOf(g) === edge,
  );
}

/** The groups in the same separate window as `group`. */
export function windowGroups(rules: DropRules, group: DockviewGroupPanel): DockviewGroupPanel[] {
  const doc = group.element.ownerDocument;
  return rules.api.groups.filter((g) => g.api.location.type === "popout" && g.element.ownerDocument === doc);
}

/**
 * Whether a split of `target` at `position` keeps a window within two by two: at most two
 * panels in the row (left, right) or column (top, bottom) of the target, four in all.
 */
function windowSplitAllowed(rules: DropRules, target: DockviewGroupPanel, position: Position, gone?: DockviewGroupPanel): boolean {
  const peers = windowGroups(rules, target).filter((g) => g !== gone);
  if (peers.length >= AREA_LIMIT * AREA_LIMIT) return false;
  const r = rectOf(target);
  const line =
    position === "left" || position === "right"
      ? peers.filter((g) => overlaps(rectOf(g).top, rectOf(g).bottom, r.top, r.bottom))
      : peers.filter((g) => overlaps(rectOf(g).left, rectOf(g).right, r.left, r.right));
  return line.length < AREA_LIMIT;
}

/** Whether a drag from `source` may be dropped at `kind`/`position` of `target`. */
export function dropAllowed(
  rules: DropRules,
  kind: DropKind,
  position: Position,
  target: DockviewGroupPanel | undefined,
  source: DropSource | undefined,
): boolean {
  // Not a panel of this dock (a file, say): not ours to judge.
  if (!source || source.viewId !== rules.api.id) return true;
  if (kind === "edge" || !target) return false;
  const score = rules.scoreGroup();
  if (source.groupId === score?.id) return false;
  if (target === score) return kind === "content" && position !== "center";
  if (kind !== "content" || position === "center") return true;
  const gone = vanishing(rules, source);
  const type = target.api.location.type;
  if (type === "popout") return windowSplitAllowed(rules, target, position, gone);
  if (type !== "grid") return false;
  const edge = rules.edgeOf(target);
  if (!edge) return false;
  const sides = edge === "left" || edge === "right";
  // Side areas stack, top and bottom areas sit side by side.
  const along = sides ? position === "top" || position === "bottom" : position === "left" || position === "right";
  return along && areaGroups(rules, edge, gone).length < AREA_LIMIT;
}

export interface TearOff {
  /** The panel (or, for a dragged group, the active panel of the group) and where on the
   *  screen it was dropped. */
  (source: { panelId: string | null; groupId: string }, screen: { x: number; y: number }): void;
}

/** Stops watching the drag before (see `watchDragOut`). */
let stopWatching: (() => void) | null = null;

/**
 * Watches a drag that started in `doc` (a tab or a group's tab strip): if it ends outside the
 * window and no Taktloft window takes the drop, `tearOff` is called with the place on the screen.
 */
export function watchDragOut(
  nativeEvent: DragEvent | PointerEvent,
  source: { panelId: string | null; groupId: string },
  dropped: () => boolean,
  tearOff: TearOff,
): void {
  if (!("dataTransfer" in nativeEvent)) return;
  const from = nativeEvent.target as Node | null;
  const doc = from?.ownerDocument;
  const win = doc?.defaultView;
  if (!from || !doc || !win) return;
  // A type of our own: without one, dockview adds empty text, which other apps (an editor
  // under the pointer, on Windows) take as a drop of text.
  nativeEvent.dataTransfer?.setData(PANEL_TYPE, "");
  // One drag at a time: a drag whose end was never seen is over once the next one starts.
  stopWatching?.();
  // Where the pointer left the window (dragend's coordinates are not set everywhere).
  let left: { x: number; y: number } | null = null;
  const leave = (event: DragEvent) => {
    if (event.relatedTarget === null) left = { x: event.screenX, y: event.screenY };
  };
  const enter = () => {
    left = null;
  };
  const stop = () => {
    doc.removeEventListener("dragleave", leave, true);
    doc.removeEventListener("dragenter", enter, true);
    doc.removeEventListener("dragend", end, true);
    from.removeEventListener("dragend", end);
    if (stopWatching === stop) stopWatching = null;
  };
  const end = (event: Event) => {
    if (stopWatching !== stop) return;
    stop();
    const drag = event as DragEvent;
    // Dropped in a window of Taktloft's (any of them: dockview's drop).
    if (dropped()) return;
    // Only where the pointer ended counts, not the drop effect: on Windows, another app under
    // the pointer may accept the drag, and dockview's drops inside the window are `dropped`.
    const outside =
      drag.clientX < 0 || drag.clientY < 0 || drag.clientX > win.innerWidth || drag.clientY > win.innerHeight;
    const unknown = drag.screenX === 0 && drag.screenY === 0;
    if (!outside && !(left && unknown)) return;
    tearOff(source, unknown && left ? left : { x: drag.screenX, y: drag.screenY });
  };
  stopWatching = stop;
  doc.addEventListener("dragleave", leave, true);
  doc.addEventListener("dragenter", enter, true);
  doc.addEventListener("dragend", end, true);
  // dragend goes to the dragged tab; when a drop rebuilt the tab strip, the tab is no longer
  // in the document and the event doesn't reach it.
  from.addEventListener("dragend", end);
}
