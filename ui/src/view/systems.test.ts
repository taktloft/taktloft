// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import type { Staff, System, SystemInfo } from "../bridge/protocol";
import { PAGE_MARGIN, SYSTEM_BAND } from "./constants";
import { bandAbove, staffAt, stackSystems, stavesIn, systemAt } from "./systems";

const info = (height: number, staffTops: number[] = []): SystemInfo => ({
  first: 0, end: 1, startWidth: 0, indent: 0, width: 100, height, staffTops, top: 0, left: 0, topOnPage: 0,
});
const GAP = 4;
const staff = (top: number, lines = 5, lineSpacing = 1): Staff => ({ top, lines, lineSpacing, kind: 0, model: 0 }) as Staff;

describe("systems of the page view", () => {
  const middle = info(35);
  const systems = [info(20), middle, info(10)];
  stackSystems(systems, GAP);

  it("are below each other, each as high as it is", () => {
    const second = PAGE_MARGIN + 20 + GAP + SYSTEM_BAND;
    expect(systems.map((s) => s.top)).toEqual([PAGE_MARGIN, second, second + 35 + GAP + SYSTEM_BAND]);
  });

  it("have a band in the middle between them, not around them", () => {
    const top = PAGE_MARGIN + 20 + GAP / 2;
    expect(bandAbove(systems, 1)).toEqual([top, top + SYSTEM_BAND]);
    expect(bandAbove(systems, 0)).toBeNull();
    expect(bandAbove(systems, 3)).toBeNull();
  });

  it("are found by y, with the gap below them", () => {
    expect(systemAt(systems, 0)).toBe(-1);
    expect(systemAt(systems, PAGE_MARGIN)).toBe(0);
    expect(systemAt(systems, middle.top - 0.1)).toBe(0);
    expect(systemAt(systems, middle.top)).toBe(1);
    expect(systemAt(systems, 1e6)).toBe(2);
    expect(systemAt([], 5)).toBe(-1);
  });

  it("have their staves where the engine put them", () => {
    const system = { staves: [staff(5), staff(20)] } as System;
    expect(stavesIn(system, info(30, [3, 12])).map((s) => s.top)).toEqual([3, 12]);
    expect(stavesIn(system, undefined)).toBe(system.staves);
  });
});

describe("the staff at a point", () => {
  const staves = [staff(5), staff(13, 6, 1.5)];
  it("is the nearest one within reach", () => {
    expect(staffAt(staves, 1.9, 3)).toBe(-1);
    expect(staffAt(staves, 2, 3)).toBe(0);
    expect(staffAt(staves, 7, 3)).toBe(0);
    // Between the two, within reach of both.
    expect(staffAt(staves, 10.9, 3)).toBe(0);
    expect(staffAt(staves, 11.1, 3)).toBe(1);
    expect(staffAt(staves, 23.5, 3)).toBe(1);
    expect(staffAt(staves, 23.6, 3)).toBe(-1);
  });
});
