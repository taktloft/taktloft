// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { deviation, levelPercent, nameParts } from "./model";

describe("how far a string is off", () => {
  it("says which way to turn", () => {
    expect(deviation(21.4)).toEqual({ text: "+21", turn: "down", place: 71.4 });
    expect(deviation(-14)).toEqual({ text: "−14", turn: "up", place: 36 });
  });

  it("is in tune within five cents, and never minus zero", () => {
    expect(deviation(-0.4)).toMatchObject({ text: "0", turn: "ok" });
    expect(deviation(5.4)).toMatchObject({ text: "+5", turn: "ok" });
    expect(deviation(-5.6)).toMatchObject({ text: "−6", turn: "up" });
  });

  it("stays on the bar", () => {
    expect(deviation(180)).toEqual({ text: "+180", turn: "down", place: 100 });
    expect(deviation(-70).place).toBe(0);
  });
});

it("names strings with their octave", () => {
  expect(nameParts(64)).toEqual({ name: "E", octave: "4" });
  expect(nameParts(30)).toEqual({ name: "F♯", octave: "1" });
  expect(nameParts(9)).toEqual({ name: "A", octave: "-1" });
});

it("shows the level in decibels", () => {
  expect(levelPercent(0)).toBe(0);
  expect(levelPercent(1)).toBe(100);
  expect(levelPercent(2)).toBe(100);
  expect(levelPercent(0.0316)).toBeCloseTo(50, 0);
  expect(levelPercent(1e-5)).toBe(0);
});
