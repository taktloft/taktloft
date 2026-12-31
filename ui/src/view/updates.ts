// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Updates from the engine: applying them, and the cursor and selection they bring.

import {
  type CursorUpdate,
  decodeUpdate,
  FLAG_CAN_REDO,
  FLAG_CAN_UNDO,
  FLAG_DIRTY,
  FLAG_PICKUP,
  FLAG_RESET,
  type Id,
  PAGE,
  parseIdText,
  sameId,
  type SelectionRef,
  START,
  type System,
  type Update,
} from "../bridge/protocol";
import type { ReplayInfo, ReplayNote } from "../bridge/api";
import type { Cursor, Pos, SelectedNote } from "./types";
import { ViewTexts } from "./texts";
import { movedStaves } from "./systems";
import { setPickup } from "../barnumbers";

const EMPTY = new Uint8Array(0);
const EMPTY_BANDS = new Uint32Array(0);

export abstract class ViewUpdates extends ViewTexts {
  apply(update: Update): void {
    const titleBefore = this.system?.title;
    const offsetsBefore = this.offsets;
    const anchor = this.anchorStaff();
    let orphan: Cursor | null = null;
    if (update.flags & FLAG_RESET && update.system) {
      orphan = this.keepTargetAcross(update.system);
      this.system = update.system;
      this.generation = update.generation;
      this.columns.clear();
      this.pending.clear();
      this.renderer.clearColumns();
      this.systems = [];
      this.paper = null;
      // A background fetch of the previous view stops by itself (it checks the generation).
      this.backgroundFetch = false;
      this.allColumnsAt = 0;
      this.onSystem(update.system);
      this.onPaper();
    }
    // The song information changed (the Edit panel's song info, its undo; #303): the title
    // bar and the tab show the new title. Without a new structure the system keeps the old one.
    if (update.title !== null && this.system && update.title !== titleBefore) {
      if (this.system.title !== update.title) this.system = { ...this.system, title: update.title };
      this.onTitle();
    }
    if (update.offsets) this.offsets = update.offsets.slice();
    if (update.systems) {
      this.systems = update.systems;
      this.systemGap = update.systemGap;
      this.paper = update.paper;
      this.placeSystems();
      this.onPaper();
    }
    if (update.line && this.system) this.placeLine(this.system, update.line);
    if (update.dropped.length > 0) this.droppedColumns = true;
    for (const index of update.dropped) {
      this.columns.delete(index);
      this.renderer.dropColumn(index);
      this.renderer.dropColumn(START + index);
    }
    this.keepAnchor(anchor);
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
      // The start of a system and the texts of a page are only drawn: no hit-test data.
      if (column.index < PAGE) this.columns.set(column.index, column);
    }
    this.canUndo = (update.flags & FLAG_CAN_UNDO) !== 0;
    this.canRedo = (update.flags & FLAG_CAN_REDO) !== 0;
    this.dirty = (update.flags & FLAG_DIRTY) !== 0;
    setPickup((update.flags & FLAG_PICKUP) !== 0);
    if (update.timings.total > 0) this.lastTimings = update.timings;
    // Once the new columns are here. On the staff that took the removed one's place.
    if (orphan) this.cursor = this.placeInstead(Math.min(orphan.staff, (this.system?.modelStaves.length ?? 1) - 1), orphan);
    const cursor = this.cursor;
    if (update.cursor) this.takeCursor(update.cursor, update.replay !== null);
    else if (this.cursor) this.cursor = this.refind(this.cursor);
    if (update.selection) this.takeSelection(update.selection, update.replay?.notes);
    else if (update.replay && update.cursor && !this.keepsSelection(update.replay, cursor)) this.selection = null;
    if (update.offsets) this.followOffsets(offsetsBefore);
    if (update.problem) this.onProblem(update.problem.code, update.problem.detail);
    this.onStatus();
    for (const listener of this.updateListeners) listener(update);
    if (update.cursor || update.selection || update.flags & FLAG_RESET) this.notifyTarget();
  }

  /** Whether the user's selection outlasts an undo or redo that selects nothing: it does where
   * nothing in the score changed (a fader), and the cursor is still where it was, `before`. */
  private keepsSelection(replay: ReplayInfo, before: Cursor | null): boolean {
    const now = this.cursor;
    // The staves have other places now.
    if (replay.inScore || ["addTrack", "removeTrack", "moveTrack", "staves"].includes(replay.kind)) return false;
    return !!before && !!now && now.staff === before.staff && now.column === before.column && now.voice === before.voice && sameId(now.bar, before.bar);
  }

  /** An edit's update. Where it gave the pages another size (the paper, its orientation, the
   * staff height), fitted pages are fitted again. */
  protected applyEdit(update: Update): void {
    const before = this.paper;
    this.apply(update);
    const now = this.paper;
    if (before && now && (before.width !== now.width || before.height !== now.height)) this.onPagesResized();
  }

  /** The horizontal view: where its staves are. Their places are part of `system` there. */
  private placeLine(system: System, line: { height: number; staffTops: number[] }): void {
    if (system.height === line.height && system.staves.every((s, k) => s.top === line.staffTops[k])) return;
    this.system = { ...system, height: line.height, staves: movedStaves(system.staves, line.staffTops) };
  }

  /** What an update must not move on the screen: the staff the cursor is on if its system is
   * in view, else the first system in view. Null at the top of the song. */
  private anchorStaff(): { column: number; staff: number | null; x: number; y: number } | null {
    if (!this.system || (this.y <= 0 && !(this.paper && this.x > 0))) return null;
    const visible = this.canvas.clientHeight / this.scale;
    const cursor = this.cursor;
    if (cursor && cursor.column < this.offsets.length - 1) {
      const y = this.anchorY(cursor.column, cursor.staff);
      const x = this.anchorX(cursor.column);
      const beside = this.paper !== null && (x > this.x + this.widthInStaffSpaces || x < this.x - this.paper.width);
      if (y !== null && y > this.y - 5 && y < this.y + visible && !beside) return { column: cursor.column, staff: cursor.staff, x, y };
    }
    if (!this.isPage) return null;
    const column = this.systems[this.visibleSystems()[0]]?.first;
    return column === undefined ? null : { column, staff: null, x: this.anchorX(column), y: this.columnY(column) };
  }

  /** World x of the system a column is in. */
  private anchorX(column: number): number {
    return this.systemLeft(this.isPage ? this.systemOf(column) : 0);
  }

  /** World y of the drawn staff with the cursor's box (the tab, if a model staff has one) at a
   * column; of the system's top for null. */
  private anchorY(column: number, staff: number | null): number | null {
    if (staff === null) return this.columnY(column);
    const model = this.system?.modelStaves[staff];
    const drawn = model && this.columnStaves(column)[model.tab >= 0 ? model.tab : model.standard];
    return drawn ? this.columnY(column) + drawn.top : null;
  }

  /** Whether that drawn staff is wholly in view. */
  private staffInView(column: number, staff: number): boolean {
    const y = this.anchorY(column, staff);
    const visible = this.canvas.clientHeight / this.scale;
    return y !== null && y >= this.y && y + 8 <= this.y + visible;
  }

  /** Scrolls by as much as the systems and staves above the anchor grew or shrank (#167). */
  private keepAnchor(anchor: ReturnType<ViewUpdates["anchorStaff"]>): void {
    if (!anchor) return;
    // A new view keeps the cursor's bar and staff at new indices.
    const at = anchor.staff === null ? anchor : this.cursor;
    const y = at && this.anchorY(at.column, at.staff);
    if (!at || y === null) return;
    const x = this.paper ? this.anchorX(at.column) - anchor.x : 0;
    if (x === 0 && y === anchor.y) return;
    this.x += x;
    this.y += y - anchor.y;
    this.clampScroll();
  }

  /**
   * New offsets came in (horizontal view). The engine counts columns it hasn't laid out yet
   * with an estimated width and answers with the real ones as they are laid out, so the same
   * bar can move a long way between two updates (issue #502: after a bar was added, the song's
   * end went from 560 to 300 staff spaces). What was on screen is drawn again; if the camera
   * was placed to keep the cursor in view it is placed again (unless the playhead is
   * leading); and it never stays past the end of the song, where nothing is drawn.
   */
  private followOffsets(before: Float32Array | number[]): void {
    if (this.isPage) return;
    const offsets = this.offsets;
    // What is in view moved, the cursor's bar moved (it may be far out of view), or the end did.
    let moved = before.length !== offsets.length || offsets[offsets.length - 1] !== before[before.length - 1];
    const cursor = this.cursor;
    if (cursor && offsets[cursor.column] !== before[cursor.column]) moved = true;
    const last = Math.min(this.visibleColumns()[1] + 1, offsets.length - 1);
    for (let i = 0; i <= last && !moved; i++) moved = offsets[i] !== before[i];
    if (!moved) return;
    if (this.cursorFollowed && this.playhead === null) this.scrollCursorIntoView();
    const end = offsets[offsets.length - 1] ?? 0;
    const limit = end - this.widthInStaffSpaces / 2;
    if (this.x > limit) this.x = Math.max(-4, limit);
    this.requestDraw();
  }

  /** A new view (bars or tracks were added, removed or moved): the cursor and the selection
   * name their staves and bars by ID, so they follow them to their new indices. Returns the
   * cursor whose staff is gone, with its bar's new index. */
  private keepTargetAcross(next: System): Cursor | null {
    const old = this.system;
    if (!old) return null;
    const staffIndex = (index: number): number => {
      const id = old.modelStaves[index]?.id;
      return id ? next.modelStaves.findIndex((s) => sameId(s.id, id)) : -1;
    };
    const barIndex = (bar: Id, fallback: number): number => {
      const found = next.masterBars.findIndex((b) => sameId(b, bar));
      return found >= 0 ? found : Math.min(fallback, next.masterBars.length - 1);
    };
    const cursor = this.cursor;
    let orphan: Cursor | null = null;
    if (cursor) {
      const staff = staffIndex(cursor.staff);
      const column = barIndex(cursor.bar, cursor.column);
      this.cursor = staff < 0 ? null : { ...cursor, staff, column };
      if (staff < 0) orphan = { ...cursor, column };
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
    return orphan;
  }

  /** Applies an update the engine sent for a request that wasn't an edit command (inspector
   * and drum grid writes): the same as the answer to an edit. */
  applyExternal(buffer: ArrayBuffer): void {
    this.applyEdit(decodeUpdate(buffer));
    this.drawNow();
  }

  /** The engine says where the cursor is after an editing command (update version 4).
   * `replayed`: by an undo or redo, which scrolls there itself (`showPlace`). */
  takeCursor(c: CursorUpdate, replayed = false): void {
    const staff = this.system?.modelStaves.findIndex((s) => sameId(s.id, c.staff)) ?? -1;
    if (staff < 0) return;
    const string = c.string === 255 ? (this.cursor?.string ?? 0) : c.string;
    const before = this.cursor;
    this.cursor = { staff, column: c.column, bar: c.bar, voice: c.voice, beat: c.beat, string };
    if (replayed) return;
    // An edit inside a line of the page view leaves the scroll alone while the staff is in view,
    // also when the line isn't wholly: it would jump with every note that makes it higher.
    const sameLine = this.isPage && before && this.systemOf(before.column) === this.systemOf(c.column);
    if (!sameLine || !this.staffInView(c.column, staff)) this.scrollToCursor();
  }

  /** The selection a paste, an undo or a redo left. `notes`: only these. */
  takeSelection(ref: SelectionRef, notes: ReplayNote[] = []): void {
    const system = this.system;
    if (!system) return;
    const indices = ref.staves
      .map((id) => system.modelStaves.findIndex((s) => sameId(s.id, id)))
      .filter((k) => k >= 0);
    if (indices.length === 0) return;
    const column = (bar: Id) => Math.max(0, system.masterBars.findIndex((b) => sameId(b, bar)));
    const selected = notes.flatMap((n): SelectedNote[] => {
      const [id, staff, bar, beat] = [n.id, n.staff, n.bar, n.beat].map(parseIdText);
      const index = staff ? system.modelStaves.findIndex((s) => sameId(s.id, staff)) : -1;
      return id && bar && beat && index >= 0 ? [{ id, staff: index, pos: { column: n.column, bar, beat } }] : [];
    });
    this.selection = {
      anchor: { column: column(ref.startBar), bar: ref.startBar, beat: ref.startBeat },
      focus: { column: column(ref.endBar), bar: ref.endBar, beat: ref.endBeat },
      anchorStaff: Math.min(...indices),
      staves: [Math.min(...indices), Math.max(...indices)],
      voices: ref.voices,
      pieces: ref.pieces,
      notes: selected.length > 0 ? selected : null,
      wholeBars: ref.wholeBars,
      trackStaves: ref.wholeTracks ? ref.staves : undefined,
    };
  }
}
