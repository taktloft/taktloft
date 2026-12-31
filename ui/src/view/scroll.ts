// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Scrolling: the camera's position and its limits.

import { ViewLookup } from "./lookup";
import { systemsOf } from "./pages";

export abstract class ViewScroll extends ViewLookup {
  /** The scroll place a song came back with (`restoreView`), where that put the view (inside
   * the layout of that moment) and the width it was for; null once the view has moved. */
  protected restored: { x: number; y: number; at: [number, number]; width: number } | null = null;

  /**
   * Scrolls up or down until model staff `staff` is in view, in the system of the cursor's
   * bar (page view). Leaves the scroll alone if it is.
   */
  scrollToStaff(staff: number): void {
    const system = this.system;
    const model = system?.modelStaves[staff];
    if (!system || !model) return;
    const column = this.cursor?.column ?? 0;
    const staves = this.columnStaves(column);
    let top = Infinity;
    let bottom = -Infinity;
    for (const index of [model.standard, model.tab]) {
      const drawn = index >= 0 ? staves[index] : undefined;
      if (!drawn) continue;
      top = Math.min(top, drawn.top);
      bottom = Math.max(bottom, drawn.top + (drawn.lines - 1) * drawn.lineSpacing);
    }
    if (!Number.isFinite(top)) return;
    const base = this.columnY(column);
    top += base - 2;
    bottom += base + 2;
    const visible = this.canvas.clientHeight / this.scale;
    if (top >= this.y && bottom <= this.y + visible) return;
    // In the middle of the view, or at its top if the staff is taller than the view.
    this.y = top - Math.max(0, (visible - (bottom - top)) / 2);
    this.clampScroll();
    this.requestDraw();
  }

  scrollBy(dx: number, dy: number): void {
    if (dx !== 0 || dy !== 0) this.restored = null;
    this.y += dy;
    if (this.paper) {
      this.x += dx;
    } else if (this.isPage) {
      this.x = 0;
    } else {
      const end = this.offsets[this.offsets.length - 1] ?? 0;
      this.x = Math.max(-4, Math.min(end - this.widthInStaffSpaces / 2, this.x + dx));
      if (dx !== 0) this.cursorFollowed = false;
    }
    this.clampScroll();
    this.requestDraw();
  }

  /** Scrolls to world position (x, y), within the same limits as `scrollBy`. */
  scrollTo(x: number, y: number): void {
    this.scrollBy(x - this.x, y - this.y);
  }

  /** The first bar on page `page` (0-based); null without such a page. */
  firstBarOf(page: number): number | null {
    if (!this.paper?.pages[page]) return null;
    return this.systems[systemsOf(this.paper, page)[0]]?.first ?? null;
  }

  /** Scrolls to the top of page `page` (0-based), as far as the pages go. */
  scrollToPage(page: number): void {
    const place = this.paper?.pages[page];
    if (place) this.scrollTo(place.x - 1, place.y - 1);
  }

  /**
   * What a scrollbar shows on one axis, in staff spaces: the extent scrolled through (the
   * content, widened to include the view where it is beyond it), the visible size and where the
   * view starts. Null when everything fits (no scrollbar), and always for the continuous page
   * view's horizontal axis (its systems fill the width).
   */
  scrollExtent(axis: "x" | "y"): { start: number; end: number; size: number; position: number } | null {
    if (!this.system) return null;
    let start: number;
    let end: number;
    let size: number;
    let position: number;
    if (axis === "x") {
      if (this.isPage && !this.paper) return null;
      size = this.widthInStaffSpaces;
      position = this.x;
      start = Math.min(this.paper ? 0 : -2, position);
      const content = this.paper ? this.paperSize.width : (this.offsets[this.offsets.length - 1] ?? 0) + 2;
      end = Math.max(content, position + size);
    } else {
      size = this.canvas.clientHeight / this.scale;
      position = this.y;
      start = Math.min(0, position);
      end = Math.max(this.contentHeight(), position + size);
    }
    if (end - start <= size + 0.01 || size <= 0) return null;
    return { start, end, size, position };
  }

  /** Scrolls until a rectangle of the world is in view, no further than it takes; one that
   * doesn't fit shows its top left corner. */
  protected reveal(x0: number, y0: number, x1: number, y1: number): void {
    const [width, height] = [this.widthInStaffSpaces, this.canvas.clientHeight / this.scale];
    const along = (at: number, size: number, from: number, to: number): number => {
      if (from >= at && to <= at + size) return at;
      return from < at || to - from > size ? from : to - size;
    };
    this.x = along(this.x, width, x0, x1);
    this.y = along(this.y, height, y0, y1);
    this.clampScroll();
  }

  /** On paper: shows system `k`, and of one wider than the view the part around world x. */
  protected revealSystem(k: number, x: number): void {
    const left = this.systemLeft(k);
    const right = left + (this.systems[k]?.width ?? 0);
    const width = this.widthInStaffSpaces;
    const wide = right - left > width;
    const [x0, x1] = wide ? [Math.max(left, x - width * 0.2), Math.min(right, x + width * 0.3)] : [left, right];
    const top = this.systemTop(k);
    this.reveal(x0 - 1, top - 1, x1 + 1, top + this.systemHeight(k) + 1);
  }

  /** Keeps the scroll inside the content. */
  protected clampScroll(): void {
    const visible = this.canvas.clientHeight / this.scale;
    if (this.paper) {
      // The pages stay in view, in the middle if all of them fit side by side.
      const { width, height } = this.paperSize;
      const spare = width - this.widthInStaffSpaces;
      this.x = spare <= 0 ? spare / 2 : Math.max(0, Math.min(spare, this.x));
      this.y = Math.max(0, Math.min(Math.max(0, height - visible), this.y));
      return;
    }
    // The page view scrolls until the last system is at the top; the horizontal view has
    // one system, which shows entirely.
    const lastSystem = this.systemHeight(this.systems.length - 1) + this.systemGap;
    const limit = this.contentHeight() - (this.isPage ? Math.min(visible, lastSystem) : visible);
    this.y = Math.max(0, Math.min(Math.max(0, limit), this.y));
  }
}
