// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Looking things up in the columns: beats, bars, notes and the cursor's place.

import {
  type Bar,
  type Beat,
  type ColumnData,
  type CursorRef,
  type Id,
  type Note,
  sameId,
} from "../bridge/protocol";
import type { Cursor } from "./types";
import { ViewGeometry } from "./geometry";

export abstract class ViewLookup extends ViewGeometry {
  /** x (in the column) of the end slot of the cursor's voice: right of the last beat, or at
   * the start of an empty bar (after its clef, key and time signature). */
  protected endSlotX(column: ColumnData, cursor: Pick<Cursor, "staff" | "bar" | "voice">): number {
    let right = 0;
    for (const beat of this.beatsOf(column, cursor.staff, cursor.bar, cursor.voice)) right = Math.max(right, beat.x1);
    if (right > 0) return right + 1;
    const bar = column.bars.find((b) => b.staff === cursor.staff && sameId(b.id, cursor.bar));
    return bar ? bar.start : 1.5;
  }

  /** The beats of a voice in a bar of a model staff, left to right. */
  beatsOf(column: ColumnData, staff: number, bar: Id, voice: number): Beat[] {
    return column.beats
      .filter((b) => b.staff === staff && b.voice === voice && sameId(column.bars[b.bar]?.id ?? bar, bar))
      .sort((a, b) => a.x - b.x);
  }

  /** The bar a model staff has in a column: the first one, or with `last` the last one (a
   * staff with its own meter can have several local bars in one column, and a bar can run on
   * into the next column). */
  barOf(column: ColumnData, staff: number, last = false): Bar | null {
    const bars = column.bars.filter((b) => b.staff === staff);
    return (last ? bars[bars.length - 1] : bars[0]) ?? null;
  }

  /** The beats of a voice of a staff in a column, in the order of its bars and then left to
   * right, each with the position of its bar among the staff's bars of the column. */
  protected voiceBeats(column: ColumnData, staff: number, voice: number): { beat: Beat; bar: Id }[] {
    const out: { beat: Beat; bar: Id }[] = [];
    for (const bar of column.bars.filter((b) => b.staff === staff)) {
      for (const beat of this.beatsOf(column, staff, bar.id, voice)) out.push({ beat, bar: bar.id });
    }
    return out;
  }

  /** The beat the cursor is on, in the column data as it is now; null at an end slot. */
  cursorBeat(): { beat: Beat; column: ColumnData; index: number } | null {
    const cursor = this.cursor;
    if (!cursor?.beat) return null;
    const column = this.columns.get(cursor.column);
    if (!column) return null;
    const index = column.beats.findIndex((b) => b.staff === cursor.staff && sameId(b.id, cursor.beat!));
    return index < 0 ? null : { beat: column.beats[index], column, index };
  }

  /** After a column was laid out again: the cursor's beat may be at another index, or gone
   * (an undo took it away): then the cursor is at the end slot of its bar. */
  protected refind(cursor: Cursor): Cursor | null {
    if (!cursor.beat) return cursor;
    for (const column of [cursor.column, cursor.column - 1, cursor.column + 1]) {
      const data = this.columns.get(column);
      if (data?.beats.some((b) => b.staff === cursor.staff && sameId(b.id, cursor.beat!))) {
        return { ...cursor, column };
      }
    }
    return this.columns.has(cursor.column) ? { ...cursor, beat: null } : cursor;
  }

  /** The notes of a beat in the order the cursor's `string` indexes them: by string on a
   * fretted staff, from the top of the staff down on a drum staff. */
  notesOfBeat(column: ColumnData, beat: Beat): Note[] {
    const notes = column.notes.slice(beat.firstNote, beat.firstNote + beat.noteCount);
    if (this.system?.modelStaves[beat.staff]?.instrument === 1) notes.sort((a, b) => a.yStandard - b.yStandard);
    return notes;
  }

  /** The note the cursor is on, if it is on one. */
  cursorNote(): Note | null {
    const found = this.cursorBeat();
    const cursor = this.cursor;
    if (!found || !cursor) return null;
    const notes = this.notesOfBeat(found.column, found.beat);
    if (this.system?.modelStaves[cursor.staff]?.instrument === 1) return notes[cursor.string] ?? null;
    return notes.find((n) => n.string === cursor.string) ?? null;
  }

  /** A cursor on a beat. */
  cursorOn(column: ColumnData, beat: Beat, string: number): Cursor {
    return {
      staff: beat.staff,
      column: column.index,
      bar: column.bars[beat.bar].id,
      voice: beat.voice,
      beat: beat.id,
      string,
    };
  }

  /** A cursor at the end slot of a voice of a staff in a column, or null if the staff has no bar there. */
  endSlot(column: ColumnData, staff: number, voice: number, string = 255, last = false): Cursor | null {
    const bar = this.barOf(column, staff, last);
    return bar ? { staff, column: column.index, bar: bar.id, voice, beat: null, string } : null;
  }

  /** A place on `staff` for a cursor whose own staff is gone (its track hidden or removed), in
   * the same bar: that bar's first beat, else its end slot; while the column isn't here, the bar
   * itself. The cursor is not dropped: the selected track is the one it is on (#913). */
  protected placeInstead(staff: number, gone: Cursor): Cursor | null {
    const model = this.system?.modelStaves[staff];
    if (!model) return null;
    const string = Math.max(model.strings - 1, 0);
    const column = this.columns.get(gone.column);
    if (!column) return { staff, column: gone.column, bar: gone.bar, voice: 0, beat: null, string };
    const beat = this.voiceBeats(column, staff, 0)[0]?.beat;
    return beat ? this.cursorOn(column, beat, string) : this.endSlot(column, staff, 0, string);
  }

  /** The cursor in the form commands carry. */
  cursorRef(): CursorRef | null {
    const c = this.cursor;
    const staff = c && this.system?.modelStaves[c.staff];
    if (!c || !staff) return null;
    return { staff: staff.id, bar: c.bar, voice: c.voice, beat: c.beat, string: c.string };
  }

  /** The x (in the column) the cursor is at. */
  protected cursorX(column: ColumnData, cursor: Cursor): number {
    const found = this.cursorBeat();
    return found ? found.beat.x : this.endSlotX(column, cursor);
  }

  /** The beats of fretted staves with notes, in view (for the benchmark). */
  beatsWithNotes(): { column: number; beat: Beat; note: Note }[] {
    const result: { column: number; beat: Beat; note: Note }[] = [];
    const [first, last] = this.visibleColumns();
    for (let i = first; i <= last; i++) {
      const column = this.columns.get(i);
      if (!column || !this.system) continue;
      for (const beat of column.beats) {
        const model = this.system.modelStaves[beat.staff];
        if (model.instrument !== 0 || beat.noteCount === 0 || beat.voice !== 0) continue;
        const note = column.notes[beat.firstNote];
        if (note.string !== 255) result.push({ column: i, beat, note });
      }
    }
    return result;
  }
}
