// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Writing hits: shown at once, sent to the engine, then read back. A gesture that goes on for a
// while (a stroke, turning the wheel) shows its changes as it goes and writes them once, as one
// undo step.

import { onCleanup, onMount } from "solid-js";
import { ProblemError } from "../bridge/api";
import { problemText } from "../editor";
import { asWarning } from "../messagestack";
import { api } from "./api";
import { type Change, type GridHit, applied, louder, onHit } from "./hits";
import { TICKS, cellAt } from "./model";
import type { StatePart } from "./state";
import type { CursorPart } from "./cursor";
import type { LoadingPart } from "./loading";

/** How long the velocity keys and the wheel may pause and still make one undo step. */
const NUDGE_MS = 350;

export function createWriting(ctx: StatePart & CursorPart & LoadingPart) {
  const { dom, grid, setGrid, track, step, layouts, beatKey, setSession, say, reload, hold, release, isHeld, cancelLater, cursorTo } = ctx;

  /** Writes the changes as one undo step; then the score's cursor goes to `cursor`. */
  function send(changes: Change[], cursor?: { bar: number; ticks: number }): Promise<void> {
    return (last = write(changes, cursor));
  }
  let last = Promise.resolve();
  /** Resolves once the latest write is read back. */
  const written = () => last;
  async function write(changes: Change[], cursor?: { bar: number; ticks: number }): Promise<void> {
    flush();
    const g = grid();
    const t = track();
    const list = changes.filter((c) => c.hit || c.lane.piece !== null);
    if (!api || !g || !t || list.length === 0) return;
    hold();
    // A hit in a triplet beat keeps the beat a triplet for the session, also once cleared.
    const triplets = list.flatMap((c): Array<[string, number]> => {
      const layout = layouts()[c.bar];
      const cell = layout?.cells[cellAt(layout, (c.index * c.step[0] * TICKS) / c.step[1])];
      const id = g.bars[c.bar]?.id;
      return id && cell && cell.division > 0 ? [[beatKey(id, cell.beat), cell.division]] : [];
    });
    setGrid(applied(g, list));
    if (triplets.length > 0) setSession(triplets);
    try {
      const hits = list.map(({ lane, bar, step, index, hit, span, voice }) => ({
        bar: g.bars[bar]!.id, step, index, hit, piece: lane.piece ?? 0, ...(span ? { span } : {}), ...(voice === undefined ? {} : { voice }), ...(lane.add !== null ? { addPiece: lane.add } : {}),
      }));
      // A single hit that can't be written says why; of several, the others are written.
      if (hits.length === 1) await api.setDrumHit({ track: t.id, ...hits[0]! });
      else await api.writeDrumHits({ track: t.id, step: step(), hits });
    } catch (error) {
      if (error instanceof ProblemError) say(problemText(error.problem, error.detail), asWarning);
    } finally {
      release();
    }
    // The grid's own edit is read back at once; edits elsewhere wait for typing to pause.
    cancelLater();
    await reload();
    if (cursor && !isHeld()) cursorTo(cursor.bar, cursor.ticks);
  }

  /** A gesture that goes on: `show` shows its changes so far, `commit` writes them, `cancel`
   * takes them back. */
  function preview() {
    flush();
    const before = grid();
    let changes: Change[] = [];
    hold();
    return {
      show(next: Change[]): void {
        changes = next;
        if (before) setGrid(applied(before, changes));
      },
      commit(cursor?: { bar: number; ticks: number }): void {
        release();
        if (changes.length > 0) void send(changes, cursor);
        else void reload();
      },
      cancel(): void {
        release();
        setGrid(before);
        void reload();
      },
    };
  }

  /** Louder and softer, turn by turn: written once they pause. */
  let burst: { view: ReturnType<typeof preview>; changes: Map<string, Change>; timer: ReturnType<typeof setTimeout> } | null = null;
  function nudge(hits: readonly GridHit[], by: number): void {
    const next = hits.filter((h) => louder(h.dynamic, by) !== h.dynamic);
    if (next.length === 0) return;
    if (!burst) burst = { view: preview(), changes: new Map(), timer: setTimeout(flush, NUDGE_MS) };
    clearTimeout(burst.timer);
    burst.timer = setTimeout(flush, NUDGE_MS);
    for (const h of next) burst.changes.set(`${h.bar}:${h.at.join("/")}:${h.piece}:${h.voice}`, onHit(h, { dynamic: louder(h.dynamic, by) }));
    burst.view.show([...burst.changes.values()]);
  }
  /** Writes the velocity changes that are still waiting. */
  function flush(): void {
    const b = burst;
    if (!b) return;
    burst = null;
    clearTimeout(b.timer);
    b.view.commit();
  }
  // What the user does next, wherever the focus is, comes after the velocity they see: an undo
  // takes the turn of the wheel back, not the edit before it.
  const onNext = (event: Event) => {
    const key = event instanceof KeyboardEvent ? event.key : "";
    // A held Alt repeats on Windows while the wheel turns.
    if (!["PageUp", "PageDown", "Alt", "AltGraph", "Control", "Meta", "Shift"].includes(key)) flush();
  };
  onMount(() => {
    const doc = dom.root.ownerDocument;
    doc.addEventListener("keydown", onNext, true);
    doc.addEventListener("pointerdown", onNext, true);
    onCleanup(() => {
      doc.removeEventListener("keydown", onNext, true);
      doc.removeEventListener("pointerdown", onNext, true);
      flush();
    });
  });

  return { send, written, preview, nudge, flush };
}

export type WritingPart = ReturnType<typeof createWriting>;
