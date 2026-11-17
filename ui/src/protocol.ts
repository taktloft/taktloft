// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Decoding the engine's binary messages (format: crates/engine/src/protocol.rs). Item arrays
// are views into the received buffer, not copies: they go to the GPU as they are.

export const FLAG_RESET = 1;
export const FLAG_OFFSETS = 2;
export const FLAG_CAN_UNDO = 4;
export const FLAG_CAN_REDO = 8;

/** Added to a column index: the start of the system that begins with that column (clefs and
 * key signature in the page view). */
export const START = 0x80000000;

export const GLYPH_BYTES = 16;
export const QUAD_BYTES = 24;
export const BAR_BYTES = 16;
export const BEAT_BYTES = 36;
export const NOTE_BYTES = 24;

/** An element ID as the engine sends it: origin low, origin high, counter. */
export type Id = [number, number, number];

export function sameId(a: Id, b: Id): boolean {
  return a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
}

export enum StaffKind {
  Standard = 0,
  Tab = 1,
  Percussion = 2,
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
  /** Whether its staves are in the layout. */
  shown: boolean;
}

export interface System {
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
  /** Width of the whole system. */
  width: number;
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

export interface Bar {
  staff: number;
  id: Id;
  local: boolean;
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
}

export interface Timings {
  operation: number;
  layout: number;
  encoding: number;
  total: number;
}

export interface Update {
  flags: number;
  generation: number;
  timings: Timings;
  system: System | null;
  offsets: Float32Array | null;
  /** With the offsets: the systems of the page view, none in the horizontal view. */
  systems: SystemInfo[] | null;
  columns: ColumnData[];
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
  if (version !== 3) throw new Error(`update version ${version} is not supported`);
  const flags = r.u32();
  const generation = r.u32();
  const timings = { operation: r.f32(), layout: r.f32(), encoding: r.f32(), total: r.f32() };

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
      tracks.push({ name: r.string(), instrument, strings, program, shown });
    }
    const title = r.string();
    system = { height, staves, modelStaves, tracks, title };
  }

  let offsets: Float32Array | null = null;
  let systems: SystemInfo[] | null = null;
  if (flags & FLAG_OFFSETS) {
    const count = r.u32();
    offsets = new Float32Array(buffer, r.offset, count + 1);
    r.offset += (count + 1) * 4;
    systems = [];
    for (let n = r.u32(); n > 0; n--) {
      const first = r.u32();
      const end = r.u32();
      const startWidth = r.f32();
      systems.push({ first, end, startWidth, width: r.f32() });
    }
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
      const local = r.u16() === 1;
      bars.push({ staff, local, id: r.id() });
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
    columns.push({ index, width, glyphs, glyphCount, quads, quadCount, glyphBands, quadBands, bars, beats, notes });
  }
  return { flags, generation, timings, system, offsets, systems, columns };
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
