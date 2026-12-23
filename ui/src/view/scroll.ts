// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Scrolling: the camera's position and its limits.

import { SYSTEM_GAP } from "./constants";
import { ViewLookup } from "./lookup";

export abstract class ViewScroll extends ViewLookup {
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
    this.y += dy;
    if (this.isPage) {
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

  /**
   * What a scrollbar shows on one axis, in staff spaces: the extent scrolled through (the
   * content, widened to include the view where it is beyond it), the visible size and where the
   * view starts. Null when everything fits (no scrollbar), and always for the page view's
   * horizontal axis (its systems fill the width).
   */
  scrollExtent(axis: "x" | "y"): { start: number; end: number; size: number; position: number } | null {
    if (!this.system) return null;
    let start: number;
    let end: number;
    let size: number;
    let position: number;
    if (axis === "x") {
      if (this.isPage) return null;
      size = this.widthInStaffSpaces;
      position = this.x;
      start = Math.min(-2, position);
      end = Math.max((this.offsets[this.offsets.length - 1] ?? 0) + 2, position + size);
    } else {
      size = this.canvas.clientHeight / this.scale;
      position = this.y;
      start = Math.min(0, position);
      end = Math.max(this.contentHeight(), position + size);
    }
    if (end - start <= size + 0.01 || size <= 0) return null;
    return { start, end, size, position };
  }

  /** Keeps the vertical scroll inside the content. */
  protected clampScroll(): void {
    const visible = this.canvas.clientHeight / this.scale;
    // The page view scrolls until the last system is at the top; the horizontal view has
    // one system, which shows entirely.
    const lastSystem = this.systemHeight(this.systems.length - 1) + SYSTEM_GAP;
    const limit = this.contentHeight() - (this.isPage ? Math.min(visible, lastSystem) : visible);
    this.y = Math.max(0, Math.min(Math.max(0, limit), this.y));
  }
}
