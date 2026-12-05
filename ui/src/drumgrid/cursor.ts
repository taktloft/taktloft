// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The score's cursor and the playhead in the grid: where they are, scrolling them into view, and
// moving the score's cursor from the grid.

import { createEffect, createMemo } from "solid-js";
import { api } from "./api";
import { HEAD, QUARTER, TICKS } from "./model";
import type { StatePart } from "./state";
import type { TilesPart } from "./tiles";

export function createCursor(ctx: StatePart & TilesPart) {
  const { dom, props, grid, setCursor, shown, toTicks, layouts, quarterW, geometry } = ctx;

  /** Where a time (ticks into grid bar `k`) is, from the first bar's left edge: every quarter
   * note has the same width, straight or triplet. */
  const xAt = (k: number, ticks: number) => (geometry().left[k] ?? 0) + (ticks / QUARTER) * quarterW();
  /** Where a tile of bar `k` starts, from the first bar's left edge. */
  const cellX = (k: number, cell: number) => (geometry().left[k] ?? 0) + (layouts()[k]?.cells[cell]?.x ?? 0);

  /** Puts the grid's cursor line where the score's cursor is; `scroll`: and into view. */
  function placeCursor(scroll: boolean): void {
    const g = grid();
    const at = api?.cursorBeat();
    if (!g || !at) {
      setCursor(null);
      return;
    }
    const own = at.track === shown();
    let k = own ? g.bars.findIndex((b) => b.id === at.bar) : -1;
    if (k < 0) k = g.bars.findIndex((b) => b.index === at.column);
    if (k < 0) {
      setCursor(null);
      return;
    }
    let steps = 0;
    if (own) {
      // The cursor's own voice (#312): a cursor in voice 2 stands on its beat too.
      const beats = g.beats.filter((b) => b.bar === k && b.voice === at.voice);
      steps = at.beat === null ? (beats.at(-1)?.end ?? 0) : (beats.find((b) => b.id === at.beat)?.start ?? 0);
    }
    const x = xAt(k, toTicks(steps));
    setCursor({ x, own });
    if (scroll) reveal(x);
  }

  /** Scrolls so `x` is in view, with some room before it. */
  function reveal(x: number, margin = 48): void {
    if (!dom.scroller) return;
    const width = dom.scroller.clientWidth - HEAD;
    if (x < dom.scroller.scrollLeft + margin / 2 || x > dom.scroller.scrollLeft + width - margin) {
      dom.scroller.scrollLeft = Math.max(0, x - Math.min(width * 0.25, 160));
    }
  }

  /** The playhead's x, or null when stopped. */
  const playhead = createMemo(() => {
    const status = props.app.state.playback.status;
    const g = grid();
    if (status.state !== "playing" || !g) return null;
    // A master bar has one bar of the grid, or several in a meter region: walk through them.
    let offset = status.offset;
    for (let k = 0; k < g.bars.length; k++) {
      const bar = g.bars[k];
      if (bar.index !== status.bar) continue;
      const length = bar.timeSignature[0] / bar.timeSignature[1];
      if (offset < length || g.bars[k + 1]?.index !== status.bar) return xAt(k, Math.min(offset, length) * TICKS);
      offset -= length;
    }
    return null;
  });
  createEffect(() => {
    const x = playhead();
    if (x !== null && dom.scroller) {
      const width = dom.scroller.clientWidth - HEAD;
      if (x > dom.scroller.scrollLeft + width * 0.85 || x < dom.scroller.scrollLeft) dom.scroller.scrollLeft = Math.max(0, x - width * 0.2);
    }
  });

  /** Puts the score's cursor on the beat at `ticks` into grid bar `k` (the end slot past the
   * voice's last beat). */
  function cursorTo(k: number, ticks: number): void {
    const g = grid();
    const index = shown();
    if (!api || !g || index === null || !g.bars[k]) return;
    // The score's cursor goes into voice 1 (goToBeat).
    const beats = g.beats.filter((b) => b.bar === k && b.voice === 0);
    const beat = beats.find((b) => toTicks(b.start) <= ticks + 1e-9 && ticks < toTicks(b.end) - 1e-9) ?? null;
    api.goToBeat(index, g.bars[k].index, g.bars[k].id, beat?.id ?? null);
  }

  return { cellX, placeCursor, reveal, playhead, cursorTo };
}

export type CursorPart = ReturnType<typeof createCursor>;
