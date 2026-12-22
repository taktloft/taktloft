// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Writing hits to the engine and the mouse on the tiles: clicks that set or clear a hit, and the
// drag that selects.

import { type DynamicName, ProblemError } from "../bridge/api";
import { problemText } from "../editor";
import { api } from "./api";
import { HEAD, type Lane, RULER, TICKS, louder } from "./model";
import type { StatePart } from "./state";
import type { TilesPart } from "./tiles";
import type { CursorPart } from "./cursor";
import type { LoadingPart } from "./loading";
import type { LanesPart } from "./lanes";
import type { SelectionPart } from "./selection";
import { asWarning } from "../messagestack";

export function createPointer(ctx: StatePart & TilesPart & CursorPart & LoadingPart & LanesPart & SelectionPart) {
  const {
    dom, props, grid, active, setActive, track, beatKey, setSession, layouts, reload, tileAt, hitAt, lanes,
    cursorTo, toAt, selection, setSelection, spotOf, cancelLater,
  } = ctx;

  /** Sets a hit on a tile (on its start, in its beat's division), or clears every note under
   * it. A hit in a triplet beat keeps the beat a triplet for the session, also once it is
   * cleared again. */
  async function write(lane: Lane, bar: number, stepIndex: number, hit: { dynamic: DynamicName; accent: boolean } | null) {
    const g = grid();
    const t = track();
    const cell = layouts()[bar]?.cells[stepIndex];
    if (!api || !g || !t || !cell) return;
    if (lane.piece === null && hit === null) return;
    try {
      await api.setDrumHit({
        track: t.id,
        bar: g.bars[bar].id,
        step: cell.step,
        index: cell.index,
        piece: lane.piece ?? 0,
        hit,
        ...(hit === null ? { span: [cell.length, TICKS] as [number, number] } : {}),
        ...(lane.add !== null ? { addPiece: lane.add } : {}),
      });
      if (cell.division > 0) setSession([[beatKey(g.bars[bar].id, cell.beat), cell.division]]);
      // The grid's own click shows at once; edits elsewhere wait for typing to pause.
      cancelLater();
      await reload();
      cursorTo(bar, cell.start);
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail), asWarning);
    }
  }

  /** What the press that starts a click found: whether its tile had the focus already, and
   * the tile focused before (where a Shift+click selects from). Set in startSelect(). */
  let pressed: { cell: HTMLElement; focused: boolean; before: { lane: string; bar: number; step: number } | null } | null = null;
  /** The tile ("lane:bar:step") whose hit the last click set or cleared: the further clicks of
   * a quick series on it leave it as it is. */
  let toggledBy: string | null = null;

  /** A click on a tile. The first click focuses it (and puts the score's cursor there); a click
   * on the focused tile sets or clears its hit (with Shift: a loud hit with an accent). Shift+click
   * on another tile selects from the focused tile (or where the selection started) to it.
   * Enter on the focused tile is a click on it. */
  function press(event: MouseEvent, lane: Lane, bar: number, stepIndex: number): void {
    // The click that ends a drag selects, it doesn't set a hit.
    if (dragged) {
      dragged = false;
      return;
    }
    const cell = event.currentTarget as HTMLElement;
    // A click from the keyboard (Enter, Space) comes without a press: its tile has the focus.
    const fromKeys = event.detail === 0;
    const info = !fromKeys && pressed?.cell === cell ? pressed : null;
    pressed = null;
    // A quick double-click sets or clears the hit once (issue #338, point 5): its second click
    // counts as a click on the focused tile, unless its first click already did that.
    const spot = `${lane.key}:${bar}:${stepIndex}`;
    const second = event.detail >= 2 && !event.shiftKey;
    if (second && toggledBy === spot) return;
    toggledBy = null;
    const focused = fromKeys || second || (info?.focused ?? false);
    if (!focused && event.shiftKey) {
      const list = lanes();
      const from = info?.before ?? active();
      const row = list.findIndex((l) => l.key === from?.lane);
      if (from && row >= 0) {
        const sel = selection();
        const anchor = sel?.anchor ?? { row, at: toAt(from.bar, from.step) };
        setSelection({ anchor, head: { row: list.indexOf(lane), at: toAt(bar, stepIndex) } });
        setActive({ lane: lane.key, bar, step: stepIndex });
        return;
      }
    }
    setSelection(null);
    setActive({ lane: lane.key, bar, step: stepIndex });
    if (!focused) {
      cursorTo(bar, layouts()[bar]?.cells[stepIndex]?.start ?? 0);
      return;
    }
    // A tile with notes under it is cleared, all of them (issue #338).
    const existing = tileAt(lane, bar, stepIndex);
    // Further clicks of the same quick series leave it as it is now.
    if (!fromKeys) toggledBy = spot;
    if (event.shiftKey) void write(lane, bar, stepIndex, { dynamic: "f", accent: true });
    else if (existing) void write(lane, bar, stepIndex, null);
    else void write(lane, bar, stepIndex, { dynamic: "mf", accent: false });
  }

  function louderBy(lane: Lane, bar: number, stepIndex: number, by: number): boolean {
    const existing = hitAt(lane, bar, stepIndex);
    if (!existing) return false;
    void write(lane, bar, stepIndex, { dynamic: louder(existing.dynamic, by), accent: existing.accent });
    return true;
  }

  /** Set while a drag selected: the click at its end then does nothing. */
  let dragged = false;
  /** A press on a cell: a drag from there to another cell selects them (the view scrolls along
   * at the edges); a press without a drag is a click (press()). */
  function startSelect(event: PointerEvent): void {
    const cell = (event.target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell");
    if (event.button !== 0 || !cell) return;
    const from = spotOf(cell);
    if (!from) return;
    // Before the press moves the focus: had this tile the focus, and which tile had it.
    const doc0 = dom.root.ownerDocument;
    pressed = { cell, focused: doc0.activeElement === cell, before: active() };
    // Shift+press is a Shift+click (select from the focused tile), not the start of a drag.
    if (event.shiftKey) return;
    dragged = false;
    const doc = dom.root.ownerDocument;
    let last = from;
    const move = (e: PointerEvent) => {
      const box = dom.scroller.getBoundingClientRect();
      const zoom = box.width / dom.scroller.offsetWidth || 1;
      // Past the grid's edges (or over the lane names or the ruler) the view scrolls along.
      if (e.clientX > box.right) dom.scroller.scrollLeft += 18;
      else if (e.clientX < box.left + HEAD * zoom) dom.scroller.scrollLeft -= 18;
      if (e.clientY > box.bottom) dom.scroller.scrollTop += 10;
      else if (e.clientY < box.top + RULER * zoom) dom.scroller.scrollTop -= 10;
      const under = doc.elementFromPoint(e.clientX, e.clientY)?.closest?.<HTMLElement>(".drumgrid-cell");
      const at = under ? spotOf(under) : null;
      if (at) last = at;
      if (last.row !== from.row || last.at !== from.at) {
        dragged = true;
        setSelection({ anchor: from, head: last });
      }
    };
    const end = () => {
      doc.removeEventListener("pointermove", move);
      doc.removeEventListener("pointerup", end);
      doc.removeEventListener("pointercancel", end);
      // A click only comes when the press and the release are on one element.
      if (dragged) setTimeout(() => (dragged = false), 0);
    };
    doc.addEventListener("pointermove", move);
    doc.addEventListener("pointerup", end);
    doc.addEventListener("pointercancel", end);
  }

  return { write, press, louderBy, startSelect };
}

export type PointerPart = ReturnType<typeof createPointer>;
