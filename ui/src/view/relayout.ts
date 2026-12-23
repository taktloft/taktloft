// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The view mode, zoom and cutting the systems again when the width changes.

import { decodeUpdate } from "../bridge/protocol";
import { trackBands } from "./bands";
import { ZOOM_MAX, ZOOM_MIN } from "./constants";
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
      this.drawNow();
      return;
    }
    this.scheduleRelayout();
    this.requestDraw();
  }

  setZoom(zoom: number, anchorCssX = this.canvas.clientWidth / 2): void {
    const worldX = this.x + anchorCssX / this.scale;
    this.zoom = Math.max(ZOOM_MIN, Math.min(ZOOM_MAX, zoom));
    this.onZoom();
    // The page view's systems fill the width: a new zoom cuts them again, once it has
    // settled. In both views a track may need another height for its controls (#571).
    if (this.isPage) this.x = 0;
    else this.x = worldX - anchorCssX / this.scale;
    this.scheduleRelayout();
    this.requestDraw();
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
    const want = this.trackRoom > 0 ? Math.ceil(this.trackRoom / this.scale) + 2 : 0;
    if (!system || want === this.sentRoom) return false;
    const limit = Math.max(want, this.sentRoom) + 3;
    const systems = this.isPage ? this.systems.keys() : [0];
    for (const k of systems) {
      const bands = trackBands(system, this.stavesOf(k), this.systemHeight(k));
      if (bands.some((band) => band.bottom - band.top < limit)) return true;
    }
    return false;
  }

  /** Switches between the horizontal and the page view, keeping the bar in view. */
  async setMode(mode: "horizontal" | "page"): Promise<void> {
    if (mode === this.mode) return;
    const bar = this.anchorBar();
    this.mode = mode;
    this.followedSystem = null;
    await this.restart(bar);
  }

  /** The master bar the view is anchored on: the cursor's if it is in view, else the first
   * one in view. */
  private anchorBar(): number {
    const [first, last] = this.visibleColumns();
    const cursor = this.cursor?.column;
    return cursor !== undefined && cursor >= first && cursor <= last ? cursor : Math.max(0, first);
  }

  /** Starts a new view of the current mode and width, scrolled to `bar`; with `keep`, the
   * horizontal view stays where it is scrolled to. */
  private restart(bar: number, keep = false): Promise<void> {
    clearTimeout(this.relayoutTimer);
    this.edits = this.edits.then(async () => {
      const width = this.requestWidth();
      const [x, y] = [this.x, this.y];
      const update = decodeUpdate(await this.transport.view(width, this.isPage, this.room()));
      this.pageWidth = width;
      this.apply(update);
      this.x = this.isPage ? 0 : -2;
      this.y = this.isPage ? this.systemTop(this.systemOf(bar)) - 1 : 0;
      if (!this.isPage) this.x = Math.max(-2, this.offsets[bar] - 2);
      if (!this.isPage && keep) [this.x, this.y] = [x, y];
      this.clampScroll();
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
      const width = this.isPage && Math.abs(this.systemWidth() - this.pageWidth) >= 0.5;
      if (width || this.roomChanged()) void this.restart(this.anchorBar(), true);
    }, RELAYOUT_DELAY_MS);
  }
}
