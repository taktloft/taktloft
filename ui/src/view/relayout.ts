// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The view mode, zoom and cutting the systems again when the width changes.

import { decodeUpdate } from "../bridge/protocol";
import { layoutKind, type ViewMode } from "../bridge/viewmodes";
import { trackBands } from "./bands";
import { ZOOM_MAX, ZOOM_MIN } from "./constants";
import { PAGE_GAP_MM, pageNear } from "./pages";
import { ViewTabs } from "./tabs";

/** How long after the last resize or zoom the page view cuts its systems again. */
const RELAYOUT_DELAY_MS = 120;

export abstract class ViewRelayout extends ViewTabs {
  resize(): void {
    const dpr = window.devicePixelRatio || 1;
    const width = Math.round(this.canvas.clientWidth * dpr);
    const height = Math.round(this.canvas.clientHeight * dpr);
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
      // A new size clears the canvas: drawing now, not on the next frame, keeps the frame in
      // between from showing an empty score (#516).
      this.scheduleRelayout();
      this.resizePages();
      this.drawNow();
      return;
    }
    this.scheduleRelayout();
    this.resizePages();
    this.requestDraw();
  }

  private resizePages(): void {
    if (!this.paper) return;
    this.rearrange(this.placeOnPage(0, 0));
    this.onPagesResized();
  }

  setZoom(zoom: number, anchorCssX = this.canvas.clientWidth / 2, anchorCssY = 0): void {
    const worldX = this.x + anchorCssX / this.scale;
    const place = this.placeOnPage(anchorCssX, anchorCssY);
    this.zoom = Math.max(ZOOM_MIN, Math.min(ZOOM_MAX, zoom));
    this.onZoom();
    if (place) {
      // The pages only need another arrangement; what is at the anchor stays there.
      this.rearrange(place);
      return;
    }
    // The page view's systems fill the width: a new zoom cuts them again, once it has
    // settled. In both views a track may need another height for its controls (#571).
    if (this.isPage) this.x = 0;
    else this.x = worldX - anchorCssX / this.scale;
    this.scheduleRelayout();
    this.requestDraw();
  }

  /** On paper: the page nearest to a point of the canvas, and the point from that page's corner. */
  private placeOnPage(cssX: number, cssY: number): { page: number; dx: number; dy: number; cssX: number; cssY: number } | null {
    if (!this.paper) return null;
    const [x, y] = [this.x + cssX / this.scale, this.y + cssY / this.scale];
    const page = pageNear(this.paper, x, y);
    const corner = this.paper.pages[page] ?? { x: 0, y: 0 };
    return { page, dx: x - corner.x, dy: y - corner.y, cssX, cssY };
  }

  /** Arranges the pages for the view's size and zoom, with `place` where it was on the screen. */
  private rearrange(place: ReturnType<ViewRelayout["placeOnPage"]>): void {
    this.placeSystems();
    const corner = place && this.paper?.pages[place.page];
    if (place && corner) {
      this.x = corner.x + place.dx - place.cssX / this.scale;
      this.y = corner.y + place.dy - place.cssY / this.scale;
    }
    this.clampScroll();
    this.requestDraw();
  }

  /** The zoom at which a page is as wide as the view, wholly in it, or two fit side by side. */
  zoomToFit(what: "width" | "page" | "two"): number {
    const paper = this.paper;
    if (!paper) return this.zoom;
    const gap = PAGE_GAP_MM / paper.spaceMm;
    const pages = what === "two" ? 2 : 1;
    // A little less, so that rounding doesn't leave the last page out.
    const wide = (0.999 * this.canvas.clientWidth) / (pages * (paper.width + gap) + gap);
    const high = this.canvas.clientHeight / (paper.height + 2 * gap);
    return (what === "page" ? Math.min(wide, high) : wide) / this.unzoomedScale;
  }

  /** The height every track needs beside the score for its name and controls, in CSS px (0:
   * none). The track headers set it (#571); a track too short for it gets room below. */
  setTrackRoom(px: number): void {
    if (px === this.trackRoom) return;
    this.trackRoom = px;
    this.scheduleRelayout();
  }

  /** Whether a track would get another height than it has now: the room the tracks need at
   * this zoom differs from what the engine was asked for, and some track is short enough to
   * be padded, now or then. */
  private roomChanged(): boolean {
    const system = this.system;
    const want = this.wantedRoom();
    if (!system || want === this.sentRoom) return false;
    const limit = Math.max(want, this.sentRoom) + 3;
    const systems = this.isPage ? this.systems.keys() : [0];
    for (const k of systems) {
      const bands = trackBands(system, this.stavesOf(k), this.systemHeight(k));
      if (bands.some((band) => band.bottom - band.top < limit)) return true;
    }
    return false;
  }

  /** Shows the score in another view, keeping the bar in view: at `zoom`, or smaller where
   * the pages need it to have `fit` in view (zoomToFit). */
  async setMode(mode: ViewMode, zoom = this.zoom, fit?: "width" | "page" | "two"): Promise<void> {
    if (mode === this.mode) return;
    const bar = this.anchorBar();
    const again = layoutKind(mode) !== this.kind;
    this.mode = mode;
    this.followedSystem = null;
    this.zoom = zoom;
    const fitPages = () => {
      if (fit && this.paper) this.zoom = Math.max(ZOOM_MIN, Math.min(zoom, this.zoomToFit(fit)));
      this.placeSystems();
      this.onZoom();
    };
    if (!again) {
      fitPages();
      this.showBar(bar);
      this.requestDraw();
      this.fetchMissing();
      return;
    }
    await this.restart(bar, fitPages);
  }

  /** The master bar the view is anchored on: the cursor's if it is in view, else the first
   * one in view. */
  private anchorBar(): number {
    const [first, last] = this.visibleColumns();
    const cursor = this.cursor?.column;
    return cursor !== undefined && cursor >= first && cursor <= last ? cursor : Math.max(0, first);
  }

  /** On paper: scrolls to the system of bar `bar`; to its page if that fits. */
  private showBar(bar: number): void {
    const paper = this.paper;
    if (!paper) return;
    const k = this.systemOf(bar);
    const page = paper.pages.findIndex((p) => k < p.end);
    const { x, y } = paper.pages[page] ?? { x: 0, y: 0 };
    this.x = x;
    this.y = y;
    this.reveal(x - 1, y - 1, x + paper.width + 1, y + paper.height + 1);
    this.revealSystem(k, this.columnX(bar));
    // A page's first system shows with what is above it (the title), if that leaves it room.
    const above = this.systemTop(k) - y;
    if (page >= 0 && k === (paper.pages[page - 1]?.end ?? 0) && above < this.canvas.clientHeight / this.scale / 2) {
      this.y = Math.max(0, y - PAGE_GAP_MM / paper.spaceMm);
      this.clampScroll();
    }
  }

  /** The engine draws something differently now: a new view of the same place. Before the
   * first view: nothing. */
  async refresh(): Promise<void> {
    if (this.system) await this.restart(null);
  }

  /**
   * Starts a new view of the current mode and width, scrolled to `bar`; without one, at the
   * same place. That is where the view is when the new layout arrives, not when it was asked
   * for: meanwhile the user may have scrolled, or a song's place come back (#895). `arrived`
   * runs before the new view shows.
   */
  private restart(bar: number | null, arrived?: () => void): Promise<void> {
    clearTimeout(this.relayoutTimer);
    this.edits = this.edits.then(async () => {
      const width = this.requestWidth();
      const update = decodeUpdate(await this.transport.view(width, this.kind, this.room()));
      const sameWidth = Math.abs(width - this.pageWidth) < 0.5;
      const at = bar ?? this.anchorBar();
      const [x, y] = [this.x, this.y];
      const before = this.systemOf(at);
      const [left, top, height] = [this.systemLeft(before), this.systemTop(before), this.systemHeight(before)];
      const paper = this.paper?.width;
      const restored = bar === null ? this.restoredPlace(width) : null;
      this.pageWidth = width;
      this.apply(update);
      arrived?.();
      if (restored) this.restorePlaceAgain(restored);
      else if (this.isPage && bar === null && this.paper?.width === paper && (sameWidth || this.paper)) {
        // With the same width (on paper: of the pages) the systems hold the same bars: this one
        // stays where it is on the screen; one that starts above it, as far through.
        const system = this.systemOf(at);
        this.x = x + this.systemLeft(system) - left;
        const into = y - top;
        this.y = this.systemTop(system) + (into > 0 && height > 0 ? (into * this.systemHeight(system)) / height : into);
        this.clampScroll();
      } else if (this.isPage) {
        this.x = 0;
        this.y = this.systemTop(this.systemOf(at)) - 1;
        this.showBar(at);
        this.clampScroll();
      } else {
        [this.x, this.y] = bar === null ? [x, y] : [Math.max(-2, this.offsets[at] - 2), 0];
        this.clampScroll();
      }
      this.drawNow();
      this.fetchMissing();
    });
    return this.edits;
  }

  /** The page view cuts its systems again when the view or the zoom changed the width; both
   * views start again when a track needs another height for its controls. */
  protected scheduleRelayout(): void {
    if (!this.system) return;
    clearTimeout(this.relayoutTimer);
    this.relayoutTimer = setTimeout(() => {
      const width = this.kind === "page" && Math.abs(this.systemWidth() - this.pageWidth) >= 0.5;
      if (width || this.roomChanged()) void this.restart(null);
    }, RELAYOUT_DELAY_MS);
  }
}
