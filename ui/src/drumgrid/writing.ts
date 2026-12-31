// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Writing hits. A gesture says what it does as a plan: a function that works the changes out from
// the grid. It is worked out on the grid shown, to show the changes at once, and sent with that
// grid's revision; if the song has changed since (an undo the grid doesn't show yet), the engine
// refuses it, and the plan is worked out again on the song as it is (issue #901). Then the grid is
// read back. A gesture that goes on for a while (a stroke, turning the wheel) shows its changes as it goes and writes them once, as one
// undo step.

import { batch, onCleanup, onMount } from "solid-js";
import { type DrumGridSet, type DrumGridWrite, type DrumGrid as Grid, type DynamicName, ProblemError, SONG_CHANGED } from "../bridge/api";
import { problemText } from "../editor";
import { asWarning } from "../messagestack";
import { api } from "./api";
import { type Change, GUESS, applied, louder, onHit } from "./hits";
import type { Area, AreaPart } from "./area";
import { hitId } from "./moves";
import { TICKS, cellAt } from "./model";
import type { StatePart } from "./state";
import type { CursorPart } from "./cursor";
import type { LoadingPart } from "./loading";

/** How long the velocity keys and the wheel may pause and still make one undo step. */
const NUDGE_MS = 350;
/** How often a change is worked out before it is given up: the song changes under it only when
 * something else than this window edits it. */
const TRIES = 5;

/** What a gesture changes, worked out from the grid as it is when it is asked; null: not possible
 * there. It may be asked more than once. */
export type Plan = () => Change[] | null;

export function createWriting(ctx: StatePart & CursorPart & LoadingPart & AreaPart) {
  const { dom, grid, setGrid, track, step, layouts, beatKey, setSession, say, reload, hold, release, isHeld, cancelLater, cursorTo, hitsOf } = ctx;

  /** What `work` answers with `on` as the grid, whatever is shown. */
  function workedOut<T>(on: Grid, work: () => T): T {
    return batch(() => {
      const was = grid();
      setGrid(on);
      try {
        return work();
      } finally {
        setGrid(was);
      }
    });
  }
  const read = (id: string) => api!.drumGrid({ track: id, firstBar: 0, bars: 1_000_000, step: step() });
  /** Counts the gestures: only the newest shows its changes. */
  let newest = 0;
  /** The one way a change gets into the song. `make` works it out on a grid: on `from`, and again
   * on the song's own as long as the song has changed since. `done` runs before the next edit. */
  async function change(from: Grid, make: (now: Grid) => DrumGridSet | DrumGridWrite, done: () => void): Promise<void> {
    const id = track()?.id;
    if (!api || !id) return;
    await api.editDrumHits(async (write) => {
      let now = from;
      for (let k = 0; k < TRIES; k++) {
        if (now.revision === GUESS) now = await read(id);
        if (await write(make(now))) return done();
        now = { ...now, revision: GUESS };
      }
      throw new ProblemError(SONG_CHANGED, "");
    });
  }

  /** Resolves once the grid shows the song after the edits under way. */
  async function caughtUp(): Promise<void> {
    const id = track()?.id;
    if (!api || !id) return;
    await api.editDrumHits(async () => {
      const now = await read(id);
      if (!isHeld()) setGrid(now);
    }).catch(() => undefined);
  }

  /** Writes what `plan` changes as one undo step; then the score's cursor goes to `cursor`.
   * `whole`: if one hit can't be written, none is. Answers whether something was written. */
  async function send(plan: Plan, cursor?: { bar: number; ticks: number }, whole = false): Promise<boolean> {
    flush();
    const g = grid();
    const t = track();
    if (!api || !g || !t) return false;
    const mine = ++newest;
    const cursorBar = cursor && g.bars[cursor.bar]?.id;
    let list: Change[] = [];
    let triplets: Array<[string, number]> = [];
    let seen = layouts();
    const work = (now: Grid) => {
      seen = layouts();
      const after = workedOut(now, () => {
        list = (plan() ?? []).filter((c) => c.hit || c.lane.piece !== null);
        // A hit in a triplet beat keeps the beat a triplet for the session, also once cleared.
        triplets = list.flatMap((c): Array<[string, number]> => {
          const layout = layouts()[c.bar];
          const cell = layout?.cells[cellAt(layout, (c.index * c.step[0] * TICKS) / c.step[1])];
          const id = now.bars[c.bar]?.id;
          return id && cell && cell.division > 0 ? [[beatKey(id, cell.beat), cell.division]] : [];
        });
        return applied(now, list);
      });
      // Not over what a later gesture shows by now.
      if (mine === newest) setGrid(after);
    };
    hold();
    work(g);
    let ok = true;
    try {
      await change(g, (now) => {
        // Also when a beat was switched to a triplet for the session meanwhile.
        if (now !== g || layouts() !== seen) work(now);
        const hits = list.map(({ lane, bar, step, index, hit, span, voice, from }) => ({
          bar: now.bars[bar]!.id, step, index, hit, piece: lane.piece ?? 0, midi: now.pieces[lane.piece ?? -1]?.midi ?? null, ...(span ? { span } : {}), ...(voice === undefined ? {} : { voice }), ...(lane.add !== null ? { addPiece: lane.add } : {}),
          ...(from ? { from: { ...from, bar: now.bars[from.bar]!.id } } : {}),
        }));
        const to = { track: t.id, revision: now.revision };
        // A single hit that can't be written says why; of several, the others are written.
        return hits.length === 1 && !whole ? { ...to, ...hits[0]! } : { ...to, step: step(), hits, whole };
      }, () => {
        if (triplets.length > 0) setSession(triplets);
      });
    } catch (error) {
      ok = false;
      if (error instanceof ProblemError) say(problemText(error.problem, error.detail), asWarning);
    } finally {
      release();
    }
    // The grid's own edit is read back at once; edits elsewhere wait for typing to pause.
    cancelLater();
    await reload();
    const bar = grid()?.bars.findIndex((b) => b.id === cursorBar) ?? -1;
    if (cursor && bar >= 0 && list.length > 0 && !isHeld()) cursorTo(bar, cursor.ticks);
    return ok && list.length > 0;
  }

  /** A gesture that goes on: `show` shows its changes so far, `commit` writes them, `cancel`
   * takes them back. */
  function preview() {
    flush();
    const before = grid();
    newest++;
    let plan: Plan | null = null;
    hold();
    return {
      /** Answers the changes shown; null if there is no room for them. */
      show(next: Plan): Change[] | null {
        if (!before) return null;
        plan = next;
        const changes = workedOut(before, next);
        setGrid(applied(before, changes ?? []));
        return changes;
      },
      async commit(cursor?: { bar: number; ticks: number }, whole = false): Promise<boolean> {
        release();
        // Written over what was there before: the preview's own hits aren't there twice.
        setGrid(before);
        if (plan) return send(plan, cursor, whole);
        await reload();
        return false;
      },
      cancel(): void {
        release();
        setGrid(before);
        void reload();
      },
    };
  }

  /** Louder and softer, turn by turn: written once they pause. */
  let burst: { view: ReturnType<typeof preview>; turns: Array<{ area: Area; by: number }>; timer: ReturnType<typeof setTimeout> } | null = null;
  function nudge(area: Area, by: number): void {
    if (!burst) burst = { view: preview(), turns: [], timer: setTimeout(flush, NUDGE_MS) };
    clearTimeout(burst.timer);
    burst.timer = setTimeout(flush, NUDGE_MS);
    const { turns, view } = burst;
    turns.push({ area, by });
    view.show(() => {
      // One turn after the other: a hit at the loudest level goes down with the next turn back.
      const levels = new Map<string, DynamicName>();
      const hits = turns.flatMap((t) => hitsOf(t.area).map((h) => {
        levels.set(hitId(h), louder(levels.get(hitId(h)) ?? h.dynamic, t.by));
        return h;
      }));
      const each = new Map(hits.map((h) => [hitId(h), h] as const));
      return [...each].flatMap(([id, h]) => (levels.get(id) === h.dynamic ? [] : [onHit(h, { dynamic: levels.get(id)! })]));
    });
  }
  /** Writes the velocity changes that are still waiting. */
  function flush(): void {
    const b = burst;
    if (!b) return;
    burst = null;
    clearTimeout(b.timer);
    void b.view.commit();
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

  return { send, change, workedOut, caughtUp, preview, nudge, flush };
}

export type WritingPart = ReturnType<typeof createWriting>;
