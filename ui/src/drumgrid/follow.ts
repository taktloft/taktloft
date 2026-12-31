// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The selection stays on its sounds and its time when lanes, bars or tiles change (issue #888).

import { type BarLayout, type Lane, type Spot, cellAt } from "./model";

export interface Selection {
  anchor: Spot;
  head: Spot;
}
/** What a selection's rows and tiles count through. */
export interface Shown {
  lanes: ReadonlyArray<Pick<Lane, "key" | "midi">>;
  bars: ReadonlyArray<{ id: string }>;
  layouts: readonly BarLayout[];
}

/** The selection made in `before` as it is in `now`; null if its lanes aren't together any more,
 * or its bars are gone. */
export function followed(sel: Selection, before: Shown, now: Shown): Selection | null {
  const [top, bottom] = [Math.min(sel.anchor.row, sel.head.row), Math.max(sel.anchor.row, sel.head.row)];
  const rows = new Set<number>();
  for (const lane of before.lanes.slice(top, bottom + 1)) {
    const same = now.lanes.findIndex((l) => l.key === lane.key && l.midi === lane.midi);
    // A sound that joins or leaves the kit has another key.
    const row = same >= 0 ? same : now.lanes.findIndex((l) => l.midi === lane.midi);
    if (row >= 0) rows.add(row);
  }
  const [r0, r1] = [Math.min(...rows), Math.max(...rows)];
  if (rows.size === 0 || r1 - r0 + 1 !== rows.size) return null;
  /** The tile now at the start (or the end) of a tile before. */
  const place = (at: number, end: boolean): number | null => {
    let k = 0;
    let rest = at;
    while (k < before.layouts.length && rest >= before.layouts[k]!.cells.length) rest -= before.layouts[k++]!.cells.length;
    const cell = before.layouts[k]?.cells[rest];
    const bar = now.bars.findIndex((b) => b.id === before.bars[k]?.id);
    const layout = now.layouts[bar];
    if (!cell || !layout) return null;
    const tile = cellAt(layout, end ? cell.start + cell.length - 1e-3 : cell.start);
    return tile < 0 ? null : now.layouts.slice(0, bar).reduce((sum, l) => sum + l.cells.length, tile);
  };
  const forward = sel.anchor.at <= sel.head.at;
  const [anchor, head] = [place(sel.anchor.at, !forward), place(sel.head.at, forward)];
  if (anchor === null || head === null || anchor <= head !== forward) return null;
  const down = sel.anchor.row <= sel.head.row;
  return { anchor: { row: down ? r0 : r1, at: anchor }, head: { row: down ? r1 : r0, at: head } };
}
