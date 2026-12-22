// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The selection of tiles (a box over lanes and steps), copying, clearing and pasting it, and the
// tab stop and focus of the tiles.

import { createEffect, createMemo, createSignal, on } from "solid-js";
import { type DynamicName, ProblemError } from "../bridge/api";
import { problemText } from "../editor";
import { m } from "../i18n";
import { api } from "./api";
import { HEAD, type Lane, ROW, RULER, STEP_W, type Spot, TICKS, cellAt, isPlain, tickOf } from "./model";
import type { StatePart } from "./state";
import type { TilesPart } from "./tiles";
import type { CursorPart } from "./cursor";
import type { LoadingPart } from "./loading";
import type { LanesPart } from "./lanes";
import { asDone, asWarning } from "../messagestack";

/** What Ctrl+C / Ctrl+X in the grid copied: the sounds of the selected lanes (top to bottom),
 * the width in ticks, and the hits by row and offset in ticks (so a paste works on any step
 * size and over triplet beats). Kept for the session, across tracks and songs. */
interface Clip {
  track: string;
  rows: Array<{ key: string; name: string; midi: number }>;
  width: number;
  hits: Array<{ row: number; offset: number; dynamic: DynamicName; accent: boolean }>;
}
let clip: Clip | null = null;

export function createSelection(ctx: StatePart & TilesPart & CursorPart & LoadingPart & LanesPart) {
  const {
    dom, props, stepId, grid, active, setActive, shown, track, step, beatKey, setSession, layouts, reload,
    visibleBars, tileAt, midiOf, lanes, laneTops, cellX, reveal, cancelLater,
  } = ctx;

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
  const toAt = (bar: number, stepIndex: number) => (stepStarts().starts[bar] ?? 0) + stepIndex;
  /** The bar and step of a step through the song. */
  function fromAt(at: number): { bar: number; step: number } {
    const starts = stepStarts().starts;
    let lo = 0;
    let hi = starts.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (starts[mid] <= at) lo = mid;
      else hi = mid - 1;
    }
    return { bar: lo, step: at - (starts[lo] ?? 0) };
  }

  /** The selection: from where it started (anchor) to where it ends (head), both included. */
  const [selection, setSelection] = createSignal<{ anchor: Spot; head: Spot } | null>(null);
  const selected = () => {
    const sel = selection();
    if (!sel) return null;
    const rows = Math.max(0, lanes().length - 1);
    return {
      r0: Math.min(Math.min(sel.anchor.row, sel.head.row), rows),
      r1: Math.min(Math.max(sel.anchor.row, sel.head.row), rows),
      a0: Math.min(sel.anchor.at, sel.head.at),
      a1: Math.max(sel.anchor.at, sel.head.at),
    };
  };
  // Another track or step size: the selection doesn't carry over.
  createEffect(on([shown, stepId], () => setSelection(null), { defer: true }));
  /** The selection's rectangle over the grid, in px from the canvas. */
  const selectionBox = () => {
    const box = selected();
    if (!box) return null;
    const first = fromAt(box.a0);
    const last = fromAt(box.a1);
    const end = layouts()[last.bar]?.cells[last.step];
    const left = HEAD + cellX(first.bar, first.step);
    return {
      left,
      width: HEAD + cellX(last.bar, last.step) + (end?.w ?? STEP_W) - left,
      top: RULER + (laneTops()[box.r0] ?? 0),
      height: (laneTops()[box.r1] ?? 0) + ROW - (laneTops()[box.r0] ?? 0),
    };
  };
  const spotOf = (cell: HTMLElement): Spot | null => {
    const row = lanes().findIndex((l) => l.key === cell.dataset.lane);
    return row < 0 ? null : { row, at: toAt(Number(cell.dataset.bar), Number(cell.dataset.step)) };
  };

  /** The hits in the selection (or the focused cell): their lane row, tile through the song
   * and time through the song (ticks). */
  function hitsIn(box: { r0: number; r1: number; a0: number; a1: number }) {
    const rowOf = new Map(lanes().map((l, row) => [l.piece, row] as const));
    return (grid()?.hits ?? []).flatMap((h) => {
      const row = rowOf.get(h.piece);
      const layout = layouts()[h.bar];
      const cell = layout ? cellAt(layout, tickOf(h)) : -1;
      if (row === undefined || cell < 0) return [];
      const at = toAt(h.bar, cell);
      const ticks = (stepStarts().ticks[h.bar] ?? 0) + tickOf(h);
      return row >= box.r0 && row <= box.r1 && at >= box.a0 && at <= box.a1 ? [{ ...h, row, at, ticks }] : [];
    });
  }
  /** The selection, else the focused cell, as a box. */
  function currentBox() {
    const box = selected();
    if (box) return box;
    const a = tabStop();
    if (!a) return null;
    const row = lanes().findIndex((l) => l.key === a.lane);
    const at = toAt(a.bar, a.step);
    return row < 0 ? null : { r0: row, r1: row, a0: at, a1: at };
  }

  function copy(): number {
    const box = currentBox();
    const t = track();
    const g = grid();
    if (!box || !t || !g) return 0;
    const list = lanes().slice(box.r0, box.r1 + 1);
    const hits = hitsIn(box);
    const base = tileTicks(box.a0).start;
    clip = {
      track: t.id,
      width: tileTicks(box.a1).end - base,
      rows: list.map((l) => ({ key: l.key, name: l.title.replace(/^.*: /, ""), midi: midiOf(l.key) })),
      hits: hits.map((h) => ({ row: h.row - box.r0, offset: h.ticks - base, dynamic: h.dynamic, accent: h.accent })),
    };
    // The kit's own name for the sound (a new sound's title is a sentence).
    clip.rows = clip.rows.map((r, k) => ({ ...r, name: list[k].piece !== null ? g.pieces[list[k].piece!].name : r.name }));
    props.app.actions.showMessage(m.drumGridCopied({ n: hits.length }), asDone);
    return hits.length;
  }

  /** Sends hits as one undo step, then shows the grid again. */
  async function writeAll(hits: Array<{ at: number; lane: Lane; hit: { dynamic: DynamicName; accent: boolean } | null }>): Promise<void> {
    const g = grid();
    const t = track();
    if (!api || !g || !t || hits.length === 0) return;
    const triplets: Array<[string, number]> = [];
    try {
      await api.writeDrumHits({
        track: t.id,
        step: step(),
        hits: hits.flatMap(({ at, lane, hit }) => {
          const where = fromAt(at);
          const cell = layouts()[where.bar]?.cells[where.step];
          if (!cell) return [];
          if (hit && cell.division > 0) triplets.push([beatKey(g.bars[where.bar].id, cell.beat), cell.division]);
          return [
            {
              bar: g.bars[where.bar].id,
              index: cell.index,
              step: cell.step,
              piece: lane.piece ?? 0,
              hit,
              ...(hit === null ? { span: [cell.length, TICKS] as [number, number] } : {}),
              ...(lane.add !== null ? { addPiece: lane.add } : {}),
            },
          ];
        }),
      });
      if (triplets.length > 0) setSession(triplets);
      cancelLater();
      await reload();
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail), asWarning);
    }
  }

  /** Clears the hits of the selection (or the focused cell): every note under its tiles. */
  function clearSelected(): void {
    const box = currentBox();
    if (!box) return;
    const list = lanes();
    const seen = new Set<string>();
    void writeAll(
      hitsIn(box).flatMap((h) => {
        const key = `${h.row}:${h.at}`;
        if (seen.has(key)) return [];
        seen.add(key);
        return [{ at: h.at, lane: list[h.row], hit: null }];
      }),
    );
  }

  /** Pastes what was copied at the selection's top left (or the focused cell): over the same
   * sounds, or, when one lane was copied, over the lane pasted on. The area pasted over is
   * replaced. Each hit goes onto the tile its time falls in (on the tile's start), so another
   * step size or a triplet beat takes it as its grid has it. */
  async function paste(): Promise<void> {
    const box = currentBox();
    const g = grid();
    const t = track();
    if (!box || !g || !t) return;
    if (!clip) {
      props.app.actions.showMessage(m.drumGridNothingCopied());
      return;
    }
    const c = clip;
    const list = lanes();
    const base = tileTicks(box.a0).start;
    /** The lane each copied row goes to. */
    const target = (row: number): Lane | null => {
      if (c.rows.length === 1) return list[box.r0] ?? null;
      const r = c.rows[row];
      if (c.track === t.id) {
        const same = list.find((l) => l.key === r.key);
        if (same) return same;
      }
      const byName = list.find((l) => l.piece !== null && g.pieces[l.piece].name === r.name && g.pieces[l.piece].midi === r.midi);
      if (byName) return byName;
      const piece = g.pieces.find((p) => p.name === r.name && p.midi === r.midi) ?? g.pieces.find((p) => p.midi === r.midi && isPlain(p.name));
      if (piece) return { key: `p${piece.index}`, label: piece.name, title: piece.name, piece: piece.index, midi: piece.midi, group: piece.group, add: null, removable: false };
      const sound = g.more.find((p) => p.midi === r.midi);
      return list.find((l) => l.add === r.midi) ?? (sound ? { key: `m${r.midi}`, label: "", title: "", piece: null, midi: r.midi, group: sound.group, add: r.midi, removable: false } : null);
    };
    const writes: Array<{ at: number; lane: Lane; hit: { dynamic: DynamicName; accent: boolean } | null }> = [];
    const rowsHit: number[] = [];
    let last = box.a0;
    for (let row = 0; row < c.rows.length; row++) {
      const lane = target(row);
      if (!lane) continue;
      const laneRow = list.findIndex((l) => l.key === lane.key);
      if (laneRow >= 0) rowsHit.push(laneRow);
      const hits = c.hits.filter((h) => h.row === row);
      for (let at = box.a0; at < stepStarts().total; at++) {
        const tile = tileTicks(at);
        if (tile.start - base >= c.width - 1e-9) break;
        last = Math.max(last, at);
        const want = hits.find((h) => h.offset >= tile.start - base - 1e-9 && h.offset < tile.end - base - 1e-9) ?? null;
        const where = fromAt(at);
        if (tileAt(lane, where.bar, where.step)) writes.push({ at, lane, hit: null });
        if (want) writes.push({ at, lane, hit: { dynamic: want.dynamic, accent: want.accent } });
      }
    }
    await writeAll(writes);
    // The pasted area is selected.
    if (rowsHit.length > 0) setSelection({ anchor: { row: Math.min(...rowsHit), at: box.a0 }, head: { row: Math.max(...rowsHit), at: last } });
  }

  /** The cell with the tab stop: the active one if it still exists, else the first in view. */
  const tabStop = createMemo(() => {
    const a = active();
    const g = grid();
    const list = lanes();
    if (!g || list.length === 0) return null;
    if (a && list.some((l) => l.key === a.lane) && g.bars[a.bar] && a.step < (layouts()[a.bar]?.cells.length ?? 0)) return a;
    return { lane: list[0].key, bar: visibleBars()[0] ?? 0, step: 0 };
  });
  const isTabStop = (lane: string, bar: number, stepIndex: number) => {
    const t = tabStop();
    return t !== null && t.lane === lane && t.bar === bar && t.step === stepIndex;
  };

  /** Focuses a cell, scrolling it into view first (only the bars in view are made). */
  function focusCell(lane: string, bar: number, stepIndex: number): void {
    setActive({ lane, bar, step: stepIndex });
    reveal(cellX(bar, stepIndex), STEP_W * 2);
    const find = () => dom.root.querySelector<HTMLElement>(`.drumgrid-cell[data-lane="${lane}"][data-bar="${bar}"][data-step="${stepIndex}"]`);
    // At once when the cell is made (fast keys then start from it), else once it is.
    const cell = find();
    if (cell) cell.focus();
    else requestAnimationFrame(() => find()?.focus());
  }

  return {
    stepStarts, toAt, fromAt, selection, setSelection, selected, selectionBox, spotOf, currentBox, copy,
    clearSelected, paste, tabStop, isTabStop, focusCell,
  };
}

export type SelectionPart = ReturnType<typeof createSelection>;
