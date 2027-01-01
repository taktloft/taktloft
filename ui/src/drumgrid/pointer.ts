// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The mouse on the tiles, by mode (issue #866): clicks that set or clear a hit, the drag that
// selects or moves the selection, the stroke that paints, and Alt+drag up or down for the velocity.

import { createSignal } from "solid-js";
import { type Mode, kindOf, louder, onHit, opFor, tileChanges } from "./hits";
import { type Area, boxOf } from "./area";
import { HEAD, type Lane, QUARTER, ROW, RULER, type Spot, cellAt } from "./model";
import { createStroke } from "./stroke";
import type { StatePart } from "./state";
import type { TilesPart } from "./tiles";
import type { CursorPart } from "./cursor";
import type { LoadingPart } from "./loading";
import type { LanesPart } from "./lanes";
import type { WritingPart } from "./writing";
import type { SelectionPart } from "./selection";
import type { MovingPart } from "./moving";

/** How far the pointer goes for one level of velocity (px). */
const LEVEL_PX = 12;

export function createPointer(ctx: StatePart & TilesPart & CursorPart & LoadingPart & LanesPart & WritingPart & SelectionPart & MovingPart) {
  const {
    dom, active, setActive, mode, level, layouts, quarterW, geometry, lanes, laneTops, cursorTo, toAt,
    fromAt, areaOf, areaAt, tilesOf, hitsOf, selection, setSelection, selected, inSelection, spotOf, hitsIn, send, preview,
    tileTicks, atOf, take, moveNear,
  } = ctx;

  /** The press that a click may end: its tile, the tile focused before (where a Shift+click
   * selects from), and whether it became a drag, which the click then leaves alone. */
  let pressed: { cell: HTMLElement; before: { lane: string; bar: number; step: number } | null; done: boolean } | null = null;
  /** The tile ("lane:bar:step") the last click changed: the further clicks of a quick series on
   * it leave it as it is. */
  let toggledBy: string | null = null;
  /** The drag under way: Esc takes it back. */
  let gesture: { cancel: () => void } | null = null;
  const [dragging, setDragging] = createSignal(false);
  /** Presses so far: a mode's key that was held for one goes back when it is let go. */
  let presses = 0;

  function select(cell: HTMLElement, lane: Lane, bar: number, stepIndex: number): void {
    setActive({ lane: lane.key, bar, step: stepIndex });
    // Not every browser gives a clicked button the focus.
    cell.focus({ preventScroll: true });
  }

  /** A click on a tile. In Select mode it only goes there, and Shift+click selects up to it. */
  function press(event: MouseEvent, lane: Lane, bar: number, stepIndex: number): void {
    // A click from a screen reader comes without a press.
    const info = event.detail === 0 ? null : pressed;
    pressed = null;
    if (info?.done) return;
    const cell = event.currentTarget as HTMLElement;
    const layoutCell = layouts()[bar]?.cells[stepIndex];
    if (!layoutCell) return;
    if (mode() === "select") {
      const list = lanes();
      const from = info?.before ?? active();
      const row = list.findIndex((l) => l.key === from?.lane);
      if (event.shiftKey && from && row >= 0) {
        const anchor = selection()?.anchor ?? { row, at: toAt(from.bar, from.step) };
        setSelection({ anchor, head: { row: list.indexOf(lane), at: toAt(bar, stepIndex) } });
      } else {
        setSelection(null);
        cursorTo(bar, layoutCell.start);
      }
      select(cell, lane, bar, stepIndex);
      return;
    }
    // A rapid double-click still produces a single undoable edit.
    const spot = `${lane.key}:${bar}:${stepIndex}`;
    if (event.detail >= 2 && toggledBy === spot) return;
    toggledBy = event.detail === 0 ? null : spot;
    setSelection(null);
    select(cell, lane, bar, stepIndex);
    toggle(lane, bar, stepIndex, event);
  }

  /** Sets, clears or changes one tile: what a click or Enter with these keys does. */
  function toggle(lane: Lane, bar: number, stepIndex: number, keys: { shiftKey: boolean; altKey: boolean }): void {
    const cell = layouts()[bar]?.cells[stepIndex];
    if (!cell) return;
    const area = areaAt(lane, bar, stepIndex);
    const kind = kindOf(keys);
    const loud = level();
    // The song decides whether that enters or clears a hit, not what the tile shows.
    void send(() => {
      const t = tilesOf(area)[0];
      return t ? tileChanges(opFor(kind, t.hits), t.lane, t.bar, t.cell, t.hits, loud) : [];
    }, { bar, ticks: cell.start });
  }

  /** A point on screen in px from the canvas's top left. */
  function canvasPoint(x: number, y: number): { x: number; y: number } {
    const canvas = dom.scroller.firstElementChild as HTMLElement;
    const box = canvas.getBoundingClientRect();
    const zoom = box.width / canvas.offsetWidth || 1;
    return { x: (x - box.left) / zoom, y: (y - box.top) / zoom };
  }
  /** The tile at a point of the canvas, or null (a group's band, past the song). */
  function spotAt(p: { x: number; y: number }): Spot | null {
    const row = laneTops().findIndex((top) => p.y - RULER >= top && p.y - RULER < top + ROW);
    const x = p.x - HEAD;
    const next = geometry().left.findIndex((left) => left > x);
    const bar = (next < 0 ? geometry().left.length : next) - 1;
    const layout = layouts()[bar];
    const cell = layout ? cellAt(layout, ((x - geometry().left[bar]!) / quarterW()) * QUARTER) : -1;
    return row < 0 || cell < 0 ? null : { row, at: toAt(bar, cell) };
  }

  /** The lines and lanes a stroke runs over, on the canvas. */
  function ground() {
    const lines = layouts().flatMap((layout, bar) =>
      layout.cells.map((c, step) => ({ x: HEAD + geometry().left[bar]! + (c.start / QUARTER) * quarterW(), at: toAt(bar, step), end: c.length })));
    const last = lines.at(-1);
    if (last) lines.push({ x: last.x + (last.end / QUARTER) * quarterW(), at: -1, end: 0 });
    return { lines, tops: laneTops().map((top) => RULER + top), height: ROW };
  }

  /** Follows the pointer until it is let go (`end`) or Esc takes the drag back (`cancel`). */
  function follow(on: { move: (e: PointerEvent) => void; end: () => void; cancel: () => void }): void {
    const doc = dom.root.ownerDocument;
    const stop = () => {
      doc.removeEventListener("pointermove", on.move);
      doc.removeEventListener("pointerup", up);
      doc.removeEventListener("pointercancel", cancel);
      gesture = null;
      setDragging(false);
    };
    const up = () => {
      stop();
      on.end();
    };
    const cancel = () => {
      stop();
      on.cancel();
    };
    doc.addEventListener("pointermove", on.move);
    doc.addEventListener("pointerup", up);
    doc.addEventListener("pointercancel", cancel);
    gesture = { cancel };
    setDragging(true);
  }
  /** Past the grid's edges (or over the lane names or the ruler) the view scrolls along.
   * Answers the point within the view, on the canvas. */
  function scrollAlong(e: PointerEvent): { x: number; y: number } {
    const box = dom.scroller.getBoundingClientRect();
    const zoom = box.width / dom.scroller.offsetWidth || 1;
    const left = box.left + HEAD * zoom;
    const top = box.top + RULER * zoom;
    if (e.clientX > box.right) dom.scroller.scrollLeft += 18;
    else if (e.clientX < left) dom.scroller.scrollLeft -= 18;
    if (e.clientY > box.bottom) dom.scroller.scrollTop += 10;
    else if (e.clientY < top) dom.scroller.scrollTop -= 10;
    return canvasPoint(Math.min(Math.max(e.clientX, left), box.right - 1), Math.min(Math.max(e.clientY, top), box.bottom - 1));
  }

  /** A press on the canvas. A press without a drag is a click (press()), except in Paint, where
   * the stroke starts at once. */
  function onPress(event: PointerEvent): void {
    const cell = (event.target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell");
    if (event.button !== 0 || !cell || gesture) return;
    const from = spotOf(cell);
    if (!from) return;
    presses++;
    const info = (pressed = { cell, before: active(), done: false });
    const how: Mode = mode();
    if (how === "paint") startStroke(event, from, cell, info);
    else if (event.altKey && startVelocity(event, from, info)) return;
    else if (inSelection(from) && !event.shiftKey && startMove(event, from, info)) return;
    else startSelect(from, info);
  }

  /** Whether the pointer is over the selection, where a drag moves it ("move"), or a drag moves
   * or copies it now. */
  const [grab, setGrab] = createSignal<"move" | "moving" | "copying" | undefined>();
  function onOver(event: PointerEvent): void {
    if (gesture) return;
    const cell = event.type === "pointerleave" ? null : (event.target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell");
    const spot = cell && mode() !== "paint" ? spotOf(cell) : null;
    setGrab(spot && inSelection(spot) ? "move" : undefined);
  }

  /** A drag that starts in the selection moves its hits, with Ctrl (pressed at any time) a copy
   * of them. Answers false if it holds none. */
  function startMove(event: PointerEvent, from: Spot, info: { done: boolean }): boolean {
    const box = selected()!;
    if (hitsIn(box).length === 0) return false;
    const doc = dom.root.ownerDocument;
    let taken: ReturnType<typeof take> = null;
    let to = from;
    let copy = event.ctrlKey || event.metaKey;
    let shown = "";
    const update = () => {
      const next = `${to.row}:${to.at}:${copy}`;
      if (next === shown) return;
      shown = next;
      taken ??= take();
      setGrab(copy ? "copying" : "moving");
      const by = tileTicks(to.at).start - tileTicks(from.at).start;
      if (taken) moveNear(taken, to.row - from.row, atOf(Math.max(0, taken.start + by)), copy);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Control" && e.key !== "Meta") return;
      copy = e.type === "keydown";
      if (info.done) update();
    };
    doc.addEventListener("keydown", onKey, true);
    doc.addEventListener("keyup", onKey, true);
    const stop = () => {
      doc.removeEventListener("keydown", onKey, true);
      doc.removeEventListener("keyup", onKey, true);
      setGrab(undefined);
    };
    follow({
      move(e) {
        const at = spotAt(scrollAlong(e));
        if (!at || (!info.done && at.row === from.row && at.at === from.at)) return;
        info.done = true;
        to = at;
        copy = e.ctrlKey || e.metaKey;
        update();
      },
      end() {
        stop();
        taken?.focusAlong();
        void taken?.commit();
      },
      cancel() {
        stop();
        info.done = true;
        taken?.cancel();
      },
    });
    return true;
  }

  /** A drag of the selection's right edge repeats it up to the pointer. */
  function startRepeat(event: PointerEvent): void {
    if (event.button !== 0 || gesture) return;
    event.preventDefault();
    presses++;
    const taken = take();
    if (!taken) return;
    follow({
      move(e) {
        const x = scrollAlong(e).x;
        const at = spotAt({ x, y: RULER + laneTops()[taken.box.r0]! + 1 });
        if (at) taken.repeatTo(Math.max(taken.end, tileTicks(at.at).end));
      },
      end: () => void taken.commit(),
      cancel: taken.cancel,
    });
  }

  /** A drag to another tile selects from here to there. */
  function startSelect(from: Spot, info: { done: boolean }): void {
    const before = selection();
    follow({
      move(e) {
        const at = spotAt(scrollAlong(e));
        if (!at || (!info.done && at.row === from.row && at.at === from.at)) return;
        info.done = true;
        setSelection({ anchor: from, head: at });
      },
      end() {},
      cancel() {
        info.done = true;
        setSelection(before);
      },
    });
  }

  /** Paint: the first tile says what the stroke does (add, or clear when it starts on a hit),
   * every tile it takes (stroke.ts) gets that. */
  function startStroke(event: PointerEvent, from: Spot, cell: HTMLElement, info: { done: boolean }): void {
    info.done = true;
    setSelection(null);
    const list = lanes();
    const start = fromAt(from.at);
    select(cell, list[from.row]!, start.bar, start.step);
    const kind = kindOf(event);
    const loud = level();
    const view = preview();
    const stroke = createStroke(ground(), from, canvasPoint(event.clientX, event.clientY));
    // Kept by the tile: where it is in the song doesn't change with the stroke.
    const areas = new Map<string, Area>();
    const areaFor = (s: Spot): Area => {
      const key = `${s.row}:${s.at}`;
      const where = fromAt(s.at);
      const area = areas.get(key) ?? areaAt(list[s.row]!, where.bar, where.step);
      areas.set(key, area);
      return area;
    };
    let painted = [areaFor(from)];
    const plan = () => {
      const tiles = painted.flatMap((a) => tilesOf(a).slice(0, 1));
      const op = opFor(kind, tiles[0]?.hits ?? []);
      return tiles.flatMap((t) => tileChanges(op, t.lane, t.bar, t.cell, t.hits, loud));
    };
    view.show(plan);
    follow({
      move(e) {
        stroke.move(scrollAlong(e));
        const next = stroke.tiles().map(areaFor);
        if (next.length === painted.length && next.every((a, k) => a === painted[k])) return;
        painted = next;
        view.show(plan);
      },
      end: () => void view.commit({ bar: start.bar, ticks: layouts()[start.bar]?.cells[start.step]?.start ?? 0 }),
      cancel: view.cancel,
    });
  }

  /** Alt+drag up or down on a hit: louder or softer, the whole selection if the hit is in it.
   * Answers false without a hit there. */
  function startVelocity(event: PointerEvent, from: Spot, info: { done: boolean }): boolean {
    if (hitsIn(boxOf(from)).length === 0) return false;
    const area = areaOf(inSelection(from) ? selected()! : boxOf(from));
    let view: ReturnType<typeof preview> | null = null;
    follow({
      move(e) {
        const by = Math.trunc((event.clientY - e.clientY) / LEVEL_PX);
        if (!view && by === 0) return;
        info.done = true;
        view ??= preview();
        view.show(() => hitsOf(area).filter((h) => louder(h.dynamic, by) !== h.dynamic).map((h) => onHit(h, { dynamic: louder(h.dynamic, by) })));
      },
      end: () => void view?.commit(),
      cancel() {
        info.done = true;
        view?.cancel();
      },
    });
    return true;
  }

  /** Takes the drag under way back; false if there is none. */
  function cancelGesture(): boolean {
    if (!gesture) return false;
    gesture.cancel();
    return true;
  }

  return { press, toggle, onPress, onOver, grab, startRepeat, follow, cancelGesture, dragging, presses: () => presses };
}

export type PointerPart = ReturnType<typeof createPointer>;
