// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The keyboard in the grid.

import { DYNAMIC_NAMES } from "../bridge/api";
import type { Mode } from "./hits";
import type { StatePart } from "./state";
import type { LanesPart } from "./lanes";
import type { WritingPart } from "./writing";
import type { SelectionPart } from "./selection";
import type { PointerPart } from "./pointer";
import type { TripletsPart } from "./triplets";

const MODE_KEYS: Record<string, Mode | undefined> = { v: "select", n: "single", p: "paint" };
/** A mode's key held longer than this is held, not tapped. */
const HOLD_MS = 400;

export function createKeys(ctx: StatePart & LanesPart & WritingPart & SelectionPart & PointerPart & TripletsPart) {
  const {
    dom, props, grid, mode, setMode, layouts, lanes, nudge, flush, toggle, cancelGesture, dragging, presses,
    stepStarts, toAt, selection, setSelection, selected, hitsIn, currentBox, fillSelected, chooseLevel, copy, clearSelected,
    paste, focusCell, toggleTriplet,
  } = ctx;

  /** A mode's key: a tap switches, holding it switches for as long as it is held. */
  function modeKey(event: KeyboardEvent, next: Mode): void {
    const before = mode();
    const pressesBefore = presses();
    const since = performance.now();
    const key = event.key.toLowerCase();
    const doc = dom.root.ownerDocument;
    setMode(next);
    const up = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== key) return;
      doc.removeEventListener("keyup", up, true);
      if (presses() > pressesBefore || performance.now() - since > HOLD_MS) setMode(before);
    };
    doc.addEventListener("keyup", up, true);
  }

  /** Bound on the panel's root itself (not delegated), so it runs before the dock's Escape
   * (which goes back to the score unless the event was used). */
  function onKeyDown(event: KeyboardEvent): void {
    const velocity = event.key === "PageUp" || event.key === "PageDown";
    // Any other key ends a turn of the velocity: undo then takes it back.
    if (!velocity) flush();
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      if (cancelGesture()) return;
      // The first Escape drops the selection, the next one goes back to the score.
      if (selection()) setSelection(null);
      else props.app.actions.focusScore();
      return;
    }
    // T: triplet beats (issue #338); not while typing in a field.
    const typing = (event.target as Element | null)?.closest?.("input, select, textarea");
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey && !typing;
    // While the pointer drags, only Esc does something.
    if (dragging() && !typing) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (plain && grid()) {
      const key = event.key.toLowerCase();
      const next = MODE_KEYS[key];
      const level = DYNAMIC_NAMES[Number(key) - 1];
      if (key === "t" || next || level) {
        event.preventDefault();
        event.stopPropagation();
        if (event.repeat) return;
        if (next) modeKey(event, next);
        else if (level) chooseLevel(level, true);
        else toggleTriplet();
        return;
      }
    }
    const cell = (event.target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell");
    const g = grid();
    if (!cell || !g) return;
    const command = event.ctrlKey || event.metaKey;
    const letter = event.key.toLowerCase();
    if ((command && !event.altKey && ["c", "x", "v", "a"].includes(letter)) || (!command && (event.key === "Delete" || event.key === "Backspace"))) {
      event.preventDefault();
      event.stopPropagation();
      if (letter === "c") copy();
      else if (letter === "x") {
        copy();
        clearSelected();
      } else if (letter === "v") void paste();
      else if (letter === "a") {
        const rows = lanes().length - 1;
        if (rows >= 0) setSelection({ anchor: { row: 0, at: 0 }, head: { row: rows, at: stepStarts().total - 1 } });
      } else clearSelected();
      return;
    }
    const laneKey = cell.dataset.lane!;
    const bar = Number(cell.dataset.bar);
    const stepIndex = Number(cell.dataset.step);
    const lane = lanes().find((l) => l.key === laneKey);
    if (!lane) return;
    // Enter (Shift: accent, Alt: ghost note) on the selection, else on the focused tile.
    if (event.key === "Enter" && !command) {
      event.preventDefault();
      event.stopPropagation();
      if (event.repeat) return;
      if (selected()) fillSelected(event);
      else toggle(lane, bar, stepIndex, event);
      return;
    }
    if (velocity) {
      event.preventDefault();
      event.stopPropagation();
      const box = currentBox();
      if (box) nudge(hitsIn(box), event.key === "PageUp" ? 1 : -1);
      return;
    }
    const list = lanes();
    const row = list.indexOf(lane);
    let next: { lane: string; bar: number; step: number } | null = null;
    if (event.key === "ArrowUp" && row > 0) next = { lane: list[row - 1].key, bar, step: stepIndex };
    else if (event.key === "ArrowDown" && row < list.length - 1) next = { lane: list[row + 1].key, bar, step: stepIndex };
    else if (event.key === "ArrowLeft") {
      if (stepIndex > 0) next = { lane: laneKey, bar, step: stepIndex - 1 };
      else if (bar > 0) next = { lane: laneKey, bar: bar - 1, step: (layouts()[bar - 1]?.cells.length ?? 1) - 1 };
    } else if (event.key === "ArrowRight") {
      if (stepIndex < (layouts()[bar]?.cells.length ?? 0) - 1) next = { lane: laneKey, bar, step: stepIndex + 1 };
      else if (bar < g.bars.length - 1) next = { lane: laneKey, bar: bar + 1, step: 0 };
    } else return;
    // The arrows move in the grid, not the score's cursor.
    event.preventDefault();
    event.stopPropagation();
    if (!next) return;
    // Shift+arrows select from where the selection started (or this cell) to the next cell.
    if (event.shiftKey) {
      const head = { row: list.findIndex((l) => l.key === next.lane), at: toAt(next.bar, next.step) };
      // A selection goes on from its end; from anywhere else a new one starts here.
      const sel = selection();
      const here = { row, at: toAt(bar, stepIndex) };
      const goesOn = sel && sel.head.row === here.row && sel.head.at === here.at;
      setSelection({ anchor: goesOn ? sel.anchor : here, head });
    } else setSelection(null);
    focusCell(next.lane, next.bar, next.step);
  }

  return { onKeyDown };
}

export type KeysPart = ReturnType<typeof createKeys>;
