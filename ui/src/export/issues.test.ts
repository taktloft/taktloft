// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { missingText } from "./issues";

const text = (characters: string) => missingText(new Set(characters), "en");

describe("characters without a glyph", () => {
  it("aren't mentioned when there are none", () => {
    expect(text("")).toBe("");
  });
  it("are all named when they are few", () => {
    expect(text("語")).toContain(": 語.");
    expect(text("ABCDEF")).toContain(": A, B, C, D, E, and F.");
  });
  it("are counted from the sixth on when they are many", () => {
    expect(text("ABCDEFG")).toContain(": A, B, C, D, E, and 2 more.");
  });
  it("show an accent on a circle", () => {
    expect(text("\u0301")).toContain("\u25cc\u0301");
  });
});
