// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import type { DrumGrid as Grid } from "../bridge/api";
import { type GridHit, applied, clearTile, ifEmpty, kindOf, louder, onHit, onTile, opFor, pieceOf, tileChanges } from "./hits";

const hit = (over: Partial<GridHit> = {}): GridHit => ({
  bar: 0, at: [1, 4], piece: 1, voice: 0, dynamic: "mf", accent: false, ghost: false, note: "n", ...over,
});
const grid = (...hits: GridHit[]) => ({ hits }) as unknown as Grid;
const lane = { piece: 1, add: null };
/** The eighth-note tile on beat 2. */
const cell = { start: 48, length: 24, x: 0, w: 0, step: [1, 8] as [number, number], index: 2, beat: 1, division: 0 };

describe("what a click does", () => {
  it("sets a hit on an empty tile and clears a set one", () => {
    expect(opFor("plain", [])).toBe("add");
    expect(opFor("plain", [hit()])).toBe("clear");
  });
  it("makes an accent or ghost note, and a normal hit of one that is one", () => {
    expect(opFor("accent", [])).toBe("accent");
    expect(opFor("accent", [hit({ ghost: true })])).toBe("accent");
    expect(opFor("accent", [hit({ accent: true })])).toBe("noAccent");
    expect(opFor("accent", [hit({ accent: true }), hit()])).toBe("accent");
    expect(opFor("ghost", [hit({ accent: true })])).toBe("ghost");
    expect(opFor("ghost", [hit({ ghost: true })])).toBe("noGhost");
  });
  it("goes by the keys held", () => {
    expect(kindOf({ shiftKey: true, altKey: false })).toBe("accent");
    expect(kindOf({ shiftKey: false, altKey: true })).toBe("ghost");
    expect(kindOf({ shiftKey: false, altKey: false })).toBe("plain");
  });
});

describe("the changes to a tile", () => {
  const change = (op: Parameters<typeof tileChanges>[0], hits: GridHit[]) => applied(grid(...hits), tileChanges(op, lane, 0, cell, hits, "mp")).hits;
  it("adds at the chosen level and leaves hits alone", () => {
    expect(change("add", [])).toMatchObject([{ at: [2, 8], dynamic: "mp", accent: false, ghost: false }]);
    expect(change("add", [hit()])).toEqual([hit()]);
  });
  it("fills a tile only if it has no hit, wherever in the tile that is", () => {
    const fill = (...hits: GridHit[]) => applied(grid(...hits), [ifEmpty(lane, 0, cell, { dynamic: "mp", accent: false, ghost: false })]).hits;
    expect(fill()).toMatchObject([{ at: [2, 8], dynamic: "mp" }]);
    for (const there of [hit(), hit({ at: [5, 16] }), hit({ voice: 1 })]) expect(fill(there)).toEqual([there]);
    for (const beside of [hit({ at: [3, 8] }), hit({ at: [3, 16] }), hit({ piece: 2 }), hit({ bar: 1 })]) expect(fill(beside)).toHaveLength(2);
  });
  it("clears every hit under the tile and none beside it", () => {
    const beside = [hit({ at: [3, 8] }), hit({ bar: 1 }), hit({ piece: 2 }), hit({ at: [3, 16] })];
    expect(change("clear", [hit(), hit({ at: [5, 16] })])).toEqual([]);
    expect(applied(grid(hit(), ...beside), [clearTile(lane, 0, cell)]).hits).toEqual(beside);
  });
  it("changes a hit off the tile's start where it is", () => {
    const off = hit({ at: [5, 16] });
    expect(change("accent", [off])).toEqual([{ ...off, dynamic: "f", accent: true }]);
    expect(change("ghost", [hit({ accent: true })])).toEqual([hit({ dynamic: "p", ghost: true })]);
  });
  it("changes a hit only if the song still has it, but a click asks for it anew", () => {
    expect(onHit(hit(), { dynamic: "ff" }).existing).toBe(true);
    for (const op of ["accent", "ghost"] as const) {
      expect(tileChanges(op, lane, 0, cell, [hit()], "mp", true)).toMatchObject([{ existing: true }]);
      expect(tileChanges(op, lane, 0, cell, [hit()], "mp")).toMatchObject([{ existing: false }]);
      expect(tileChanges(op, lane, 0, cell, [], "mp", true)[0]?.existing).toBeUndefined();
    }
    for (const [op, there] of [["noAccent", hit({ accent: true })], ["noGhost", hit({ ghost: true })]] as const) {
      expect(tileChanges(op, lane, 0, cell, [there], "mp")).toMatchObject([{ existing: true }]);
    }
  });
  it("takes accents and ghost notes back, and only those", () => {
    expect(change("noAccent", [hit({ accent: true, dynamic: "f" }), hit({ at: [5, 16], dynamic: "p" })])).toEqual([hit({ dynamic: "mp" }), hit({ at: [5, 16], dynamic: "p" })]);
    expect(change("noGhost", [hit({ ghost: true, dynamic: "p" })])).toEqual([hit({ dynamic: "mp" })]);
    expect(change("noGhost", [])).toEqual([]);
  });
});

describe("the grid shown at once", () => {
  it("shows the first hit of a sound the kit lacks under its number", () => {
    const g = grid(hit());
    const sound = { piece: null, add: 51 };
    const next = applied(g, [onTile(sound, 0, cell, { dynamic: "mf", accent: false, ghost: false })]);
    expect(next.hits[1]).toMatchObject({ piece: pieceOf(sound), at: [2, 8] });
    // A change to it before the kit has the sound still says which it is.
    expect(onHit(next.hits[1]!, {}).lane).toEqual(sound);
    expect(applied(g, [])).toBe(g);
  });
  it("changes the hit of its own voice", () => {
    const [one, two] = [hit(), hit({ voice: 1 })];
    expect(applied(grid(one, two), [onHit(two, { dynamic: "ff" })]).hits).toEqual([one, { ...two, dynamic: "ff" }]);
  });
  it("keeps what a change doesn't name", () => {
    expect(applied(grid(hit({ ghost: true })), [onHit(hit({ ghost: true }), { dynamic: "ff" })]).hits).toEqual([hit({ ghost: true, dynamic: "ff" })]);
  });
});

it("goes one level at a time and stops at the ends", () => {
  expect([louder("mf", 1), louder("fff", 1), louder("ppp", -1)]).toEqual(["f", "fff", "ppp"]);
});
