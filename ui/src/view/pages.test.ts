// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import type { Paper, SystemInfo } from "../bridge/protocol";
import { asViewMode, layoutKind } from "../bridge/viewmodes";
import { arrangePages, PAGE_GAP_MM, pageNear, pagesIn, systemsOf } from "./pages";

/** Three pages, 100 × 150, with two systems on the first two and one on the last. */
function song(): { paper: Paper; systems: SystemInfo[] } {
  const system = (topOnPage: number): SystemInfo => ({
    first: 0, end: 1, startWidth: 0, indent: 0, width: 80, height: 40, staffTops: [], top: 0, left: 0, topOnPage,
  });
  return {
    paper: { width: 100, height: 150, spaceMm: 2, left: 10, pages: [2, 4, 5].map((end) => ({ end, x: 0, y: 0 })) },
    systems: [30, 80, 10, 60, 10].map(system),
  };
}
const GAP = PAGE_GAP_MM / 2;

describe("the arrangement of the pages", () => {
  it("puts one below the other, with their systems", () => {
    const { paper, systems } = song();
    expect(arrangePages("pages", paper, systems, 500)).toEqual({ width: 100 + 2 * GAP, height: 3 * 150 + 4 * GAP });
    expect(paper.pages.map((p) => p.y)).toEqual([GAP, 150 + 2 * GAP, 300 + 3 * GAP]);
    expect(systems.map((s) => s.left)).toEqual(Array(5).fill(GAP + 10));
    expect(systems.map((s) => s.top)).toEqual([GAP + 30, GAP + 80, 150 + 2 * GAP + 10, 150 + 2 * GAP + 60, 300 + 3 * GAP + 10]);
  });

  it("puts them side by side", () => {
    const { paper, systems } = song();
    expect(arrangePages("spread", paper, systems, 50).height).toBe(150 + 2 * GAP);
    expect(paper.pages.map((p) => p.x)).toEqual([GAP, 100 + 2 * GAP, 200 + 3 * GAP]);
    expect(systems[4]?.left).toBe(200 + 3 * GAP + 10);
  });

  it("has as many in a row of the grid as fit, at least one", () => {
    const { paper, systems } = song();
    const rows = (width: number) => {
      arrangePages("grid", paper, systems, width);
      return paper.pages.map((p) => p.y).filter((y, k, all) => all.indexOf(y) === k).length;
    };
    expect(rows(200 + 3 * GAP)).toBe(2);
    expect(rows(200 + 3 * GAP - 1)).toBe(3);
    expect(rows(20)).toBe(3);
    expect(rows(5000)).toBe(1);
  });

  it("finds the pages at a place", () => {
    const { paper, systems } = song();
    arrangePages("grid", paper, systems, 200 + 3 * GAP);
    expect(pageNear(paper, 150, 20)).toBe(1);
    expect(pageNear(paper, 150, 1000)).toBe(2);
    expect(pageNear(paper, -50, -50)).toBe(0);
    expect(pagesIn(paper, 0, 0, 50, 50)).toEqual([0, 0]);
    expect(pagesIn(paper, 0, 0, 200, 300)).toEqual([0, 2]);
    expect(pagesIn(paper, 180, 400, 190, 410)).toEqual([2, 2]);
    expect([0, 1, 2].map((page) => systemsOf(paper, page))).toEqual([[0, 2], [2, 4], [4, 5]]);
  });
});

describe("the view modes", () => {
  it("are known by name", () => {
    expect(asViewMode("grid")).toBe("grid");
    expect(asViewMode("shelf")).toBeNull();
    expect(asViewMode(undefined)).toBeNull();
    expect(["horizontal", "page", "pages", "spread", "grid"].map((mode) => layoutKind(asViewMode(mode) ?? "horizontal"))).toEqual([
      "horizontal", "page", "paper", "paper", "paper",
    ]);
  });
});
