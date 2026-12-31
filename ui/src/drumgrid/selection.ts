// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The selection of tiles (a box over lanes and steps), copying, clearing and pasting it, and the
// tab stop and focus of the tiles.

import { createEffect, createMemo, createSignal, on } from "solid-js";
import type { DynamicName } from "../bridge/api";
import { m } from "../i18n";
import { type Change, type Hit, clearTile, kindOf, onHit, onTile, opFor, pieceOf, tileChanges } from "./hits";
import { type Selection, type Shown, followed } from "./follow";
import { HEAD, type Lane, ROW, RULER, STEP_W, type Spot, cellAt, isPlain, tickOf } from "./model";
import type { StatePart } from "./state";
import type { TilesPart } from "./tiles";
import type { CursorPart } from "./cursor";
import type { LanesPart } from "./lanes";
import { type Area, type AreaPart, type Box, boxOf } from "./area";
import type { WritingPart } from "./writing";
import { asDone } from "../messagestack";

/** What Ctrl+C / Ctrl+X in the grid copied: the sounds of the selected lanes (top to bottom),
 * the width in ticks, and the hits by row and offset in ticks (so a paste works on any step
 * size and over triplet beats). Kept for the session, across tracks and songs. */
interface Clip {
  track: string;
  rows: Array<{ key: string; name: string; midi: number }>;
  width: number;
  hits: Array<{ row: number; offset: number; hit: Hit }>;
}
/** The latest copy. A paste takes the one there is when it is asked for; what a copy holds is known
 * for sure once the song has answered, and a later copy is another one. */
let copied: { clip: Clip | null } = { clip: null };

export function createSelection(ctx: StatePart & TilesPart & CursorPart & LanesPart & AreaPart & WritingPart) {
  const {
    dom, props, stepId, grid, active, setActive, shown, track, layouts, level,
    setLevel, visibleBars, tileAt, hitAt, lanes, laneTops, cellX, reveal, send,
    stepStarts, tileTicks, atOf, toAt, fromAt, areaOf, spanOf, tilesOf, hitsOf, live,
  } = ctx;

  /** The selection: from where it started (anchor) to where it ends (head), both included. */
  const [selection, setSelected] = createSignal<Selection | null>(null);
  /** Counts the selections made (not those that follow their lanes). */
  let made = 0;
  function setSelection(next: Selection | null): void {
    made++;
    setSelected(next);
  }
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
  // Another track or step size: the selection doesn't carry over. A memo: the song's update after
  // an edit names the same track again, and the selection stays.
  const showing = createMemo(() => `${shown()}|${stepId()}`);
  createEffect(on(showing, () => setSelection(null), { defer: true }));
  // Lanes that move, bars that come or go: the selection stays on its sounds and its time.
  createEffect(
    on([lanes, layouts], ([list, now], _, old?: Shown): Shown => {
      const next = { lanes: list, bars: grid()?.bars ?? [], layouts: now };
      const sel = selection();
      if (!sel || !old) return next;
      const to = followed(sel, old, next);
      const same = to && [[to.anchor, sel.anchor], [to.head, sel.head]].every(([a, b]) => a!.row === b!.row && a!.at === b!.at);
      if (!same) setSelected(to);
      return next;
    }),
  );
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

  const inSelection = (s: Spot) => {
    const box = selected();
    return box !== null && s.row >= box.r0 && s.row <= box.r1 && s.at >= box.a0 && s.at <= box.a1;
  };

  /** The hits in the selection (or the focused cell): their lane row, tile through the song
   * and time through the song (ticks). */
  function hitsIn(box: Box) {
    const rowOf = new Map(lanes().map((l, row) => [pieceOf(l), row] as const));
    return (grid()?.hits ?? []).flatMap((h) => {
      const row = rowOf.get(h.piece);
      const layout = layouts()[h.bar];
      const cell = layout ? cellAt(layout, tickOf(h)) : -1;
      if (row === undefined || cell < 0) return [];
      const at = toAt(h.bar, cell);
      const ticks = (stepStarts().ticks[h.bar] ?? 0) + tickOf(h);
      return row >= box.r0 && row <= box.r1 && at >= box.a0 && at <= box.a1 ? [{ ...h, row, tile: at, ticks }] : [];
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
    return row < 0 ? null : boxOf({ row, at });
  }

  /** The selection, else the focused cell, as an area. */
  function currentArea(): Area | null {
    const box = currentBox();
    return box && areaOf(box);
  }

  /** Copies the selection (or the focused tile); `cut` clears it then. Copying changes nothing, but
   * goes the way of the edits: what is copied is what the song has (#901). */
  async function copy(cut = false): Promise<void> {
    const area = currentArea();
    if (!area) return;
    const mine: typeof copied = { clip: null };
    copied = mine;
    await send(() => {
      mine.clip = taken(area) ?? mine.clip;
      return cut ? cleared(area) : [];
    });
    if (mine.clip) props.app.actions.showMessage(m.drumGridCopied({ n: mine.clip.hits.length }), asDone);
  }
  /** What an area holds, to copy it. */
  function taken(area: Area): Clip | null {
    const t = track();
    const g = grid();
    const span = spanOf(area);
    if (!t || !g || !span) return null;
    const list = area.lanes.map(live);
    return {
      track: t.id,
      width: area.to - area.from,
      // The kit's own name for the sound (a new sound's title is a sentence).
      rows: list.map((l) => ({ key: l.key, name: l.piece === null ? l.title.replace(/^.*: /, "") : g.pieces[l.piece]!.name, midi: l.midi })),
      hits: hitsOf(area).map((h) => ({ row: h.row, offset: h.ticks - span.from, hit: { dynamic: h.dynamic, accent: h.accent, ghost: h.ghost } })),
    };
  }

  /** The change that sets a tile through the song to `hit`, or clears it. */
  function tileChange(lane: Lane, at: number, hit: Hit | null): Change[] {
    const where = fromAt(at);
    const cell = layouts()[where.bar]?.cells[where.step];
    if (!cell) return [];
    return [hit ? onTile(lane, where.bar, cell, hit) : clearTile(lane, where.bar, cell)];
  }

  /** The changes that clear an area: every note under its tiles. */
  const cleared = (area: Area): Change[] => tilesOf(area).flatMap((t) => (t.hits.length > 0 ? [clearTile(t.lane, t.bar, t.cell)] : []));
  /** Clears the hits of the selection (or the focused cell). */
  function clearSelected(): void {
    const area = currentArea();
    if (area) void send(() => cleared(area));
  }

  /** Enter on a selection: fills its empty tiles. With Shift or Alt its hits become accents or
   * ghost notes (or normal again), the empty tiles only when it holds no hit. `every`: only each
   * so-many-th tile, from the selection's left edge. */
  function fillSelected(keys: { shiftKey: boolean; altKey: boolean }, every = 1): void {
    const box = selected();
    if (!box) return;
    const area = areaOf(box);
    const kind = kindOf(keys);
    const loud = level();
    void send(() => {
      const tiles = tilesOf(area);
      const all = tiles.flatMap((t) => t.hits);
      const op = kind === "plain" ? "add" : opFor(kind, all);
      return tiles
        .filter((t) => (t.at - tiles[0]!.at) % every === 0 && (op === "add" || t.hits.length > 0 || all.length === 0))
        .flatMap((t) => tileChanges(op, t.lane, t.bar, t.cell, t.hits, loud));
    });
  }

  /** The level of new hits; the selection's hits (else the focused tile's, with `focused`) get
   * it too. */
  function chooseLevel(next: DynamicName, focused = false): void {
    setLevel(next);
    const box = focused ? currentBox() : selected();
    if (!box) return;
    const area = areaOf(box);
    void send(() => hitsOf(area).filter((h) => h.dynamic !== next).map((h) => onHit(h, { dynamic: next })));
  }

  /** Pastes what was copied at the selection's top left (or the focused cell): over the same
   * sounds, or, when one lane was copied, over the lane pasted on. The area pasted over is
   * replaced. Each hit goes onto the tile its time falls in (on the tile's start), so another
   * step size or a triplet beat takes it as its grid has it. */
  async function paste(): Promise<void> {
    const area = currentArea();
    const t = track();
    if (!area || !t) return;
    const from = copied;
    if (!from.clip) {
      props.app.actions.showMessage(m.drumGridNothingCopied());
      return;
    }
    /** The rows and the last tile pasted over. */
    let rowsHit: number[] = [];
    let first = 0;
    let last = 0;
    const plan = () => {
      const g = grid()!;
      const c = from.clip!;
      const span = spanOf(area);
      rowsHit = [];
      if (!span) return [];
      first = atOf(span.from);
      const list = lanes();
      const base = tileTicks(first).start;
      /** The lane each copied row goes to. */
      const target = (row: number): Lane | null => {
        if (c.rows.length === 1) return live(area.lanes[0]!);
        const r = c.rows[row]!;
        if (c.track === t.id) {
          const same = list.find((l) => l.key === r.key && l.midi === r.midi);
          if (same) return same;
        }
        const byName = list.find((l) => l.piece !== null && g.pieces[l.piece].name === r.name && g.pieces[l.piece].midi === r.midi);
        if (byName) return byName;
        const piece = g.pieces.find((p) => p.name === r.name && p.midi === r.midi) ?? g.pieces.find((p) => p.midi === r.midi && isPlain(p.name));
        if (piece) return { key: `p${piece.index}`, label: piece.name, title: piece.name, piece: piece.index, midi: piece.midi, group: piece.group, add: null, removable: false };
        const sound = g.more.find((p) => p.midi === r.midi);
        return list.find((l) => l.add === r.midi) ?? (sound ? { key: `m${r.midi}`, label: "", title: "", piece: null, midi: r.midi, group: sound.group, add: r.midi, removable: false } : null);
      };
      const writes: Change[] = [];
      last = first;
      for (let row = 0; row < c.rows.length; row++) {
        const lane = target(row);
        if (!lane) continue;
        const laneRow = list.findIndex((l) => l.key === lane.key);
        if (laneRow >= 0) rowsHit.push(laneRow);
        const hits = c.hits.filter((h) => h.row === row);
        for (let at = first; at < stepStarts().total; at++) {
          const tile = tileTicks(at);
          if (tile.start - base >= c.width - 1e-9) break;
          last = Math.max(last, at);
          const want = hits.find((h) => h.offset >= tile.start - base - 1e-9 && h.offset < tile.end - base - 1e-9) ?? null;
          const where = fromAt(at);
          const there = tileAt(lane, where.bar, where.step);
          // What is there already stays: pasting a selection over itself changes nothing.
          const same = want && there?.length === 1 && hitAt(lane, where.bar, where.step);
          if (same && same.dynamic === want.hit.dynamic && same.accent === want.hit.accent && same.ghost === want.hit.ghost) continue;
          if (there) writes.push(...tileChange(lane, at, null));
          if (want) writes.push(...tileChange(lane, at, want.hit));
        }
      }
      return writes;
    };
    await send(plan);
    // The pasted area is selected.
    if (rowsHit.length > 0) setSelection({ anchor: { row: Math.min(...rowsHit), at: first }, head: { row: Math.max(...rowsHit), at: last } });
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

  /** Gives the keys back to the grid (after a menu) without scrolling it: to the focused tile, or
   * the grid itself if that is out of view. */
  function focusBack(): void {
    const t = tabStop();
    const cell = t && dom.root.querySelector<HTMLElement>(`.drumgrid-cell[data-lane="${t.lane}"][data-bar="${t.bar}"][data-step="${t.step}"]`);
    (cell ?? dom.scroller).focus({ preventScroll: true });
  }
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
    stepStarts, tileTicks, atOf, toAt, fromAt, selection, setSelection, selected, inSelection, selectionBox, spotOf, hitsIn, currentBox, currentArea, copy,
    fillSelected, chooseLevel, clearSelected, paste, tabStop, isTabStop, focusCell, focusBack, selectionsMade: () => made,
  };
}

export type SelectionPart = ReturnType<typeof createSelection> & AreaPart;
