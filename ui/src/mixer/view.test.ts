// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { columnCovers, fullHeight } from "./view";

describe("the mixer's view", () => {
  it("needs more height with every insert and send row", () => {
    expect(fullHeight(3, 2) - fullHeight(1, 1)).toBe(75);
    expect(fullHeight(1, 1)).toBeGreaterThan(400);
  });
  it("puts the column over the strips in a narrow panel only", () => {
    expect(columnCovers(519)).toBe(true);
    expect(columnCovers(520)).toBe(false);
    // Not measured yet.
    expect(columnCovers(0)).toBe(false);
  });
});
