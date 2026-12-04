// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The score view: what the engine has sent (system, column offsets, columns), the camera,
// the cursor, and everything local to the UI that needs no round trip: scrolling, zooming,
// hit-testing, cursor movement (plan §7).

import { LatencyLog, nextFrame } from "./latency";
import {
  type Bar,
  type Beat,
  type ColumnData,
  type CursorRef,
  type CursorUpdate,
  decodeUpdate,
  EditCode,
  type EditCommand,
  encodeEdit,
  FLAG_CAN_REDO,
  FLAG_CAN_UNDO,
  FLAG_DIRTY,
  FLAG_RESET,
  GLYPH_BYTES,
  type Id,
  idText,
  type ModelStaff,
  type Note,
  parseIdText,
  type PasteOptions,
  QUAD_BYTES,
  sameId,
  type SelectionRef,
  START,
  StaffKind,
  type System,
  type SystemInfo,
  type Timings,
  type Update,
} from "./bridge/protocol";
import {
  type Camera,
  GlyphBatch,
  QuadBatch,
  ROLE_CURSOR,
  ROLE_CURSOR_EDGE,
  ROLE_GHOST,
  ROLE_LOOP,
  ROLE_PLAYHEAD,
  ROLE_SELECTION,
  ROLE_STAFF_LINE,
  type ParkedColumns,
  type Renderer,
} from "./renderer";
import { type GhostRestGlyphs, type Transport, VIEW_FORMAT, type ViewState } from "./bridge/transport";

/**
 * CSS pixels per staff space at zoom 1 (shown as 100 %). It was 8 until 80 % of that became
 * the new 100 % (#350); `viewZoom` (transport.ts) converts the zooms older versions stored.
 * The limits are the old 0.3 and 5 in the new unit.
 */
const BASE_SCALE = 6.4;
const ZOOM_MIN = 0.375;
const ZOOM_MAX = 6.25;
const STAFF_LINE = 0.13;
/**
 * Bytes per background request. Smaller batches let an edit typed while a big song is still
 * loading get through sooner; one round trip costs about a millisecond up to ~200 KB on
 * WebKitGTK (ADR 0004).
 */
const BATCH_BYTES = 128 * 1024;
/**
 * How much the songs in the back may keep on the GPU (bytes of glyphs and quads), so that
 * switching back to one shows it at once instead of laying it out and sending it again.
 * The song left longest ago goes first. The largest test song (the "monster", ADR 0004) has
 * 36 MB.
 */
const PARKED_BYTES = 96 * 1024 * 1024;

/** What the UI keeps of a song in the back (another tab is in front): its view as the
 * engine sent it, with the columns still on the GPU. */
interface Parked {
  system: System;
  generation: number;
  mode: "horizontal" | "page";
  systems: SystemInfo[];
  offsets: Float32Array<ArrayBufferLike>;
  columns: Map<number, ColumnData>;
  buffers: ParkedColumns;
  pageWidth: number;
  shown: number[] | null;
  allColumnsAt: number;
  bytes: number;
}
/**
 * The page view: space around the systems and between them, in staff spaces. (A continuous
 * vertical scroll of systems; paper pages with margins and page breaks come with printing,
 * plan §11 step 5.)
 */
const PAGE_MARGIN = 2;
const SYSTEM_GAP = 6;
/** How long after the last resize or zoom the page view cuts its systems again. */
const RELAYOUT_DELAY_MS = 120;
/** Two digits typed within this time make one fret number (Guitar Pro does the same). */
export const DIGIT_WINDOW_MS = 600;

const EMPTY = new Uint8Array(0);
const EMPTY_BANDS = new Uint32Array(0);

/** The note value of the ghost rest: index into `NoteValueName` order, and dots. */
export interface GhostDuration {
  value: number;
  dots: number;
}

export interface Cursor {
  /** Model staff. */
  staff: number;
  column: number;
  /** The bar (master or local) the cursor is in. */
  bar: Id;
  voice: number;
  /** null: the end slot, after the last beat of the voice in this bar, where typing appends. */
  beat: Id | null;
  /** Fretted: string (0 = lowest). Drums: index of the note in the beat, top first; 255: none. */
  string: number;
}

/** A place in the score the selection starts or ends at. `beat` null: the end of the bar. */
export interface Pos {
  column: number;
  bar: Id;
  beat: Id | null;
}

/** What is selected: a range of beats (or whole bars) over some model staves. */
export interface SelectionState {
  anchor: Pos;
  /** The model staff the selection started on. */
  anchorStaff: number;
  focus: Pos;
  /** First and last model staff (inclusive). */
  staves: [number, number];
  /** Bit k: voice k. */
  voices: number;
  /** Drum pieces; null: all. */
  pieces: number[] | null;
  /** Only these notes (Alt+drag, issue #104); null: every note of the beats. */
  notes: SelectedNote[] | null;
  wholeBars: boolean;
}

/** A note of a selection of single notes: its ID, and where its beat is. */
export interface SelectedNote {
  id: Id;
  pos: Pos;
  /** Its model staff. */
  staff: number;
}

/** A rubber band in CSS pixels of the canvas. `free`: Alt+drag, it selects only the notes in
 * the rectangle; otherwise it selects whole beats on every staff it touches. */
export interface RubberBand {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  free: boolean;
}

/** What a rubber band covers in the world: the systems it spans (the horizontal view has
 * one), its rectangle, and the model staves it touches. */
export interface BandArea {
  systems: [number, number];
  left: number;
  right: number;
  top: number;
  bottom: number;
  /** World x of its corner at the top and of its corner at the bottom: a band over several
   * systems of the page view selects like text, from the one to the other. */
  topX: number;
  bottomX: number;
  /** First and last model staff it touches; null: none. */
  staves: [number, number] | null;
}

const noteKey = (id: Id): string => id.join(",");

/** What is under a point of the score. */
export interface Hit {
  cursor: Cursor;
  /** The note under the point, if the point is on one. */
  note: Note | null;
  /** The drawn staff (index into `system.staves`) and its kind. */
  drawn: number;
  /** Position within the staff, in half spaces from its top line (down positive). */
  halfSpace: number;
  /** x within the column, in staff spaces. */
  local: number;
}

export class ScoreView {
  system: System | null = null;
  generation = 0;
  /** The horizontal view (one long system) or the page view (systems below each other). */
  mode: "horizontal" | "page" = "horizontal";
  /** Page view: the systems; empty in the horizontal view. */
  systems: SystemInfo[] = [];
  /** x of each column's left edge in its system, and the end (horizontal view: from the start). */
  offsets: Float32Array<ArrayBufferLike> = new Float32Array(1);
  readonly columns = new Map<number, ColumnData>();
  private readonly pending = new Set<number>();
  zoom = 1;
  x = -2;
  y = 0;
  cursor: Cursor | null = null;
  /** Where playback is (x in staff spaces from the system's start), or null when stopped. */
  playhead: number | null = null;
  /** The master bar playback is in (the page view finds the system from it). */
  playheadBar = 0;
  /** Whether the view scrolls with the playhead. A scroll by the user during playback that
   * takes the view away from the playhead turns it off (the "Follow playback" button, its key
   * and starting playback turn it on again). */
  following = true;
  /** The system the page view followed last (issue #331): when the music reaches another,
   * the camera moves on to it. */
  private followedSystem: number | null = null;
  /** Called after each frame drawn (the scrollbars and the follow button show the camera). */
  private readonly cameraListeners = new Set<() => void>();
  /** The system width (staff spaces) the page view was last cut for. */
  private pageWidth = 0;
  private relayoutTimer: ReturnType<typeof setTimeout> | undefined;
  /** What is selected, or null. */
  selection: SelectionState | null = null;
  /** Whether playback loops the selection (drawn in the loop colour). */
  looping = false;
  canUndo = false;
  canRedo = false;
  /** The document has changes no file has (the engine says so with every update). */
  dirty = false;
  /** The tracks shown (indices), null for all. */
  private shown: number[] | null = null;
  /** The highest fret the keyboard accepts (the engine's `MAX_FRET`, from `editorInfo`). */
  maxFret = 30;
  lastTimings: Timings | null = null;
  readonly latency = new LatencyLog();
  /** Called after anything the toolbar shows has changed. */
  onStatus: () => void = () => {};
  /** Called with each update after it was applied (edits, undo, inspector and grid writes). */
  private readonly updateListeners = new Set<(update: Update) => void>();
  /** Called when the cursor or the selection moved or changed. */
  private readonly targetListeners = new Set<() => void>();
  /** Called when a command did nothing, or not everything (code of the engine's `Problem`). */
  onProblem: (code: number, detail: string) => void = () => {};
  /** Called when a new view starts (another song, other tracks, a change of structure). */
  onSystem: (system: System) => void = () => {};
  /** The song information changed (an update with `FLAG_TITLE`): `system.title` is new. */
  onTitle: () => void = () => {};
  /** When the last column arrived (performance.now()), 0 until then. */
  allColumnsAt = 0;
  private edits: Promise<void> = Promise.resolve();
  private lastDigit: { time: number; value: number; beat: Id | null; string: number } | null = null;
  /** The fret typed last: a double click on a string adds this one. */
  lastFret = 0;
  /** The rubber band being dragged, in CSS pixels of the canvas. */
  band: RubberBand | null = null;
  /** Where a note being dragged would land (CSS pixels of the canvas). */
  ghost: { x: number; y: number } | null = null;
  private drawScheduled = false;
  private readonly background = new QuadBatch();
  private readonly overlay = new QuadBatch();
  private readonly overlayGlyphs = new GlyphBatch();
  /** How the ghost rest is drawn (from the engine's editor info), and the note value it has
   * at the cursor's end slot now (from the inspection; null: none drawn). Issue #333. */
  ghostGlyphs: GhostRestGlyphs | null = null;
  private ghostRest: GhostDuration | null = null;
  private backgroundFetch = false;
  /** The songs in the back whose views are kept, by song ID; the one left last at the end. */
  private readonly parked = new Map<string, Parked>();
  /** Counts the songs brought to the front: an answer to a request made before is dropped. */
  private epoch = 0;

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

  get isPage(): boolean {
    return this.mode === "page";
  }

  /** Width the page view cuts its systems for. */
  private systemWidth(): number {
    return Math.max(40, this.widthInStaffSpaces - 2 * PAGE_MARGIN);
  }

  /** Vertical distance from one system's top to the next one's (page view). */
  get pitch(): number {
    return (this.system?.height ?? 0) + SYSTEM_GAP;
  }

  /** World y of the top of system `k` (page view; the horizontal view has one, at 0). */
  systemTop(k: number): number {
    return this.isPage ? PAGE_MARGIN + k * this.pitch : 0;
  }

  /** Total height of what is scrolled through. */
  contentHeight(): number {
    return this.isPage ? PAGE_MARGIN + this.systems.length * this.pitch : (this.system?.height ?? 0);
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
    return (this.isPage ? PAGE_MARGIN : 0) + (this.offsets[index] ?? 0);
  }

  /** World y of the top of the system a column is in. */
  columnY(index: number): number {
    return this.isPage ? this.systemTop(this.systemOf(index)) : 0;
  }

  /** World x of where master bar `bar` ends (page view: at its system's end if it ends it). */
  private barEndX(bar: number): number {
    if (!this.isPage) return this.offsets[Math.min(bar + 1, this.offsets.length - 1)];
    const system = this.systems[this.systemOf(bar)];
    return PAGE_MARGIN + (bar + 1 >= system.end ? system.width : this.offsets[bar + 1]);
  }

  /** World x where master bar `bar` starts: at the system's start for its first bar. */
  private barStartX(bar: number): number {
    if (!this.isPage) return this.offsets[bar];
    const system = this.systems[this.systemOf(bar)];
    return PAGE_MARGIN + (bar === system.first ? 0 : this.offsets[bar]);
  }

  /** The page-view systems in view, first and last (with `extra` more on either side). */
  visibleSystems(extra = 0): [number, number] {
    const count = this.systems.length;
    if (count === 0) return [0, -1];
    const top = this.y;
    const bottom = this.y + this.canvas.clientHeight / this.scale;
    const first = Math.floor((top - PAGE_MARGIN) / this.pitch);
    const last = Math.floor((bottom - PAGE_MARGIN) / this.pitch);
    return [Math.max(0, first - extra), Math.min(count - 1, last + extra)];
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

  resize(): void {
    const dpr = window.devicePixelRatio || 1;
    const width = Math.round(this.canvas.clientWidth * dpr);
    const height = Math.round(this.canvas.clientHeight * dpr);
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
    }
    this.scheduleRelayout();
    this.requestDraw();
  }

  // ---- Updates from the engine ---------------------------------------------------------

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
        this.selection = {
          ...selection,
          notes: notes ?? null,
          anchor: pos(selection.anchor),
          focus: pos(selection.focus),
          anchorStaff: anchor,
          staves: [Math.min(first, last), Math.max(first, last)],
        };
      }
    }
  }

  /** Calls `listener` after every applied update. Returns the function that stops it. */
  onUpdate(listener: (update: Update) => void): () => void {
    this.updateListeners.add(listener);
    return () => this.updateListeners.delete(listener);
  }

  /** Calls `listener` when the cursor or the selection moved. Returns the function that stops it. */
  onTarget(listener: () => void): () => void {
    this.targetListeners.add(listener);
    return () => this.targetListeners.delete(listener);
  }

  private notifyTarget(): void {
    for (const listener of this.targetListeners) listener();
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
    };
  }

  /** The first page: the system and the columns that fill the screen. */
  async open(): Promise<void> {
    const update = decodeUpdate(await this.transport.view(this.requestWidth(), this.isPage));
    this.pageWidth = this.requestWidth();
    this.apply(update);
    if (this.isPage) this.x = 0;
    this.drawNow();
  }

  /** The width the engine is asked for: the horizontal view fills the screen with a margin,
   * the page view cuts systems of the screen's width. */
  private requestWidth(): number {
    return this.isPage ? this.systemWidth() : this.widthInStaffSpaces + 8;
  }

  /**
   * Another song came to the front (`to`; `from` went to the back, null if it is gone):
   * forgets cursor, selection, loop and scroll position, then shows the new song's first
   * page. The zoom stays. The view of `from` is kept (its columns stay on the GPU), and if
   * the view of `to` was kept and is still current, it comes back without being laid out
   * and sent again.
   */
  async reopen(from: string | null, to: string): Promise<void> {
    const kept = this.parked.get(to);
    this.parked.delete(to);
    // Until the answer is here, the song that leaves stays on the screen.
    const answer = await this.transport.view(this.requestWidth(), this.isPage, kept?.generation);
    if (from !== null && from !== to) this.park(from);
    this.epoch++;
    this.pending.clear();
    this.backgroundFetch = false;
    this.cursor = null;
    this.selection = null;
    this.looping = false;
    this.playhead = null;
    this.lastDigit = null;
    this.dirty = false;
    this.shown = null;
    this.x = -2;
    this.y = 0;
    const update = decodeUpdate(answer);
    this.pageWidth = this.requestWidth();
    if (kept && !(update.flags & FLAG_RESET) && update.generation === kept.generation) this.unpark(kept);
    else if (kept) this.renderer.freeColumns(kept.buffers);
    this.apply(update);
    if (this.isPage) this.x = 0;
    this.drawNow();
    this.fetchMissing();
  }

  /** Keeps what is shown now as the view of song `id`, which goes to the back. */
  private park(id: string): void {
    const system = this.system;
    if (!system) return;
    let bytes = 0;
    for (const column of this.columns.values()) bytes += column.glyphCount * GLYPH_BYTES + column.quadCount * QUAD_BYTES;
    this.parked.set(id, {
      system,
      generation: this.generation,
      mode: this.mode,
      systems: this.systems,
      offsets: this.offsets,
      columns: new Map(this.columns),
      buffers: this.renderer.takeColumns(),
      pageWidth: this.pageWidth,
      shown: this.shown,
      allColumnsAt: this.allColumnsAt,
      bytes,
    });
    this.columns.clear();
    this.system = null;
    // The songs left longest ago give their columns up first.
    let total = 0;
    for (const p of this.parked.values()) total += p.bytes;
    for (const [other, p] of this.parked) {
      if (total <= PARKED_BYTES) break;
      this.renderer.freeColumns(p.buffers);
      this.parked.delete(other);
      total -= p.bytes;
    }
  }

  /** Brings back the kept view of the song now in front (the engine said it is current). */
  private unpark(kept: Parked): void {
    this.system = kept.system;
    this.generation = kept.generation;
    this.systems = kept.systems;
    this.offsets = kept.offsets;
    this.columns.clear();
    for (const [index, column] of kept.columns) this.columns.set(index, column);
    this.renderer.restoreColumns(kept.buffers);
    this.pageWidth = kept.pageWidth;
    this.shown = kept.shown;
    this.allColumnsAt = kept.allColumnsAt;
    this.onSystem(kept.system);
    this.notifyTarget();
  }

  /** Lets go of the kept views of songs that are no longer open. */
  forgetClosed(open: readonly string[]): void {
    for (const [id, p] of this.parked) {
      if (open.includes(id)) continue;
      this.renderer.freeColumns(p.buffers);
      this.parked.delete(id);
    }
  }

  /**
   * Shows only `tracks` (all with null). The cursor stays on its beat if its track is still
   * shown, else it moves to the first shown staff in the same bar.
   */
  async showTracks(tracks: number[] | null): Promise<void> {
    this.shown = tracks;
    const cursor = this.cursor;
    const staffId = cursor && this.system ? this.system.modelStaves[cursor.staff]?.id : undefined;
    this.cursor = null;
    const update = decodeUpdate(await this.transport.showTracks(tracks, this.requestWidth(), this.isPage));
    this.pageWidth = this.requestWidth();
    this.apply(update);
    if (cursor && this.system) {
      const staff = staffId ? this.system.modelStaves.findIndex((s) => sameId(s.id, staffId)) : -1;
      this.cursor = staff >= 0 ? { ...cursor, staff } : null;
      if (!this.cursor) {
        const column = this.columns.get(cursor.column);
        const beat = column?.beats.find((b) => b.voice === 0);
        if (column && beat) this.cursor = this.cursorOn(column, beat, 0);
      }
    }
    // The selection's staves are model staves: they keep their meaning.
    this.notifyTarget();
    // The system may be shorter now.
    this.scrollBy(0, 0);
    this.drawNow();
    this.fetchMissing();
  }

  /** What the next session needs to bring this view back: mode, zoom, scroll position, the
   * cursor and the shown tracks. */
  viewState(): ViewState {
    const c = this.cursor;
    const staff = c && this.system?.modelStaves[c.staff];
    return {
      format: VIEW_FORMAT,
      mode: this.mode,
      zoom: this.zoom,
      x: Math.round(this.x * 100) / 100,
      y: Math.round(this.y * 100) / 100,
      cursor:
        c && staff
          ? { staff: idText(staff.id), bar: idText(c.bar), beat: c.beat && idText(c.beat), voice: c.voice, string: c.string }
          : null,
      tracks: this.shown,
    };
  }

  /** Brings back what `viewState` saved, after the song's first page is here (the mode and
   * the zoom are set before it: they decide what the first page is). */
  async restoreView(state: ViewState): Promise<void> {
    if (state.tracks && state.tracks.length > 0 && state.tracks.length !== this.system?.tracks.length) {
      // The engine keeps the tracks a song shows while it is in the back: a new view only if
      // they differ.
      const shown = (this.system?.tracks ?? []).flatMap((track, index) => (track.shown ? [index] : []));
      if (shown.join() === [...state.tracks].sort((a, b) => a - b).join()) this.shown = state.tracks;
      else await this.showTracks(state.tracks);
    }
    this.x = state.x;
    this.y = state.y;
    const system = this.system;
    const wanted = state.cursor;
    if (system && wanted) {
      const staffId = parseIdText(wanted.staff);
      const bar = parseIdText(wanted.bar);
      const beat = wanted.beat === null ? null : parseIdText(wanted.beat);
      const staff = staffId ? system.modelStaves.findIndex((s) => sameId(s.id, staffId)) : -1;
      const column = bar ? system.masterBars.findIndex((b) => sameId(b, bar)) : -1;
      if (staff >= 0 && column >= 0 && bar && (wanted.beat === null || beat)) {
        this.cursor = { staff, column, bar, voice: wanted.voice, beat, string: wanted.string };
        this.notifyTarget();
      }
    }
    this.clampScroll();
    this.requestDraw();
    this.fetchMissing();
  }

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
    if (draw) this.requestDraw();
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
    const columns: [number, number, number][] = [];
    let missing = false;
    if (this.isPage) {
      const [firstSystem, lastSystem] = this.visibleSystems();
      for (let k = firstSystem; k <= lastSystem; k++) {
        const info = this.systems[k];
        const top = this.systemTop(k);
        for (const staff of system.staves) {
          for (let line = 0; line < staff.lines; line++) {
            const y = top + staff.top + line * staff.lineSpacing;
            this.background.push(PAGE_MARGIN, y, PAGE_MARGIN + info.width, y, STAFF_LINE, ROLE_STAFF_LINE);
          }
        }
        if (k > 0 && this.renderer.hasColumn(START + info.first)) columns.push([START + info.first, PAGE_MARGIN, top]);
      }
    } else {
      for (const staff of system.staves) {
        for (let line = 0; line < staff.lines; line++) {
          const y = staff.top + line * staff.lineSpacing;
          this.background.push(Math.max(0, this.x), y, Math.min(end, right), y, STAFF_LINE, ROLE_STAFF_LINE);
        }
      }
    }
    for (let i = first; i <= last; i++) {
      if (this.renderer.hasColumn(i)) columns.push([i, this.columnX(i), this.columnY(i)]);
      else missing = true;
    }
    this.overlay.clear();
    this.overlayGlyphs.clear();
    this.drawSelection();
    this.drawGestures();
    this.drawCursor();
    this.drawPlayhead();
    this.renderer.draw(this.camera(), this.background, columns, this.visibleStaves(), this.overlay, this.overlayGlyphs);
    for (const listener of this.cameraListeners) listener();
    if (missing) this.fetchMissing();
  }

  /** Calls `listener` after every frame drawn: the camera may have moved. */
  onCamera(listener: () => void): () => void {
    this.cameraListeners.add(listener);
    return () => this.cameraListeners.delete(listener);
  }

  /** The rubber band and the ghost of a note being dragged. */
  private drawGestures(): void {
    const world = (cssX: number, cssY: number): [number, number] => [
      this.x + cssX / this.scale,
      this.y + cssY / this.scale,
    ];
    const edge = 0.12;
    const rectangle = (x0: number, y0: number, x1: number, y1: number) => {
      this.overlay.push(x0, y0, x1, y1, 0, ROLE_SELECTION, 2);
      this.overlay.push(x0, y0, x1, y0, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x0, y1, x1, y1, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x0, y0, x0, y1, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x1, y0, x1, y1, edge, ROLE_CURSOR_EDGE);
    };
    const area = this.band && this.bandArea(this.band);
    if (this.band && area) {
      // A free band (Alt) is the rectangle itself; otherwise it covers the whole height of the
      // staves it touches, like the beats it selects (issue #104).
      const extent = this.band.free || !area.staves ? null : this.stavesExtent(area.staves);
      if (!extent) {
        const [x0, y0] = world(Math.min(this.band.x0, this.band.x1), Math.min(this.band.y0, this.band.y1));
        const [x1, y1] = world(Math.max(this.band.x0, this.band.x1), Math.max(this.band.y0, this.band.y1));
        rectangle(x0, y0, x1, y1);
      } else {
        for (let k = area.systems[0]; k <= area.systems[1]; k++) {
          const y = this.systemTop(k);
          rectangle(area.left, y + extent[0], area.right, y + extent[1]);
        }
      }
    }
    if (this.ghost) {
      const [x, y] = world(this.ghost.x, this.ghost.y);
      this.overlay.push(x - 0.9, y - 0.75, x + 0.9, y + 0.75, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x - 0.9, y - 0.75, x + 0.9, y - 0.75, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x - 0.9, y + 0.75, x + 0.9, y + 0.75, edge, ROLE_CURSOR_EDGE);
    }
  }

  private drawCursor(): void {
    const cursor = this.cursor;
    if (!cursor || !this.system) return;
    const column = this.columns.get(cursor.column);
    if (!column) return;
    const model = this.system.modelStaves[cursor.staff];
    if (!model) return;
    let x: number;
    let half: number;
    const found = this.cursorBeat();
    if (found) {
      x = this.columnX(column.index) + found.beat.x;
      half = Math.max(0.9, (found.beat.x1 - found.beat.x0) / 2 + 0.2);
    } else {
      // The end slot: after the last beat of the voice, or at the start of an empty bar.
      x = this.columnX(column.index) + this.endSlotX(column, cursor);
      half = Math.max(0.9, this.drawGhostRest(x, model) / 2 + 0.2);
    }
    const top = this.columnY(column.index);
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
      const line = staff.lines - 1 - Math.min(cursor.string === 255 ? 0 : cursor.string, staff.lines - 1);
      const y = top + staff.top + line * staff.lineSpacing;
      box(y - 0.75, y + 0.75);
    } else if (model.standard >= 0) {
      const staff = this.system.staves[model.standard];
      box(top + staff.top - 1, top + staff.top + 5);
    }
  }

  /** The ghost rest at the end slot (issue #333): the beat Enter adds and a typed fret turns
   * into a note, faint, in the standard notation and the tab, placed as the layout places a
   * rest (crates/layout/src/column.rs). Answers its width (0: none drawn). */
  private drawGhostRest(x: number, model: ModelStaff): number {
    const glyphs = this.ghostGlyphs;
    const ghost = this.ghostRest;
    const cursor = this.cursor;
    if (!glyphs || !ghost || !cursor || this.selection || !this.system) return 0;
    const glyph = glyphs.rests[ghost.value];
    const em = glyphs.widths[ghost.value];
    if (glyph === undefined || em === undefined) return 0;
    const top = this.columnY(cursor.column);
    // Whole, double whole and longa (indices 0–2) hang from the second line.
    const long = ghost.value <= 2;
    let width = 0;
    if (model.standard >= 0) {
      const staff = this.system.staves[model.standard];
      const w = em * glyphs.music;
      const y = top + staff.top + (long ? 1 : 2);
      this.overlayGlyphs.push(x - w / 2, y, glyphs.music, glyph, ROLE_GHOST);
      for (let dot = 0; dot < ghost.dots; dot++) {
        this.overlayGlyphs.push(x + w / 2 + 0.3 + dot * 0.5, top + staff.top + 1.5, glyphs.music, glyphs.dot, ROLE_GHOST);
      }
      width = w + ghost.dots * 0.9;
    }
    if (model.tab >= 0) {
      const staff = this.system.staves[model.tab];
      const w = em * glyphs.tab;
      const middle = staff.top + ((staff.lines - 1) * staff.lineSpacing) / 2;
      const y = top + middle + (ghost.value === 2 ? -0.4 : ghost.value === 3 ? 0.2 : 0);
      this.overlayGlyphs.push(x - w / 2, y, glyphs.tab, glyph, ROLE_GHOST);
      width = Math.max(width, w);
    }
    return width;
  }

  /** The note value of the ghost rest at the cursor's end slot (null: none). */
  setGhostRest(ghost: GhostDuration | null): void {
    const same =
      ghost === this.ghostRest || (ghost !== null && this.ghostRest !== null && ghost.value === this.ghostRest.value && ghost.dots === this.ghostRest.dots);
    this.ghostRest = ghost;
    if (!same) this.requestDraw();
  }

  /** x (in the column) of the end slot of the cursor's voice: right of the last beat, or at
   * the left of an empty bar. */
  private endSlotX(column: ColumnData, cursor: Pick<Cursor, "staff" | "bar" | "voice">): number {
    let right = 0;
    for (const beat of this.beatsOf(column, cursor.staff, cursor.bar, cursor.voice)) right = Math.max(right, beat.x1);
    return right > 0 ? right + 1 : 1.5;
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
  private voiceBeats(column: ColumnData, staff: number, voice: number): { beat: Beat; bar: Id }[] {
    const out: { beat: Beat; bar: Id }[] = [];
    for (const bar of column.bars.filter((b) => b.staff === staff)) {
      for (const beat of this.beatsOf(column, staff, bar.id, voice)) out.push({ beat, bar: bar.id });
    }
    return out;
  }

  /** The x ranges of the selection: per system in view (the horizontal view has one), from
   * the first selected beat's left edge to the last one's right edge. */
  private selectionSegments(selection: SelectionState): { system: number; x0: number; x1: number }[] {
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
    const wanted = new Set(notes.map((n) => noteKey(n.id)));
    const role = this.looping ? ROLE_LOOP : ROLE_SELECTION;
    const [from, to] = this.visibleColumns();
    for (let c = from; c <= to; c++) {
      const column = this.columns.get(c);
      if (!column) continue;
      for (const beat of column.beats) {
        for (const note of column.notes.slice(beat.firstNote, beat.firstNote + beat.noteCount)) {
          if (!wanted.has(noteKey(note.id))) continue;
          for (const [x, y] of this.notePlaces(column, beat, note)) {
            const [x0, y0, x1, y1] = [x - 0.85, y - 0.8, x + 0.85, y + 0.8];
            this.overlay.push(x0, y0, x1, y1, 0, role, 2);
            this.overlay.push(x0, y0, x1, y0, 0.1, ROLE_CURSOR_EDGE);
            this.overlay.push(x0, y1, x1, y1, 0.1, ROLE_CURSOR_EDGE);
            this.overlay.push(x0, y0, x0, y1, 0.1, ROLE_CURSOR_EDGE);
            this.overlay.push(x1, y0, x1, y1, 0.1, ROLE_CURSOR_EDGE);
          }
        }
      }
    }
  }

  private drawSelection(): void {
    const system = this.system;
    const selection = this.selection;
    if (!selection || !system || system.staves.length === 0) return;
    if (selection.notes) {
      this.drawSelectedNotes(selection.notes);
      return;
    }
    if (this.offsets[Math.min(selection.anchor.column, selection.focus.column)] === undefined) return;
    // The drawn staves of the selected model staves, from the first to the last.
    let first = Infinity;
    let last = -1;
    for (const [index, staff] of system.staves.entries()) {
      if (staff.model >= selection.staves[0] && staff.model <= selection.staves[1]) {
        first = Math.min(first, index);
        last = Math.max(last, index);
      }
    }
    if (last < 0) return;
    const topStaff = system.staves[first];
    const bottomStaff = system.staves[last];
    const top = topStaff.top - 2;
    const bottom = bottomStaff.top + (bottomStaff.lines - 1) * bottomStaff.lineSpacing + 2;
    const role = this.looping ? ROLE_LOOP : ROLE_SELECTION;
    for (const segment of this.selectionSegments(selection)) {
      const y = this.isPage ? this.systemTop(segment.system) : 0;
      this.overlay.push(segment.x0, y + top, segment.x1, y + bottom, 0, role, 2);
    }
  }

  /** The anchor and the focus, the earlier one first. */
  private selectionOrder(selection: SelectionState): [Pos, Pos] {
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
    };
    this.notifyTarget();
    this.requestDraw();
    return true;
  }

  /** What the selection covers as bars and tracks (all 0-based, inclusive), or null. */
  selectedTrackBars(): { bars: [number, number]; tracks: [number, number] } | null {
    const s = this.selection;
    const bars = this.selectedBars();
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
      const last = Math.max(0, this.systems.length - 1);
      const at = (y: number) => Math.max(0, Math.min(last, Math.floor((y - PAGE_MARGIN) / this.pitch)));
      systems = [at(top), at(bottom)];
    }
    const from = top - this.systemTop(systems[0]);
    const to = bottom - this.systemTop(systems[1]);
    const oneSystem = systems[0] === systems[1];
    let first = Infinity;
    let last = -1;
    for (const staff of system.staves) {
      const staffTop = staff.top - 1;
      const staffBottom = staff.top + (staff.lines - 1) * staff.lineSpacing + 1;
      const touched = oneSystem ? staffBottom >= from && staffTop <= to : staffBottom >= from || staffTop <= to;
      if (!touched) continue;
      first = Math.min(first, staff.model);
      last = Math.max(last, staff.model);
    }
    const [topX, bottomX] = (band.y0 <= band.y1 ? [band.x0, band.x1] : [band.x1, band.x0]).map((x) => this.x + x / scale);
    return { systems, left, right, top, bottom, topX, bottomX, staves: last < 0 ? null : [first, last] };
  }

  /** The vertical extent (in the system) of the drawn staves of the model staves `range`. */
  private stavesExtent(range: [number, number]): [number, number] | null {
    const system = this.system;
    if (!system) return null;
    let first = Infinity;
    let last = -1;
    for (const [index, staff] of system.staves.entries()) {
      if (staff.model >= range[0] && staff.model <= range[1]) {
        first = Math.min(first, index);
        last = Math.max(last, index);
      }
    }
    if (last < 0) return null;
    const bottomStaff = system.staves[last];
    return [system.staves[first].top - 2, bottomStaff.top + (bottomStaff.lines - 1) * bottomStaff.lineSpacing + 2];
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


  /** The selection in the binary form commands use, or null. */
  selectionRef(): SelectionRef | null {
    const s = this.selection;
    const system = this.system;
    if (!s || !system) return null;
    const [a, b] = this.selectionOrder(s);
    const staves: Id[] = [];
    for (let k = s.staves[0]; k <= s.staves[1]; k++) {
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
    };
  }

  private drawPlayhead(): void {
    const staves = this.system?.staves;
    if (this.playhead === null || !staves || staves.length === 0) return;
    const first = staves[0];
    const last = staves[staves.length - 1];
    const top = first.top - 2;
    const bottom = last.top + (last.lines - 1) * last.lineSpacing + 2;
    if (!this.isPage) {
      this.overlay.push(this.playhead, top, this.playhead, bottom, 0.22, ROLE_PLAYHEAD);
      return;
    }
    const y = this.systemTop(this.systemOf(this.playheadBar));
    const x = PAGE_MARGIN + this.playhead;
    this.overlay.push(x, y + top, x, y + bottom, 0.22, ROLE_PLAYHEAD);
  }

  /** Playback is at `x` staff spaces from the start of the system of master bar `bar`. */
  setPlayhead(x: number, bar: number): void {
    // Playback (re)started: the view follows it again.
    if (this.playhead === null) {
      this.following = true;
      this.followedSystem = null;
    }
    this.playhead = x;
    this.playheadBar = bar;
  }

  /** The user scrolled (issue #331): during playback the view stops following the playhead
   * only when the scroll took it away from the playhead, so that following would pull the
   * camera back: in the horizontal view a sideways scroll past it (a scroll up or down to
   * another instrument never does), in the page view a scroll that leaves the playing system
   * out of view. */
  userScrolled(): void {
    if (this.playhead === null || !this.following || !this.playheadAway()) return;
    this.following = false;
    this.requestDraw();
  }

  /** Follows the playhead again and scrolls to it at once (the "Follow playback" button). */
  followAgain(): void {
    this.following = true;
    if (this.playhead === null) return;
    if (this.isPage) {
      this.followedSystem = this.systemOf(this.playheadBar);
      this.y = Math.max(0, this.systemTop(this.followedSystem) - 3);
      this.clampScroll();
    } else {
      this.x = this.playhead - this.widthInStaffSpaces * 0.2;
    }
    this.requestDraw();
  }

  /** Whether the playhead is on screen (false when stopped). */
  playheadInView(): boolean {
    if (this.playhead === null) return false;
    const visible = this.canvas.clientHeight / this.scale;
    if (this.isPage) {
      const top = this.systemTop(this.systemOf(this.playheadBar));
      return top + (this.system?.height ?? 0) > this.y && top < this.y + visible;
    }
    return this.playhead >= this.x && this.playhead <= this.x + this.widthInStaffSpaces;
  }

  /** Whether following would move the camera to the playhead now: in the horizontal view
   * when it is left of the view or past 85 % of its width, in the page view when the
   * playing system is out of view. */
  private playheadAway(): boolean {
    if (this.playhead === null) return false;
    if (this.isPage) return !this.playheadInView();
    const width = this.widthInStaffSpaces;
    return this.playhead > this.x + width * 0.85 || this.playhead < this.x;
  }

  /** Scrolls so the playhead stays in view: when it nears the right edge (or is out of
   * view), it moves to a fifth of the width from the left. Not while the user has scrolled
   * away (`following` is off). */
  followPlayhead(): void {
    if (this.playhead === null || !this.following) return;
    if (this.isPage) {
      // When the music reaches another system and it isn't wholly in view, the camera moves
      // on to it, as far into it as the user had scrolled into the last one (the same
      // instruments stay in view in a system taller than the screen); a system that fits
      // starts near the top. Inside a system the user's scrolling is left alone.
      const system = this.systemOf(this.playheadBar);
      const top = this.systemTop(system);
      const height = this.system?.height ?? 0;
      const visible = this.canvas.clientHeight / this.scale;
      const previous = this.followedSystem;
      const outside = top + height <= this.y || top >= this.y + visible;
      if (system === previous && !outside) return;
      this.followedSystem = system;
      if (!outside && top >= this.y && top + height <= this.y + visible) return;
      const into = previous === null || previous === system ? -3 : this.y - this.systemTop(previous);
      this.y = Math.max(0, top + Math.min(Math.max(into, -3), Math.max(-3, height - visible + 3)));
      this.clampScroll();
      this.fetchMissing();
      return;
    }
    const width = this.widthInStaffSpaces;
    if (this.playhead > this.x + width * 0.85 || this.playhead < this.x) {
      this.x = this.playhead - width * 0.2;
    }
  }

  // ---- Cursor ----------------------------------------------------------------------------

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
  private refind(cursor: Cursor): Cursor | null {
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

  /** The cursor in the form commands carry. */
  cursorRef(): CursorRef | null {
    const c = this.cursor;
    const staff = c && this.system?.modelStaves[c.staff];
    if (!c || !staff) return null;
    return { staff: staff.id, bar: c.bar, voice: c.voice, beat: c.beat, string: c.string };
  }

  /** The x (in the column) the cursor is at. */
  private cursorX(column: ColumnData, cursor: Cursor): number {
    const found = this.cursorBeat();
    return found ? found.beat.x : this.endSlotX(column, cursor);
  }

  /** What is under a point of the canvas (CSS pixels), or null. */
  hit(cssX: number, cssY: number): Hit | null {
    const system = this.system;
    if (!system) return null;
    let x = this.x + cssX / this.scale;
    let y = this.y + cssY / this.scale;
    let columnIndex: number;
    if (this.isPage) {
      const k = Math.floor((y - PAGE_MARGIN) / this.pitch);
      if (k < 0 || k >= this.systems.length) return null;
      y -= this.systemTop(k);
      x -= PAGE_MARGIN;
      // The column whose left edge is the last one before x (the first column takes the start).
      const info = this.systems[k];
      columnIndex = info.first;
      while (columnIndex + 1 < info.end && this.offsets[columnIndex + 1] <= x) columnIndex++;
    } else {
      columnIndex = this.columnAt(x);
    }
    const drawn = system.staves.findIndex((s) => y >= s.top - 3 && y <= s.top + (s.lines - 1) * s.lineSpacing + 3);
    if (drawn < 0) return null;
    const staff = system.staves[drawn];
    const column = this.columns.get(columnIndex);
    if (!column) return null;
    const local = x - this.offsets[columnIndex];
    if (!this.barOf(column, staff.model)) return null;
    const halfSpace = Math.round((y - staff.top) / (staff.lineSpacing / 2));
    const preferred = this.cursor?.voice ?? 0;
    const model = system.modelStaves[staff.model];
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

  setCursor(cursor: Cursor): void {
    this.cursor = cursor;
    this.lastDigit = null;
    this.notifyTarget();
  }

  /** Moves the cursor like the arrow keys do; `bar`: by bars. Beyond the last beat of a bar
   * that isn't full comes the end slot, where typing adds a beat. */
  move(dx: number, dy: number, bar: boolean): void {
    const system = this.system;
    const cursor = this.cursor;
    if (!system || !cursor) return;
    const column = this.columns.get(cursor.column);
    if (!column) return;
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
      this.moveByBar(dx);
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
        this.moveToColumn(cursor.column + 1, "first");
      } else {
        this.moveToColumn(cursor.column + dx, dx > 0 ? "first" : "last");
      }
    }
    this.lastDigit = null;
    this.scrollToCursor();
    this.notifyTarget();
    this.requestDraw();
  }

  /** The cursor to the first or last beat of its voice in another bar, or its end slot if
   * the bar has none (or the first beat of the next bar from a full one). */
  private moveToColumn(index: number, which: "first" | "last"): void {
    const cursor = this.cursor;
    const column = this.columns.get(index);
    if (!cursor || !column) return;
    const beats = this.voiceBeats(column, cursor.staff, cursor.voice);
    const found = which === "first" ? beats[0] : beats[beats.length - 1];
    if (found) this.cursor = this.cursorOn(column, found.beat, cursor.string);
    else {
      const slot = this.endSlot(column, cursor.staff, cursor.voice, cursor.string, which === "last");
      if (slot) this.cursor = slot;
    }
  }

  /** Ctrl+Left and Ctrl+Right: to the first beat (or the end slot) of the next or previous
   * bar of the cursor's staff. With meter regions a column can hold several bars, and a bar
   * can run through several columns. */
  private moveByBar(dx: number): void {
    const cursor = this.cursor;
    if (!cursor) return;
    const bars = (i: number): Bar[] => this.columns.get(i)?.bars.filter((b) => b.staff === cursor.staff) ?? [];
    let found: { column: number; bar: Bar } | null = null;
    let i = cursor.column;
    // Where the cursor's bar is among the bars of its column; the search starts beside it.
    let k = cursor.bar ? bars(i).findIndex((b) => sameId(b.id, cursor.bar)) : -1;
    // A cursor that names no bar of its column: go by columns.
    if (k < 0) return this.moveToColumn(cursor.column + dx, "first");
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
      if (!this.columns.has(i)) return;
      k = dx > 0 ? -1 : bars(i).length;
    }
    if (!found) return;
    // The bar's first column: it may have started before.
    let column = found.column;
    while (dx < 0 && bars(column - 1).some((b) => sameId(b.id, found!.bar.id))) column--;
    const data = this.columns.get(column);
    if (!data) return;
    const first = this.beatsOf(data, cursor.staff, found.bar.id, cursor.voice)[0];
    this.cursor = first
      ? this.cursorOn(data, first, cursor.string)
      : { staff: cursor.staff, column, bar: found.bar.id, voice: cursor.voice, beat: null, string: cursor.string };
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

  /** The earlier end of the selection, or null (where a play starts). */
  selectionStart(): Pos | null {
    return this.selection ? this.selectionOrder(this.selection)[0] : null;
  }

  /** Loads column `index` if it isn't here yet (to put the cursor there). */
  async ensureColumn(index: number): Promise<void> {
    if (index < 0 || index >= this.offsets.length - 1 || this.columns.has(index)) return;
    await this.fetch(index, index + 1, true);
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

  private scrollCursorIntoView(): void {
    const cursor = this.cursor;
    const column = cursor && this.columns.get(cursor.column);
    if (!cursor || !column) return;
    const found = { column, beat: { x: this.cursorX(column, cursor) } };
    if (this.isPage) {
      const top = this.columnY(found.column.index);
      const height = this.system?.height ?? 0;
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
  }

  /**
   * Scrolls up or down until model staff `staff` is in view, in the system of the cursor's
   * bar (page view). Leaves the scroll alone if it is.
   */
  scrollToStaff(staff: number): void {
    const system = this.system;
    const model = system?.modelStaves[staff];
    if (!system || !model) return;
    let top = Infinity;
    let bottom = -Infinity;
    for (const index of [model.standard, model.tab]) {
      const drawn = index >= 0 ? system.staves[index] : undefined;
      if (!drawn) continue;
      top = Math.min(top, drawn.top);
      bottom = Math.max(bottom, drawn.top + (drawn.lines - 1) * drawn.lineSpacing);
    }
    if (!Number.isFinite(top)) return;
    const base = this.columnY(this.cursor?.column ?? 0);
    top += base - 2;
    bottom += base + 2;
    const visible = this.canvas.clientHeight / this.scale;
    if (top >= this.y && bottom <= this.y + visible) return;
    // In the middle of the view, or at its top if the staff is taller than the view.
    this.y = top - Math.max(0, (visible - (bottom - top)) / 2);
    this.clampScroll();
    this.requestDraw();
  }

  scrollBy(dx: number, dy: number): void {
    this.y += dy;
    if (this.isPage) {
      this.x = 0;
    } else {
      const end = this.offsets[this.offsets.length - 1] ?? 0;
      this.x = Math.max(-4, Math.min(end - this.widthInStaffSpaces / 2, this.x + dx));
    }
    this.clampScroll();
    this.requestDraw();
  }

  /** Scrolls to world position (x, y), within the same limits as `scrollBy`. */
  scrollTo(x: number, y: number): void {
    this.scrollBy(x - this.x, y - this.y);
  }

  /**
   * What a scrollbar shows on one axis, in staff spaces: the extent scrolled through (the
   * content, widened to include the view where it is beyond it), the visible size and where the
   * view starts. Null when everything fits (no scrollbar), and always for the page view's
   * horizontal axis (its systems fill the width).
   */
  scrollExtent(axis: "x" | "y"): { start: number; end: number; size: number; position: number } | null {
    if (!this.system) return null;
    let start: number;
    let end: number;
    let size: number;
    let position: number;
    if (axis === "x") {
      if (this.isPage) return null;
      size = this.widthInStaffSpaces;
      position = this.x;
      start = Math.min(-2, position);
      end = Math.max((this.offsets[this.offsets.length - 1] ?? 0) + 2, position + size);
    } else {
      size = this.canvas.clientHeight / this.scale;
      position = this.y;
      start = Math.min(0, position);
      end = Math.max(this.contentHeight(), position + size);
    }
    if (end - start <= size + 0.01 || size <= 0) return null;
    return { start, end, size, position };
  }

  /** Keeps the vertical scroll inside the content. */
  private clampScroll(): void {
    const visible = this.canvas.clientHeight / this.scale;
    // The page view scrolls until the last system is at the top; the horizontal view has
    // one system, which shows entirely.
    const limit = this.isPage ? this.contentHeight() - Math.min(visible, this.pitch) : this.contentHeight() - visible;
    this.y = Math.max(0, Math.min(Math.max(0, limit), this.y));
  }

  /** Called after every zoom change (the toolbar shows the zoom). */
  onZoom: () => void = () => undefined;

  setZoom(zoom: number, anchorCssX = this.canvas.clientWidth / 2): void {
    const worldX = this.x + anchorCssX / this.scale;
    this.zoom = Math.max(ZOOM_MIN, Math.min(ZOOM_MAX, zoom));
    this.onZoom();
    if (this.isPage) {
      // The systems fill the width: a new zoom cuts them again, once it has settled.
      this.x = 0;
      this.scheduleRelayout();
    } else {
      this.x = worldX - anchorCssX / this.scale;
    }
    this.requestDraw();
  }

  // ---- Views -------------------------------------------------------------------------------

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

  /** Starts a new view of the current mode and width, scrolled to `bar`. */
  private restart(bar: number): Promise<void> {
    clearTimeout(this.relayoutTimer);
    this.edits = this.edits.then(async () => {
      const width = this.requestWidth();
      const update = decodeUpdate(await this.transport.view(width, this.isPage));
      this.pageWidth = width;
      this.apply(update);
      this.x = this.isPage ? 0 : -2;
      this.y = this.isPage ? this.systemTop(this.systemOf(bar)) - 1 : 0;
      if (!this.isPage) this.x = Math.max(-2, this.offsets[bar] - 2);
      this.clampScroll();
      this.drawNow();
      this.fetchMissing();
    });
    return this.edits;
  }

  /** The page view cuts its systems again when the view or the zoom changed the width. */
  private scheduleRelayout(): void {
    if (!this.isPage || !this.system) return;
    clearTimeout(this.relayoutTimer);
    this.relayoutTimer = setTimeout(() => {
      if (Math.abs(this.systemWidth() - this.pageWidth) < 0.5) return;
      void this.restart(this.anchorBar());
    }, RELAYOUT_DELAY_MS);
  }

  // ---- Edits -----------------------------------------------------------------------------

  /** Resolves when the edits queued so far are applied. */
  settled(): Promise<void> {
    return this.edits;
  }

  /**
   * Queues an edit. Edits run one after another, each on the state the previous one left,
   * so fast typing never drops or reorders keys (plan §5.1). `eventTime` is the key event's
   * timestamp, for the latency log. `after` runs once the engine's answer is applied.
   */
  enqueue(
    make: () => EditCommand | Uint8Array | null,
    eventTime: number,
    after?: () => void,
  ): Promise<void> {
    this.edits = this.edits.then(async () => {
      const command = make();
      if (!command) return;
      const buffer = await this.transport.edit(command instanceof Uint8Array ? command : encodeEdit(command));
      const response = performance.now();
      const update = decodeUpdate(buffer);
      this.apply(update);
      after?.();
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

  /**
   * Queues an editor command at the cursor as it is when the command runs. `selection`: the
   * command works on the selected beats if there are any.
   */
  edit(
    code: EditCode,
    eventTime: number,
    options: {
      a?: number;
      b?: number;
      c?: number;
      flags?: number;
      selection?: boolean;
      text?: string;
      paste?: PasteOptions;
    } = {},
  ): Promise<void> {
    // The selection is the one at the time of the call: the caller may clear it at once.
    const selection = options.selection ? this.selectionRef() : null;
    return this.enqueue(() => {
      const cursor = this.cursorRef();
      if (!cursor) return null;
      const command: EditCommand = { code, cursor, a: options.a, b: options.b, c: options.c, flags: options.flags };
      if (selection) command.selection = selection;
      if (options.text !== undefined) command.text = options.text;
      if (options.paste) command.paste = options.paste;
      return command;
    }, eventTime);
  }

  /** A digit key: a fret on a fretted staff, a General MIDI drum number on a drum staff. Two
   * digits typed within `DIGIT_WINDOW_MS` on the same beat and string make one number. */
  type(digit: number, eventTime: number): Promise<void> {
    return this.enqueue(
      () => {
        const cursor = this.cursorRef();
        const c = this.cursor;
        const model = c && this.system?.modelStaves[c.staff];
        if (!cursor || !c || !model || model.instrument === 2) return null;
        const max = model.instrument === 1 ? 127 : this.maxFret;
        const last = this.lastDigit;
        let value = digit;
        if (
          last?.beat &&
          eventTime - last.time < DIGIT_WINDOW_MS &&
          c.beat &&
          sameId(last.beat, c.beat) &&
          last.string === c.string &&
          last.value * 10 + digit <= max
        ) {
          value = last.value * 10 + digit;
        }
        this.lastDigit = { time: eventTime, value, beat: c.beat, string: c.string };
        if (model.instrument === 0) this.lastFret = value;
        return { code: EditCode.SetFret, cursor, a: value };
      },
      eventTime,
      // The beat to combine with is the one after the update: at an end slot the first digit
      // makes it.
      () => {
        if (this.lastDigit && this.cursor) this.lastDigit.beat = this.cursor.beat;
      },
    );
  }

  /** Undo or redo (the toolbar buttons and keys). The cursor stays where it is. */
  history(code: EditCode.Undo | EditCode.Redo, eventTime: number): Promise<void> {
    return this.enqueue(() => {
      const none: Id = [0, 0, 0];
      const cursor = this.cursorRef() ?? { staff: none, bar: none, voice: 0, beat: null, string: 255 };
      return { code, cursor };
    }, eventTime);
  }
}
