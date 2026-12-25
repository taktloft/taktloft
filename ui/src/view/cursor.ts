// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The cursor: hit-testing, moving it and scrolling it into view.

import {
  type Bar,
  type Beat,
  type ColumnData,
  type Id,
  type Note,
  sameId,
  StaffKind,
} from "../bridge/protocol";
import type { Cursor, Hit, SelectionState } from "./types";
import { ViewSelectionEdges } from "./edges";
import { staffAt } from "./systems";

export abstract class ViewCursor extends ViewSelectionEdges {
  /** What is under a point of the canvas (CSS pixels), or null. */
  hit(cssX: number, cssY: number): Hit | null {
    const system = this.system;
    if (!system) return null;
    let x = this.x + cssX / this.scale;
    let y = this.y + cssY / this.scale;
    let columnIndex: number;
    let staves = system.staves;
    if (this.isPage) {
      const k = this.systemAt(x, y);
      if (k < 0 || y > this.systemTop(k) + this.systemHeight(k) + this.spaceBelow(k)) return null;
      staves = this.stavesOf(k);
      y -= this.systemTop(k);
      x -= this.systemLeft(k);
      // The column whose left edge is the last one before x (the first column takes the start).
      const info = this.systems[k];
      columnIndex = info.first;
      while (columnIndex + 1 < info.end && this.offsets[columnIndex + 1] <= x) columnIndex++;
    } else {
      columnIndex = this.columnAt(x);
    }
    const drawn = staffAt(staves, y, 3);
    if (drawn < 0) return null;
    const staff = staves[drawn];
    const column = this.columns.get(columnIndex);
    if (!column || !staff) return null;
    const local = x - this.offsets[columnIndex];
    if (!this.barOf(column, staff.model)) return null;
    const halfSpace = Math.round((y - staff.top) / (staff.lineSpacing / 2));
    const preferred = this.cursor?.voice ?? 0;
    const model = system.modelStaves[staff.model];
    if (!model) return null;
    // The string an end slot gets: on a tab staff the clicked line (#306); on the standard
    // staff of a fretted instrument the cursor's string, if the staff has it; else none.
    const tabString = (): number => {
      const line = Math.round((y - staff.top) / staff.lineSpacing);
      return Math.max(0, Math.min(staff.lines - 1, staff.lines - 1 - line));
    };
    const slotString = (): number => {
      if (staff.kind === StaffKind.Tab) return tabString();
      if (model.instrument !== 0) return 255;
      const current = this.cursor?.string ?? 255;
      return current < model.strings ? current : 0;
    };
    // The nearest beat of the staff in the column, whichever of its bars it is in: a staff
    // with its own meter can have several bars in one column.
    let best: Beat | null = null;
    for (const beat of column.beats) {
      if (beat.staff !== staff.model) continue;
      const nearer = !best || Math.abs(beat.x - local) < Math.abs(best.x - local) - 0.01;
      const tie = best && Math.abs(Math.abs(beat.x - local) - Math.abs(best.x - local)) <= 0.01;
      if (nearer || (tie && beat.voice === preferred && best!.voice !== preferred)) best = beat;
    }
    if (!best) {
      const cursor = this.endSlot(column, staff.model, preferred, slotString());
      return cursor ? { cursor, note: null, drawn, halfSpace, local } : null;
    }
    const bar = column.bars[best.bar];
    const voiceBeats = this.beatsOf(column, staff.model, bar.id, best.voice);
    const last = voiceBeats[voiceBeats.length - 1];
    // Right of the last beat of the last bar: its end slot (unless the bar is full).
    const lastBar = this.barOf(column, staff.model, true);
    if (lastBar && sameId(lastBar.id, bar.id) && local > last.x1 + 0.5 && !(bar.full & (1 << best.voice))) {
      const cursor = this.endSlot(column, staff.model, best.voice, slotString(), true);
      return cursor ? { cursor, note: null, drawn, halfSpace, local } : null;
    }
    let string = 0;
    let note: Note | null = null;
    const notes = this.notesOfBeat(column, best);
    if (staff.kind === StaffKind.Tab) {
      string = tabString();
      note = notes.find((n) => n.string === string && Math.abs(n.yTab - y) < 0.9) ?? null;
    } else if (staff.kind === StaffKind.Slash) {
      // A slash is all notes of its beat: the cursor stays on its string, and there is no note
      // to drag to another pitch.
      string = model.instrument === 1 && notes.length > 0 ? 0 : slotString();
    } else if (model.instrument === 1) {
      // Drums: the note nearest to the pointer, by its height on the staff.
      string = notes.length > 0 ? 0 : 255;
      let nearest = Infinity;
      notes.forEach((n, k) => {
        const distance = Math.abs(n.yStandard - y);
        if (distance < nearest) {
          nearest = distance;
          string = k;
          note = distance < 0.9 ? n : null;
        }
      });
    } else if (model.instrument === 0) {
      // Standard notation of a fretted instrument: the nearest note's string.
      let nearest = Infinity;
      for (const n of notes) {
        const distance = Math.abs(n.yStandard - y);
        if (n.string !== 255 && distance < nearest) {
          nearest = distance;
          string = n.string;
          note = distance < 0.9 ? n : null;
        }
      }
    }
    return { cursor: this.cursorOn(column, best, string), note, drawn, halfSpace, local };
  }

  /** Puts the cursor on whatever is under a point of the canvas (CSS pixels). */
  click(cssX: number, cssY: number): Hit | null {
    const hit = this.hit(cssX, cssY);
    if (hit) this.setCursor(hit.cursor);
    this.requestDraw();
    return hit;
  }

  setCursor(cursor: Cursor): void {
    this.cursor = cursor;
    this.lastDigit = null;
    this.notifyTarget();
  }

  /** Moves the cursor like the arrow keys do; `bar`: by bars; `extend`: for growing a
   * selection (Ctrl+Shift+→ then goes to the end of the bar, not the next one's start). Beyond
   * the last beat of a bar that isn't full comes the end slot, where typing adds a beat.
   * Returns true when → or Ctrl+→ (not selecting) found no place after the cursor because it
   * is in the last bar of the song: the caller appends a bar there (#467). */
  move(dx: number, dy: number, bar: boolean, extend = false): boolean {
    const system = this.system;
    const cursor = this.cursor;
    if (!system || !cursor) return false;
    const column = this.columns.get(cursor.column);
    if (!column) return false;
    // The cursor is in the song's last bar (or bars, with a staff's own meter).
    const inLastBar = dx > 0 && !extend && cursor.column >= system.masterBars.length - 1;
    let pastEnd = false;
    const model = system.modelStaves[cursor.staff];
    const found = this.cursorBeat();
    if (dy !== 0) {
      let moved = false;
      if (model.tab >= 0) {
        const strings = system.staves[model.tab].lines;
        const string = (cursor.string === 255 ? 0 : cursor.string) - dy; // up = higher string
        if (string >= 0 && string < strings) {
          this.cursor = { ...cursor, string };
          moved = true;
        }
      } else if (model.instrument === 1 && found) {
        const count = found.beat.noteCount;
        const string = cursor.string === 255 ? (dy > 0 ? -1 : count) : cursor.string;
        if (string + dy >= 0 && string + dy < count) {
          this.cursor = { ...cursor, string: string + dy };
          moved = true;
        }
      }
      if (!moved) this.moveToStaff(cursor.staff + dy, this.cursorX(column, cursor), column, dy);
    } else if (bar) {
      pastEnd = !this.moveByBar(dx, extend) && inLastBar;
    } else {
      // The beats of the voice in this column, across its bars: a staff with its own meter
      // can have several bars here.
      const beats = this.voiceBeats(column, cursor.staff, cursor.voice);
      const rows = column.bars.filter((b) => b.staff === cursor.staff);
      let at: number;
      if (cursor.beat) {
        at = Math.max(0, beats.findIndex((b) => sameId(b.beat.id, cursor.beat!)));
      } else {
        // The end slot comes after the beats of its bar and the bars before it.
        const upTo = cursor.bar ? rows.findIndex((b) => sameId(b.id, cursor.bar)) : -1;
        const before = new Set(rows.slice(0, upTo < 0 ? rows.length : upTo + 1).map((b) => b.id.join(",")));
        at = beats.filter((b) => before.has(b.bar.join(","))).length;
      }
      const target = at + dx;
      const row = (cursor.bar && rows.find((b) => sameId(b.id, cursor.bar))) || null;
      const leavesBar = dx > 0 && cursor.beat !== null && (target >= beats.length || !cursor.bar || !sameId(beats[target].bar, cursor.bar));
      if (leavesBar && row && !(row.full & (1 << cursor.voice))) {
        this.cursor = { ...cursor, beat: null };
      } else if (target >= 0 && target < beats.length) {
        this.cursor = this.cursorOn(column, beats[target].beat, cursor.string);
      } else if (target === beats.length && dx > 0 && cursor.beat) {
        pastEnd = !this.moveToColumn(cursor.column + 1, "first") && inLastBar;
      } else {
        pastEnd = !this.moveToColumn(cursor.column + dx, dx > 0 ? "first" : "last") && inLastBar;
      }
    }
    this.lastDigit = null;
    this.scrollToCursor();
    this.notifyTarget();
    this.requestDraw();
    return pastEnd;
  }

  /** The cursor to the previous (`step` < 0) or next (`step` > 0) track shown, in the same bar
   * and at about the same place, on its first staff (#334). Stays at the first and last track.
   * False if it didn't move. */
  moveByTrack(step: number): boolean {
    const system = this.system;
    const cursor = this.cursor;
    const column = cursor && this.columns.get(cursor.column);
    if (!system || !cursor || !column || step === 0) return false;
    const staves = system.modelStaves;
    const here = staves[cursor.staff]?.track;
    if (here === undefined) return false;
    // The staves are in track order: the first staff of the nearest track in that direction.
    const tracks = staves.map((s) => s.track).filter((t) => (step > 0 ? t > here : t < here));
    if (tracks.length === 0) return false;
    const track = step > 0 ? Math.min(...tracks) : Math.max(...tracks);
    this.moveToStaff(staves.findIndex((s) => s.track === track), this.cursorX(column, cursor), column, step);
    this.lastDigit = null;
    this.scrollToCursor();
    if (this.cursor) this.scrollToStaff(this.cursor.staff);
    this.notifyTarget();
    this.requestDraw();
    return true;
  }

  /** The cursor to the first or last beat of its voice in another bar, or its end slot if
   * the bar has none (or the first beat of the next bar from a full one). False if there is
   * no such column. */
  private moveToColumn(index: number, which: "first" | "last"): boolean {
    const cursor = this.cursor;
    const column = this.columns.get(index);
    if (!cursor || !column) return false;
    const beats = this.voiceBeats(column, cursor.staff, cursor.voice);
    const found = which === "first" ? beats[0] : beats[beats.length - 1];
    if (found) this.cursor = this.cursorOn(column, found.beat, cursor.string);
    else {
      const slot = this.endSlot(column, cursor.staff, cursor.voice, cursor.string, which === "last");
      if (slot) this.cursor = slot;
    }
    return true;
  }

  /** The first and last column a bar of a staff runs through, going by the column the cursor
   * is in: with meter regions a bar can run through several columns. */
  private barSpan(staff: number, bar: Id, column: number): { first: number; last: number } {
    const has = (i: number): boolean => this.columns.get(i)?.bars.some((b) => b.staff === staff && sameId(b.id, bar)) ?? false;
    let [first, last] = [column, column];
    while (has(first - 1)) first--;
    while (has(last + 1)) last++;
    return { first, last };
  }

  /** The first or last beat of a voice in a bar, or the bar's end slot if the voice has none
   * (an empty bar's only place: it is both its first and its last). */
  private barPlace(staff: number, bar: Id, voice: number, string: number, span: { first: number; last: number }, which: "first" | "last"): Cursor | null {
    const first = which === "first";
    for (let i = first ? span.first : span.last; first ? i <= span.last : i >= span.first; i += first ? 1 : -1) {
      const data = this.columns.get(i);
      const beats = data ? this.beatsOf(data, staff, bar, voice) : [];
      const beat = first ? beats[0] : beats[beats.length - 1];
      if (data && beat) return this.cursorOn(data, beat, string);
    }
    const column = first ? span.first : span.last;
    return this.columns.has(column) ? { staff, column, bar, voice, beat: null, string } : null;
  }

  /** Ctrl+Left and Ctrl+Right: Ctrl+Left goes to the first beat of the cursor's bar, and from
   * there to the first beat of the previous bar; Ctrl+Right to the first beat of the next bar
   * (the end slot where a bar has no beat). With `extend` (growing a selection), Right goes to
   * the last beat of the bar, and from there to the last beat of the next one. With meter
   * regions a column can hold several bars, and a bar can run through several columns. False
   * if there is no bar to go to. */
  private moveByBar(dx: number, extend: boolean): boolean {
    const cursor = this.cursor;
    if (!cursor) return false;
    const bars = (i: number): Bar[] => this.columns.get(i)?.bars.filter((b) => b.staff === cursor.staff) ?? [];
    let found: { column: number; bar: Bar } | null = null;
    let i = cursor.column;
    // Where the cursor's bar is among the bars of its column; the search starts beside it.
    let k = cursor.bar ? bars(i).findIndex((b) => sameId(b.id, cursor.bar)) : -1;
    // A cursor that names no bar of its column: go by columns.
    if (k < 0) return this.moveToColumn(cursor.column + dx, "first");
    const here = this.barSpan(cursor.staff, cursor.bar, cursor.column);
    // Not on the bar's first beat (Left) or past its last (Right, selecting): to that beat.
    const edge = dx < 0 ? "first" : "last";
    if (dx < 0 || extend) {
      const place = this.barPlace(cursor.staff, cursor.bar, cursor.voice, cursor.string, here, edge);
      // The end slot is the end of the bar, wherever the voice's last beat is.
      const sameBeat = cursor.beat && place?.beat ? sameId(cursor.beat, place.beat) : cursor.beat === place?.beat;
      const on = (edge === "last" && cursor.beat === null) || (place !== null && cursor.column === place.column && sameBeat);
      if (place && !on) {
        this.cursor = place;
        return true;
      }
    }
    for (let n = 0; n < 1000 && !found; n++) {
      const list = bars(i);
      for (let j = k + dx; j >= 0 && j < list.length; j += dx) {
        if (!sameId(list[j].id, cursor.bar)) {
          found = { column: i, bar: list[j] };
          break;
        }
      }
      if (found) break;
      i += dx;
      if (!this.columns.has(i)) return false;
      k = dx > 0 ? -1 : bars(i).length;
    }
    if (!found) return false;
    const span = this.barSpan(cursor.staff, found.bar.id, found.column);
    this.cursor = this.barPlace(cursor.staff, found.bar.id, cursor.voice, cursor.string, span, dx > 0 && extend ? "last" : "first") ?? cursor;
    return true;
  }

  /** Home and End: the first beat or the end slot of the bar; with `song`, of the whole song. */
  moveToEdge(end: boolean, song: boolean): void {
    const cursor = this.cursor;
    if (!cursor) return;
    if (song) {
      const count = this.system?.masterBars.length ?? 1;
      const index = end ? count - 1 : 0;
      if (!this.columns.has(index)) return;
      if (end) {
        const slot = this.endSlot(this.columns.get(index)!, cursor.staff, cursor.voice, cursor.string);
        if (slot) this.cursor = slot;
      } else {
        this.moveToColumn(index, "first");
      }
    } else if (end) {
      this.cursor = { ...cursor, beat: null };
    } else {
      this.moveToColumn(cursor.column, "first");
    }
    this.lastDigit = null;
    this.scrollToCursor();
    this.notifyTarget();
    this.requestDraw();
  }

  /** Puts the cursor on beat `beat` of its staff and voice in column `index`: else on the
   * first beat of that voice there, or its end slot. Without a cursor: the first staff. */
  placeCursor(index: number, beat: Id | null): void {
    const column = this.columns.get(index);
    if (!column) return;
    const staff = this.cursor?.staff ?? 0;
    const voice = this.cursor?.voice ?? 0;
    // Without a cursor: the top string, as after a click there.
    const strings = this.system?.modelStaves[staff]?.strings ?? 1;
    const string = this.cursor?.string ?? Math.max(strings - 1, 0);
    const found = beat ? column.beats.find((b) => b.staff === staff && sameId(b.id, beat)) : undefined;
    const target = found ?? this.voiceBeats(column, staff, voice)[0]?.beat;
    const next = target ? this.cursorOn(column, target, string) : this.endSlot(column, staff, voice, string);
    if (!next) return;
    this.cursor = next;
    this.lastDigit = null;
    this.scrollToCursor();
    this.notifyTarget();
    this.requestDraw();
  }

  /** Puts the cursor on beat `beat` of voice 0 of staff `staff` in column `index` (else the
   * voice's first beat, or its end slot), on the top string, without scrolling: where playback
   * is when the user switches track, so the music and the view stay as they are (#716). The
   * selection goes, except the loop that plays, if it holds the column and the staff: the
   * cursor is never outside a selection, and edits go to the selection first, so a loop on
   * other staves can't stay. False if the column isn't loaded or has no such place. */
  placeCursorOnStaff(staff: number, index: number, beat: Id | null): boolean {
    const column = this.columns.get(index);
    const model = this.system?.modelStaves[staff];
    if (!column || !model) return false;
    const string = Math.max(model.strings - 1, 0);
    const found = beat ? column.beats.find((b) => b.staff === staff && b.voice === 0 && sameId(b.id, beat)) : undefined;
    const target = found ?? this.voiceBeats(column, staff, 0)[0]?.beat;
    const next = target ? this.cursorOn(column, target, string) : this.endSlot(column, staff, 0, string);
    if (!next) return false;
    const loop = this.looping && this.selection ? this.loopSpan() : null;
    const [first, last] = this.selection?.staves ?? [0, -1];
    if (!loop || index < loop.from.bar || index > loop.to.bar || staff < first || staff > last) this.selection = null;
    this.cursor = next;
    this.lastDigit = null;
    this.notifyTarget();
    this.requestDraw();
    return true;
  }

  /** Puts back a cursor and a selection taken earlier (where a play started). */
  restorePlace(cursor: Cursor | null, selection: SelectionState | null): void {
    this.cursor = cursor ? this.refind(cursor) : null;
    this.selection = selection;
    this.lastDigit = null;
    this.scrollToCursor();
    this.notifyTarget();
    this.requestDraw();
  }

  /** Edits another voice: the cursor goes to that voice's beat nearest in x, else its end slot. */
  setVoice(voice: number): void {
    const cursor = this.cursor;
    const column = cursor && this.columns.get(cursor.column);
    if (!cursor || !column || cursor.voice === voice) return;
    const x = this.cursorX(column, cursor);
    let best: Beat | null = null;
    for (const beat of this.beatsOf(column, cursor.staff, cursor.bar, voice)) {
      if (!best || Math.abs(beat.x - x) < Math.abs(best.x - x)) best = beat;
    }
    const next = best ? this.cursorOn(column, best, cursor.string) : this.endSlot(column, cursor.staff, voice, cursor.string);
    if (next) this.cursor = next;
    this.lastDigit = null;
    this.notifyTarget();
    this.requestDraw();
  }

  private moveToStaff(staff: number, x: number, column: ColumnData, dy: number): void {
    const system = this.system;
    if (!system || staff < 0 || staff >= system.modelStaves.length) return;
    let best: Beat | null = null;
    const voice = this.cursor?.voice ?? 0;
    for (const beat of column.beats) {
      if (beat.staff !== staff) continue;
      const better = !best || Math.abs(beat.x - x) < Math.abs(best.x - x) - 0.01;
      if (better || (best && beat.voice === voice && best.voice !== voice && Math.abs(beat.x - x) <= Math.abs(best.x - x))) best = beat;
    }
    const target = system.modelStaves[staff];
    // Coming from above, the top string; from below, the bottom one.
    const string = target.tab >= 0 ? (dy > 0 ? system.staves[target.tab].lines - 1 : 0) : target.instrument === 1 ? 0 : 255;
    if (best) {
      this.cursor = this.cursorOn(column, best, string);
    } else {
      const slot = this.endSlot(column, staff, 0, string);
      if (slot) this.cursor = slot;
    }
  }

  /** Scrolls the cursor into view. A scroll this makes during playback (the cursor keys, an
   * edit) is the user's: the view stops following the playhead. */
  scrollToCursor(): void {
    const [x, y] = [this.x, this.y];
    this.scrollCursorIntoView();
    if (this.x !== x || this.y !== y) this.userScrolled();
  }

  protected scrollCursorIntoView(): void {
    const cursor = this.cursor;
    const column = cursor && this.columns.get(cursor.column);
    if (!cursor || !column) return;
    const found = { column, beat: { x: this.cursorX(column, cursor) } };
    if (this.isPage) {
      const k = this.systemOf(found.column.index);
      if (this.paper) {
        this.revealSystem(k, this.columnX(found.column.index) + found.beat.x);
        return;
      }
      const top = this.systemTop(k);
      const height = this.systemHeight(k);
      const visible = this.canvas.clientHeight / this.scale;
      if (top < this.y || top + height > this.y + visible) {
        this.y = top - Math.max(0, (visible - height) / 3);
        this.clampScroll();
      }
      return;
    }
    const x = this.offsets[found.column.index] + found.beat.x;
    const width = this.widthInStaffSpaces;
    if (x < this.x + 3) this.x = x - width / 3;
    else if (x > this.x + width - 4) this.x = x - (2 * width) / 3;
    this.cursorFollowed = true;
  }
}
