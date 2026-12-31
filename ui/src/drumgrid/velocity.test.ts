// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { DYNAMIC_NAMES } from "../bridge/api";
import { heightOf, levelAt, passed, pressed } from "./velocity";

const hits = [10, 30, 30, 50].map((x, id) => ({ x, id }));
const said = (list: ReturnType<typeof passed<(typeof hits)[number]>>) => list.map(([h, level]) => `${h.id} ${level}`).join();

describe("the velocity lane", () => {
  it("has the eight levels from bottom to top", () => {
    for (const level of DYNAMIC_NAMES) expect(levelAt(heightOf(level))).toBe(level);
    expect(levelAt(0)).toBe("ppp");
    expect(levelAt(-3)).toBe("ppp");
    expect(levelAt(1)).toBe("fff");
    expect(levelAt(9)).toBe("fff");
  });
  it("a press takes the nearest hits within reach, all at one time", () => {
    expect(said(pressed(hits, { x: 33, up: 1 }))).toBe("1 fff,2 fff");
    expect(said(pressed(hits, { x: 16, up: 0 }))).toBe("0 ppp");
    expect(pressed(hits, { x: 20, up: 0 })).toEqual([]);
    expect(pressed([], { x: 20, up: 0 })).toEqual([]);
  });
  it("a stroke draws a line through every hit it passes, either way", () => {
    expect(said(passed(hits, { x: 10, up: 0 }, { x: 50, up: 1 }))).toBe("0 ppp,1 mf,2 mf,3 fff");
    expect(said(passed(hits, { x: 50, up: 0 }, { x: 10, up: 1 }))).toBe("0 fff,1 mf,2 mf,3 ppp");
    expect(said(passed(hits, { x: 13, up: 0 }, { x: 47, up: 0 }))).toBe("1 ppp,2 ppp");
    expect(said(passed(hits, { x: 31, up: 0 }, { x: 49, up: 1 }))).toBe("1 ppp,2 ppp,3 fff");
    expect(said(passed(hits, { x: 30, up: 0 }, { x: 30, up: 1 }))).toBe("1 fff,2 fff");
  });
});
