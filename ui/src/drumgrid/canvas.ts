// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The canvas: the ruler's beats and menu, the wheel, and measuring the scroll area.

import { createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import { QUARTER, TICKS, cellAt } from "./model";
import type { StatePart } from "./state";
import type { CursorPart } from "./cursor";
import type { LanesPart } from "./lanes";
import type { SelectionPart } from "./selection";
import type { PointerPart } from "./pointer";
import type { TripletsPart } from "./triplets";

export function createCanvas(ctx: StatePart & CursorPart & LanesPart & SelectionPart & PointerPart & TripletsPart) {
  const {
    dom, grid, setScrollX, setScrollY, setViewWidth, active, track, layouts, quarterW, lanes, placeCursor,
    cursorTo, louderBy, toAt, selection, setSelection, selected, spotOf, focusCell, targetBeats,
    selectedBeats, beatCells,
  } = ctx;

  /** Where the triplet menu is open (px in the window), or null. */
  const [menuAt, setMenuAt] = createSignal<{ x: number; y: number } | null>(null);

  /** A click on the ruler: selects the beat there in every lane (Shift: from the selection's
   * start to it), focuses its first tile and puts the score's cursor there. */
  function selectBeat(k: number, ticks: number, extend: boolean): void {
    const layout = layouts()[k];
    const rows = lanes().length - 1;
    if (!layout) return;
    const cell = cellAt(layout, Math.min(ticks, layout.ticks - 1e-6));
    if (cell < 0) return;
    const [first, last] = beatCells(k, layout.cells[cell].beat);
    cursorTo(k, layout.cells[first].start);
    if (rows < 0) return;
    const a0 = toAt(k, first);
    const a1 = toAt(k, last);
    const sel = selection();
    if (extend && sel) {
      const anchor = sel.anchor.at;
      setSelection({ anchor: { row: 0, at: Math.min(anchor, a0) }, head: { row: rows, at: anchor <= a0 ? a1 : a0 } });
    } else setSelection({ anchor: { row: 0, at: a0 }, head: { row: rows, at: a1 } });
    const lane = lanes().find((l) => l.key === active()?.lane) ?? lanes()[0];
    focusCell(lane.key, k, first);
  }

  /** The context menu over the tiles and the ruler: the triplet choices for the beat there (or
   * the selection, if the pointer is in it). */
  function onContextMenu(event: MouseEvent): void {
    const target = event.target as Element | null;
    const cell = target?.closest?.<HTMLElement>(".drumgrid-cell");
    const ruler = target?.closest?.<HTMLElement>(".drumgrid-ruler");
    if (cell) {
      const spot = spotOf(cell);
      const box = selected();
      const inside = spot && box && spot.row >= box.r0 && spot.row <= box.r1 && spot.at >= box.a0 && spot.at <= box.a1;
      if (!inside) {
        setSelection(null);
        focusCell(cell.dataset.lane!, Number(cell.dataset.bar), Number(cell.dataset.step));
      }
    } else if (ruler) {
      const k = Number(ruler.dataset.bar);
      const rect = ruler.getBoundingClientRect();
      selectBeat(k, ((event.clientX - rect.left) / rect.width) * (layouts()[k]?.ticks ?? 0), false);
    } else return;
    if (targetBeats().length === 0) return;
    event.preventDefault();
    setMenuAt({ x: event.clientX, y: event.clientY });
  }

  /** The wheel as in the score: sideways through the song, with Shift up and down. Alt+wheel
   * over a hit makes it louder or softer; Ctrl+wheel is left to the app (zoom). */
  function onWheel(event: WheelEvent): void {
    if (event.ctrlKey) return;
    event.preventDefault();
    const pixels = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? dom.scroller.clientWidth : 1;
    // Some systems turn Shift+wheel into a sideways delta.
    const delta = (event.deltaY || event.deltaX) * pixels;
    if (event.altKey) {
      const cell = (event.target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell");
      const lane = cell && lanes().find((l) => l.key === cell.dataset.lane);
      if (cell && lane) louderBy(lane, Number(cell.dataset.bar), Number(cell.dataset.step), delta < 0 ? 1 : -1);
    } else if (event.shiftKey) {
      dom.scroller.scrollTop += delta;
    } else {
      dom.scroller.scrollLeft += (event.deltaX + event.deltaY) * pixels;
    }
  }

  onMount(() => {
    let frame = 0;
    const measure = () => {
      frame = 0;
      setScrollX(dom.scroller.scrollLeft);
      setScrollY(dom.scroller.scrollTop);
      setViewWidth(dom.scroller.clientWidth);
    };
    const onScroll = () => {
      if (!frame) frame = requestAnimationFrame(measure);
    };
    dom.scroller.addEventListener("scroll", onScroll, { passive: true });
    dom.scroller.addEventListener("wheel", onWheel, { passive: false });
    const resize = new ResizeObserver(onScroll);
    resize.observe(dom.scroller);
    measure();
    onCleanup(() => {
      dom.scroller.removeEventListener("scroll", onScroll);
      dom.scroller.removeEventListener("wheel", onWheel);
      resize.disconnect();
      if (frame) cancelAnimationFrame(frame);
    });
  });
  // A new track or step size: the cursor's place again, and into view.
  createEffect(on(grid, (g, before) => {
    if (g && (!before || before.bars.length !== g.bars.length)) queueMicrotask(() => placeCursor(true));
  }));

  /** The numbers of a bar's ruler: its quarter-note beats (with their division and whether
   * they are selected) in x/4, else the beats of its time signature. */
  const rulerBeats = (k: number) => {
    const bar = grid()!.bars[k];
    const layout = layouts()[k];
    if (bar.timeSignature[1] === 4 && layout) {
      return layout.beats.map((b, i) => ({ x: b.x, w: b.w, label: i + 1, beat: i, division: b.division, session: b.session, sel: selectedBeats().has(`${k}:${i}`) }));
    }
    const ticks = TICKS / bar.timeSignature[1];
    const w = (ticks / QUARTER) * quarterW();
    return Array.from({ length: bar.timeSignature[0] }, (_, i) => ({ x: i * w, w, label: i + 1, beat: -1, division: 0, session: false, sel: false }));
  };

  const color = () => track()?.color ?? "var(--primary)";

  return { menuAt, setMenuAt, selectBeat, onContextMenu, rulerBeats, color };
}

export type CanvasPart = ReturnType<typeof createCanvas>;
