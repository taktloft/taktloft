// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { DYNAMIC_NAMES, type DynamicName } from "../bridge/api";
import type { GridHit } from "./hits";
import { type Shape, beatOf, shapeChanges } from "./shapes";

type Placed = GridHit & { ticks: number };
const hit = (sixteenth: number, dynamic: DynamicName, over: Partial<GridHit> = {}): Placed => ({
  bar: 0, at: [sixteenth, 16], piece: 1, voice: 0, dynamic, accent: false, ghost: false, note: "n", ticks: sixteenth * 12, ...over,
});
function shaped(shape: Shape, hits: Placed[], { time = [4, 4] as [number, number], random = (): number => 0.5 } = {}) {
  const changes = shapeChanges(shape, hits, () => time, random);
  return hits.map((h) => ({ ...h, ...changes.find((c) => c.index === h.at[0] && c.lane.piece === h.piece)?.hit }));
}
const levels = (hits: GridHit[]) => hits.map((h) => h.dynamic).join(" ");
const mf = (n: number) => Array.from({ length: n }, (_, k) => hit(k, "mf"));

describe("velocity shapes", () => {
  it("a ramp over equal hits goes over five levels", () => {
    expect(levels(shaped("up", mf(5)))).toBe("p mp mf f ff");
    expect(levels(shaped("down", mf(5)))).toBe("ff f mf mp p");
  });
  it("stays within ppp and fff", () => {
    expect(levels(shaped("up", Array.from({ length: 5 }, (_, k) => hit(k, "fff"))))).toBe("mp mf f ff fff");
    expect(levels(shaped("up", Array.from({ length: 5 }, (_, k) => hit(k, "ppp"))))).toBe("ppp pp p mp mf");
  });
  it("goes between the softest and the loudest hit, and stays when repeated", () => {
    const once = shaped("up", [hit(0, "ff"), hit(1, "mf"), hit(4, "pp")]);
    expect(levels(once)).toBe("pp p ff");
    expect(shapeChanges("up", once, () => [4, 4], () => 0)).toEqual([]);
  });
  it("goes by time: hits at one time are equally loud", () => {
    const [a, b] = shaped("up", [hit(4, "mf"), hit(4, "p", { piece: 2 }), hit(0, "ff")]);
    expect(a!.dynamic).toBe(b!.dynamic);
  });
  it("a ramp needs two times, a shape a hit", () => {
    expect(shapeChanges("up", [hit(0, "mf"), hit(0, "p", { piece: 2 })], () => [4, 4], () => 0)).toEqual([]);
    for (const shape of ["up", "down", "beats", "vary"] as const) expect(shapeChanges(shape, [], () => [4, 4], () => 0)).toEqual([]);
  });
  it("accents the beats, no louder hit gets softer, the others stay", () => {
    const out = shaped("beats", [hit(0, "fff"), hit(1, "p", { ghost: true }), hit(4, "p", { ghost: true }), hit(6, "mf")]);
    expect(out.map((h) => [h.dynamic, h.accent, h.ghost])).toEqual([["fff", true, false], ["p", false, true], ["f", true, false], ["mf", false, false]]);
  });
  it("knows the beats of a bar", () => {
    expect([[4, 4], [3, 2], [6, 8], [12, 8], [7, 8], [9, 16]].map((t) => beatOf(t as [number, number]))).toEqual([48, 96, 72, 72, 48, 36]);
  });
  it("varies by one level at most, and changes something", () => {
    let k = 0;
    const out = shaped("vary", mf(16), { random: () => (k++ * 0.37) % 1 });
    expect(new Set(out.map((h) => h.dynamic))).toEqual(new Set(["mp", "mf", "f"]));
    expect(levels(shaped("vary", mf(3)))).toBe("mp mf mf");
    expect(levels(shaped("vary", [hit(0, "ppp")]))).toBe("pp");
    expect(DYNAMIC_NAMES).toContain(shaped("vary", [hit(0, "fff")], { random: () => 0.99 })[0]!.dynamic);
  });
});
