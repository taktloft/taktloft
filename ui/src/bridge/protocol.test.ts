// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { type Id, idText, parseIdText, sameId } from "./protocol";

describe("element IDs", () => {
  it("round-trip through their text form", () => {
    const ids: Id[] = [
      [0, 0, 0],
      [0x1f3a, 0, 0x2c],
      [0xffffffff, 0xffffffff, 0xffffffff],
      [1, 2, 3],
    ];
    for (const id of ids) {
      const back = parseIdText(idText(id));
      expect(back).not.toBeNull();
      expect(sameId(back ?? [0, 0, 0], id)).toBe(true);
    }
    expect(idText([0x1f3a, 0, 0x2c])).toBe("1f3a.2c");
    expect(idText([0, 1, 0])).toBe("100000000.0");
  });

  it("refuse what isn't one", () => {
    for (const text of ["", "1f3a", "1f3a.", "XYZ.1", "1.2.3", "11111111111111111.1"]) expect(parseIdText(text)).toBeNull();
  });
});
