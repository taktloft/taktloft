// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Decoding the engine's binary messages (format: crates/engine/src/protocol.rs). Item arrays
// are views into the received buffer, not copies: they go to the GPU as they are.

// The format's version, flags and item sizes come from the engine's own constants (#376).
import type { ReplayInfo } from "./replay.gen";
import {
  EDIT_MARKER,
  FLAG_CURSOR,
  FLAG_OFFSETS,
  FLAG_PROBLEM,
  FLAG_REPLAY,
  FLAG_RESET,
  FLAG_SELECTION,
  FLAG_TITLE,
  GLYPH_BYTES,
  QUAD_BYTES,
  UPDATE_VERSION,
} from "./protocol.gen";

export {
  BAR_BYTES,
  BEAT_BYTES,
  EDIT_MARKER,
  FLAG_CAN_REDO,
  FLAG_CAN_UNDO,
  FLAG_CURSOR,
  FLAG_DIRTY,
  FLAG_PICKUP,
  FLAG_OFFSETS,
  FLAG_PROBLEM,
  FLAG_REPLAY,
  FLAG_RESET,
  FLAG_SELECTION,
  FLAG_TITLE,
  GLYPH_BYTES,
  NOTE_BYTES,
  PAGE,
  QUAD_BYTES,
  START,
  UPDATE_VERSION,
} from "./protocol.gen";

/** An element ID as the engine sends it: origin low, origin high, counter. */
export type Id = [number, number, number];

export function sameId(a: Id, b: Id): boolean {
  return a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
}

/** The text form of an ID, as the engine's JSON uses it: origin and counter in hexadecimal,
 * joined by a dot ("1f3a.2c"). The origin is 64 bits, hence BigInt. */
export function idText(id: Id): string {
  const origin = (BigInt(id[1]) << BigInt(32)) | BigInt(id[0]);
  return `${origin.toString(16)}.${id[2].toString(16)}`;
}

export function parseIdText(text: string): Id | null {
  const match = /^([0-9a-f]{1,16})\.([0-9a-f]{1,8})$/.exec(text);
  if (!match) return null;
  const origin = BigInt("0x" + match[1]);
  const mask = BigInt(0xffffffff);
  return [Number(origin & mask), Number((origin >> BigInt(32)) & mask), parseInt(match[2], 16)];
}

export enum StaffKind {
  Standard = 0,
  Tab = 1,
  Percussion = 2,
  /** One line with slashes for the rhythm (#176). */
  Slash = 3,
}

/** The lines of a staff that are drawn, from the top: a slash staff has the middle one of its
 *  five. */
export function drawnLines(staff: Staff): number[] {
  if (staff.kind === StaffKind.Slash) return [Math.floor(staff.lines / 2)];
  return Array.from({ length: staff.lines }, (_, line) => line);
}

export interface Staff {
  top: number;
  lineSpacing: number;
  lines: number;
  kind: StaffKind;
  model: number;
}

export interface ModelStaff {
  id: Id;
  track: number;
  instrument: number; // 0 fretted, 1 drums, 2 pitched
  strings: number;
  standard: number; // index into staves, -1 if none
  tab: number;
}

/** A track of the song, shown or not. */
export interface TrackInfo {
  name: string;
  instrument: number; // 0 fretted, 1 drums, 2 pitched
  /** Strings of its first staff (0 unless fretted). */
  strings: number;
  /** General MIDI program (0–127). */
  program: number;
  /** The SoundFont bank of `program`, or on a drum track its kit (the program in bank 128). */
  bank: number;
  /** Whether its staves are in the layout. */
  shown: boolean;
  /** Its staves, shown or not: copying and pasting whole tracks takes them all (#471). */
  staves: Id[];
}

/** A section of the song: it starts at master bar `firstBar`. */
export interface SectionInfo {
  firstBar: number;
  id: Id;
  letter: string;
  name: string;
}

export interface System {
  /** The master bars' IDs, in order. */
  masterBars: Id[];
  sections: SectionInfo[];
  height: number;
  staves: Staff[];
  modelStaves: ModelStaff[];
  tracks: TrackInfo[];
  title: string;
}

/** A system of the page view: master bars `first` to `end` (exclusive). */
export interface SystemInfo {
  first: number;
  end: number;
  /** Width of the clefs and key before the first column; the first system has none. */
  startWidth: number;
  /** How far the staves are moved in for the names of the tracks (part of `startWidth`; on paper). */
  indent: number;
  /** Width of the whole system. */
  width: number;
  height: number;
  /** The top line of each drawn staff, from the system's top. */
  staffTops: number[];
  /** World position of its top left corner (`stackSystems`, `arrangePages`), and its staves there
   * (`stavesIn`). */
  top: number;
  left: number;
  /** On paper: its top from the top of its page. */
  topOnPage: number;
  staves?: Staff[];
}

/** The pages of the view on paper; lengths in staff spaces. */
export interface Paper {
  width: number;
  height: number;
  /** How many millimetres a staff space is. */
  spaceMm: number;
  /** Left edge of the systems on a page. */
  left: number;
  /** Each page: the system after its last one, and its place in the world (`arrangePages`). */
  pages: { end: number; x: number; y: number }[];
}

export interface Beat {
  id: Id;
  staff: number;
  voice: number;
  rest: boolean;
  bar: number;
  x: number;
  x0: number;
  x1: number;
  firstNote: number;
  noteCount: number;
}

export interface Note {
  id: Id;
  string: number; // 255: not fretted
  fret: number;
  yStandard: number;
  yTab: number;
}

/** A free text above a staff: its beat, its edges and its baseline. */
export interface TextTarget {
  beat: Id;
  staff: number;
  x0: number;
  x1: number;
  y: number;
}

export interface Bar {
  staff: number;
  id: Id;
  local: boolean;
  /** Bit k set: voice k fills the bar, so moving on from its last beat leaves the bar. */
  full: number;
  /** x in the column where the bar's content starts (after clef, key and time signature). */
  start: number;
}

export interface ColumnData {
  index: number;
  width: number;
  glyphs: Uint8Array; // GLYPH_BYTES per item
  glyphCount: number;
  quads: Uint8Array; // QUAD_BYTES per item
  quadCount: number;
  /** Per drawn staff (+ 1): index of its first glyph / quad. */
  glyphBands: Uint32Array;
  quadBands: Uint32Array;
  bars: Bar[];
  beats: Beat[];
  notes: Note[];
  texts: TextTarget[];
}

export interface Timings {
  operation: number;
  layout: number;
  encoding: number;
  total: number;
}

/** Where the engine put the cursor after an editing command. */
export interface CursorUpdate {
  staff: Id;
  bar: Id;
  /** null: the end slot of the voice. */
  beat: Id | null;
  voice: number;
  /** 255: none. */
  string: number;
  /** The layout column of the bar. */
  column: number;
}

export interface Update {
  flags: number;
  generation: number;
  /** The number of the latest undo step: higher than any before after an edit that made one. */
  step: number;
  /** What an undo or redo did, and where (#863). */
  replay: ReplayInfo | null;
  timings: Timings;
  system: System | null;
  offsets: Float32Array | null;
  /** With the offsets: the systems of the page view, none in the horizontal view. */
  systems: SystemInfo[] | null;
  /** With the offsets: the space between two systems of the page view, and the pages on paper
   * (null in the other views). */
  systemGap: number;
  paper: Paper | null;
  /** With the offsets, in the horizontal view: its height and each drawn staff's top line. */
  line: { height: number; staffTops: number[] } | null;
  /** Columns that look different now and aren't in `columns`: to be fetched again when needed. */
  dropped: number[];
  columns: ColumnData[];
  /** Version 4: after an editing command. */
  cursor: CursorUpdate | null;
  selection: SelectionRef | null;
  /** Why a command did nothing (code of `Problem` in crates/engine/src/edit/mod.rs). */
  problem: { code: number; detail: string } | null;
  /** The song information changed: the new title. */
  title: string | null;
}

class Reader {
  offset = 0;
  private readonly view: DataView;
  constructor(readonly buffer: ArrayBuffer) {
    this.view = new DataView(buffer);
  }
  u8(): number {
    return this.view.getUint8(this.offset++);
  }
  u16(): number {
    const v = this.view.getUint16(this.offset, true);
    this.offset += 2;
    return v;
  }
  i16(): number {
    const v = this.view.getInt16(this.offset, true);
    this.offset += 2;
    return v;
  }
  u32(): number {
    const v = this.view.getUint32(this.offset, true);
    this.offset += 4;
    return v;
  }
  f32(): number {
    const v = this.view.getFloat32(this.offset, true);
    this.offset += 4;
    return v;
  }
  id(): Id {
    return [this.u32(), this.u32(), this.u32()];
  }
  /** An ID, or null if all its bytes are 0xFF. */
  optionalId(): Id | null {
    const id = this.id();
    return id[0] === 0xffffffff && id[1] === 0xffffffff && id[2] === 0xffffffff ? null : id;
  }
  string(): string {
    const length = this.u32();
    const text = new TextDecoder().decode(new Uint8Array(this.buffer, this.offset, length));
    this.offset += (length + 3) & ~3;
    return text;
  }
  bytes(length: number): Uint8Array {
    const bytes = new Uint8Array(this.buffer, this.offset, length);
    this.offset += length;
    return bytes;
  }
}

export function decodeUpdate(buffer: ArrayBuffer): Update {
  const r = new Reader(buffer);
  const magic = String.fromCharCode(r.u8(), r.u8(), r.u8(), r.u8());
  if (magic !== "TKLU") throw new Error(`not an update message: ${magic}`);
  const version = r.u32();
  if (version !== UPDATE_VERSION) throw new Error(`update version ${version} is not supported`);
  const flags = r.u32();
  const generation = r.u32();
  const timings = { operation: r.f32(), layout: r.f32(), encoding: r.f32(), total: r.f32() };
  const step = r.u32();

  let system: System | null = null;
  if (flags & FLAG_RESET) {
    const height = r.f32();
    const staves: Staff[] = [];
    for (let n = r.u32(); n > 0; n--) {
      const top = r.f32();
      const lineSpacing = r.f32();
      const lines = r.u8();
      const kind = r.u8() as StaffKind;
      const model = r.u16();
      staves.push({ top, lineSpacing, lines, kind, model });
    }
    const modelStaves: ModelStaff[] = [];
    for (let n = r.u32(); n > 0; n--) {
      const id = r.id();
      const track = r.u16();
      const instrument = r.u8();
      const strings = r.u8();
      const standard = r.i16();
      const tab = r.i16();
      modelStaves.push({ id, track, instrument, strings, standard, tab });
    }
    const tracks: TrackInfo[] = [];
    for (let n = r.u32(); n > 0; n--) {
      const instrument = r.u8();
      const strings = r.u8();
      const program = r.u8();
      const shown = r.u8() === 1;
      const bank = r.u8();
      // Padding: the strings that follow are aligned.
      r.u8();
      r.u8();
      r.u8();
      const staves: Id[] = [];
      for (let k = r.u32(); k > 0; k--) staves.push(r.id());
      tracks.push({ name: r.string(), instrument, strings, program, bank, shown, staves });
    }
    const title = r.string();
    const masterBars: Id[] = [];
    for (let n = r.u32(); n > 0; n--) masterBars.push(r.id());
    const sections: SectionInfo[] = [];
    for (let n = r.u32(); n > 0; n--) {
      const firstBar = r.u32();
      const id = r.id();
      const letter = r.string();
      sections.push({ firstBar, id, letter, name: r.string() });
    }
    system = { masterBars, sections, height, staves, modelStaves, tracks, title };
  }

  let offsets: Float32Array | null = null;
  let systems: SystemInfo[] | null = null;
  let line: Update["line"] = null;
  let systemGap = 0;
  let paper: Paper | null = null;
  const dropped: number[] = [];
  if (flags & FLAG_OFFSETS) {
    const count = r.u32();
    offsets = new Float32Array(buffer, r.offset, count + 1);
    r.offset += (count + 1) * 4;
    systems = [];
    const systemCount = r.u32();
    const staffCount = r.u32();
    const placement = () => {
      const height = r.f32();
      const staffTops: number[] = [];
      for (let k = 0; k < staffCount; k++) staffTops.push(r.f32());
      return { height, staffTops };
    };
    for (let k = 0; k < systemCount; k++) {
      const first = r.u32();
      const end = r.u32();
      const startWidth = r.f32();
      const indent = r.f32();
      const width = r.f32();
      systems.push({ first, end, startWidth, indent, width, top: 0, left: 0, topOnPage: 0, ...placement() });
    }
    if (systemCount === 0) line = placement();
    systemGap = r.f32();
    const pageCount = r.u32();
    if (pageCount > 0) {
      paper = { width: r.f32(), height: r.f32(), spaceMm: r.f32(), left: r.f32(), pages: [] };
      for (let k = 0; k < pageCount; k++) paper.pages.push({ end: r.u32(), x: 0, y: 0 });
      for (const info of systems) info.topOnPage = r.f32();
    }
    for (let n = r.u32(); n > 0; n--) dropped.push(r.u32());
  }

  const columns: ColumnData[] = [];
  for (let n = r.u32(); n > 0; n--) {
    const index = r.u32();
    const width = r.f32();
    const glyphCount = r.u32();
    const quadCount = r.u32();
    const barCount = r.u32();
    const beatCount = r.u32();
    const noteCount = r.u32();
    const textCount = r.u32();
    const bandCount = r.u32();
    const glyphBands = new Uint32Array(buffer, r.offset, bandCount);
    r.offset += bandCount * 4;
    const quadBands = new Uint32Array(buffer, r.offset, bandCount);
    r.offset += bandCount * 4;
    const glyphs = r.bytes(glyphCount * GLYPH_BYTES);
    const quads = r.bytes(quadCount * QUAD_BYTES);
    const bars: Bar[] = [];
    for (let k = 0; k < barCount; k++) {
      const staff = r.u16();
      const bits = r.u16();
      const id = r.id();
      bars.push({ staff, local: (bits & 1) !== 0, full: (bits >> 1) & 15, id, start: r.f32() });
    }
    const beats: Beat[] = [];
    for (let k = 0; k < beatCount; k++) {
      const id = r.id();
      const staff = r.u16();
      const voice = r.u8();
      const rest = r.u8() === 1;
      const bar = r.u16();
      const count = r.u16();
      const firstNote = r.u32();
      const x = r.f32();
      const x0 = r.f32();
      const x1 = r.f32();
      beats.push({ id, staff, voice, rest, bar, x, x0, x1, firstNote, noteCount: count });
    }
    const notes: Note[] = [];
    for (let k = 0; k < noteCount; k++) {
      const id = r.id();
      const string = r.u8();
      const fret = r.u8();
      r.u16();
      notes.push({ id, string, fret, yStandard: r.f32(), yTab: r.f32() });
    }
    const texts: TextTarget[] = [];
    for (let k = 0; k < textCount; k++) {
      const beat = r.id();
      const staff = r.u16();
      r.u16();
      texts.push({ beat, staff, x0: r.f32(), x1: r.f32(), y: r.f32() });
    }
    columns.push({ index, width, glyphs, glyphCount, quads, quadCount, glyphBands, quadBands, bars, beats, notes, texts });
  }
  let cursor: CursorUpdate | null = null;
  if (flags & FLAG_CURSOR) {
    const staff = r.id();
    const bar = r.id();
    const beat = r.optionalId();
    const voice = r.u8();
    const string = r.u8();
    r.u16();
    cursor = { staff, bar, beat, voice, string, column: r.u32() };
  }
  const selection = flags & FLAG_SELECTION ? decodeSelection(r) : null;
  let problem: { code: number; detail: string } | null = null;
  if (flags & FLAG_PROBLEM) {
    const code = r.u32();
    problem = { code, detail: r.string() };
  }
  const title = flags & FLAG_TITLE ? r.string() : null;
  const replay = flags & FLAG_REPLAY ? (JSON.parse(r.string()) as ReplayInfo) : null;
  return { flags, generation, step, replay, timings, system, offsets, systems, systemGap, paper, line, dropped, columns, cursor, selection, problem, title };
}

function decodeSelection(r: Reader): SelectionRef {
  const start = r.offset;
  const startBar = r.id();
  const startBeat = r.optionalId();
  const endBar = r.id();
  const endBeat = r.optionalId();
  const voices = r.u8();
  const bits = r.u8();
  const staffCount = r.u16();
  const pieceCount = r.u16();
  const noteCount = r.u16();
  const staves: Id[] = [];
  for (let n = 0; n < staffCount; n++) staves.push(r.id());
  const pieces: number[] = [];
  for (let n = 0; n < pieceCount; n++) pieces.push(r.u16());
  const notes: Id[] = [];
  for (let n = 0; n < noteCount; n++) notes.push(r.id());
  while ((r.offset - start) % 4 !== 0) r.u8();
  return {
    startBar,
    startBeat,
    endBar,
    endBeat,
    staves,
    voices,
    pieces: pieceCount > 0 ? pieces : null,
    notes: noteCount > 0 ? notes : null,
    wholeBars: (bits & 1) !== 0,
    wholeTracks: (bits & 2) !== 0,
  };
}

export enum CommandKind {
  SetFret = 1,
  RemoveNote = 2,
  Undo = 3,
  Redo = 4,
}

export interface Command {
  kind: CommandKind;
  voice: number;
  string: number;
  fret: number;
  staff: Id;
  bar: Id;
  beat: Id;
  note: Id | null;
}

const NO_ID: Id = [0xffffffff, 0xffffffff, 0xffffffff];

/** The 52-byte edit command. */
export function encodeCommand(c: Command): Uint8Array {
  const bytes = new Uint8Array(52);
  const view = new DataView(bytes.buffer);
  view.setUint8(0, c.kind);
  view.setUint8(1, c.voice);
  view.setUint8(2, c.string);
  view.setUint8(3, c.fret);
  const ids = [c.staff, c.bar, c.beat, c.note ?? NO_ID];
  ids.forEach((id, k) => {
    for (let w = 0; w < 3; w++) view.setUint32(4 + k * 12 + w * 4, id[w], true);
  });
  return bytes;
}

// ---- Editing commands, version 2 (crates/engine/src/edit/mod.rs) ---------------------------

export const enum EditCode {
  SetFret = 1,
  RemoveNote,
  Undo,
  Redo,
  SetNoteValue,
  Longer,
  Shorter,
  ToggleDot,
  ToggleDoubleDot,
  /** a in the time of b; c: 1 inside the beat's tuplet, 2 never takes it off (#181). */
  ToggleTuplet,
  ToggleRest,
  ToggleTie,
  InsertBeat,
  DeleteBeat,
  ToggleNoteEffect,
  ToggleBeatEffect,
  SetDynamic,
  InsertBars,
  DeleteBars,
  AddStaffPosition,
  MoveNote,
  Paste,
  ClearSelection,
  Duplicate,
  SectionMove,
  SectionDelete,
  SectionDuplicate,
  /** a: the lyric line (0–4), b: where the cursor goes (0 stays, 1 next, 2 previous sung beat); text: the syllable (none: only moves). */
  SetLyric,
  /** a: the lyric line; text: the text spread over the sung beats from the cursor on. */
  PasteLyrics,
  /** b: 0 to the next higher string, 1 to the next lower one; the pitch stays (#115). */
  ShiftString,
  /** a: semitones; b: 0 up, 1 down (#115). */
  Transpose,
  /** b: 0 to the staff above, 1 to the staff below, in the same track (a grand staff, #142). */
  MoveToStaff,
  /** b: where the cursor goes (0 stays, 1 next, 2 previous beat); text: the beat's free text (none: only moves). */
  SetText,
}

export const EDIT_SELECTION = 1;
export const EDIT_TEXT = 2;
export const EDIT_KEEP_FRET = 4;
export const EDIT_AFTER = 8;
export const EDIT_OPTIONS = 16;

/** Where the cursor is. `beat: null` is the end slot of the voice. `string` 255: none. */
export interface CursorRef {
  staff: Id;
  bar: Id;
  voice: number;
  beat: Id | null;
  string: number;
}

/** A range of beats; the end is inclusive. A null beat means the bar's start (start) or end (end). */
export interface SelectionRef {
  startBar: Id;
  startBeat: Id | null;
  endBar: Id;
  endBeat: Id | null;
  staves: Id[];
  /** Bit k: voice k. */
  voices: number;
  /** Drum pieces; null: all. */
  pieces: number[] | null;
  /** Only these notes (Alt+drag selects single notes); null: every note of the beats. */
  notes?: Id[] | null;
  wholeBars: boolean;
  /**
   * `staves` are all staves of a range of tracks, hidden ones too, chosen as whole tracks (copy
   * all tracks, a selection in the track overview): a clip copied from them pastes track for
   * track, onto hidden tracks too (#471).
   */
  wholeTracks?: boolean;
}

export interface EditCommand {
  code: EditCode;
  cursor: CursorRef;
  a?: number;
  b?: number;
  c?: number;
  /** Only EDIT_KEEP_FRET and EDIT_AFTER; the others follow from selection and text. */
  flags?: number;
  selection?: SelectionRef;
  /** MoveNote: where the note goes (beat null: the end slot). */
  target?: { bar: Id; beat: Id | null; voice: number; string: number; fret: number };
  /** The section commands: the section, and the bar a copy or move goes in front of (null: the end). */
  section?: { section: Id; before: Id | null };
  /** Paste: what to paste and where (paste special); without it, everything once from the cursor's staff. */
  paste?: PasteOptions;
  /** Paste: the system clipboard's text. */
  text?: string;
}

/** What a paste writes: 0 everything, 1 rhythm, 2 pitches, 3 effects, 4 dynamics. */
export type PasteWhat = 0 | 1 | 2 | 3 | 4;

/** The options of a paste (`crates/engine/src/edit/paste.rs`). */
export interface PasteOptions {
  what: PasteWhat;
  /** How often the clip is pasted one after the other (1: once). */
  repeat: number;
  /** Fill this many bars with the clip, repeated and cut at the end (0: no fill). */
  fillBars: number;
  /** Between fretted staves: keep the pitch (find strings and frets) instead of the fret shape. */
  keepPitch: boolean;
  /** Octaves added when pitches are converted. */
  octaves: number;
  /** Drums: only these pieces of the clip (none: all). */
  pieces: number[];
  /** Drums: pieces pasted as other pieces, [from, to]. */
  remap: [number, number][];
  /** The staves to paste into (none: the cursor's staff and those after it). */
  staves: Id[];
}

/** The paste options in the binary form of a command's tail. */
function encodePasteOptions(o: PasteOptions): number[] {
  const out: number[] = [o.what, o.keepPitch ? 1 : 0, o.octaves & 0xff, 0];
  for (const value of [o.repeat, o.fillBars, o.pieces.length, o.remap.length, o.staves.length, 0]) putU16(out, value);
  for (const piece of o.pieces) putU16(out, piece);
  for (const [from, to] of o.remap) {
    putU16(out, from);
    putU16(out, to);
  }
  for (const staff of o.staves) putId(out, staff);
  while (out.length % 4 !== 0) out.push(0);
  return out;
}

function putId(out: number[], id: Id | null): void {
  const words = id ?? NO_ID;
  for (const word of words) out.push(word & 0xff, (word >>> 8) & 0xff, (word >>> 16) & 0xff, (word >>> 24) & 0xff);
}

function putU16(out: number[], value: number): void {
  out.push(value & 0xff, (value >> 8) & 0xff);
}

/** The selection in the binary form commands and `copy` use. */
export function encodeSelection(s: SelectionRef): Uint8Array {
  const out: number[] = [];
  putId(out, s.startBar);
  putId(out, s.startBeat);
  putId(out, s.endBar);
  putId(out, s.endBeat);
  out.push(s.voices & 0xff, (s.wholeBars ? 1 : 0) | (s.wholeTracks ? 2 : 0));
  putU16(out, s.staves.length);
  putU16(out, s.pieces?.length ?? 0);
  putU16(out, s.notes?.length ?? 0);
  for (const staff of s.staves) putId(out, staff);
  for (const piece of s.pieces ?? []) putU16(out, piece);
  for (const note of s.notes ?? []) putId(out, note);
  while (out.length % 4 !== 0) out.push(0);
  return Uint8Array.from(out);
}

/** An editor command: a 52-byte header (marker 0xE0) and a tail. */
export function encodeEdit(c: EditCommand): Uint8Array {
  const tail: number[] = [];
  let flags = (c.flags ?? 0) & (EDIT_KEEP_FRET | EDIT_AFTER);
  if (c.selection) {
    flags |= EDIT_SELECTION;
    tail.push(...encodeSelection(c.selection));
  }
  if (c.target) {
    putId(tail, c.target.bar);
    putId(tail, c.target.beat);
    tail.push(c.target.voice, c.target.string, c.target.fret, 0);
  }
  if (c.section) {
    putId(tail, c.section.section);
    putId(tail, c.section.before);
  }
  if (c.paste) {
    flags |= EDIT_OPTIONS;
    tail.push(...encodePasteOptions(c.paste));
  }
  if (c.text !== undefined) {
    flags |= EDIT_TEXT;
    tail.push(...new TextEncoder().encode(c.text));
  }
  const bytes = new Uint8Array(52 + tail.length);
  const view = new DataView(bytes.buffer);
  view.setUint8(0, EDIT_MARKER);
  view.setUint8(1, c.code);
  view.setUint8(2, flags);
  view.setUint8(3, c.cursor.voice);
  view.setUint8(4, c.cursor.string);
  view.setUint8(5, c.a ?? 0);
  view.setUint8(6, c.b ?? 0);
  view.setUint8(7, c.c ?? 0);
  const ids: (Id | null)[] = [c.cursor.staff, c.cursor.bar, c.cursor.beat];
  ids.forEach((id, k) => {
    const words = id ?? NO_ID;
    for (let w = 0; w < 3; w++) view.setUint32(8 + k * 12 + w * 4, words[w], true);
  });
  view.setUint32(44, tail.length, true);
  bytes.set(tail, 52);
  return bytes;
}

export interface Atlas {
  width: number;
  height: number;
  range: number;
  glyphCount: number;
  /** Per glyph: atlas x, y, width, height (pixels), plane left, bottom, right, top (em). */
  table: Float32Array;
  pixels: Uint8Array;
}

export function decodeAtlas(buffer: ArrayBuffer): Atlas {
  const r = new Reader(buffer);
  const magic = String.fromCharCode(r.u8(), r.u8(), r.u8(), r.u8());
  if (magic !== "TKLA") throw new Error(`not an atlas: ${magic}`);
  r.u32();
  const width = r.u32();
  const height = r.u32();
  const range = r.f32();
  const glyphCount = r.u32();
  const table = new Float32Array(buffer, r.offset, glyphCount * 8);
  r.offset += glyphCount * 32;
  const pixels = new Uint8Array(buffer, r.offset, width * height * 3);
  return { width, height, range, glyphCount, table, pixels };
}
