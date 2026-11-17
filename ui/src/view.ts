// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The score view: what the engine has sent (system, column offsets, columns), the camera,
// the cursor, and everything local to the UI that needs no round trip: scrolling, zooming,
// hit-testing, cursor movement (plan §7).

import { LatencyLog, nextFrame } from "./latency";
import {
  type Beat,
  type ColumnData,
  type Command,
  CommandKind,
  decodeUpdate,
  encodeCommand,
  FLAG_CAN_REDO,
  FLAG_CAN_UNDO,
  FLAG_RESET,
  type Id,
  type Note,
  sameId,
  StaffKind,
  type System,
  type Timings,
  type Update,
} from "./protocol";
import {
  type Camera,
  QuadBatch,
  ROLE_CURSOR,
  ROLE_CURSOR_EDGE,
  ROLE_LOOP,
  ROLE_PLAYHEAD,
  ROLE_SELECTION,
  ROLE_STAFF_LINE,
  type Renderer,
} from "./renderer";
import type { Transport } from "./transport";

/** CSS pixels per staff space at zoom 1. */
const BASE_SCALE = 8;
const STAFF_LINE = 0.13;
/**
 * Bytes per background request. Smaller batches let an edit typed while a big song is still
 * loading get through sooner; one round trip costs about a millisecond up to ~200 KB on
 * WebKitGTK (ADR 0004).
 */
const BATCH_BYTES = 128 * 1024;
/** Two digits typed within this time make one fret number (Guitar Pro does the same). */
const DIGIT_WINDOW_MS = 600;
const MAX_FRET = 30;

const EMPTY = new Uint8Array(0);
const EMPTY_BANDS = new Uint32Array(0);

export interface Cursor {
  /** Model staff. */
  staff: number;
  column: number;
  beat: Id;
  /** String (0 = lowest) on fretted staves. */
  string: number;
}

export class ScoreView {
  system: System | null = null;
  generation = 0;
  offsets: Float32Array<ArrayBufferLike> = new Float32Array(1);
  readonly columns = new Map<number, ColumnData>();
  private readonly pending = new Set<number>();
  zoom = 1;
  x = -2;
  y = 0;
  cursor: Cursor | null = null;
  /** Where playback is (world x, staff spaces), or null when stopped. */
  playhead: number | null = null;
  /** Selected master bars, first and last (0-based, inclusive), or null. */
  selection: [number, number] | null = null;
  /** Whether playback loops the selection (drawn in the loop colour). */
  looping = false;
  /** The bar a selection grows from (where Shift+arrow or Shift+click started). */
  private anchor: number | null = null;
  canUndo = false;
  canRedo = false;
  lastTimings: Timings | null = null;
  readonly latency = new LatencyLog();
  /** Called after anything the toolbar shows has changed. */
  onStatus: () => void = () => {};
  /** Called when a new view starts (another song, other tracks, a change of structure). */
  onSystem: (system: System) => void = () => {};
  /** When the last column arrived (performance.now()), 0 until then. */
  allColumnsAt = 0;
  private edits: Promise<void> = Promise.resolve();
  private lastDigit: { time: number; fret: number; beat: Id; string: number } | null = null;
  private drawScheduled = false;
  private readonly background = new QuadBatch();
  private readonly overlay = new QuadBatch();
  private backgroundFetch = false;

  constructor(
    readonly canvas: HTMLCanvasElement,
    readonly renderer: Renderer,
    readonly transport: Transport,
  ) {}

  // ---- Geometry ------------------------------------------------------------------------

  /** CSS pixels per staff space. */
  get scale(): number {
    return BASE_SCALE * this.zoom;
  }

  get widthInStaffSpaces(): number {
    return this.canvas.clientWidth / this.scale;
  }

  private camera(): Camera {
    const dpr = window.devicePixelRatio || 1;
    return {
      scale: this.scale * dpr,
      x: this.x,
      y: this.y,
      width: this.canvas.width,
      height: this.canvas.height,
    };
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

  visibleColumns(): [number, number] {
    if (this.offsets.length < 2) return [0, -1];
    const first = this.columnAt(this.x);
    const last = this.columnAt(this.x + this.widthInStaffSpaces);
    return [first, last];
  }

  /** The drawn staves in view, with one more above and below: items of a staff's band can
   * reach a little into its neighbours' (stems, beams). */
  visibleStaves(): [number, number] {
    const staves = this.system?.staves ?? [];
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

  resize(): void {
    const dpr = window.devicePixelRatio || 1;
    const width = Math.round(this.canvas.clientWidth * dpr);
    const height = Math.round(this.canvas.clientHeight * dpr);
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
    }
    this.requestDraw();
  }

  // ---- Updates from the engine ---------------------------------------------------------

  apply(update: Update): void {
    if (update.flags & FLAG_RESET && update.system) {
      this.system = update.system;
      this.generation = update.generation;
      this.columns.clear();
      this.pending.clear();
      this.renderer.clearColumns();
      // A background fetch of the previous view stops by itself (it checks the generation).
      this.backgroundFetch = false;
      this.allColumnsAt = 0;
      this.onSystem(update.system);
    }
    if (update.offsets) this.offsets = update.offsets.slice();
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
      this.columns.set(column.index, column);
    }
    this.canUndo = (update.flags & FLAG_CAN_UNDO) !== 0;
    this.canRedo = (update.flags & FLAG_CAN_REDO) !== 0;
    if (update.timings.total > 0) this.lastTimings = update.timings;
    if (this.cursor) this.cursor = this.refind(this.cursor);
    this.onStatus();
  }

  /** The first page: the system and the columns that fill the screen. */
  async open(): Promise<void> {
    const update = decodeUpdate(await this.transport.view(this.widthInStaffSpaces + 8));
    this.apply(update);
    this.drawNow();
  }

  /**
   * Another song was opened: forgets cursor, selection, loop and scroll position, then shows
   * the new song's first page. The zoom stays.
   */
  async reopen(): Promise<void> {
    this.cursor = null;
    this.selection = null;
    this.anchor = null;
    this.looping = false;
    this.playhead = null;
    this.lastDigit = null;
    this.x = -2;
    this.y = 0;
    await this.open();
    this.fetchMissing();
  }

  /**
   * Shows only `tracks` (all with null). The cursor stays on its beat if its track is still
   * shown, else it moves to the first shown staff in the same bar.
   */
  async showTracks(tracks: number[] | null): Promise<void> {
    const cursor = this.cursor;
    const staffId = cursor && this.system ? this.system.modelStaves[cursor.staff]?.id : undefined;
    this.cursor = null;
    const update = decodeUpdate(await this.transport.showTracks(tracks, this.widthInStaffSpaces + 8));
    this.apply(update);
    if (cursor && this.system) {
      const staff = staffId ? this.system.modelStaves.findIndex((s) => sameId(s.id, staffId)) : -1;
      this.cursor = staff >= 0 ? { ...cursor, staff } : null;
      if (!this.cursor) {
        const column = this.columns.get(cursor.column);
        const beat = column?.beats.find((b) => b.voice === 0);
        if (beat) this.cursor = { staff: beat.staff, column: cursor.column, beat: beat.id, string: 0 };
      }
    }
    // The system may be shorter now.
    this.scrollBy(0, 0);
    this.drawNow();
    this.fetchMissing();
  }

  /** Fetches columns that aren't here yet: the visible ones now, the others in batches. */
  fetchMissing(): void {
    const [first, last] = this.visibleColumns();
    const visible: number[] = [];
    for (let i = Math.max(0, first - 2); i <= last + 2 && i < this.offsets.length - 1; i++) {
      if (!this.columns.has(i) && !this.pending.has(i)) visible.push(i);
    }
    if (visible.length > 0) void this.fetch(visible[0], visible[visible.length - 1] + 1, true);
    if (!this.backgroundFetch) {
      this.backgroundFetch = true;
      void this.fetchRest();
    }
  }

  private async fetch(from: number, to: number, draw: boolean): Promise<void> {
    for (let i = from; i < to; i++) this.pending.add(i);
    const generation = this.generation;
    const update = decodeUpdate(await this.transport.columns(from, to));
    for (let i = from; i < to; i++) this.pending.delete(i);
    if (generation !== this.generation) return;
    this.apply(update);
    if (draw) this.requestDraw();
  }

  /** Everything else, in the background, one batch at a time, edits first. */
  private async fetchRest(): Promise<void> {
    const generation = this.generation;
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
      if (generation !== this.generation) return;
      await this.fetch(start, end, false);
      if (generation !== this.generation) return;
    }
    this.backgroundFetch = false;
    if (this.columns.size === count && this.allColumnsAt === 0) this.allColumnsAt = performance.now();
    this.requestDraw();
  }

  // ---- Drawing ---------------------------------------------------------------------------

  requestDraw(): void {
    if (this.drawScheduled) return;
    this.drawScheduled = true;
    requestAnimationFrame(() => {
      this.drawScheduled = false;
      this.drawNow();
    });
  }

  drawNow(): void {
    const system = this.system;
    if (!system) return;
    const [first, last] = this.visibleColumns();
    const right = this.x + this.widthInStaffSpaces;
    const end = this.offsets[this.offsets.length - 1];

    this.background.clear();
    for (const staff of system.staves) {
      for (let line = 0; line < staff.lines; line++) {
        const y = staff.top + line * staff.lineSpacing;
        this.background.push(Math.max(0, this.x), y, Math.min(end, right), y, STAFF_LINE, ROLE_STAFF_LINE);
      }
    }
    const columns: [number, number][] = [];
    for (let i = first; i <= last; i++) {
      if (this.renderer.hasColumn(i)) columns.push([i, this.offsets[i]]);
    }
    this.overlay.clear();
    this.drawSelection();
    this.drawCursor();
    this.drawPlayhead();
    this.renderer.draw(this.camera(), this.background, columns, this.visibleStaves(), this.overlay);
    if (columns.length < last - first + 1) this.fetchMissing();
  }

  private drawCursor(): void {
    const found = this.cursorBeat();
    if (!found || !this.system) return;
    const { beat, column } = found;
    const model = this.system.modelStaves[this.cursor!.staff];
    const x = this.offsets[column.index] + beat.x;
    const half = Math.max(0.9, (beat.x1 - beat.x0) / 2 + 0.2);
    const box = (y0: number, y1: number) => {
      this.overlay.push(x - half, y0, x + half, y1, 0, ROLE_CURSOR, 2);
      const edge = 0.12;
      this.overlay.push(x - half, y0, x + half, y0, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x - half, y1, x + half, y1, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x - half, y0, x - half, y1, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x + half, y0, x + half, y1, edge, ROLE_CURSOR_EDGE);
    };
    if (model.tab >= 0) {
      const staff = this.system.staves[model.tab];
      const line = staff.lines - 1 - Math.min(this.cursor!.string, staff.lines - 1);
      const y = staff.top + line * staff.lineSpacing;
      box(y - 0.75, y + 0.75);
    } else if (model.standard >= 0) {
      const staff = this.system.staves[model.standard];
      box(staff.top - 1, staff.top + 5);
    }
  }

  private drawSelection(): void {
    const staves = this.system?.staves;
    if (!this.selection || !staves || staves.length === 0) return;
    const [from, to] = this.selection;
    const x0 = this.offsets[from];
    const x1 = this.offsets[Math.min(to + 1, this.offsets.length - 1)];
    if (x0 === undefined || x1 === undefined) return;
    const first = staves[0];
    const last = staves[staves.length - 1];
    const top = first.top - 2;
    const bottom = last.top + (last.lines - 1) * last.lineSpacing + 2;
    this.overlay.push(x0, top, x1, bottom, 0, this.looping ? ROLE_LOOP : ROLE_SELECTION, 2);
  }

  /** The bars to loop: the selection, else the cursor's bar, else null. */
  loopRange(): [number, number] | null {
    if (this.selection) return this.selection;
    const bar = this.cursor?.column;
    return bar === undefined ? null : [bar, bar];
  }

  /** Grows the selection from the anchor to the cursor's bar (after a Shift move). */
  extendSelection(from: number): void {
    this.anchor ??= from;
    const to = this.cursor?.column ?? from;
    this.selection = [Math.min(this.anchor, to), Math.max(this.anchor, to)];
    this.requestDraw();
  }

  clearSelection(): void {
    this.selection = null;
    this.anchor = null;
    this.requestDraw();
  }

  /** The next Shift move or Shift click starts a new selection at the cursor. */
  dropAnchor(): void {
    this.anchor = null;
  }

  private drawPlayhead(): void {
    const staves = this.system?.staves;
    if (this.playhead === null || !staves || staves.length === 0) return;
    const first = staves[0];
    const last = staves[staves.length - 1];
    const top = first.top - 2;
    const bottom = last.top + (last.lines - 1) * last.lineSpacing + 2;
    this.overlay.push(this.playhead, top, this.playhead, bottom, 0.22, ROLE_PLAYHEAD);
  }

  /** Scrolls so the playhead stays in view: when it nears the right edge (or is out of
   * view), it moves to a fifth of the width from the left. */
  followPlayhead(): void {
    if (this.playhead === null) return;
    const width = this.widthInStaffSpaces;
    if (this.playhead > this.x + width * 0.85 || this.playhead < this.x) {
      this.x = this.playhead - width * 0.2;
    }
  }

  // ---- Cursor ----------------------------------------------------------------------------

  /** The beat the cursor is on, in the column data as it is now. */
  cursorBeat(): { beat: Beat; column: ColumnData; index: number } | null {
    const cursor = this.cursor;
    if (!cursor) return null;
    const column = this.columns.get(cursor.column);
    if (!column) return null;
    const index = column.beats.findIndex((b) => b.staff === cursor.staff && sameId(b.id, cursor.beat));
    return index < 0 ? null : { beat: column.beats[index], column, index };
  }

  /** After a column was laid out again: the cursor's beat may be at another index. */
  private refind(cursor: Cursor): Cursor | null {
    for (const column of [cursor.column, cursor.column - 1, cursor.column + 1]) {
      const data = this.columns.get(column);
      if (data?.beats.some((b) => b.staff === cursor.staff && sameId(b.id, cursor.beat))) {
        return { ...cursor, column };
      }
    }
    return cursor;
  }

  /** The note on the cursor's string, if there is one. */
  private cursorNote(): Note | null {
    const found = this.cursorBeat();
    if (!found) return null;
    const { beat, column } = found;
    for (let k = 0; k < beat.noteCount; k++) {
      const note = column.notes[beat.firstNote + k];
      if (note.string === this.cursor!.string) return note;
    }
    return null;
  }

  /** Puts the cursor on whatever is under a point of the canvas (CSS pixels). */
  click(cssX: number, cssY: number): void {
    const system = this.system;
    if (!system) return;
    const x = this.x + cssX / this.scale;
    const y = this.y + cssY / this.scale;
    const staffIndex = system.staves.findIndex((s) => y >= s.top - 3 && y <= s.top + (s.lines - 1) * s.lineSpacing + 3);
    if (staffIndex < 0) return;
    const staff = system.staves[staffIndex];
    const columnIndex = this.columnAt(x);
    const column = this.columns.get(columnIndex);
    if (!column) return;
    const local = x - this.offsets[columnIndex];
    let best: Beat | null = null;
    for (const beat of column.beats) {
      if (beat.staff !== staff.model) continue;
      if (!best || Math.abs(beat.x - local) < Math.abs(best.x - local)) best = beat;
    }
    if (!best) return;
    let string = 0;
    const model = system.modelStaves[staff.model];
    if (staff.kind === StaffKind.Tab) {
      const line = Math.round((y - staff.top) / staff.lineSpacing);
      string = Math.max(0, Math.min(staff.lines - 1, staff.lines - 1 - line));
    } else if (model.instrument === 0) {
      // Standard notation of a fretted instrument: the nearest note's string.
      let nearest = Infinity;
      for (let k = 0; k < best.noteCount; k++) {
        const note = column.notes[best.firstNote + k];
        const distance = Math.abs(note.yStandard - y);
        if (note.string !== 255 && distance < nearest) {
          nearest = distance;
          string = note.string;
        }
      }
    }
    this.cursor = { staff: staff.model, column: columnIndex, beat: best.id, string };
    this.lastDigit = null;
    this.requestDraw();
  }

  /** Puts the cursor on the first note of a fretted staff in view (for the benchmark). */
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

  setCursor(cursor: Cursor): void {
    this.cursor = cursor;
    this.lastDigit = null;
  }

  move(dx: number, dy: number, bar: boolean): void {
    const found = this.cursorBeat();
    const system = this.system;
    if (!found || !system) return;
    const cursor = this.cursor!;
    const model = system.modelStaves[cursor.staff];
    if (dy !== 0) {
      if (model.tab >= 0) {
        const strings = system.staves[model.tab].lines;
        const string = cursor.string - dy; // up = higher string
        if (string >= 0 && string < strings) {
          this.cursor = { ...cursor, string };
        } else {
          this.moveToStaff(cursor.staff + dy, found.beat.x, found.column);
        }
      } else {
        this.moveToStaff(cursor.staff + dy, found.beat.x, found.column);
      }
    } else {
      let columnIndex = found.column.index;
      let target: Beat | null = null;
      if (bar) {
        columnIndex += dx;
        const column = this.columns.get(columnIndex);
        target = column?.beats.find((b) => b.staff === cursor.staff && b.voice === found.beat.voice) ?? null;
      } else {
        const same = (b: Beat) => b.staff === cursor.staff && b.voice === found.beat.voice;
        const beats = found.column.beats.filter(same).sort((a, b) => a.x - b.x);
        const position = beats.findIndex((b) => sameId(b.id, found.beat.id));
        target = beats[position + dx] ?? null;
        while (!target) {
          columnIndex += dx;
          const column = this.columns.get(columnIndex);
          if (!column) break;
          const others = column.beats.filter(same).sort((a, b) => a.x - b.x);
          target = (dx > 0 ? others[0] : others[others.length - 1]) ?? null;
        }
      }
      if (target) this.cursor = { ...cursor, column: columnIndex, beat: target.id };
    }
    this.lastDigit = null;
    this.scrollToCursor();
    this.requestDraw();
  }

  private moveToStaff(staff: number, x: number, column: ColumnData): void {
    if (!this.system || staff < 0 || staff >= this.system.modelStaves.length) return;
    let best: Beat | null = null;
    for (const beat of column.beats) {
      if (beat.staff !== staff) continue;
      if (!best || Math.abs(beat.x - x) < Math.abs(best.x - x)) best = beat;
    }
    if (best) this.cursor = { staff, column: column.index, beat: best.id, string: 0 };
  }

  scrollToCursor(): void {
    const found = this.cursorBeat();
    if (!found) return;
    const x = this.offsets[found.column.index] + found.beat.x;
    const width = this.widthInStaffSpaces;
    if (x < this.x + 3) this.x = x - width / 3;
    else if (x > this.x + width - 4) this.x = x - (2 * width) / 3;
  }

  scrollBy(dx: number, dy: number): void {
    const end = this.offsets[this.offsets.length - 1] ?? 0;
    this.x = Math.max(-4, Math.min(end - this.widthInStaffSpaces / 2, this.x + dx));
    const height = this.system?.height ?? 0;
    const visible = this.canvas.clientHeight / this.scale;
    this.y = Math.max(0, Math.min(Math.max(0, height - visible), this.y + dy));
    this.requestDraw();
  }

  setZoom(zoom: number, anchorCssX = this.canvas.clientWidth / 2): void {
    const worldX = this.x + anchorCssX / this.scale;
    this.zoom = Math.max(0.3, Math.min(5, zoom));
    this.x = worldX - anchorCssX / this.scale;
    this.requestDraw();
  }

  // ---- Edits -----------------------------------------------------------------------------

  /**
   * Queues an edit. Edits run one after another, each on the state the previous one left,
   * so fast typing never drops or reorders keys (plan §5.1). `eventTime` is the key event's
   * timestamp, for the latency log.
   */
  enqueue(make: () => Command | null, eventTime: number): Promise<void> {
    this.edits = this.edits.then(async () => {
      const command = make();
      if (!command) return;
      const buffer = await this.transport.edit(encodeCommand(command));
      const response = performance.now();
      const update = decodeUpdate(buffer);
      this.apply(update);
      this.drawNow();
      const drawn = performance.now();
      const frame = await nextFrame();
      this.latency.add({
        response: response - eventTime,
        drawn: drawn - eventTime,
        draw: drawn - response,
        frame: Math.max(frame, drawn) - eventTime,
        engine: update.timings.total,
      });
      this.onStatus();
    }).catch((error: unknown) => {
      console.error(error);
    });
    return this.edits;
  }

  digit(digit: number, eventTime: number): Promise<void> {
    return this.enqueue(() => {
      const found = this.cursorBeat();
      const system = this.system;
      if (!found || !system) return null;
      const cursor = this.cursor!;
      const model = system.modelStaves[cursor.staff];
      if (model.instrument !== 0) return null;
      let fret = digit;
      const last = this.lastDigit;
      if (
        last &&
        eventTime - last.time < DIGIT_WINDOW_MS &&
        sameId(last.beat, cursor.beat) &&
        last.string === cursor.string &&
        last.fret * 10 + digit <= MAX_FRET
      ) {
        fret = last.fret * 10 + digit;
      }
      this.lastDigit = { time: eventTime, fret, beat: cursor.beat, string: cursor.string };
      const note = this.cursorNote();
      const bar = found.column.bars[found.beat.bar];
      return {
        kind: CommandKind.SetFret,
        voice: found.beat.voice,
        string: cursor.string,
        fret,
        staff: model.id,
        bar: bar.id,
        beat: found.beat.id,
        note: note?.id ?? null,
      };
    }, eventTime);
  }

  remove(eventTime: number): Promise<void> {
    return this.enqueue(() => {
      const found = this.cursorBeat();
      const note = this.cursorNote();
      if (!found || !note || !this.system) return null;
      return {
        kind: CommandKind.RemoveNote,
        voice: found.beat.voice,
        string: note.string,
        fret: 0,
        staff: this.system.modelStaves[this.cursor!.staff].id,
        bar: found.column.bars[found.beat.bar].id,
        beat: found.beat.id,
        note: note.id,
      };
    }, eventTime);
  }

  history(kind: CommandKind.Undo | CommandKind.Redo, eventTime: number): Promise<void> {
    const none: Id = [0, 0, 0];
    return this.enqueue(
      () => ({ kind, voice: 0, string: 0, fret: 0, staff: none, bar: none, beat: none, note: null }),
      eventTime,
    );
  }
}
