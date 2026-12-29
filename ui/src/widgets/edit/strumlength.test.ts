// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { milliseconds, noteValueOf, PLACES, placeOf, QUARTER, ticksAt } from "./strumlength";

describe("the strum length slider", () => {
  it("goes from very short to a quarter note, longer with every place", () => {
    const all = Array.from({ length: PLACES + 1 }, (_, place) => ticksAt(place));
    expect(all[0]).toBe(10);
    expect(all[PLACES]).toBe(QUARTER);
    for (let k = 1; k < all.length; k++) expect(all[k]!).toBeGreaterThanOrEqual(all[k - 1]!);
  });

  it("has a place with exactly each note value", () => {
    for (const ticks of [960, 480, 240, 120, 60, 30, 15]) {
      expect(ticksAt(Math.round(placeOf(ticks)))).toBe(ticks);
    }
  });

  it("stands between the ends while the length is natural, and for lengths beyond them", () => {
    expect(placeOf(null)).toBeGreaterThan(20);
    expect(placeOf(null)).toBeLessThan(100);
    expect(placeOf(1)).toBe(0);
    expect(placeOf(5000)).toBe(PLACES);
  });

  it("names the nearest note value", () => {
    expect(noteValueOf(240)).toBe("1/16");
    expect(noteValueOf(250)).toBe("≈ 1/16");
    expect(noteValueOf(1)).toBe("≈ 1/256");
  });

  it("counts the milliseconds at the tempo", () => {
    expect(milliseconds(240, 120)).toBe(125);
    expect(milliseconds(960, 60)).toBe(1000);
  });
});
