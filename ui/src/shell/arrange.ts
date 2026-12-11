// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Putting the areas around the score in the nesting their order asks for (areas.ts, #522).
//
// dockview keeps the dock as a tree of splits, and a panel added beside the score always lands
// innermost: the area that was opened last ends up the smallest, whatever it is. When the tree
// doesn't nest as the order says, the areas that are in the wrong place are moved to the outer
// edge of the dock one after another, the innermost first, so that the outermost ends up
// outside all the others. Only the panels' groups move (their panels stay as they are, tabs and
// all); the sizes are put back by the caller (`keepingSizes`).

import type { DockviewApi, DockviewGroupPanel } from "dockview-core";
import { type AreaOrder, type Box, isSide, misplaced } from "./areas";
import type { DockEdge } from "./registry";

export interface ArrangeHost {
  api: DockviewApi;
  /** The groups shown in the main window's grid at one edge of the score. */
  groupsAt(edge: DockEdge): DockviewGroupPanel[];
  /** Runs a change of the layout and puts the areas back to the sizes they had. */
  keepingSizes(change: () => void): void;
}

const DIRECTION = { left: "left", right: "right", top: "above", bottom: "below" } as const;

/** The box an area takes on screen (the groups of a stacked area together), if it is open. */
function boxOf(groups: DockviewGroupPanel[]): Box | undefined {
  if (groups.length === 0) return undefined;
  const rects = groups.map((g) => g.element.getBoundingClientRect());
  return {
    left: Math.min(...rects.map((r) => r.left)),
    top: Math.min(...rects.map((r) => r.top)),
    right: Math.max(...rects.map((r) => r.right)),
    bottom: Math.max(...rects.map((r) => r.bottom)),
  };
}

const EDGES: readonly DockEdge[] = ["left", "right", "top", "bottom"];

/** The open areas and where they are. */
export function areaBoxes(host: ArrangeHost): Partial<Record<DockEdge, Box>> {
  const boxes: Partial<Record<DockEdge, Box>> = {};
  for (const edge of EDGES) boxes[edge] = boxOf(host.groupsAt(edge));
  return boxes;
}

/** The groups of an area in order: from the top (side areas), from the left (top, bottom). */
function inOrder(groups: DockviewGroupPanel[], side: boolean): DockviewGroupPanel[] {
  const at = (g: DockviewGroupPanel) => {
    const r = g.element.getBoundingClientRect();
    return side ? r.top : r.left;
  };
  return [...groups].sort((a, b) => at(a) - at(b));
}

/** Moves an area to the outer edge of the dock, as wide (side) or high (top, bottom) as the
 *  dock. An area of two groups keeps them stacked or side by side, with their sizes. */
function moveOutside(host: ArrangeHost, edge: DockEdge): void {
  const side = isSide(edge);
  const groups = inOrder(host.groupsAt(edge), side);
  const [first, ...others] = groups;
  if (!first) return;
  // Their length along the area, by their first panel (the groups themselves are replaced).
  const lengths = groups.map((g) => ({ panel: g.panels[0]?.id, length: side ? g.height : g.width }));
  const target = host.api.addGroup({ direction: DIRECTION[edge], skipSetActive: true });
  first.api.moveTo({ group: target, position: "center", skipSetActive: true });
  let previous = target;
  for (const group of others) {
    group.api.moveTo({ group: previous, position: side ? "bottom" : "right", skipSetActive: true });
    previous = group;
  }
  // Back to the lengths they had along the area (the last one takes what is left).
  inOrder(host.groupsAt(edge), side)
    .slice(0, -1)
    .forEach((group, k) => {
      const length = lengths.find((l) => l.panel === group.panels[0]?.id)?.length ?? lengths[k]?.length;
      if (length) group.api.setSize(side ? { height: length } : { width: length });
    });
}

/**
 * Makes the areas nest as `order` says. Nothing moves when they do already, which is nearly
 * always. Returns whether something moved.
 */
export function arrangeAreas(host: ArrangeHost, order: AreaOrder): boolean {
  const wrong = misplaced(order, areaBoxes(host));
  if (wrong.length === 0) return false;
  // The areas that must be moved are the wrong ones and every area that comes before them:
  // those go outside the rest, so the ones that stay (inside) already nest right among
  // themselves.
  const last = Math.max(...wrong.map((edge) => order.indexOf(edge)));
  const open = order.slice(0, last + 1).filter((edge) => host.groupsAt(edge).length > 0);
  host.keepingSizes(() => {
    for (const edge of [...open].reverse()) moveOutside(host, edge);
  });
  return true;
}
