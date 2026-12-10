// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Updates from the engine: applying them, and the cursor and selection they bring.

import {
  type CursorUpdate,
  decodeUpdate,
  FLAG_CAN_REDO,
  FLAG_CAN_UNDO,
  FLAG_DIRTY,
  FLAG_RESET,
  type Id,
  sameId,
  type SelectionRef,
  START,
  type System,
  type Update,
} from "../bridge/protocol";
import type { Pos } from "./types";
import { ViewCursor } from "./cursor";

const EMPTY = new Uint8Array(0);
const EMPTY_BANDS = new Uint32Array(0);

export abstract class ViewUpdates extends ViewCursor {
  apply(update: Update): void {
    const titleBefore = this.system?.title;
    if (update.flags & FLAG_RESET && update.system) {
      this.keepTargetAcross(update.system);
      this.system = update.system;
      this.generation = update.generation;
      this.columns.clear();
      this.pending.clear();
      this.renderer.clearColumns();
      this.systems = [];
      // A background fetch of the previous view stops by itself (it checks the generation).
      this.backgroundFetch = false;
      this.allColumnsAt = 0;
      this.onSystem(update.system);
    }
    // The song information changed (the Edit panel's song info, its undo; #303): the title
    // bar and the tab show the new title. Without a new structure the system keeps the old one.
    if (update.title !== null && this.system && update.title !== titleBefore) {
      if (this.system.title !== update.title) this.system = { ...this.system, title: update.title };
      this.onTitle();
    }
    if (update.offsets) this.offsets = update.offsets.slice();
    if (update.systems) this.systems = update.systems;
    for (const column of update.columns) {
      this.renderer.setColumn(
        column.index,
        column.glyphs,
        column.glyphCount,
        column.quads,
        column.quadCount,
        column.glyphBands.slice(),
        column.quadBands.slice(),
      );
      // The items live on the GPU now. Dropping them here (and copying the small band
      // tables above) lets the message buffer go; only the hit-test data stays.
      column.glyphs = EMPTY;
      column.quads = EMPTY;
      column.glyphBands = EMPTY_BANDS;
      column.quadBands = EMPTY_BANDS;
      // The start of a system (page view) is only drawn: no hit-test data.
      if (column.index < START) this.columns.set(column.index, column);
    }
    this.canUndo = (update.flags & FLAG_CAN_UNDO) !== 0;
    this.canRedo = (update.flags & FLAG_CAN_REDO) !== 0;
    this.dirty = (update.flags & FLAG_DIRTY) !== 0;
    if (update.timings.total > 0) this.lastTimings = update.timings;
    if (update.cursor) this.takeCursor(update.cursor);
    else if (this.cursor) this.cursor = this.refind(this.cursor);
    if (update.selection) this.takeSelection(update.selection);
    if (update.problem) this.onProblem(update.problem.code, update.problem.detail);
    this.onStatus();
    for (const listener of this.updateListeners) listener(update);
    if (update.cursor || update.selection || update.flags & FLAG_RESET) this.notifyTarget();
  }

  /** A new view (bars or tracks were added, removed or moved): the cursor and the selection
   * name their staves and bars by ID, so they follow them to their new indices. */
  private keepTargetAcross(next: System): void {
    const old = this.system;
    if (!old) return;
    const staffIndex = (index: number): number => {
      const id = old.modelStaves[index]?.id;
      return id ? next.modelStaves.findIndex((s) => sameId(s.id, id)) : -1;
    };
    const barIndex = (bar: Id, fallback: number): number => {
      const found = next.masterBars.findIndex((b) => sameId(b, bar));
      return found >= 0 ? found : Math.min(fallback, next.masterBars.length - 1);
    };
    const cursor = this.cursor;
    if (cursor) {
      const staff = staffIndex(cursor.staff);
      this.cursor = staff < 0 ? null : { ...cursor, staff, column: barIndex(cursor.bar, cursor.column) };
    }
    const selection = this.selection;
    if (selection) {
      const first = staffIndex(selection.staves[0]);
      const last = staffIndex(selection.staves[1]);
      const anchor = staffIndex(selection.anchorStaff);
      if (first < 0 || last < 0 || anchor < 0) {
        this.selection = null;
      } else {
        const pos = (p: Pos): Pos => ({ ...p, column: barIndex(p.bar, p.column) });
        const notes = selection.notes
          ?.map((n) => ({ ...n, pos: pos(n.pos), staff: staffIndex(n.staff) }))
          .filter((n) => n.staff >= 0);
        // Whole tracks keep the staves that are still in the song.
        const trackStaves = selection.trackStaves?.filter((id) => next.tracks.some((t) => t.staves.some((s) => sameId(s, id))));
        this.selection = {
          ...selection,
          trackStaves: trackStaves?.length ? trackStaves : undefined,
          notes: notes ?? null,
          anchor: pos(selection.anchor),
          focus: pos(selection.focus),
          anchorStaff: anchor,
          staves: [Math.min(first, last), Math.max(first, last)],
        };
      }
    }
  }

  /** Applies an update the engine sent for a request that wasn't an edit command (inspector
   * and drum grid writes): the same as the answer to an edit. */
  applyExternal(buffer: ArrayBuffer): void {
    this.apply(decodeUpdate(buffer));
    this.drawNow();
  }

  /** The engine says where the cursor is after an editing command (update version 4). */
  private takeCursor(c: CursorUpdate): void {
    const staff = this.system?.modelStaves.findIndex((s) => sameId(s.id, c.staff)) ?? -1;
    if (staff < 0) return;
    const string = c.string === 255 ? (this.cursor?.string ?? 0) : c.string;
    this.cursor = { staff, column: c.column, bar: c.bar, voice: c.voice, beat: c.beat, string };
    this.scrollToCursor();
  }

  /** The selection a paste left (update version 4). */
  private takeSelection(ref: SelectionRef): void {
    const system = this.system;
    if (!system) return;
    const indices = ref.staves
      .map((id) => system.modelStaves.findIndex((s) => sameId(s.id, id)))
      .filter((k) => k >= 0);
    if (indices.length === 0) return;
    const column = (bar: Id) => Math.max(0, system.masterBars.findIndex((b) => sameId(b, bar)));
    this.selection = {
      anchor: { column: column(ref.startBar), bar: ref.startBar, beat: ref.startBeat },
      focus: { column: column(ref.endBar), bar: ref.endBar, beat: ref.endBeat },
      anchorStaff: Math.min(...indices),
      staves: [Math.min(...indices), Math.max(...indices)],
      voices: ref.voices,
      pieces: ref.pieces,
      notes: null,
      wholeBars: ref.wholeBars,
      trackStaves: ref.wholeTracks ? ref.staves : undefined,
    };
  }
}
