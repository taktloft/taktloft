// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The lanes and their groups: which sounds have a lane, in which order, which groups are
// collapsed, the rows and their heights, the marks of a collapsed group, and what "Add lane"
// offers.

import { createMemo, createSignal } from "solid-js";
import type { DrumGroupId } from "../bridge/api";
import {drumRows} from "../widgets/drumrows";
import { GROUPS, GROUP_ROW, type Group, type Lane, ROW, STRENGTH, cellAt, isPlain, tickOf } from "./model";
import type { StatePart } from "./state";
import type { TilesPart } from "./tiles";

export function createLanes(ctx: StatePart & TilesPart) {
  const { grid, scrollY, layouts, hitCount } = ctx;

  const {standard,groupOf,midiOf,laneList}=drumRows(grid,hitCount);
  /** The groups shown collapsed: the saved ones, and the change being saved until the grid
   * answers (so a click folds at once). */
  const [pendingCollapsed, setPendingCollapsed] = createSignal<DrumGroupId[] | null>(null);
  const collapsedIds = () => new Set(pendingCollapsed() ?? grid()?.collapsed ?? []);
  /** The groups with their lanes: in the order of their first saved lane, else of a drum set. */
  const groups = createMemo((): Group[] => {
    const byGroup = new Map<DrumGroupId, Lane[]>();
    for (const lane of laneList()) {
      const list = byGroup.get(lane.group);
      if (list) list.push(lane);
      else byGroup.set(lane.group, [lane]);
    }
    const order = grid()?.lanes ? [...byGroup.keys()] : GROUPS.map((g) => g.id).filter((id) => byGroup.has(id));
    const collapsed = collapsedIds();
    let top = 0;
    return order.map((id) => {
      const list = byGroup.get(id)!;
      const isCollapsed = collapsed.has(id);
      const height = GROUP_ROW + (isCollapsed ? 0 : list.length * ROW);
      const group = { id, lanes: list, collapsed: isCollapsed, top, height };
      top += height;
      return group;
    });
  });
  /** Every lane, grouped. */
  const allLanes = createMemo(() => groups().flatMap((g) => g.lanes));
  /** The lanes shown (those of expanded groups), top to bottom: the rows of the cells. */
  const lanes = createMemo(() => groups().flatMap((g) => (g.collapsed ? [] : g.lanes)));
  /** Where each shown lane's row starts, in px under the ruler. */
  const laneTops = createMemo(() => groups().flatMap((g) => (g.collapsed ? [] : g.lanes.map((_, k) => g.top + GROUP_ROW + k * ROW))));
  const rowsHeight = () => groups().reduce((sum, g) => sum + g.height, 0);
  /** The rows of a bar's cells: a group's band row, then its lanes. */
  const rows = createMemo(() => groups().flatMap((g) => [{ group: g, lane: null as Lane | null }, ...(g.collapsed ? [] : g.lanes.map((lane) => ({ group: g, lane })))]));
  /** What "Add lane" offers: the kit's other pieces, and the General MIDI sounds it lacks; never
   * a note that has a lane already, and each note once, since the player plays a note the same
   * whichever piece it is written with (issue #338, point 2). */
  const offers = createMemo(() => {
    const g = grid();
    if (!g) return { kit: [], more: [] };
    const taken = new Set(allLanes().map((l) => l.midi));
    const once = (midi: number) => {
      if (taken.has(midi)) return false;
      taken.add(midi);
      return true;
    };
    // Of a note's pieces, the plain one (without a manner of playing in its name) is offered.
    const plainFirst = [...g.pieces].sort((a, b) => Number(isPlain(b.name)) - Number(isPlain(a.name)));
    const offered = new Set(plainFirst.filter((p) => once(p.midi)).map((p) => p.index));
    return {
      kit: g.pieces
        .filter((p) => offered.has(p.index))
        .map((p) => ({ key: `p${p.index}`, name: p.name, label: standard().labels.get(`p${p.index}`), midi: p.midi, group: p.group })),
      more: g.more.filter((p) => once(p.midi)).map((p) => ({ key: `m${p.midi}`, name: p.name, label: standard().labels.get(`m${p.midi}`), midi: p.midi, group: p.group })),
    };
  });

  /** The marks of a collapsed group's band: per bar, the steps where one of its sounds has a
   * hit, with the strongest velocity there. */
  const marks = createMemo(() => {
    const out = new Map<DrumGroupId, Map<number, Map<number, number>>>();
    const groupOfPiece = new Map<number, DrumGroupId>();
    for (const g of groups()) if (g.collapsed) for (const l of g.lanes) if (l.piece !== null) groupOfPiece.set(l.piece, g.id);
    for (const h of grid()?.hits ?? []) {
      const id = groupOfPiece.get(h.piece);
      const layout = layouts()[h.bar];
      if (!id || !layout) continue;
      const cell = cellAt(layout, tickOf(h));
      if (cell < 0) continue;
      let bars = out.get(id);
      if (!bars) out.set(id, (bars = new Map()));
      let steps = bars.get(h.bar);
      if (!steps) bars.set(h.bar, (steps = new Map()));
      steps.set(cell, Math.max(steps.get(cell) ?? 0, STRENGTH[h.dynamic]));
    }
    return out;
  });

  /** The group whose header is pinned at the top while its lanes scroll under it. */
  const pinned = createMemo(() => {
    const y = scrollY();
    return groups().find((g) => !g.collapsed && g.top < y && g.top + g.height > y + GROUP_ROW)?.id ?? null;
  });
  /** The group whose header has the pointer or the keyboard focus (its band shows it too). */
  const [hoverGroup, setHoverGroup] = createSignal<DrumGroupId | null>(null);
  const [focusGroup, setFocusGroup] = createSignal<DrumGroupId | null>(null);

  return {
    groupOf, midiOf, setPendingCollapsed, collapsedIds, groups, allLanes, lanes, laneTops, rowsHeight,
    rows, offers, marks, pinned, hoverGroup, setHoverGroup, setFocusGroup, focusGroup,
  };
}

export type LanesPart = ReturnType<typeof createLanes>;
