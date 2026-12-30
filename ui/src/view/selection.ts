// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The selection: bars, ranges, single notes and the rubber band, and drawing them.

import {
  type Beat,
  type ColumnData,
  type Id,
  type Note,
  sameId,
  type SelectionRef,
} from "../bridge/protocol";
import { ROLE_CURSOR_EDGE, ROLE_LOOP, ROLE_SELECTION } from "../renderer";
import type { LoopSpan } from "../bridge/sound";
import type { BandArea, Pos, RubberBand, SelectedNote, SelectionState } from "./types";
import { ViewPlayhead } from "./playhead";

const noteKey = (id: Id): string => id.join(",");

/** x0, y0, x1, y1 in the world. */
type WorldBox = [number, number, number, number];

export abstract class ViewSelection extends ViewPlayhead {
  /** The x ranges of the selection: per system in view (the horizontal view has one), from
   * the first selected beat's left edge to the last one's right edge. */
  protected selectionSegments(selection: SelectionState): { system: number; x0: number; x1: number }[] {
    const [a, b] = this.selectionOrder(selection);
    const left = (pos: Pos): number => {
      const column = this.columns.get(pos.column);
      if (selection.wholeBars || !column) return this.barStartX(pos.column);
      const beat = pos.beat ? column.beats.find((k) => sameId(k.id, pos.beat!)) : undefined;
      return beat ? this.columnX(pos.column) + beat.x0 : this.barStartX(pos.column);
    };
    const right = (pos: Pos): number => {
      const column = this.columns.get(pos.column);
      if (selection.wholeBars || !column || !pos.beat) return this.barEndX(pos.column);
      const beat = column.beats.find((k) => sameId(k.id, pos.beat!));
      return beat ? this.columnX(pos.column) + beat.x1 : this.barEndX(pos.column);
    };
    if (!this.isPage) return [{ system: 0, x0: left(a), x1: right(b) }];
    const [firstSystem, lastSystem] = this.visibleSystems();
    const result: { system: number; x0: number; x1: number }[] = [];
    const from = this.systemOf(a.column);
    const to = this.systemOf(b.column);
    for (let k = Math.max(firstSystem, from); k <= Math.min(lastSystem, to); k++) {
      const info = this.systems[k];
      if (!info) continue;
      result.push({
        system: k,
        x0: k === from ? left(a) : this.barStartX(info.first),
        x1: k === to ? right(b) : this.barEndX(info.end - 1),
      });
    }
    return result;
  }

  /** A selection of single notes: a box on each selected note (fret number and note head). */
  private drawSelectedNotes(notes: SelectedNote[]): void {
    const role = this.looping ? ROLE_LOOP : ROLE_SELECTION;
    for (const [x0, y0, x1, y1] of this.noteBoxes(notes)) {
      this.overlay.push(x0, y0, x1, y1, 0, role, 2);
      this.overlay.push(x0, y0, x1, y0, 0.1, ROLE_CURSOR_EDGE);
      this.overlay.push(x0, y1, x1, y1, 0.1, ROLE_CURSOR_EDGE);
      this.overlay.push(x0, y0, x0, y1, 0.1, ROLE_CURSOR_EDGE);
      this.overlay.push(x1, y0, x1, y1, 0.1, ROLE_CURSOR_EDGE);
    }
  }

  /** The boxes (world) of these notes in the columns in view. */
  private noteBoxes(notes: SelectedNote[]): WorldBox[] {
    const wanted = new Set(notes.map((n) => noteKey(n.id)));
    const boxes: WorldBox[] = [];
    const [from, to] = this.visibleColumns();
    for (let c = from; c <= to; c++) {
      const column = this.columns.get(c);
      if (!column) continue;
      for (const beat of column.beats) {
        for (const note of column.notes.slice(beat.firstNote, beat.firstNote + beat.noteCount)) {
          if (!wanted.has(noteKey(note.id))) continue;
          for (const [x, y] of this.notePlaces(column, beat, note)) {
            boxes.push([x - 0.85, y - 0.8, x + 0.85, y + 0.8]);
          }
        }
      }
    }
    return boxes;
  }

  protected drawSelection(): void {
    const selection = this.selection;
    if (!selection || !this.system) return;
    if (selection.notes) {
      this.drawSelectedNotes(selection.notes);
      return;
    }
    const role = this.looping ? ROLE_LOOP : ROLE_SELECTION;
    for (const [x0, y0, x1, y1] of this.rangeBoxes(selection)) this.overlay.push(x0, y0, x1, y1, 0, role, 2);
  }

  /** The boxes (world) of a selection of beats or bars: one per system in view. */
  private rangeBoxes(selection: SelectionState): WorldBox[] {
    const system = this.system;
    if (!system || this.offsets[Math.min(selection.anchor.column, selection.focus.column)] === undefined) return [];
    // The drawn staves of the selected model staves, from the first to the last.
    let first = Infinity;
    let last = -1;
    for (const [index, staff] of system.staves.entries()) {
      if (staff.model >= selection.staves[0] && staff.model <= selection.staves[1]) {
        first = Math.min(first, index);
        last = Math.max(last, index);
      }
    }
    if (last < 0) return [];
    const boxes: WorldBox[] = [];
    for (const segment of this.selectionSegments(selection)) {
      const y = this.systemTop(segment.system);
      const staves = this.stavesOf(segment.system);
      const [topStaff, bottomStaff] = [staves[first], staves[last]];
      if (!topStaff || !bottomStaff) continue;
      const top = topStaff.top - 2;
      const bottom = bottomStaff.top + (bottomStaff.lines - 1) * bottomStaff.lineSpacing + 2;
      boxes.push([segment.x0, y + top, segment.x1, y + bottom]);
    }
    return boxes;
  }

  /** The part of the window the selection's boxes in view are in, else the cursor's (CSS px);
   * null without either. It may reach out of the canvas. `cursorOnly`: the cursor's in any case. */
  placeBox(cursorOnly = false): { left: number; top: number; right: number; bottom: number } | null {
    const selection = cursorOnly ? null : this.selection;
    let boxes = selection ? (selection.notes ? this.noteBoxes(selection.notes) : this.rangeBoxes(selection)) : [];
    if (boxes.length === 0) {
      const cursor = this.cursorBox();
      boxes = cursor ? [cursor] : [];
    }
    if (boxes.length === 0) return null;
    const canvas = this.canvas.getBoundingClientRect();
    const x = (world: number) => canvas.left + (world - this.x) * this.scale;
    const y = (world: number) => canvas.top + (world - this.y) * this.scale;
    return {
      left: x(Math.min(...boxes.map((b) => b[0]))),
      top: y(Math.min(...boxes.map((b) => b[1]))),
      right: x(Math.max(...boxes.map((b) => b[2]))),
      bottom: y(Math.max(...boxes.map((b) => b[3]))),
    };
  }

  /** The place with all of the cursor's staff above and below it (CSS px): what a tag beside the
   * place stays off, so it lies on none of the strings. */
  placeOnStaff(): { left: number; top: number; right: number; bottom: number } | null {
    const place = this.placeBox();
    const cursor = this.cursor;
    const model = cursor && this.system?.modelStaves[cursor.staff];
    if (!place || !cursor || !model) return place;
    const canvas = this.canvas.getBoundingClientRect();
    const staves = this.columnStaves(cursor.column);
    const y = (world: number) => canvas.top + (this.columnY(cursor.column) + world - this.y) * this.scale;
    for (const staff of [staves[model.standard], staves[model.tab]]) {
      if (!staff) continue;
      place.top = Math.min(place.top, y(staff.top));
      place.bottom = Math.max(place.bottom, y(staff.top + (staff.lines - 1) * staff.lineSpacing));
    }
    return place;
  }

  /** The cursor's box (world), or null while its bar isn't here. */
  private cursorBox(): WorldBox | null {
    const cursor = this.cursor;
    const column = cursor && this.columns.get(cursor.column);
    const model = cursor && this.system?.modelStaves[cursor.staff];
    if (!cursor || !column || !model) return null;
    const x = this.columnX(column.index) + this.cursorX(column, cursor);
    const drawn = this.columnStaves(column.index)[model.tab >= 0 ? model.tab : model.standard];
    if (!drawn) return null;
    const string = model.tab >= 0 ? drawn.lines - 1 - Math.min(cursor.string === 255 ? 0 : cursor.string, drawn.lines - 1) : 0;
    const y = this.columnY(column.index) + drawn.top + string * drawn.lineSpacing;
    return model.tab >= 0 ? [x - 1, y - 0.75, x + 1, y + 0.75] : [x - 1, y - 1, x + 1, y + 5];
  }

  /** The anchor and the focus, the earlier one first. */
  protected selectionOrder(selection: SelectionState): [Pos, Pos] {
    const { anchor, focus } = selection;
    return this.comparePos(anchor, focus) <= 0 ? [anchor, focus] : [focus, anchor];
  }

  /** Orders two places in the score: by bar, then by the beat's x (the end of the bar last). */
  private comparePos(a: Pos, b: Pos): number {
    if (a.column !== b.column) return a.column - b.column;
    const x = (pos: Pos): number => {
      if (!pos.beat) return Infinity;
      const beat = this.columns.get(pos.column)?.beats.find((k) => sameId(k.id, pos.beat!));
      return beat?.x ?? 0;
    };
    return x(a) - x(b);
  }

  /** The selected master bars, first and last (0-based, inclusive), or null. */
  selectedBars(): [number, number] | null {
    const s = this.selection;
    if (!s) return null;
    return [Math.min(s.anchor.column, s.focus.column), Math.max(s.anchor.column, s.focus.column)];
  }

  /** The bars to loop: the selection, else the cursor's bar, else null. */
  loopRange(): [number, number] | null {
    const bars = this.selectedBars();
    if (bars) return bars;
    const bar = this.cursor?.column;
    return bar === undefined ? null : [bar, bar];
  }

  /**
   * The span to loop while playing: from the selection's first beat to the end of its last beat
   * (a bar end of the selection without a beat: that bar's start or end), else the whole song
   * when nothing is selected. Or null when there is no song.
   */
  loopSpan(): LoopSpan | null {
    const system = this.system;
    if (!system || system.masterBars.length === 0) return null;
    if (!this.selection) return { from: { bar: 0, beat: null }, to: { bar: system.masterBars.length - 1, beat: null } };
    const [first, last] = this.selectionOrder(this.selection);
    return {
      from: { bar: first.column, beat: first.beat },
      to: { bar: last.column, beat: last.beat },
    };
  }

  /** Selects whole master bars `first` to `last` (0-based, inclusive) on every staff shown. */
  selectBars(first: number, last: number): void {
    const system = this.system;
    if (!system || system.masterBars.length === 0) return;
    const clamp = (k: number) => Math.max(0, Math.min(system.masterBars.length - 1, k));
    const [a, b] = [clamp(Math.min(first, last)), clamp(Math.max(first, last))];
    this.selection = {
      anchor: { column: a, bar: system.masterBars[a], beat: null },
      focus: { column: b, bar: system.masterBars[b], beat: null },
      anchorStaff: 0,
      staves: [0, Math.max(0, system.modelStaves.length - 1)],
      voices: 15,
      pieces: null,
      notes: null,
      wholeBars: true,
    };
    this.notifyTarget();
    this.requestDraw();
  }

  /**
   * Selects whole master bars `firstBar` to `lastBar` (0-based, inclusive) on the shown staves
   * of tracks `firstTrack` to `lastTrack` (what a drag in the track overview covers). False if
   * none of those tracks is shown.
   */
  selectTrackBars(firstBar: number, lastBar: number, firstTrack: number, lastTrack: number): boolean {
    const system = this.system;
    if (!system || system.masterBars.length === 0) return false;
    const [t0, t1] = [Math.min(firstTrack, lastTrack), Math.max(firstTrack, lastTrack)];
    const staves: number[] = [];
    for (const [index, staff] of system.modelStaves.entries()) {
      if (staff.track >= t0 && staff.track <= t1) staves.push(index);
    }
    if (staves.length === 0) return false;
    const clamp = (k: number) => Math.max(0, Math.min(system.masterBars.length - 1, k));
    const [a, b] = [clamp(Math.min(firstBar, lastBar)), clamp(Math.max(firstBar, lastBar))];
    this.selection = {
      anchor: { column: a, bar: system.masterBars[a], beat: null },
      focus: { column: b, bar: system.masterBars[b], beat: null },
      anchorStaff: staves[0],
      notes: null,
      staves: [staves[0], staves[staves.length - 1]],
      voices: 15,
      pieces: null,
      wholeBars: true,
      trackStaves: system.tracks.slice(Math.max(0, t0), t1 + 1).flatMap((track) => track.staves),
    };
    this.notifyTarget();
    this.requestDraw();
    return true;
  }

  /** What the selection covers as bars and tracks (all 0-based, inclusive), or null. Whole
   * tracks count with their hidden ones (what copy takes). */
  selectedTrackBars(): { bars: [number, number]; tracks: [number, number] } | null {
    const s = this.selection;
    const bars = this.selectedBars();
    const tracks = this.system?.tracks;
    if (bars && s?.trackStaves && tracks) {
      const trackOf = (id: Id) => tracks.findIndex((track) => track.staves.some((staff) => sameId(staff, id)));
      const first = trackOf(s.trackStaves[0]);
      const last = trackOf(s.trackStaves[s.trackStaves.length - 1]);
      if (first >= 0 && last >= 0) return { bars, tracks: [first, last] };
    }
    const staves = this.system?.modelStaves;
    const first = s && staves?.[s.staves[0]];
    const last = s && staves?.[s.staves[1]];
    return bars && first && last ? { bars, tracks: [first.track, last.track] } : null;
  }

  /** Selects the whole song on every staff shown. */
  selectAll(): void {
    this.selectBars(0, (this.system?.masterBars.length ?? 1) - 1);
  }

  /** The cursor as a position in the score. */
  private cursorPos(): Pos | null {
    const c = this.cursor;
    return c ? { column: c.column, bar: c.bar, beat: c.beat } : null;
  }

  /** Where a selection grows from: the anchor of the selection (not one of whole bars), else
   * the cursor. Take it before moving the cursor, hand it to `extendSelection` after. */
  anchorInfo(): { pos: Pos; staff: number } | null {
    const s = this.selection;
    if (s && !s.wholeBars) return { pos: s.anchor, staff: s.anchorStaff };
    const pos = this.cursorPos();
    return pos && this.cursor ? { pos, staff: this.cursor.staff } : null;
  }

  /** Selects from `anchor` to the cursor, on the staves between the anchor's and the cursor's. */
  extendSelection(anchor: { pos: Pos; staff: number }): void {
    const focus = this.cursorPos();
    const c = this.cursor;
    if (!focus || !c) return;
    this.selection = {
      anchor: anchor.pos,
      anchorStaff: anchor.staff,
      focus,
      staves: [Math.min(anchor.staff, c.staff), Math.max(anchor.staff, c.staff)],
      voices: 15,
      pieces: null,
      notes: null,
      wholeBars: false,
    };
    this.notifyTarget();
    this.requestDraw();
  }

  /** Sets the selection from two places and the staves between them (rubber band). */
  selectRange(anchor: Pos, focus: Pos, staves: [number, number]): void {
    this.selection = { anchor, anchorStaff: staves[0], focus, staves, voices: 15, pieces: null, notes: null, wholeBars: false };
    this.notifyTarget();
    this.requestDraw();
  }

  /** Selects single notes (Alt+drag), from the first one's beat to the last one's, on the
   * staves between them. `add`: to the notes selected already (Shift+Alt); with `toggle`, a
   * note selected already is taken out. None left: nothing is selected. */
  selectNotes(found: SelectedNote[], add = false, toggle = false): void {
    const notes = new Map<string, SelectedNote>();
    if (add) for (const n of this.selection?.notes ?? []) notes.set(noteKey(n.id), n);
    for (const n of found) {
      const key = noteKey(n.id);
      if (toggle && notes.has(key)) notes.delete(key);
      else notes.set(key, n);
    }
    const list = [...notes.values()];
    if (list.length === 0) {
      this.selection = null;
    } else {
      let first = list[0];
      let last = list[0];
      for (const n of list) {
        if (this.comparePos(n.pos, first.pos) < 0) first = n;
        if (this.comparePos(n.pos, last.pos) > 0) last = n;
      }
      const staves = list.map((n) => n.staff);
      const range: [number, number] = [Math.min(...staves), Math.max(...staves)];
      this.selection = {
        anchor: first.pos,
        anchorStaff: range[0],
        focus: last.pos,
        staves: range,
        voices: 15,
        pieces: null,
        notes: list,
        wholeBars: false,
      };
    }
    this.notifyTarget();
    this.requestDraw();
  }

  /** What a rubber band covers: the systems it spans, and the model staves it touches (in
   * the page view like text: from its top in the first system to its bottom in the last). */
  bandArea(band: RubberBand): BandArea | null {
    const system = this.system;
    if (!system) return null;
    const scale = this.scale;
    const left = this.x + Math.min(band.x0, band.x1) / scale;
    const right = this.x + Math.max(band.x0, band.x1) / scale;
    const top = this.y + Math.min(band.y0, band.y1) / scale;
    const bottom = this.y + Math.max(band.y0, band.y1) / scale;
    let systems: [number, number] = [0, 0];
    if (this.isPage) {
      // From the corner that comes first in the song to the other: on pages side by side the one
      // further down can be on an earlier page.
      const corner = (cssX: number, cssY: number) => {
        const [x, y] = [this.x + cssX / scale, this.y + cssY / scale];
        return { x, y, system: this.systemNear(x, y) };
      };
      let [a, b] = [corner(band.x0, band.y0), corner(band.x1, band.y1)];
      if (a.system > b.system || (a.system === b.system && a.y > b.y)) [a, b] = [b, a];
      systems = [a.system, b.system];
      if (this.paper && a.system !== b.system) {
        return { systems, left, right, top, bottom, topX: a.x, bottomX: b.x, staves: this.stavesFromTo(systems, a.y, b.y) };
      }
    }
    const staves = this.stavesFromTo(systems, top, bottom);
    const [topX, bottomX] = (band.y0 <= band.y1 ? [band.x0, band.x1] : [band.x1, band.x0]).map((x) => this.x + x / scale);
    return { systems, left, right, top, bottom, topX, bottomX, staves };
  }

  /** The model staves a band touches that goes from world y `top` in the first of `systems` to
   * `bottom` in the second. */
  private stavesFromTo(systems: [number, number], top: number, bottom: number): [number, number] | null {
    const from = top - this.systemTop(systems[0]);
    const to = bottom - this.systemTop(systems[1]);
    const oneSystem = systems[0] === systems[1];
    let first = Infinity;
    let last = -1;
    // The staves' places in the first system and in the last (the same one mostly).
    const lastStaves = this.stavesOf(systems[1]);
    for (const [index, staff] of this.stavesOf(systems[0]).entries()) {
      const staffTop = (lastStaves[index] ?? staff).top - 1;
      const staffBottom = staff.top + (staff.lines - 1) * staff.lineSpacing + 1;
      const touched = oneSystem ? staffBottom >= from && staffTop <= to : staffBottom >= from || staffTop <= to;
      if (!touched) continue;
      first = Math.min(first, staff.model);
      last = Math.max(last, staff.model);
    }
    return last < 0 ? null : [first, last];
  }

  /** The vertical extent, from the top of system `k`, of the drawn staves of the model staves
   * `range`. */
  protected stavesExtent(range: [number, number], k: number): [number, number] | null {
    const staves = this.stavesOf(k);
    let first = Infinity;
    let last = -1;
    for (const [index, staff] of staves.entries()) {
      if (staff.model >= range[0] && staff.model <= range[1]) {
        first = Math.min(first, index);
        last = Math.max(last, index);
      }
    }
    const [topStaff, bottomStaff] = [staves[first], staves[last]];
    if (!topStaff || !bottomStaff) return null;
    return [topStaff.top - 2, bottomStaff.top + (bottomStaff.lines - 1) * bottomStaff.lineSpacing + 2];
  }

  /** The loaded columns a band spans: also those scrolled out of view while it was dragged
   * (#327), which were loaded when they were in view. */
  private bandColumns(area: BandArea): number[] {
    const out: number[] = [];
    let from: number;
    let to: number;
    if (this.isPage) {
      const first = this.systems[area.systems[0]];
      const last = this.systems[area.systems[1]];
      if (!first || !last) return out;
      [from, to] = [first.first, last.end - 1];
    } else {
      if (this.offsets.length < 2) return out;
      [from, to] = [this.columnAt(area.left), Math.min(this.offsets.length - 2, this.columnAt(area.right))];
    }
    for (let c = from; c <= to; c++) if (this.columns.has(c)) out.push(c);
    return out;
  }

  /** What a rubber band (not a free one) selects: from the first beat in its x range to the
   * last, on the staves it touches. */
  bandBeats(area: BandArea): [Pos, Pos] | null {
    if (!area.staves) return null;
    let first: Pos | null = null;
    let last: Pos | null = null;
    const [firstSystem, lastSystem] = area.systems;
    for (const c of this.bandColumns(area)) {
      const column = this.columns.get(c)!;
      const base = this.columnX(c);
      // Over several systems: from the top corner on in the first, everything in between,
      // up to the bottom corner in the last.
      const k = this.isPage ? this.systemOf(c) : 0;
      const from = firstSystem === lastSystem ? area.left : k === firstSystem ? area.topX : -Infinity;
      const to = firstSystem === lastSystem ? area.right : k === lastSystem ? area.bottomX : Infinity;
      for (const beat of [...column.beats].sort((a, b) => a.x - b.x)) {
        if (beat.staff < area.staves[0] || beat.staff > area.staves[1]) continue;
        const bx = base + beat.x;
        if (bx < from || bx > to) continue;
        const pos = { column: c, bar: column.bars[beat.bar].id, beat: beat.id };
        first ??= pos;
        last = pos;
      }
    }
    return first && last ? [first, last] : null;
  }

  /** Where a note is drawn (world): its fret number on the tab, its head on the standard staff. */
  private notePlaces(column: ColumnData, beat: Beat, note: Note): [number, number][] {
    const model = this.system?.modelStaves[beat.staff];
    if (!model) return [];
    const x = this.columnX(column.index) + beat.x;
    const y = this.columnY(column.index);
    const places: [number, number][] = [];
    if (model.tab >= 0 && note.string !== 255) places.push([x, y + note.yTab]);
    if (model.standard >= 0) places.push([x, y + note.yStandard]);
    return places;
  }

  /** The notes inside a free rubber band (Alt+drag): their fret number or note head is in it. */
  bandNotes(area: BandArea): SelectedNote[] {
    const found: SelectedNote[] = [];
    for (const c of this.bandColumns(area)) {
      const column = this.columns.get(c)!;
      for (const beat of column.beats) {
        for (const note of column.notes.slice(beat.firstNote, beat.firstNote + beat.noteCount)) {
          const inside = this.notePlaces(column, beat, note).some(
            ([x, y]) => x >= area.left && x <= area.right && y >= area.top && y <= area.bottom,
          );
          if (inside) found.push({ id: note.id, pos: { column: c, bar: column.bars[beat.bar].id, beat: beat.id }, staff: beat.staff });
        }
      }
    }
    return found;
  }

  clearSelection(): void {
    if (!this.selection) return;
    this.selection = null;
    this.notifyTarget();
    this.requestDraw();
  }

  /** The selection in the binary form commands use, or null. `wholeTracks`: for copy and cut,
   * which take every staff of a selection of whole tracks, hidden ones too. */
  selectionRef(wholeTracks = false): SelectionRef | null {
    const s = this.selection;
    const system = this.system;
    if (!s || !system) return null;
    const [a, b] = this.selectionOrder(s);
    const tracks = wholeTracks && !s.notes && s.trackStaves?.length ? s.trackStaves : null;
    const staves: Id[] = tracks ? [...tracks] : [];
    for (let k = s.staves[0]; !tracks && k <= s.staves[1]; k++) {
      if (system.modelStaves[k]) staves.push(system.modelStaves[k].id);
    }
    return {
      startBar: s.wholeBars ? system.masterBars[a.column] : a.bar,
      startBeat: s.wholeBars ? null : a.beat,
      endBar: s.wholeBars ? system.masterBars[b.column] : b.bar,
      endBeat: s.wholeBars ? null : b.beat,
      staves,
      voices: s.voices,
      pieces: s.pieces,
      notes: s.notes?.map((n) => n.id) ?? null,
      wholeBars: s.wholeBars,
      wholeTracks: tracks !== null,
    };
  }

  /** The bars of the selection (else the cursor's bar) as a whole-bar selection of every track
   * of the song, hidden ones too, whichever tracks are selected: what Ctrl+Shift+C copies. Or
   * null. */
  allTracksRef(): SelectionRef | null {
    const system = this.system;
    const bars = this.loopRange();
    const staves = system?.tracks.flatMap((track) => track.staves) ?? [];
    if (!system || !bars || staves.length === 0) return null;
    return {
      startBar: system.masterBars[bars[0]],
      startBeat: null,
      endBar: system.masterBars[bars[1]],
      endBeat: null,
      staves,
      voices: 15,
      pieces: null,
      notes: null,
      wholeBars: true,
      wholeTracks: true,
    };
  }

  /** The earlier end of the selection, or null (where a play starts). */
  selectionStart(): Pos | null {
    return this.selection ? this.selectionOrder(this.selection)[0] : null;
  }
}
