// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The pages on paper (#143): the engine says how large a page is and which systems are where on
// it; the view only arranges the pages (one below the other, side by side, as a grid), so
// changing the arrangement or the zoom needs no new layout.

import type { Paper, SystemInfo } from "../bridge/protocol";
import type { ViewMode } from "../bridge/viewmodes";

/** The space around the pages and between them, in millimetres. */
export const PAGE_GAP_MM = 6;

/** How many pages a row of the arrangement has. */
export function pagesPerRow(mode: ViewMode, paper: Paper, gap: number, viewWidth: number): number {
  if (mode === "spread") return Math.max(1, paper.pages.length);
  if (mode !== "grid") return 1;
  const fit = Math.floor((viewWidth - gap) / (paper.width + gap) + 1e-6);
  return Math.max(1, Math.min(paper.pages.length, fit));
}

/** Gives each page its place, and each system its own on it. Returns the size of it all. */
export function arrangePages(mode: ViewMode, paper: Paper, systems: SystemInfo[], viewWidth: number): { width: number; height: number } {
  const gap = PAGE_GAP_MM / paper.spaceMm;
  const perRow = pagesPerRow(mode, paper, gap, viewWidth);
  let first = 0;
  for (const [index, page] of paper.pages.entries()) {
    page.x = gap + (index % perRow) * (paper.width + gap);
    page.y = gap + Math.floor(index / perRow) * (paper.height + gap);
    for (const system of systems.slice(first, page.end)) {
      system.left = page.x + paper.left;
      system.top = page.y + system.topOnPage;
    }
    first = page.end;
  }
  const rows = Math.ceil(paper.pages.length / perRow);
  return { width: gap + perRow * (paper.width + gap), height: gap + rows * (paper.height + gap) };
}

/** The page nearest to a point. */
export function pageNear(paper: Paper, x: number, y: number): number {
  let best = 0;
  let nearest = Infinity;
  for (const [index, page] of paper.pages.entries()) {
    const dx = Math.max(page.x - x, x - page.x - paper.width, 0);
    const dy = Math.max(page.y - y, y - page.y - paper.height, 0);
    const distance = Math.hypot(dx, dy);
    if (distance < nearest) [best, nearest] = [index, distance];
  }
  return best;
}

/** The first and the last page that reach into a rectangle; the nearest one if none does. */
export function pagesIn(paper: Paper, x0: number, y0: number, x1: number, y1: number): [number, number] {
  let first = -1;
  let last = -1;
  for (const [index, page] of paper.pages.entries()) {
    if (page.x > x1 || page.x + paper.width < x0 || page.y > y1 || page.y + paper.height < y0) continue;
    if (first < 0) first = index;
    last = index;
  }
  if (first >= 0) return [first, last];
  const near = pageNear(paper, (x0 + x1) / 2, (y0 + y1) / 2);
  return [near, near];
}

/** The systems of page `page`: the first and the one after the last. */
export function systemsOf(paper: Paper, page: number): [number, number] {
  return [paper.pages[page - 1]?.end ?? 0, paper.pages[page]?.end ?? 0];
}
