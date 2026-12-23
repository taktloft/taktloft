// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Loading columns: the visible ones now, the rest in the background.

import { decodeUpdate } from "../bridge/protocol";
import { ViewUpdates } from "./updates";

/**
 * Bytes per background request. Smaller batches let an edit typed while a big song is still
 * loading get through sooner; one round trip costs about a millisecond up to ~200 KB on
 * WebKitGTK (ADR 0004).
 */
const BATCH_BYTES = 128 * 1024;

export abstract class ViewLoading extends ViewUpdates {
  /** Fetches columns that aren't here yet: the visible ones now, the others in batches. */
  fetchMissing(): void {
    // The page view fetches the systems in view and one more on either side; scrolling
    // fetches the rest. The horizontal view then loads everything in the background.
    const [first, last] = this.isPage ? this.visibleColumns(1) : this.visibleColumns();
    const margin = this.isPage ? 0 : 2;
    const visible: number[] = [];
    for (let i = Math.max(0, first - margin); i <= last + margin && i < this.offsets.length - 1; i++) {
      if (!this.columns.has(i) && !this.pending.has(i)) visible.push(i);
    }
    if (visible.length > 0) void this.fetch(visible[0], visible[visible.length - 1] + 1, true);
    else if (this.isPage && this.allColumnsAt === 0 && this.pending.size === 0) this.allColumnsAt = performance.now();
    if (!this.isPage && !this.backgroundFetch) {
      this.backgroundFetch = true;
      void this.fetchRest();
    }
  }

  private async fetch(from: number, to: number, draw: boolean): Promise<void> {
    for (let i = from; i < to; i++) this.pending.add(i);
    const generation = this.generation;
    const epoch = this.epoch;
    const update = decodeUpdate(await this.transport.columns(from, to));
    if (epoch !== this.epoch) return;
    for (let i = from; i < to; i++) this.pending.delete(i);
    // The answer may be about another view: a new one started, or another song came to the
    // front, while the request was under way.
    if (generation !== this.generation || update.generation !== generation) return;
    this.apply(update);
    if (this.isPage && this.allColumnsAt === 0) this.allColumnsAt = performance.now();
    // A background batch that holds columns now in view is drawn at once, not at the end of
    // the whole background load (issue #502).
    const [first, last] = this.isPage ? this.visibleColumns(1) : this.visibleColumns();
    if (draw || (from <= last && to > first)) this.requestDraw();
  }

  /** Everything else, in the background, one batch at a time, edits first. */
  private async fetchRest(): Promise<void> {
    const generation = this.generation;
    const epoch = this.epoch;
    const count = this.offsets.length - 1;
    // Columns per batch, from the size of those already here.
    let bytes = 0;
    for (const column of this.columns.values()) bytes += column.glyphCount * 16 + column.quadCount * 24;
    const perColumn = this.columns.size > 0 ? bytes / this.columns.size : 16 * 1024;
    const batch = Math.max(1, Math.min(64, Math.floor(BATCH_BYTES / perColumn)));
    for (let start = 0; start < count; start += batch) {
      const end = Math.min(count, start + batch);
      let missing = false;
      for (let i = start; i < end; i++) if (!this.columns.has(i) && !this.pending.has(i)) missing = true;
      if (!missing) continue;
      await this.edits;
      await new Promise((resolve) => setTimeout(resolve, 0));
      if (generation !== this.generation || epoch !== this.epoch) return;
      await this.fetch(start, end, false);
      if (generation !== this.generation || epoch !== this.epoch) return;
    }
    this.backgroundFetch = false;
    if (this.columns.size === count && this.allColumnsAt === 0) this.allColumnsAt = performance.now();
    // The staves moved while the rest was loading: what was here before comes again.
    if (this.droppedColumns) {
      this.droppedColumns = false;
      this.fetchMissing();
    }
    this.requestDraw();
  }

  /** Loads column `index` if it isn't here yet (to put the cursor there). */
  async ensureColumn(index: number): Promise<void> {
    if (index < 0 || index >= this.offsets.length - 1 || this.columns.has(index)) return;
    await this.fetch(index, index + 1, true);
  }
}
