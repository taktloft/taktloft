// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Triplet beats: which beats the command acts on, and switching them between straight and
// triplet.

import { createMemo } from "solid-js";
import { type DrumGrid as Grid, ProblemError } from "../bridge/api";
import { problemText } from "../editor";
import { m } from "../i18n";
import { asWarning } from "../messagestack";
import { api } from "./api";
import { QUARTER, TICKS, straightOf, tickOf } from "./model";
import type { StatePart } from "./state";
import type { LoadingPart } from "./loading";
import type { SelectionPart } from "./selection";
import type { WritingPart } from "./writing";

export function createTriplets(ctx: StatePart & LoadingPart & SelectionPart & WritingPart) {
  const {
    grid, active, track, step, beatKey, setSession, layouts, reload, toAt, fromAt, selection, setSelection,
    selected, currentBox, focusCell, say, cancelLater, change, workedOut,
  } = ctx;

  /** The beats the triplet command acts on: the selection's, else the focused tile's (bars in
   * eighths, 6/8 …, have none). */
  const targetBeats = createMemo((): Array<{ bar: number; beat: number }> => {
    const box = currentBox();
    if (!box) return [];
    const out: Array<{ bar: number; beat: number }> = [];
    const seen = new Set<string>();
    for (let at = box.a0; at <= box.a1; at++) {
      const where = fromAt(at);
      const layout = layouts()[where.bar];
      const cell = layout?.cells[where.step];
      if (!cell || layout.beats.length === 0) continue;
      const key = `${where.bar}:${cell.beat}`;
      if (seen.has(key)) continue;
      seen.add(key);
      out.push({ bar: where.bar, beat: cell.beat });
    }
    return out;
  });
  const beatView = (b: { bar: number; beat: number }) => layouts()[b.bar]?.beats[b.beat];
  /** How the target beats are divided, if alike (3, 6 or 0), else null. */
  const targetDivision = () => {
    const kinds = new Set(targetBeats().map((b) => beatView(b)?.division ?? 0));
    return kinds.size === 1 ? [...kinds][0] : null;
  };
  const hasTriplet = (beats: ReturnType<typeof targetBeats>) => beats.some((b) => (beatView(b)?.division ?? 0) > 0);
  const tripletPressed = () => hasTriplet(targetBeats());
  /** The target beats are triplets for this session only (still empty). */
  const sessionOnly = () => targetBeats().length > 0 && targetBeats().every((b) => beatView(b)?.session);
  /** The beats selected in the ruler's numbers. */
  const selectedBeats = createMemo(() => new Set(selection() ? targetBeats().map((b) => `${b.bar}:${b.beat}`) : []));

  /** Divides the target beats anew (3, 6, or straight: 0; "other": to eighth triplets, or back to
   * straight when one is a triplet), as one undo step. Beats with notes
   * are rewritten by the engine, their hits moved to the nearest new cell (refused where two
   * would land on one); an empty beat is only switched here. */
  async function switchBeats(to: number | "other"): Promise<void> {
    const g = grid();
    const t = track();
    if (!api || !g || !t) return;
    // By the bar's ID: bars can come or go before it (an undo).
    const asked = targetBeats().map((b) => ({ id: g.bars[b.bar]?.id, beat: b.beat }));
    if (asked.length === 0) return;
    let all: ReturnType<typeof targetBeats> = [];
    const sel = selected();
    const focused = active();
    const focusedBar = focused ? g.bars[focused.bar]?.id : undefined;
    const focusedBeat = focused ? layouts()[focused.bar]?.cells[focused.step]?.beat : undefined;
    const straight = straightOf(step()[1]);
    let list: typeof all = [];
    let division = 0;
    let moved = 0;
    let entries: Array<[string, number]> = [];
    // The song decides which beats are triplets now, and which hits move.
    const make = (now: Grid) => workedOut(now, () => {
      all = asked.flatMap(({ id, beat }) => {
        const bar = now.bars.findIndex((b) => b.id === id);
        return bar < 0 ? [] : [{ bar, beat }];
      });
      division = to === "other" ? (hasTriplet(all) ? 0 : 3) : to;
      list = all.filter((b) => beatView(b) && beatView(b)!.division !== division);
      entries = list.map((b) => [beatKey(now.bars[b.bar]!.id, b.beat), division]);
      const written = list.filter((b) => beatView(b)?.detected !== 0);
      // The hits that move to another cell (the engine moves them the same way).
      const unit = division ? QUARTER / division : TICKS / straight;
      moved = 0;
      for (const b of written) {
        const from = b.beat * QUARTER;
        for (const h of now.hits) {
          const offset = tickOf(h) - from;
          if (h.bar !== b.bar || offset < -1e-9 || offset >= QUARTER - 1e-9) continue;
          const k = Math.min(Math.max(Math.round(offset / unit), 0), QUARTER / unit - 1);
          if (Math.abs(k * unit - offset) > 1e-9) moved++;
        }
      }
      return {
        track: t.id,
        revision: now.revision,
        step: step(),
        hits: [],
        beats: written.map((b) => ({ bar: now.bars[b.bar]!.id, beat: b.beat, division, straight: [1, straight] as [number, number] })),
      };
    });
    try {
      await change(g, make, () => setSession(entries));
      if (list.length === 0) return;
      // The beats have other tiles now: the selection and the focus stay on the same beats.
      const first = all[0];
      const last = all[all.length - 1];
      if (sel) setSelection({ anchor: { row: sel.r0, at: toAt(first.bar, beatCells(first.bar, first.beat)[0]) }, head: { row: sel.r1, at: toAt(last.bar, beatCells(last.bar, last.beat)[1]) } });
      if (moved > 0) say(division ? m.drumGridMovedToTriplet({ n: moved }) : m.drumGridMovedToStraight({ n: moved }));
      cancelLater();
      await reload();
      // Not if the focus has gone on meanwhile.
      if (focused && active() === focused && focusedBeat !== undefined && grid()?.bars[focused.bar]?.id === focusedBar && list.some((b) => b.bar === focused.bar && b.beat === focusedBeat)) {
        focusCell(focused.lane, focused.bar, beatCells(focused.bar, focusedBeat)[0]);
      }
    } catch (error) {
      if (error instanceof ProblemError) say(problemText(error.problem, error.detail), asWarning);
    }
  }
  /** The first and last tile of a beat of a bar. */
  function beatCells(bar: number, beat: number): [number, number] {
    const cells = layouts()[bar]?.cells ?? [];
    const first = Math.max(0, cells.findIndex((c) => c.beat === beat));
    let last = first;
    while (cells[last + 1]?.beat === beat) last++;
    return [first, last];
  }
  /** `T`. */
  function toggleTriplet(): void {
    void switchBeats("other");
  }

  return {
    targetBeats, targetDivision, tripletPressed, sessionOnly, selectedBeats, switchBeats, beatCells,
    toggleTriplet,
  };
}

export type TripletsPart = ReturnType<typeof createTriplets>;
