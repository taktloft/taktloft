// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { drawnLines, type Id, idText, parseIdText, sameId, StaffKind } from "./protocol";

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

describe("the lines of a staff", () => {
  const lines = (kind: StaffKind, count: number) => drawnLines({ kind, lines: count, top: 0, lineSpacing: 1, model: 0 });
  it("are all drawn, but only the middle one of slashes", () => {
    expect(lines(StaffKind.Standard, 5)).toEqual([0, 1, 2, 3, 4]);
    expect(lines(StaffKind.Tab, 6)).toHaveLength(6);
    expect(lines(StaffKind.Slash, 5)).toEqual([2]);
  });
});
