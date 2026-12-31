// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { areaMinimum, clampShare, roomOf, SHEET_DEFAULT, SHEET_LEAST, sheetShare } from "./room";

describe("room", () => {
  it("divides the window by the interface size", () => {
    expect(roomOf(800, 600, 2)).toMatchObject({ width: 400, height: 300, compact: true, widthClass: "narrow" });
    expect(roomOf(1920, 1080, 1)).toMatchObject({ compact: false, widthClass: "wide" });
    expect(roomOf(1280, 800, 1).widthClass).toBe("medium");
    expect(roomOf(1499, 900, 1).widthClass).toBe("medium");
    expect(roomOf(1500, 900, 1).widthClass).toBe("wide");
    expect([1339, 1340].map((w) => roomOf(w, 900, 1).tight)).toEqual([true, false]);
    expect(roomOf(1920, 1080, 2).tight).toBe(true);
  });

  it("switches to the compact layout below 720×540 layout px", () => {
    // The cases of #647 at 200 %.
    for (const [w, h] of [
      [640, 480],
      [800, 600],
      [1024, 614],
    ] as const)
      expect(roomOf(w, h, 2).compact).toBe(true);
    // Too low alone, or too narrow alone, is enough.
    expect(roomOf(1920, 1070, 2).compact).toBe(true);
    expect(roomOf(1430, 1440, 2).compact).toBe(true);
    // At the threshold the Desk stays.
    expect(roomOf(720, 540, 1).compact).toBe(false);
    expect(roomOf(1920, 1080, 2).compact).toBe(false);
    expect(roomOf(800, 600, 1).compact).toBe(false);
    expect(roomOf(719, 600, 1).compact).toBe(true);
  });

  it("treats a missing size as 100 %", () => {
    expect(roomOf(800, 600, 0)).toMatchObject({ width: 800, height: 600 });
  });
});

describe("area minimum", () => {
  it("is the panel's minimum while the dock has room", () => {
    expect(areaMinimum(240, 2000)).toBe(240);
  });
  it("never takes more than a quarter of the dock", () => {
    expect(areaMinimum(240, 400)).toBe(100);
    expect(areaMinimum(240, 0)).toBe(0);
  });
});

describe("sheet share", () => {
  it("follows the pointer from the dock's foot", () => {
    expect(sheetShare(50, 0, 100)).toBeCloseTo(0.5);
    expect(sheetShare(-20, 0, 100)).toBe(1);
    expect(sheetShare(99, 0, 100)).toBe(SHEET_LEAST);
  });
  it("falls back to the default", () => {
    expect(sheetShare(10, 100, 100)).toBe(SHEET_DEFAULT);
    expect(clampShare(Number.NaN)).toBe(SHEET_DEFAULT);
    expect(clampShare(0.5)).toBe(0.5);
  });
});
