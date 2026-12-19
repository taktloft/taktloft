// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import type { Shape } from "../bridge/automation";
import { ease, rat, snap, Timeline, toPlace, valueAt } from "./curve";
import fixture from "./ease-fixture.json";

describe("ease", () => {
  it("matches the engine's table (ease-fixture.json)", () => {
    for (const { shape, u, value } of fixture as { shape: Shape; u: number; value: number }[]) {
      expect(ease(shape, u)).toBeCloseTo(value, 9);
    }
  });
});

// A bar of 4/4, then one of 3/4: positions are in whole notes.
const timeline = new Timeline(
  [
    [1, 1],
    [3, 4],
  ],
  [
    [4, 4],
    [3, 4],
  ],
);

describe("Timeline", () => {
  it("maps times to places and back", () => {
    expect(timeline.end).toBe(1.75);
    expect(timeline.place(1.25)).toEqual({ bar: 1, offset: 0.25 });
    expect(timeline.pos(1.375)).toBeCloseTo(1.5);
    expect(timeline.timeAt(1.5)).toBeCloseTo(1.375);
    expect(timeline.time(1, [1, 4])).toBe(1.25);
  });

  it("turns a bar's end into the next bar's start", () => {
    expect(toPlace(timeline, 1)).toEqual({ bar: 1, offset: [0, 1] });
    expect(toPlace(timeline, 9)).toEqual({ bar: 1, offset: [3, 4] });
  });

  it("snaps within the bar", () => {
    expect(snap(timeline, 0.3, "beat")).toBe(0.25);
    expect(snap(timeline, 0.3, "eighth")).toBe(0.25);
    expect(snap(timeline, 0.9, "bar")).toBe(1);
    expect(snap(timeline, 0.3, "off")).toBe(0.3);
  });
});

describe("rat", () => {
  it("reduces to 1/1920", () => {
    expect(rat(0)).toEqual([0, 1]);
    expect(rat(0.25)).toEqual([1, 4]);
    expect(rat(-1)).toEqual([0, 1]);
    expect(rat(1 / 3)).toEqual([1, 3]);
  });
});

describe("valueAt", () => {
  const points = [
    { time: 0, value: 0, shape: "linear" as const },
    { time: 1, value: 10, shape: "step" as const },
    { time: 2, value: 20, shape: "linear" as const },
  ];

  it("holds before the first and after the last point", () => {
    expect(valueAt([], 1)).toBeNull();
    expect(valueAt(points, -1)).toBe(0);
    expect(valueAt(points, 5)).toBe(20);
  });

  it("follows each point's shape", () => {
    expect(valueAt(points, 0.5)).toBe(5);
    expect(valueAt(points, 1.5)).toBe(10);
  });
});
