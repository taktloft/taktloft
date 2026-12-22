// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { FALL_DB_PER_SECOND, FallingLevel, FLOOR_DB, toDb } from "./falling";

describe("a falling meter level", () => {
  it("starts at the floor", () => {
    expect(new FallingLevel().at(1000)).toBe(FLOOR_DB);
  });

  it("falls from the last peak through readings of silence", () => {
    const level = new FallingLevel();
    level.feed(0.5, 1000);
    level.feed(0, 1020);
    expect(level.at(1020)).toBeCloseTo(toDb(0.5) - FALL_DB_PER_SECOND * 0.02);
    expect(level.at(1500)).toBeCloseTo(toDb(0.5) - FALL_DB_PER_SECOND * 0.5);
    expect(level.at(10_000)).toBe(FLOOR_DB);
  });

  it("shows a louder peak at once, and not a quieter one", () => {
    const level = new FallingLevel();
    level.feed(0.5, 0);
    level.feed(1, 100);
    expect(level.at(100)).toBe(0);
    level.feed(0.1, 200);
    expect(level.at(200)).toBeCloseTo(-FALL_DB_PER_SECOND * 0.1);
  });

  it("takes a quieter peak once it has fallen below it", () => {
    const level = new FallingLevel();
    level.feed(1, 0);
    level.feed(0.5, 1000);
    expect(level.at(1000)).toBeCloseTo(toDb(0.5));
  });
});
