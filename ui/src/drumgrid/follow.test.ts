// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { type Shown, followed } from "./follow";
import { layoutBar } from "./model";

/** 4/4 bars on a 1/16 grid; `triplets`: "bar:beat" that are eighth triplets. */
function shown(lanes: string, bars = "ab", triplets: string[] = []): Shown {
  const list = [...bars].map((id, index) => ({ id, index, timeSignature: [4, 4] as [number, number], division: [0, 1, 2, 3].map((q) => (triplets.includes(`${id}:${q}`) ? 3 : 0)) }));
  return {
    lanes: lanes.split(" ").map((key) => ({ key, midi: Number(key.slice(1)) })),
    bars: list,
    layouts: list.map((b) => layoutBar(b as unknown as Parameters<typeof layoutBar>[0], 16, () => undefined)),
  };
}
const sel = (r0: number, a0: number, r1: number, a1: number) => ({ anchor: { row: r0, at: a0 }, head: { row: r1, at: a1 } });

describe("the selection follows", () => {
  const before = shown("p1 p2 p3 p4");
  it("its lanes", () => {
    expect(followed(sel(2, 0, 3, 5), before, shown("p3 p4 p1 p2"))).toEqual(sel(0, 0, 1, 5));
    expect(followed(sel(3, 5, 2, 0), before, shown("p3 p4 p1 p2"))).toEqual(sel(1, 5, 0, 0));
    expect(followed(sel(1, 0, 1, 5), before, shown("p1 m2 p3 p4"))).toEqual(sel(1, 0, 1, 5));
  });
  it("not where they come apart or go", () => {
    expect(followed(sel(1, 0, 2, 5), before, shown("p2 p1 p3 p4"))).toBeNull();
    expect(followed(sel(1, 0, 1, 5), before, shown("p1 p3 p4"))).toBeNull();
    expect(followed(sel(1, 0, 2, 5), before, shown("p1 p3 p4"))).toEqual(sel(1, 0, 1, 5));
  });
  it("its bars", () => {
    expect(followed(sel(0, 16, 0, 19), before, shown("p1", "xab"))).toEqual(sel(0, 32, 0, 35));
    expect(followed(sel(0, 16, 0, 19), before, shown("p1", "a"))).toBeNull();
    expect(followed(sel(0, 0, 0, 3), before, shown("p1", "xy"))).toBeNull();
  });
  it("its time, when a beat gets other tiles", () => {
    expect(followed(sel(0, 4, 0, 7), before, shown("p1", "ab", ["a:1"]))).toEqual(sel(0, 4, 0, 6));
    expect(followed(sel(0, 12, 0, 8), before, shown("p1", "ab", ["a:1"]))).toEqual(sel(0, 11, 0, 7));
  });
});
