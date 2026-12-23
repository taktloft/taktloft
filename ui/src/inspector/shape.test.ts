// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { COLUMNS_FROM, CRAMPED_BELOW, editShape, STRIP_BELOW } from "./shape";

describe("editShape", () => {
  it("keeps the side column as one column", () => {
    expect(editShape(300, 566)).toBe("column");
    expect(editShape(220, 200)).toBe("column");
  });

  it("makes a strip of a short, wide panel (top and bottom)", () => {
    expect(editShape(1552, 195)).toBe("strip");
    expect(editShape(1552, 272)).toBe("strip");
  });

  it("opens into columns with width and height", () => {
    expect(editShape(1333, 861)).toBe("columns");
    expect(editShape(731, 592)).toBe("columns");
  });

  it("gives the tabs' height to the content when short and narrow", () => {
    // The compact layout's sheet at 200 % and at 320×256.
    expect(editShape(533, 164)).toBe("cramped");
    expect(editShape(355, 113)).toBe("cramped");
  });

  it("changes shape exactly at its limits", () => {
    expect(editShape(COLUMNS_FROM - 1, STRIP_BELOW - 1)).toBe("column");
    expect(editShape(COLUMNS_FROM, STRIP_BELOW - 1)).toBe("strip");
    expect(editShape(COLUMNS_FROM, STRIP_BELOW)).toBe("columns");
    expect(editShape(COLUMNS_FROM - 1, CRAMPED_BELOW - 1)).toBe("cramped");
    expect(editShape(COLUMNS_FROM - 1, CRAMPED_BELOW)).toBe("column");
  });
});
