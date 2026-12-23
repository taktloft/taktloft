// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Geometry: scale, systems, columns and bars in the world, and what part of it is visible.

import type { Staff } from "../bridge/protocol";
import type { Camera } from "../renderer";
import { BASE_SCALE, PAGE_MARGIN, SYSTEM_GAP } from "./constants";
import { ViewCore } from "./core";
import { stavesIn, systemAt } from "./systems";

export abstract class ViewGeometry extends ViewCore {
  /** CSS pixels per staff space. */
  get scale(): number {
    return BASE_SCALE * this.zoom;
  }

  get widthInStaffSpaces(): number {
    return this.canvas.clientWidth / this.scale;
  }

  protected camera(): Camera {
    const dpr = window.devicePixelRatio || 1;
    return {
      scale: this.scale * dpr,
      x: this.x,
      y: this.y,
      width: this.canvas.width,
      height: this.canvas.height,
    };
  }

  get isPage(): boolean {
    return this.mode === "page";
  }

  /** Width the page view cuts its systems for. */
  protected systemWidth(): number {
    return Math.max(40, this.widthInStaffSpaces - 2 * PAGE_MARGIN);
  }

  /** World y of the top of system `k` (page view; the horizontal view has one, at 0). */
  systemTop(k: number): number {
    return this.isPage ? (this.systems[k]?.top ?? PAGE_MARGIN) : 0;
  }

  /** The height of system `k` (the horizontal view has one). */
  systemHeight(k: number): number {
    return (this.isPage ? this.systems[k]?.height : this.system?.height) ?? 0;
  }

  /** The drawn staves of system `k`, their tops counted from the system's top. */
  stavesOf(k: number): Staff[] {
    return this.system ? stavesIn(this.system, this.isPage ? this.systems[k] : undefined) : [];
  }

  /** The page-view system at world y: the nearest one above the first and below the last. */
  protected systemNear(y: number): number {
    return Math.max(0, systemAt(this.systems, y));
  }

  /** Total height of what is scrolled through. */
  contentHeight(): number {
    if (!this.isPage) return this.system?.height ?? 0;
    const last = this.systems.length - 1;
    return last < 0 ? PAGE_MARGIN : this.systemTop(last) + this.systemHeight(last) + SYSTEM_GAP;
  }

  /** Index of the page-view system that holds master bar `bar`. */
  systemOf(bar: number): number {
    const systems = this.systems;
    let low = 0;
    let high = systems.length - 1;
    while (low < high) {
      const middle = (low + high) >> 1;
      if (systems[middle].end <= bar) low = middle + 1;
      else high = middle;
    }
    return Math.max(0, low);
  }

  /** World x of a column's left edge. */
  columnX(index: number): number {
    return (this.isPage ? PAGE_MARGIN : 0) + (this.offsets[index] ?? 0);
  }

  /** World y of the top of the system a column is in. */
  columnY(index: number): number {
    return this.isPage ? this.systemTop(this.systemOf(index)) : 0;
  }

  /** The drawn staves of the system a column is in. */
  columnStaves(index: number): Staff[] {
    return this.stavesOf(this.isPage ? this.systemOf(index) : 0);
  }

  /** World x of where master bar `bar` ends (page view: at its system's end if it ends it). */
  protected barEndX(bar: number): number {
    if (!this.isPage) return this.offsets[Math.min(bar + 1, this.offsets.length - 1)];
    const system = this.systems[this.systemOf(bar)];
    return PAGE_MARGIN + (bar + 1 >= system.end ? system.width : this.offsets[bar + 1]);
  }

  /** World x where master bar `bar` starts: at the system's start for its first bar. */
  protected barStartX(bar: number): number {
    if (!this.isPage) return this.offsets[bar];
    const system = this.systems[this.systemOf(bar)];
    return PAGE_MARGIN + (bar === system.first ? 0 : this.offsets[bar]);
  }

  /** The page-view systems in view, first and last (with `extra` more on either side). */
  visibleSystems(extra = 0): [number, number] {
    const count = this.systems.length;
    if (count === 0) return [0, -1];
    const top = this.y;
    const bottom = this.y + this.canvas.clientHeight / this.scale;
    const first = this.systemNear(top);
    const last = this.systemNear(bottom);
    return [Math.max(0, first - extra), Math.min(count - 1, last + extra)];
  }

  /** Index of the column at world x. */
  columnAt(x: number): number {
    const offsets = this.offsets;
    let low = 0;
    let high = offsets.length - 2;
    while (low < high) {
      const middle = (low + high + 1) >> 1;
      if (offsets[middle] <= x) low = middle;
      else high = middle - 1;
    }
    return Math.max(0, low);
  }

  visibleColumns(extra = 0): [number, number] {
    if (this.isPage) {
      const [first, last] = this.visibleSystems(extra);
      if (last < first) return [0, -1];
      return [this.systems[first].first, this.systems[last].end - 1];
    }
    if (this.offsets.length < 2) return [0, -1];
    const first = this.columnAt(this.x);
    const last = this.columnAt(this.x + this.widthInStaffSpaces);
    return [first, last];
  }

  /** The drawn staves in view, with one more above and below: items of a staff's band can
   * reach a little into its neighbours' (stems, beams). */
  visibleStaves(): [number, number] {
    const staves = this.system?.staves ?? [];
    if (this.isPage) return [0, staves.length - 1];
    const top = this.y;
    const bottom = this.y + this.canvas.clientHeight / this.scale;
    let first = staves.length;
    let last = -1;
    staves.forEach((staff, k) => {
      const staffBottom = staff.top + (staff.lines - 1) * staff.lineSpacing;
      if (staffBottom + 8 >= top && staff.top - 8 <= bottom) {
        first = Math.min(first, k);
        last = Math.max(last, k);
      }
    });
    return last < 0 ? [0, -1] : [Math.max(0, first - 1), Math.min(staves.length - 1, last + 1)];
  }
}
