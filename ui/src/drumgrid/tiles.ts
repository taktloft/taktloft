// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The grid's geometry (where each bar and cell is), the bars in view, and the tiles: which hits
// lie under which cell.

import { createMemo } from "solid-js";
import type { DrumGrid as Grid } from "../bridge/api";
import { BAR_GAP, BUFFER_PX, HEAD, type Lane, cellAt, tickOf } from "./model";
import type { StatePart } from "./state";

export function createTiles(ctx: StatePart) {
  const { grid, scrollX, viewWidth, layouts } = ctx;

  /** Left edge of each bar of the grid (from the first bar's), and the whole width. */
  const geometry = createMemo(() => {
    const left: number[] = [];
    let x = 0;
    for (const layout of layouts()) {
      left.push(x);
      x += layout.width + BAR_GAP;
    }
    return { left, width: x };
  });
  /** The bars that overlap the view (and the buffer either side), in order. */
  const visibleBars = createMemo(() => {
    const { left } = geometry();
    const bars = grid()?.bars ?? [];
    const from = scrollX() - BUFFER_PX;
    const to = scrollX() + viewWidth() - HEAD + BUFFER_PX;
    const out: number[] = [];
    for (let k = 0; k < bars.length; k++) {
      const right = left[k] + (layouts()[k]?.width ?? 0);
      if (right >= from && left[k] <= to) out.push(k);
      else if (left[k] > to) break;
    }
    return out;
  });

  /** The hits under each tile (`bar:cell:piece`), in time order: a tile shows how many notes
   * lie under it when they are more than one, or one off its start (issue #338). */
  const tiles = createMemo(() => {
    const map = new Map<string, Grid["hits"]>();
    const list = layouts();
    for (const h of grid()?.hits ?? []) {
      const layout = list[h.bar];
      const cell = layout ? cellAt(layout, tickOf(h)) : -1;
      if (cell < 0) continue;
      const key = `${h.bar}:${cell}:${h.piece}`;
      const found = map.get(key);
      if (found) found.push(h);
      else map.set(key, [h]);
    }
    for (const hits of map.values()) hits.sort((a, b) => tickOf(a) - tickOf(b));
    return map;
  });
  const tileAt = (lane: Lane, bar: number, cell: number) => (lane.piece === null ? undefined : tiles().get(`${bar}:${cell}:${lane.piece}`));
  /** The hit right on a tile's start: the one the velocity keys change. */
  const hitAt = (lane: Lane, bar: number, cell: number) => {
    const c = layouts()[bar]?.cells[cell];
    return c ? tileAt(lane, bar, cell)?.find((h) => Math.abs(tickOf(h) - c.start) < 1e-9) : undefined;
  };
  /** How many notes a tile shows it covers (0: none, or one on its start). */
  const countAt = (lane: Lane, bar: number, cell: number) => {
    const list = tileAt(lane, bar, cell);
    if (!list) return 0;
    return list.length > 1 || !hitAt(lane, bar, cell) ? list.length : 0;
  };

  /** The standard kit's lanes for this kit: each slot's piece (or new sound) and its name. */
  /** Hits per kit piece in the song. */
  const hitCount = createMemo(() => {
    const count = new Map<number, number>();
    for (const h of grid()?.hits ?? []) count.set(h.piece, (count.get(h.piece) ?? 0) + 1);
    return count;
  });

  return { geometry, visibleBars, tileAt, hitAt, countAt, hitCount };
}

export type TilesPart = ReturnType<typeof createTiles>;
