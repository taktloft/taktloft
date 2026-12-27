// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { singleSteps } from "./inspection";

describe("steps of the cursor", () => {
  it("are single ones when nothing came shortly before", () => {
    const single = singleSteps(120);
    expect([0, 500, 620].map(single)).toEqual([true, true, true]);
  });

  it("are a series while they follow each other quickly", () => {
    const single = singleSteps(120);
    expect([0, 30, 140, 259, 400].map(single)).toEqual([true, false, false, false, true]);
  });
});
