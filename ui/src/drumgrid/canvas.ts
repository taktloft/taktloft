// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The canvas: the ruler's beats and menu, the wheel, and measuring the scroll area.

import { createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import { wheelDeltaY, wheelScrollPanel } from "../wheel";
import { HEAD, BAR_GAP, FIRST_GAP, QUARTER, TICKS, cellAt } from "./model";
import type { TilesPart } from "./tiles";
import type { StatePart } from "./state";
import type { CursorPart } from "./cursor";
import type { LanesPart } from "./lanes";
import { boxOf } from "./area";
import type { SelectionPart } from "./selection";
import type { WritingPart } from "./writing";
import type { PointerPart } from "./pointer";
import type { TripletsPart } from "./triplets";

export function createCanvas(
  ctx: StatePart & TilesPart & CursorPart & LanesPart & WritingPart & SelectionPart & PointerPart & TripletsPart,
) {
  const {
    dom,
    grid,
    setScrollX,
    setScrollY,
    setViewWidth,
    active,
    track,
    layouts,
    quarterW,
    lanes,
    placeCursor,
    cursorTo,
    nudge,
    areaOf,
    inSelection,
    toAt,
    selection,
    setSelection,
    selected,
    spotOf,
    focusCell,
    targetBeats,
    selectedBeats,
    beatCells,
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
      if (!spot || !inSelection(spot)) {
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

  /** Keep the musical position beneath the mouse when scaling the timeline. */
  function onWheel(event: WheelEvent): void {
    event.preventDefault();
    event.stopPropagation();
    const el = dom.scroller;
    const dy = wheelDeltaY(event) || event.deltaX;
    if (event.ctrlKey || event.metaKey) {
      const rect = el.getBoundingClientRect();
      const pointer = Math.max(0, ((event.clientX - rect.left) * el.offsetWidth) / rect.width - HEAD);
      const old = ctx.zoom(),
        next = Math.min(8, Math.max(0.25, old * Math.exp(-Math.max(-180, Math.min(180, dy)) * 0.002)));
      const x = el.scrollLeft + pointer;
      const gaps = ctx.geometry().left.filter((v) => v <= x).length - 1;
      const fixed = Math.max(0, gaps) * BAR_GAP + (x > FIRST_GAP ? FIRST_GAP : 0);
      ctx.setZoom(next);
      el.scrollLeft = ((x - fixed) * next) / old + fixed - pointer;
      setScrollX(el.scrollLeft);
      return;
    }
    if (event.altKey) {
      event.preventDefault();
      const delta = wheelDeltaY(event) || event.deltaX;
      const cell = (event.target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell");
      const spot = cell && spotOf(cell);
      // Over the selection: all of it. Not while a drag shows hits that aren't written yet.
      if (spot && !ctx.dragging()) nudge(areaOf(inSelection(spot) ? selected()! : boxOf(spot)), delta < 0 ? 1 : -1);
      return;
    }
    // A panel too low for the grid and the velocity lane scrolls first.
    const top = dom.root.scrollTop;
    dom.root.scrollTop += wheelDeltaY(event);
    if (dom.root.scrollTop !== top) return;
    // Over the lane names up and down, over the bars sideways; Shift inverts it (#695).
    wheelScrollPanel(event, el, ".drumgrid-heads");
  }

  onMount(() => {
    let frame = 0;
    const measure = () => {
      frame = 0;
      setScrollX(dom.scroller.scrollLeft);
      setScrollY(dom.scroller.scrollTop);
      setViewWidth(dom.scroller.clientWidth);
      ctx.setViewHeight(dom.scroller.clientHeight);
      ctx.setPanelHeight(dom.root.clientHeight);
    };
    const onScroll = () => {
      if (!frame) frame = requestAnimationFrame(measure);
    };
    dom.scroller.addEventListener("scroll", onScroll, { passive: true });
    dom.scroller.addEventListener("wheel", onWheel, { passive: false });
    const resize = new ResizeObserver(onScroll);
    resize.observe(dom.scroller);
    resize.observe(dom.root);
    measure();
    onCleanup(() => {
      dom.scroller.removeEventListener("scroll", onScroll);
      dom.scroller.removeEventListener("wheel", onWheel);
      resize.disconnect();
      if (frame) cancelAnimationFrame(frame);
    });
  });
  // A new track or step size: the cursor's place again, and into view.
  createEffect(
    on(grid, (g, before) => {
      if (g && (!before || before.bars.length !== g.bars.length)) queueMicrotask(() => placeCursor(true));
    }),
  );

  /** The numbers of a bar's ruler: its quarter-note beats (with their division and whether
   * they are selected) in x/4, else the beats of its time signature. */
  const rulerBeats = (k: number) => {
    const bar = grid()!.bars[k];
    const layout = layouts()[k];
    if (bar.timeSignature[1] === 4 && layout) {
      return layout.beats.map((b, i) => ({
        x: b.x,
        w: b.w,
        label: i + 1,
        beat: i,
        division: b.division,
        session: b.session,
        sel: selectedBeats().has(`${k}:${i}`),
      }));
    }
    const ticks = TICKS / bar.timeSignature[1];
    const w = (ticks / QUARTER) * quarterW();
    return Array.from({ length: bar.timeSignature[0] }, (_, i) => ({
      x: i * w,
      w,
      label: i + 1,
      beat: -1,
      division: 0,
      session: false,
      sel: false,
    }));
  };

  const color = () => track()?.color ?? "var(--primary)";

  return { onWheel, menuAt, setMenuAt, selectBeat, onContextMenu, rulerBeats, color };
}

export type CanvasPart = ReturnType<typeof createCanvas>;
