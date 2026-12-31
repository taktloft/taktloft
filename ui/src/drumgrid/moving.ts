// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Moving, copying and repeating the selected hits (or the focused one) in the grid (issue #879):
// what the drag, the selection's edge, Alt+arrows and Ctrl+D share. The hits show where they
// will land; nothing is written until the gesture ends, and then as one undo step.

import { onCleanup, onMount } from "solid-js";
import { m } from "../i18n";
import { asWarning } from "../messagestack";
import { type Landing, landingChanges } from "./moves";
import type { StatePart } from "./state";
import type { TilesPart } from "./tiles";
import type { LoadingPart } from "./loading";
import type { LanesPart } from "./lanes";
import type { WritingPart } from "./writing";
import type { SelectionPart } from "./selection";
import type { Box } from "./area";

export function createMoving(ctx: StatePart & TilesPart & LoadingPart & LanesPart & WritingPart & SelectionPart) {
  const {
    dom, active, step, grid, layouts, say, keepLanes, lanes, preview, stepStarts, tileTicks, atOf, toAt, fromAt, selection,
    setSelection, selected, selectionsMade, hitsIn, currentBox, focusCell, areaOf, hitsOf, live, caughtUp,
  } = ctx;

  /** Counts the gestures: an older one's end leaves a newer one's lanes alone. */
  let latest = 0;

  /** Takes up the selection's hits, or the focused tile's; null without a hit. */
  function take() {
    const box = currentBox();
    if (!box || hitsIn(box).length === 0) return null;
    const area = areaOf(box);
    const mine = ++latest;
    const before = selection();
    const focus = active();
    const list = lanes();
    const start = tileTicks(box.a0).start;
    const end = tileTicks(box.a1).end;
    const songEnd = tileTicks(stepStarts().total - 1).end;
    const view = preview();
    keepLanes(true);
    let now: Box = box;
    /** Where the selection and the focus are then, in ticks: a triplet that lands gives its beat
     * other tiles. */
    let span = { from: start, to: end };
    let focused: { lane: string; bar: number; step: number; ticks: number } | null = null;
    /** Whether the last place asked for had no room for the hits. */
    let refused = false;
    /** Whether hits would move, and whether there was room when they were last worked out. */
    let moves = false;
    let fits = true;

    /** Shows the hits where they land, with the selection around `area`. */
    function show(landing: () => Landing[], copy: boolean, area: Box, from: number, to: number): boolean {
      const next = view.show(() => {
        const list = landing();
        const line = { layouts: layouts(), starts: stepStarts().ticks, step: step()[1] };
        const found = list.length > 0 ? landingChanges(grid()!, line, list, copy) : [];
        fits = found !== null;
        return found;
      });
      refused = next === null;
      if (!next) {
        // No room there: let go here, they stay where they were.
        moves = false;
        now = box!;
        span = { from: start, to: end };
        view.show(() => []);
        fits = true;
        setSelection(before);
        return false;
      }
      moves = next.length > 0;
      now = area;
      span = { from, to };
      if (before) setSelection({ anchor: { row: area.r0, at: area.a0 }, head: { row: area.r1, at: area.a1 } });
      return true;
    }
    /** The tiles from `from` to `to` (ticks through the song). */
    const tiles = (from: number, to: number) => ({ a0: atOf(from), a1: atOf(to - 1e-3) });

    /** Moves (or copies) the hits by `rows` lanes, the first tile onto tile `a0`; false where
     * that isn't possible: past the lanes or the song, or two hits would come together. */
    function moveTo(rows: number, a0: number, copy: boolean): boolean {
      refused = false;
      if (box!.r0 + rows < 0 || box!.r1 + rows >= list.length || a0 < 0 || a0 >= stepStarts().total) return false;
      const by = tileTicks(a0).start - start;
      if (end + by > songEnd + 1e-6) return false;
      const there = { r0: box!.r0 + rows, r1: box!.r1 + rows, ...tiles(start + by, end + by) };
      if (rows === 0 && by === 0) return show(() => [], true, box!, start, end);
      return show(() => hitsOf(area).map((h) => ({ hit: h, lane: live(list[box!.r0 + h.row + rows]!), ticks: h.ticks + by })), copy, there, start + by, end + by);
    }
    /** Repeats the hits after themselves up to `until` (ticks through the song). */
    function repeatTo(until: number, onlyLast = false): boolean {
      const landing = () => {
        const out: Landing[] = [];
        const hits = hitsOf(area);
        for (let by = end - start; start + by < until - 1e-6; by += end - start) {
          for (const h of hits) if (h.ticks + by < until - 1e-6) out.push({ hit: h, lane: live(list[box!.r0 + h.row]!), ticks: h.ticks + by });
        }
        return out;
      };
      const from = onlyLast ? end : start;
      return show(landing, true, { ...box!, ...tiles(from, until) }, from, until);
    }
    /** The focus goes along with the hits, to the same place among them. */
    function focusAlong(): void {
      const row = focus ? list.findIndex((l) => l.key === focus.lane) : -1;
      if (!focus || row < box!.r0 || row > box!.r1) return;
      const by = tileTicks(now.a0).start - start;
      const at = toAt(focus.bar, focus.step);
      const where = fromAt(at >= box!.a0 && at <= box!.a1 ? atOf(tileTicks(at).start + by) : now.a0);
      const lane = list[row + now.r0 - box!.r0];
      if (!lane) return;
      focusCell(lane.key, where.bar, where.step);
      focused = { lane: lane.key, ...where, ticks: tileTicks(toAt(where.bar, where.step)).start };
    }
    function letGo(): void {
      if (mine === latest) keepLanes(false);
    }
    /** Writes the hits where they are shown; if the engine refuses, all is as before. */
    async function commit(): Promise<void> {
      if (refused) say(m.drumGridNoRoom(), asWarning);
      const made = selectionsMade();
      const kept = selected();
      const written = await view.commit(undefined, true);
      if (!fits) say(m.drumGridNoRoom(), asWarning);
      if (!written && mine === latest && moves) {
        setSelection(before);
        const a = active();
        if (focus && focused && a?.lane === focused.lane && a.bar === focused.bar && a.step === focused.step) focusCell(focus.lane, focus.bar, focus.step);
      }
      // The selection stays on its sounds and its time: a lane that was there for its hits alone
      // is gone now, and a beat can have other tiles.
      const midis = kept && list.slice(kept.r0, kept.r1 + 1).map((l) => l.midi);
      letGo();
      if (mine !== latest || !written) return;
      const f = focused;
      const a = active();
      if (f && a?.bar === f.bar && a.step === f.step && dom.root.contains(dom.root.ownerDocument.activeElement)) {
        const where = fromAt(atOf(f.ticks));
        if (where.step !== f.step) focusCell(a.lane, where.bar, where.step);
      }
      if (!kept || !midis || selectionsMade() !== made) return;
      const rows = lanes().flatMap((l, row) => (midis.includes(l.midi) ? [row] : []));
      const { a0, a1 } = tiles(span.from, span.to);
      if (rows.length > 0) setSelection({ anchor: { row: rows[0]!, at: a0 }, head: { row: rows.at(-1)!, at: a1 } });
    }
    function cancel(): void {
      view.cancel();
      setSelection(before);
      letGo();
      if (focus) focusCell(focus.lane, focus.bar, focus.step);
    }
    return { box, start, end, songEnd, rows: list.length, now: () => now, moveTo, repeatTo, focusAlong, commit, cancel };
  }
  type Taken = NonNullable<ReturnType<typeof take>>;

  /** Moves the hits as near to there as they fit: within the lanes and the song. */
  function moveNear(taken: Taken, rows: number, a0: number, copy: boolean): void {
    const { box, start, end, songEnd } = taken;
    const down = Math.max(-box.r0, Math.min(taken.rows - 1 - box.r1, rows));
    let first = Math.max(0, a0);
    while (first > 0 && tileTicks(first).start + end - start > songEnd + 1e-6) first--;
    taken.moveTo(down, first, copy);
  }

  /** Alt+arrows: one gesture until Alt is let go or something else is done. */
  let sliding: Taken | null = null;
  /** While Alt is held and the first Alt+arrow waits for the grid. */
  let waiting = false;
  function slide(rows: number, tiles: number, again = false): void {
    sliding ??= take();
    const s = sliding;
    if (!s) {
      // The grid shows no hit, but the song may have one by now (a redo).
      if (!again) {
        waiting = true;
        void caughtUp().then(() => {
          slide(rows, tiles, true);
          if (!waiting) endSlide();
          waiting = false;
        });
      }
      return;
    }
    const row = s.now().r0 - s.box.r0;
    const a0 = s.now().a0;
    // Where there is no room for the hits, the next place that has some.
    for (let k = 1; k <= 64; k++) {
      if (s.moveTo(row + rows * k, a0 + tiles * k, false)) {
        s.focusAlong();
        return;
      }
    }
    // Nowhere: they stay as shown.
    s.moveTo(row, a0, false);
  }
  function endSlide(): void {
    const s = sliding;
    sliding = null;
    void s?.commit();
  }
  /** Takes the Alt+arrows under way back; false if there are none. */
  function cancelSlide(): boolean {
    const s = sliding;
    sliding = null;
    s?.cancel();
    return s !== null;
  }
  const goesOn = (key: string) => ["Alt", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(key);
  const onKey = (event: KeyboardEvent) => {
    if (sliding && !(goesOn(event.key) && (event.altKey || event.key === "Escape"))) endSlide();
  };
  const onKeyUp = (event: KeyboardEvent) => {
    if (event.key === "Alt") waiting = false;
    if (!sliding || event.key !== "Alt") return;
    // Alt alone would open the window's menu on some desktops.
    event.preventDefault();
    endSlide();
  };
  onMount(() => {
    const doc = dom.root.ownerDocument;
    const win = doc.defaultView;
    doc.addEventListener("keydown", onKey, true);
    doc.addEventListener("keyup", onKeyUp, true);
    doc.addEventListener("pointerdown", endSlide, true);
    // Alt+wheel changes the velocity of the hits where they are now.
    doc.addEventListener("wheel", endSlide, { capture: true, passive: true });
    win?.addEventListener("blur", endSlide);
    onCleanup(() => {
      doc.removeEventListener("keydown", onKey, true);
      doc.removeEventListener("keyup", onKeyUp, true);
      doc.removeEventListener("pointerdown", endSlide, true);
      doc.removeEventListener("wheel", endSlide, true);
      win?.removeEventListener("blur", endSlide);
      endSlide();
    });
  });

  /** Ctrl+D: the selection once more right after itself, which is then selected. */
  function repeatOnce(again = false): void {
    const s = take();
    if (!s) {
      if (!again) void caughtUp().then(() => repeatOnce(true));
      return;
    }
    const until = Math.min(2 * s.end - s.start, s.songEnd);
    if (until > s.end + 1e-6) {
      if (s.repeatTo(until, true)) s.focusAlong();
    }
    void s.commit();
  }

  return { take, moveNear, slide, cancelSlide, repeatOnce };
}

export type MovingPart = ReturnType<typeof createMoving>;
