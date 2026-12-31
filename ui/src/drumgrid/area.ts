// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the tiles are along the song, and areas of them (issue #901). An area names sounds and
// times, not rows and tiles: it stays the same place when the song changes under the grid, and an
// edit asks what is in it once it is written.

import { createMemo } from "solid-js";
import { type GridHit, pieceOf } from "./hits";
import { type BarLayout, type Lane, type Spot, cellAt, tickOf } from "./model";
import type { StatePart } from "./state";
import type { TilesPart } from "./tiles";
import type { LanesPart } from "./lanes";

/** A rectangle of tiles: lane rows and tiles through the song, both ends included. */
export interface Box {
  r0: number;
  r1: number;
  a0: number;
  a1: number;
}
/** One tile as a box. */
export const boxOf = (s: Spot): Box => ({ r0: s.row, r1: s.row, a0: s.at, a1: s.at });

/** The sounds of some lanes from one time to another, in ticks from the start of the bar `bar` (its
 * ID): bars that come or go before it don't move it to another place. */
export interface Area {
  lanes: readonly Lane[];
  bar: string;
  from: number;
  to: number;
}
/** A tile of an area; `row` counts the area's lanes, `at` the song's tiles. */
export interface AreaTile {
  row: number;
  lane: Lane;
  at: number;
  bar: number;
  cell: BarLayout["cells"][number];
  hits: readonly GridHit[];
}

const EPS = 1e-6;

export function createArea(ctx: StatePart & TilesPart & LanesPart) {
  const { grid, layouts, lanes, tileAt } = ctx;

  /** Where each bar of the grid starts, in tiles through the whole song and in ticks, and the
   * song's tiles. */
  const stepStarts = createMemo(() => {
    const starts: number[] = [];
    const ticks: number[] = [];
    let n = 0;
    let t = 0;
    for (const layout of layouts()) {
      starts.push(n);
      ticks.push(t);
      n += layout.cells.length;
      t += layout.ticks;
    }
    return { starts, ticks, total: n };
  });
  /** Where a tile through the song starts and ends, in ticks through the song. */
  const tileTicks = (at: number) => {
    const where = fromAt(at);
    const cell = layouts()[where.bar]?.cells[where.step];
    const start = (stepStarts().ticks[where.bar] ?? 0) + (cell?.start ?? 0);
    return { start, end: start + (cell?.length ?? 0) };
  };
  /** The tile through the song that a time through the song (ticks) falls in. */
  function atOf(ticks: number): number {
    const starts = stepStarts().ticks;
    let bar = starts.length - 1;
    while (bar > 0 && starts[bar]! > ticks + EPS) bar--;
    const layout = layouts()[bar];
    return toAt(bar, layout ? Math.max(0, cellAt(layout, ticks - starts[bar]!)) : 0);
  }
  const toAt = (bar: number, stepIndex: number) => (stepStarts().starts[bar] ?? 0) + stepIndex;
  /** The bar and step of a step through the song. */
  function fromAt(at: number): { bar: number; step: number } {
    const starts = stepStarts().starts;
    let lo = 0;
    let hi = starts.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (starts[mid]! <= at) lo = mid;
      else hi = mid - 1;
    }
    return { bar: lo, step: at - (starts[lo] ?? 0) };
  }

  function area(list: readonly Lane[], a0: number, a1: number): Area {
    const { bar } = fromAt(a0);
    const start = stepStarts().ticks[bar] ?? 0;
    return { lanes: list, bar: grid()?.bars[bar]?.id ?? "", from: tileTicks(a0).start - start, to: tileTicks(a1).end - start };
  }
  const areaOf = (box: Box): Area => area(lanes().slice(box.r0, box.r1 + 1), box.a0, box.a1);
  /** The area of one tile, by its lane, bar and step. */
  const areaAt = (lane: Lane, bar: number, stepIndex: number): Area => area([lane], toAt(bar, stepIndex), toAt(bar, stepIndex));
  /** Where an area is now, in ticks through the song; null if its bar is gone. */
  function spanOf(area: Area): { from: number; to: number } | null {
    const start = stepStarts().ticks[(grid()?.bars ?? []).findIndex((b) => b.id === area.bar)];
    return start === undefined ? null : { from: start + area.from, to: start + area.to };
  }
  /** A lane as the kit has it now: an undo or a first hit gives its sound another piece or none. */
  function live(lane: Lane): Lane {
    const pieces = grid()?.pieces ?? [];
    if (lane.piece !== null && pieces[lane.piece]?.midi === lane.midi) return lane;
    const piece = pieces.find((p) => p.midi === lane.midi);
    return piece ? { ...lane, key: `p${piece.index}`, piece: piece.index, add: null } : { ...lane, key: `m${lane.midi}`, piece: null, add: lane.midi };
  }
  /** The tiles of an area, lane by lane. */
  function tilesOf(area: Area): AreaTile[] {
    const span = spanOf(area);
    if (!span) return [];
    const last = atOf(span.to - 1e-3);
    return area.lanes.flatMap((was, row) => {
      const lane = live(was);
      const tiles: AreaTile[] = [];
      for (let at = atOf(span.from); at <= last; at++) {
        const { bar, step } = fromAt(at);
        const cell = layouts()[bar]?.cells[step];
        if (cell) tiles.push({ row, lane, at, bar, cell, hits: tileAt(lane, bar, step) ?? [] });
      }
      return tiles;
    });
  }
  /** The hits in an area, each with its row in it and its time through the song (ticks). */
  function hitsOf(area: Area) {
    const span = spanOf(area);
    if (!span) return [];
    const rowOf = new Map(area.lanes.map((l, row) => [pieceOf(live(l)), row] as const));
    return (grid()?.hits ?? []).flatMap((h) => {
      const row = rowOf.get(h.piece);
      const ticks = (stepStarts().ticks[h.bar] ?? 0) + tickOf(h);
      return row !== undefined && ticks >= span.from - EPS && ticks < span.to - EPS ? [{ ...h, row, ticks }] : [];
    });
  }

  return { stepStarts, tileTicks, atOf, toAt, fromAt, areaOf, areaAt, spanOf, live, tilesOf, hitsOf };
}

export type AreaPart = ReturnType<typeof createArea>;
