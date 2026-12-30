// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { columnCovers, fullHeight } from "./view";

describe("the mixer's view", () => {
  it("needs more height with every insert and send row", () => {
    expect(fullHeight(3, 2) - fullHeight(1, 1)).toBe(75);
    expect(fullHeight(1, 1)).toBeGreaterThan(400);
  });
  it("needs less height with folded blocks", () => {
    expect(fullHeight(3, 2, ["inserts"])).toBe(fullHeight(3, 2) - (3 * 25 + 10) + 22);
    expect(fullHeight(9, 9, ["input", "inserts", "sends", "output"])).toBe(356 + 4 * 22);
  });
  it("puts the column over the strips in a narrow panel only", () => {
    expect(columnCovers(519)).toBe(true);
    expect(columnCovers(520)).toBe(false);
    // Not measured yet.
    expect(columnCovers(0)).toBe(false);
  });
});
