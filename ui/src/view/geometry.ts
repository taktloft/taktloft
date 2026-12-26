// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Geometry: scale, systems, columns and bars in the world, and what part of it is visible.

import type { Staff } from "../bridge/protocol";
import { layoutKind, type LayoutKind } from "../bridge/viewmodes";
import type { Camera } from "../renderer";
import { BASE_SCALE, PAGE_MARGIN, SYSTEM_BAND, USUAL_SPACE_MM } from "./constants";
import { ViewCore } from "./core";
import { arrangePages, pageNear, pagesIn, systemsOf } from "./pages";
import { stackSystems, stavesIn, systemAt } from "./systems";

export abstract class ViewGeometry extends ViewCore {
  /** CSS pixels per staff space at 100 %. */
  protected get unzoomedScale(): number {
    return BASE_SCALE * (this.paper ? this.paper.spaceMm / USUAL_SPACE_MM : 1);
  }

  /** CSS pixels per staff space. */
  get scale(): number {
    return this.zoom * this.unzoomedScale;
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
    return this.mode !== "horizontal";
  }

  /** What the engine lays the score out as. */
  get kind(): LayoutKind {
    return layoutKind(this.mode);
  }

  /** Puts the systems in their places: below each other, or on the arranged pages. */
  protected placeSystems(): void {
    if (this.paper) this.paperSize = arrangePages(this.mode, this.paper, this.systems, this.widthInStaffSpaces);
    else stackSystems(this.systems, this.systemGap);
  }

  /** Width the page view cuts its systems for. */
  protected systemWidth(): number {
    return Math.max(40, this.widthInStaffSpaces - 2 * PAGE_MARGIN);
  }

  /** World y of the top of system `k` (page view; the horizontal view has one, at 0). */
  systemTop(k: number): number {
    return this.isPage ? (this.systems[k]?.top ?? PAGE_MARGIN) : 0;
  }

  /** World x of the left edge of system `k`. */
  systemLeft(k: number): number {
    return this.isPage ? (this.systems[k]?.left ?? PAGE_MARGIN) : 0;
  }

  /** The height of system `k` (the horizontal view has one). */
  systemHeight(k: number): number {
    return (this.isPage ? this.systems[k]?.height : this.system?.height) ?? 0;
  }

  /** The drawn staves of system `k`, their tops counted from the system's top. */
  stavesOf(k: number): Staff[] {
    return this.system ? stavesIn(this.system, this.isPage ? this.systems[k] : undefined) : [];
  }

  /** The system at a point of a page view, the gap below it included; -1 above the first (of the
   * page). */
  protected systemAt(x: number, y: number): number {
    if (!this.paper) return systemAt(this.systems, y);
    const [first, end] = systemsOf(this.paper, pageNear(this.paper, x, y));
    const at = systemAt(this.systems.slice(first, end), y);
    return at < 0 ? -1 : first + at;
  }

  /** The system nearest to a point of a page view. */
  protected systemNear(x: number, y: number): number {
    const at = this.systemAt(x, y);
    if (at >= 0 || !this.paper) return Math.max(0, at);
    const [first] = systemsOf(this.paper, pageNear(this.paper, x, y));
    return Math.min(first, this.systems.length - 1);
  }

  /** The space below system `k` that still counts as its own. */
  protected spaceBelow(k: number): number {
    if (!this.paper) return this.systemGap + SYSTEM_BAND;
    const next = this.systems[k + 1];
    const here = this.systems[k];
    return next && here && next.topOnPage > here.topOnPage ? next.topOnPage - here.topOnPage - here.height : 4;
  }

  /** Total height of what is scrolled through. */
  contentHeight(): number {
    if (!this.isPage) return this.system?.height ?? 0;
    if (this.paper) return this.paperSize.height;
    const last = this.systems.length - 1;
    return last < 0 ? PAGE_MARGIN : this.systemTop(last) + this.systemHeight(last) + this.systemGap;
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
    return this.systemLeft(this.isPage ? this.systemOf(index) : 0) + (this.offsets[index] ?? 0);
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
    if (!system) return 0;
    return system.left + (bar + 1 >= system.end ? system.width : this.offsets[bar + 1]);
  }

  /** World x where master bar `bar` starts: at the system's start for its first bar. */
  protected barStartX(bar: number): number {
    if (!this.isPage) return this.offsets[bar];
    const system = this.systems[this.systemOf(bar)];
    if (!system) return 0;
    return system.left + (bar === system.first ? system.indent : this.offsets[bar]);
  }

  /** The page-view systems in view, first and last (with `extra` more on either side). */
  visibleSystems(extra = 0): [number, number] {
    const count = this.systems.length;
    if (count === 0) return [0, -1];
    const bottom = this.y + this.canvas.clientHeight / this.scale;
    if (this.paper) {
      const [from, to] = this.visiblePages();
      const first = systemsOf(this.paper, from)[0];
      const last = systemsOf(this.paper, to)[1] - 1;
      return [Math.max(0, first - extra), Math.min(count - 1, last + extra)];
    }
    const first = this.systemNear(this.x, this.y);
    const last = this.systemNear(this.x, bottom);
    return [Math.max(0, first - extra), Math.min(count - 1, last + extra)];
  }

  /** The first and the last page in view (on paper). */
  visiblePages(): [number, number] {
    if (!this.paper) return [0, -1];
    return pagesIn(this.paper, this.x, this.y, this.x + this.widthInStaffSpaces, this.y + this.canvas.clientHeight / this.scale);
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
