// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, describe, expect, it } from "vitest";
import { barIndex, barNumber, firstBarNumber, setPickup } from "./barnumbers";

describe("bar numbers", () => {
  afterEach(() => setPickup(false));

  it("start at 1", () => {
    expect([0, 1, 16].map(barNumber)).toEqual([1, 2, 17]);
    expect(barIndex(17)).toBe(16);
  });

  it("count from the first full bar after a pickup", () => {
    setPickup(true);
    expect(firstBarNumber()).toBe(0);
    expect([0, 1, 16].map(barNumber)).toEqual([0, 1, 16]);
    expect(barIndex(1)).toBe(1);
  });
});
