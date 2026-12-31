// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The keyboard in the grid.

import { DYNAMIC_NAMES } from "../bridge/api";
import type { Mode } from "./hits";
import { cellAt } from "./model";
import type { StatePart } from "./state";
import type { LanesPart } from "./lanes";
import type { WritingPart } from "./writing";
import type { SelectionPart } from "./selection";
import type { MovingPart } from "./moving";
import type { PointerPart } from "./pointer";
import type { ShapingPart } from "./shaping";
import type { TripletsPart } from "./triplets";

/** The arrow keys as steps: lanes, tiles. */
const ARROWS: Record<string, [number, number] | undefined> = {
  ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1],
};
/** The menus of the selection's bar. */
const BAR_KEYS: Record<string, "fill" | "shape" | undefined> = { f: "fill", d: "shape" };
const MODE_KEYS: Record<string, Mode | undefined> = { v: "select", n: "single", p: "paint" };
/** A mode's key held longer than this is held, not tapped. */
const HOLD_MS = 400;

export function createKeys(ctx: StatePart & LanesPart & WritingPart & SelectionPart & MovingPart & PointerPart & ShapingPart & TripletsPart) {
  const {
    dom, props, grid, mode, setMode, layouts, lanes, nudge, toggle, cancelGesture, dragging, presses,
    stepStarts, toAt, selection, setSelection, selected, hitsIn, currentBox, fillSelected, chooseLevel, copy, clearSelected,
    paste, focusCell, slide, cancelSlide, repeatOnce, groups, laneOf, toggleTriplet, setBarMenu, tabStop,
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
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      if (cancelGesture() || cancelSlide()) return;
      // The first Escape drops the selection, the next one goes back to the score.
      if (selection()) {
        // From the selection's bar, which goes with it, back to the tile.
        const inBar = (event.target as Element | null)?.closest?.(".drumgrid-selection-bar");
        const t = tabStop();
        setSelection(null);
        if (inBar && t) focusCell(t.lane, t.bar, t.step);
      } else props.app.actions.focusScore();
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
      const menu = selected() ? BAR_KEYS[key] : undefined;
      if (key === "t" || next || level || menu) {
        event.preventDefault();
        event.stopPropagation();
        if (event.repeat) return;
        if (next) modeKey(event, next);
        else if (menu) setBarMenu(menu);
        else if (level) chooseLevel(level, (event.target as Element | null)?.closest?.(".drumgrid-cell") != null);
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
    // Ctrl+D: the selection (or the focused hit) once more, right after itself.
    if (command && !event.altKey && !event.shiftKey && letter === "d") {
      event.preventDefault();
      event.stopPropagation();
      if (!event.repeat) repeatOnce();
      return;
    }
    // A drum's letter: its hit at the focused tile's time (Shift: accent, Alt: ghost note).
    // With Alt some keyboards type another character; the key is the same.
    const typed = /^[a-z]$/.test(letter) ? letter : event.altKey ? event.code.replace(/^Key/, "").toLowerCase() : "";
    const drum = command ? null : laneOf(typed);
    if (drum) {
      event.preventDefault();
      event.stopPropagation();
      if (!event.repeat) toggle(drum, bar, stepIndex, event);
      return;
    }
    const list = lanes();
    const row = list.indexOf(lane);
    const arrow = ARROWS[event.key];
    // Alt+arrows move the selection, or the focused hit.
    if (event.altKey && arrow) {
      event.preventDefault();
      event.stopPropagation();
      if (!command) slide(arrow[0], arrow[1]);
      return;
    }
    let next: { lane: string; bar: number; step: number } | null = null;
    if (command && arrow) {
      if (arrow[0] !== 0) {
        // By category: to the start of the next one, or of this one and then the one before.
        const firsts = groups().filter((x) => !x.collapsed && x.lanes.length > 0).map((x) => list.indexOf(x.lanes[0]!));
        const to = arrow[0] > 0 ? firsts.find((r) => r > row) : firsts.filter((r) => r < row).at(-1);
        if (to !== undefined) next = { lane: list[to]!.key, bar, step: stepIndex };
      } else {
        // By bar: to the same time in it, or its last tile if it is shorter.
        const to = layouts()[bar + arrow[1]];
        const same = to ? cellAt(to, layouts()[bar]?.cells[stepIndex]?.start ?? 0) : -1;
        if (to) next = { lane: laneKey, bar: bar + arrow[1], step: same < 0 ? to.cells.length - 1 : same };
      }
    } else if (event.key === "ArrowUp" && row > 0) next = { lane: list[row - 1].key, bar, step: stepIndex };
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
