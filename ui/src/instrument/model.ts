// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the instrument panel shows, without the DOM: which notes are there at the cursor or at a
// moment of the playback, and where they are on a neck and on a keyboard.

import type { InstrumentBeat, InstrumentNote, InstrumentNotes } from "../bridge/api";

/** Where the score's cursor is, as `EditorApi.cursorBeat` says it. */
export interface CursorPlace {
  column: number;
  bar: string;
  voice: number;
  beat: string | null;
}

/** A note to draw. `own`: of the cursor's beat; the others are of other voices (or hands) that
 * sound then. */
export interface Shown {
  note: InstrumentNote;
  beat: InstrumentBeat;
  own: boolean;
}

/** Times that differ by less than this are the same (they are sums of fractions). */
const SAME = 1e-6;
/** How long a drum stays lit while the music plays, at most, in whole notes: a hit has no
 * length, and two in a row are to be seen as two. */
const DRUM_LIT = 1 / 8;

/** The notes at the cursor: those of its beat, and those of the other voices that sound (drums:
 * are hit) when it starts. */
export function notesAtCursor(data: InstrumentNotes, staff: string, at: CursorPlace): Shown[] {
  const voice = data.beats.filter((b) => b.staff === staff && b.bar === at.bar && b.voice === at.voice);
  const own = at.beat === null ? undefined : voice.find((b) => b.id === at.beat && !b.repeated);
  // At the end slot: where the next beat of the voice would start. A bar with a simile sign has
  // no beats of its own: its start, with what the sign repeats.
  const written = voice.filter((b) => !b.repeated);
  const barStart = data.beats.find((b) => b.staff === staff && b.bar === at.bar)?.start ?? data.bars.find((b) => b.index === at.column)?.start;
  const time = own?.start ?? written.at(-1)?.end ?? barStart;
  if (time === undefined) return [];
  const shown: Shown[] = [];
  for (const beat of data.beats) {
    if (beat !== own && !soundsAt(data, beat, time)) continue;
    for (const note of beat.notes) shown.push({ note, beat, own: beat === own });
  }
  return shown;
}

function soundsAt(data: InstrumentNotes, beat: InstrumentBeat, time: number): boolean {
  if (beat.end - beat.start < SAME) return false;
  if (data.kind === "drums") return Math.abs(beat.start - time) < SAME;
  return beat.start < time + SAME && time < beat.end - SAME;
}

/** The notes that sound `offset` whole notes into master bar `bar` while the music plays. */
export function notesPlaying(data: InstrumentNotes, bar: number, offset: number): Shown[] {
  const start = data.bars.find((b) => b.index === bar)?.start;
  if (start === undefined) return [];
  const time = start + offset;
  const shown: Shown[] = [];
  for (const beat of data.beats) {
    const end = data.kind === "drums" ? Math.min(beat.end, beat.start + DRUM_LIT) : beat.end;
    if (beat.start > time + SAME || time >= end - SAME) continue;
    for (const note of beat.notes) shown.push({ note, beat, own: true });
  }
  return shown;
}

/** Whether two lists draw the same, so that a new frame of the playback changes nothing. */
export function sameShown(a: readonly Shown[], b: readonly Shown[]): boolean {
  return a.length === b.length && a.every((s, i) => s.note === b[i]?.note && s.beat === b[i]?.beat && s.own === b[i]?.own);
}

const SHARP = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
const FLAT = ["C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B"];

/** A pitch's name in a key (its number of sharps, negative for flats), without the octave. */
export function noteName(midi: number, key = 0): string {
  return (key < 0 ? FLAT : SHARP)[midi % 12] ?? "";
}

// ---- The neck ---------------------------------------------------------------------------------

/** The frets a neck is drawn with; more where a note lies higher. */
export const FRETS = 24;
/** Each fret is this much narrower than the one before it (on a real neck 0.944). */
const TAPER = 0.975;
/** The room for the open strings, beside the nut. */
export const OPEN = 38;
const END = 6;
const TOP = 12;
const FOOT = 26;

export interface NeckShape {
  width: number;
  height: number;
  strings: number;
  /** How many frets there are, counted from the nut. */
  frets: number;
  /** The capo's fret, 0 for none: the tab counts from there. */
  capo: number;
  left: boolean;
}

/** The distance between two strings. */
export const stringGap = (n: NeckShape) => (n.height - TOP - FOOT) / Math.max(1, n.strings - 1);

/** x of a fret's wire (0: the nut). */
export function wireX(n: NeckShape, fret: number): number {
  const x = OPEN + ((n.width - OPEN - END) * (1 - TAPER ** fret)) / (1 - TAPER ** n.frets);
  return n.left ? n.width - x : x;
}

/** x of a note at a fret of the neck (0: an open string). */
export function fretX(n: NeckShape, fret: number): number {
  if (fret <= 0) return n.left ? n.width - OPEN / 2 : OPEN / 2;
  return (wireX(n, fret - 1) + wireX(n, fret)) / 2;
}

/** y of a string: 0 is the lowest, at the bottom as in the tab. */
export function stringY(n: NeckShape, string: number): number {
  if (n.strings === 1) return (TOP + n.height - FOOT) / 2;
  return TOP + (n.strings - 1 - string) * stringGap(n);
}

/** Where a note of the tab is on the neck: an open string stays beside the nut, or, with a capo,
 * at the capo. */
export const neckFret = (n: Pick<NeckShape, "capo">, fret: number) => fret + n.capo;

/** The string and fret (as the tab counts it) at a point; null behind the capo. */
export function neckPlace(n: NeckShape, x: number, y: number): { string: number; fret: number } | null {
  const row = n.strings === 1 ? 0 : Math.round((y - TOP) / stringGap(n));
  const string = n.strings - 1 - Math.max(0, Math.min(n.strings - 1, row));
  const along = n.left ? n.width - x : x;
  let fret = 0;
  const right = { ...n, left: false };
  while (fret < n.frets && along > wireX(right, fret)) fret++;
  if (fret < n.capo) return fret === 0 ? { string, fret } : null;
  return { string, fret: fret - n.capo };
}

/** Where a pitch is played on the strings that are free: at the lowest fret, as a click on the
 * staff chooses. Null if no free string has it. */
export function placeOnStrings(midi: number, tuning: readonly number[], capo: number, taken: ReadonlySet<number>): { string: number; fret: number } | null {
  let best: { string: number; fret: number } | null = null;
  tuning.forEach((open, string) => {
    const fret = midi - open - capo;
    if (taken.has(string) || fret < 0 || fret + capo > FRETS) return;
    if (!best || fret < best.fret) best = { string, fret };
  });
  return best;
}

// ---- The keyboard -----------------------------------------------------------------------------

const BLACK = new Set([1, 3, 6, 8, 10]);
export const isBlack = (midi: number) => BLACK.has(midi % 12);

/** The first and last key (white ones): a piano's 88, or from the C below the lowest string to
 * the C above the last fret; wider where a note lies outside. */
export function keyRange(data: Pick<InstrumentNotes, "kind" | "tuning" | "capo">, notes: readonly number[]): [number, number] {
  let low = 21;
  let high = 108;
  if (data.kind === "fretted" && data.tuning.length > 0) {
    low = Math.min(...data.tuning);
    high = Math.max(...data.tuning) + FRETS;
    low -= low % 12;
    high += (12 - (high % 12)) % 12;
  }
  for (const midi of notes) {
    low = Math.min(low, midi);
    high = Math.max(high, midi);
  }
  if (isBlack(low)) low--;
  if (isBlack(high)) high++;
  return [Math.max(0, low), Math.min(127, high)];
}

/** How many white keys lie below `midi` from the white key `low` on. */
export function whitesBelow(low: number, midi: number): number {
  let count = 0;
  for (let key = low; key < midi; key++) if (!isBlack(key)) count++;
  return count;
}

/** The black keys' share of the keyboard's height. */
export const BLACK_HEIGHT = 0.61;
/** Half a black key's width, in white keys. */
export const BLACK_HALF = 0.31;

/** The key at a point; `white` is a white key's width. */
export function keyAt([low, high]: [number, number], white: number, height: number, x: number, y: number): number | null {
  const at = x / white;
  if (y < height * BLACK_HEIGHT) {
    for (let key = low; key <= high; key++) {
      if (isBlack(key) && Math.abs(at - whitesBelow(low, key)) <= BLACK_HALF) return key;
    }
  }
  for (let key = low; key <= high; key++) {
    if (!isBlack(key) && Math.floor(at) === whitesBelow(low, key)) return key;
  }
  return null;
}

/** The room for a drawing that is at least `least` large: without the scrollbars it needs, and only
 * those. The panel measures itself without any, so that a scrollbar never decides about itself. */
export function roomFor(size: { width: number; height: number; bar: number }, least: { width: number; height: number }): { width: number; height: number } {
  const below = (beside: boolean) => size.width - (beside ? size.bar : 0) < least.width;
  const beside = (below: boolean) => size.height - (below ? size.bar : 0) < least.height;
  // Each takes room from the other, so one can make the other one needed.
  const upright = beside(below(false));
  const flat = below(upright);
  return { width: size.width - (upright ? size.bar : 0), height: size.height - (flat ? size.bar : 0) };
}
