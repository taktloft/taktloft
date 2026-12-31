// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import type { DrumGrid as Grid } from "../bridge/api";
import { type GridHit, applied } from "./hits";
import { type Landing, type Line, hitId, landingChanges } from "./moves";
import { TICKS, layoutBar, tickOf } from "./model";

const hit = (bar: number, n: number, d: number, over: Partial<GridHit> = {}): GridHit => ({
  bar, at: [n, d], piece: 1, voice: 0, dynamic: "mf", accent: false, ghost: false, note: "n", ...over,
});
/** A song of 4/4 bars (`times`: others), with each quarter's division as the engine says it. */
function song(hits: GridHit[], { step = 16, times = [[4, 4], [4, 4]] as Array<[number, number]> } = {}) {
  const bars = times.map((timeSignature, bar) => {
    const quarters = timeSignature[1] > 4 ? 0 : (timeSignature[0] * 4) / timeSignature[1];
    const division = Array.from({ length: quarters }, (_, q) => {
      const inside = hits.filter((h) => h.bar === bar && Math.floor((4 * h.at[0]) / h.at[1] + 1e-9) === q).map((h) => tickOf(h) - q * 48);
      if (inside.every((t) => t < 1e-9)) return 0;
      if (inside.every((t) => Number.isInteger((t * 128) / TICKS))) return 1;
      return [3, 6, 12, 24].find((n) => inside.every((t) => Math.abs((t * n) / 48 - Math.round((t * n) / 48)) < 1e-9)) ?? 1;
    });
    return { id: `b${bar}`, index: bar, timeSignature, division };
  });
  const grid = { bars, hits } as unknown as Grid;
  const layouts = grid.bars.map((b) => layoutBar(b, step, () => undefined));
  const starts: number[] = [];
  let t = 0;
  for (const l of layouts) { starts.push(t); t += l.ticks; }
  const line: Line = { layouts, starts, step };
  /** Moves the given hits by `ticks`; the times of all hits afterwards, or null. */
  const move = (which: GridHit[], ticks: number, { piece = 1, copy = false } = {}) => {
    const list: Landing[] = which.map((h) => ({ hit: h, lane: { piece, add: null }, ticks: starts[h.bar]! + tickOf(h) + ticks }));
    const changes = landingChanges(grid, line, list, copy);
    return changes && { changes, hits: applied(grid, changes).hits };
  };
  return { grid, line, move };
}
const times = (hits: GridHit[] | undefined) => hits?.map((h) => `${h.piece}@${h.bar}:${Math.round(tickOf(h) * 100) / 100}`).sort();

describe("hits that are moved", () => {
  it("keep their exact time, also off the tiles, and what they are", () => {
    const h = hit(0, 3, 32, { dynamic: "ff", accent: true });
    const moved = song([h]).move([h], 48)!;
    expect(times(moved.hits)).toEqual(["1@0:66"]);
    expect(moved.hits[0]).toMatchObject({ dynamic: "ff", accent: true });
    expect(moved.changes.at(-1)!.from).toEqual({ bar: 0, at: [3, 32], piece: 1, voice: 0 });
  });
  it("go over the bar line and to another lane", () => {
    const h = hit(0, 3, 4);
    expect(times(song([h]).move([h], 48, { piece: 2 })!.hits)).toEqual(["2@1:0"]);
  });
  it("don't leave the song", () => {
    const h = hit(1, 3, 4);
    expect(song([h]).move([h], 48)).toBeNull();
    const first = hit(0, 0, 1);
    expect(song([first]).move([first], -12)).toBeNull();
  });
  it("replace a hit they land on, and no other", () => {
    const [a, b, c] = [hit(0, 0, 1, { dynamic: "fff" }), hit(0, 1, 4), hit(0, 5, 16)];
    const { hits } = song([a, b, c]).move([a], 48)!;
    expect(times(hits)).toEqual(["1@0:48", "1@0:60"]);
    expect(hits.find((h) => tickOf(h) === 48)!.dynamic).toBe("fff");
  });
  it("can land where another of them was", () => {
    const list = [hit(0, 0, 1), hit(0, 1, 16), hit(0, 2, 16)];
    expect(times(song(list).move(list, 12)!.hits)).toEqual(["1@0:12", "1@0:24", "1@0:36"]);
  });
  it("stay where they were when copied", () => {
    const h = hit(0, 0, 1);
    expect(times(song([h]).move([h], 24, { copy: true })!.hits)).toEqual(["1@0:0", "1@0:24"]);
  });
});

describe("straight and triplet beats", () => {
  const triplet = [hit(0, 0, 1), hit(0, 1, 12), hit(0, 1, 6)];
  const sixteenths = [0, 1, 2, 3].map((k) => hit(0, k, 16));
  it("a triplet stays one in a free beat", () => {
    const moved = song(triplet).move(triplet, 48)!;
    expect(times(moved.hits)).toEqual(["1@0:48", "1@0:64", "1@0:80"]);
    expect(moved.changes.filter((c) => c.hit).map((c) => c.step)).toEqual([[1, 12], [1, 12], [1, 12]]);
  });
  it("one hit goes to the nearest time the beat can have", () => {
    const h = hit(0, 1, 16);
    const other = [hit(0, 1, 3, { piece: 2 })];
    expect(times(song([h, ...other]).move([h], 48)!.hits)).toEqual(["1@0:64", "2@0:64"]);
  });
  it("two hits that would come together refuse the move", () => {
    expect(song([...sixteenths, hit(0, 1, 3, { piece: 2 })]).move(sixteenths, 48)).toBeNull();
  });
  it("the and of a triplet beat of six is written as a triplet cell", () => {
    const h = hit(0, 1, 8);
    const six = [hit(0, 7, 24, { piece: 2 })];
    expect(song([h, ...six]).move([h], 48)!.changes.at(-1)).toMatchObject({ step: [1, 24], index: 9 });
  });
  it("a bar in eighths takes straight times only", () => {
    const list = [hit(0, 1, 12)];
    expect(times(song(list, { times: [[4, 4], [6, 8]] }).move(list, 192)!.hits)).toEqual(["1@1:12"]);
  });
  it("the same sound at one time in two voices stays two hits, also on another lane", () => {
    const list = [hit(0, 0, 1), hit(0, 0, 1, { voice: 1 })];
    expect(song(list).move(list, 48)!.hits.map((h) => [tickOf(h), h.voice])).toEqual([[48, 0], [48, 1]]);
    expect(song(list).move(list, 48, { piece: 2 })!.hits.map((h) => [h.piece, h.voice])).toEqual([[2, 0], [2, 1]]);
  });
  it("a hit keeps its voice on its own lane and replaces one there in another", () => {
    const [a, b] = [hit(0, 0, 1, { voice: 1, dynamic: "ff" }), hit(0, 1, 4)];
    expect(song([a, b]).move([a], 48)!.hits).toMatchObject([{ voice: 1, dynamic: "ff", at: [1, 4] }]);
    expect(song([a]).move([a], 48, { piece: 2 })!.changes.at(-1)!.voice).toBeUndefined();
  });
});

describe("any hits, moved anywhere", () => {
  /** A small generator with a fixed seed: the same cases every time. */
  let seed = 7;
  const random = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
  it("are all there afterwards, once, and the others stay", () => {
    let moved = 0;
    for (let round = 0; round < 3000; round++) {
      const kinds = Array.from({ length: 8 }, () => random(3));
      const all = new Map<string, GridHit>();
      for (let k = 0; k < 10; k++) {
        const beat = random(8);
        const n = [4, 3, 6][kinds[beat]!]!;
        const h = hit(beat >> 2, (beat % 4) * n + random(n), 4 * n, { piece: random(3) });
        all.set(hitId(h), h);
      }
      const hits = [...all.values()];
      const chosen = hits.filter(() => random(2) === 0);
      const stay = hits.filter((h) => !chosen.includes(h));
      // To a sound of their own: nothing is replaced.
      const { grid, line } = song(hits);
      const by = (random(33) - 16) * 12;
      const changes = landingChanges(grid, line, chosen.map((h) => ({ hit: h, lane: { piece: h.piece + 10, add: null }, ticks: line.starts[h.bar]! + tickOf(h) + by })), false);
      if (!changes) continue;
      moved++;
      const after = applied(grid, changes).hits;
      expect(after.filter((h) => h.piece >= 10)).toHaveLength(chosen.length);
      expect(times(after.filter((h) => h.piece < 10))).toEqual(times(stay));
      for (const h of after) expect(tickOf(h)).toBeLessThan(TICKS);
      for (const c of changes.filter((c) => c.hit)) {
        const f = c.from!;
        const target = line.starts[f.bar]! + tickOf(f) + by;
        expect(Math.abs(line.starts[c.bar]! + (c.index * TICKS) / c.step[1] - target)).toBeLessThanOrEqual(16);
      }
    }
    expect(moved).toBeGreaterThan(500);
  });
});
