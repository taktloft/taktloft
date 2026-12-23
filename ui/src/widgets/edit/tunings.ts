// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Tunings for the Tuning section (#655, #197): the named presets, note names and how to read a
// typed or pasted tuning. Pitches are MIDI numbers, lowest string first, like the engine's.

const NOTE_NAMES = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
const LETTER = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 } as const;

/** `E2`, `F♯1`: the name of a MIDI pitch (middle C, 60, is C4). */
export const noteName = (midi: number): string => `${NOTE_NAMES[midi % 12]}${Math.floor(midi / 12) - 1}`;

/** The strings as text, lowest first: `B1 E2 A2 D3 G3 B3 E4`. */
export const tuningText = (strings: readonly number[]): string => strings.map(noteName).join(" ");

/** The note names of a tuning without octaves, for a menu: `B E A D G B E`. */
export const letters = (strings: readonly number[]): string => strings.map((s) => NOTE_NAMES[s % 12]).join(" ");

interface Named {
  pitchClass: number;
  /** The octave when it was written (`B1`), else null. */
  octave: number | null;
}

/** Reads one note: `B1`, `Bb1`, `f#2`, `F♯`, `e`; null if it isn't one. */
function readNote(word: string): Named | null {
  const found = /^([A-Ga-g])([#♯b♭]?)(\d{1,2})?$/.exec(word);
  if (!found) return null;
  const accidental = found[2] === "#" || found[2] === "♯" ? 1 : found[2] === "b" || found[2] === "♭" ? -1 : 0;
  const pitchClass = (LETTER[found[1].toUpperCase() as keyof typeof LETTER] + accidental + 12) % 12;
  return { pitchClass, octave: found[3] === undefined ? null : Number(found[3]) };
}

/** Splits a word that has several notes written together (`DADGAD`, `EbAbDb`) into notes. */
function readWord(word: string): Named[] | null {
  const single = readNote(word);
  if (single) return [single];
  const parts = word.match(/[A-Ga-g][#♯b♭]?\d{0,2}/g);
  if (!parts || parts.join("") !== word) return null;
  const notes = parts.map(readNote);
  return notes.every((n) => n !== null) ? (notes as Named[]) : null;
}

/**
 * Reads a typed or pasted tuning, lowest string first: `B1 E2 A2 D3 G3 B3 E4`, `B-E-A-D-G-B-E`,
 * `DADGAD`, `Eb Ab Db Gb Bb Eb`. A note without an octave is the next one above the string
 * before it; the first is the one nearest to `near` (the string it replaces). A single note
 * is read the same way. Null if it isn't a tuning of 1 to 12 strings.
 */
export function parseTuning(text: string, near: number): number[] | null {
  const words = text
    .trim()
    .split(/[\s,;/-]+/)
    .filter((w) => w !== "");
  const named: Named[] = [];
  for (const word of words) {
    const notes = readWord(word);
    if (!notes) return null;
    named.push(...notes);
  }
  if (named.length < 1 || named.length > 12) return null;
  const out: number[] = [];
  for (const [i, note] of named.entries()) {
    let midi: number;
    if (note.octave !== null) midi = 12 * (note.octave + 1) + note.pitchClass;
    else if (i === 0) {
      midi = near - (((near - note.pitchClass) % 12) + 12) % 12;
      if (near - midi > 6) midi += 12;
    } else {
      midi = out[i - 1] - (((out[i - 1] - note.pitchClass) % 12) + 12) % 12 + 12;
    }
    if (midi < 0 || midi > 127) return null;
    out.push(midi);
  }
  return out;
}

export type Family = "guitar" | "bass";

export interface Preset {
  id: string;
  family: Family;
  strings: readonly number[];
}

const shifted = (strings: readonly number[], by: number): number[] => strings.map((s) => s + by);
const GUITAR = [40, 45, 50, 55, 59, 64];
const DROP_D = [38, 45, 50, 55, 59, 64];
const BASS = [28, 33, 38, 43];

/** The presets, by instrument, then by string count (#197). */
export const PRESETS: readonly Preset[] = [
  { id: "standard", family: "guitar", strings: GUITAR },
  { id: "halfStepDown", family: "guitar", strings: shifted(GUITAR, -1) },
  { id: "wholeStepDown", family: "guitar", strings: shifted(GUITAR, -2) },
  { id: "dropD", family: "guitar", strings: DROP_D },
  { id: "dropC", family: "guitar", strings: shifted(DROP_D, -2) },
  { id: "dropB", family: "guitar", strings: shifted(DROP_D, -3) },
  { id: "dropA", family: "guitar", strings: shifted(DROP_D, -5) },
  { id: "dadgad", family: "guitar", strings: [38, 45, 50, 55, 57, 62] },
  { id: "openG", family: "guitar", strings: [38, 43, 50, 55, 59, 62] },
  { id: "openD", family: "guitar", strings: [38, 45, 50, 54, 57, 62] },
  { id: "standard", family: "guitar", strings: [35, ...GUITAR] },
  { id: "dropA", family: "guitar", strings: [33, 40, 45, 50, 55, 59, 64] },
  { id: "standard", family: "guitar", strings: [30, 35, ...GUITAR] },
  { id: "standard", family: "bass", strings: BASS },
  { id: "halfStepDown", family: "bass", strings: shifted(BASS, -1) },
  { id: "dropD", family: "bass", strings: [26, 33, 38, 43] },
  { id: "standard", family: "bass", strings: [23, ...BASS] },
  { id: "standard", family: "bass", strings: [23, ...BASS, 48] },
];

/** What kind of instrument a tuning is for, if it is a guitar's or a bass's. */
export function familyOf(strings: readonly number[]): Family | null {
  const top = Math.max(...strings);
  if (top < 55) return strings.length >= 3 ? "bass" : null;
  return top <= 70 && strings.length >= 4 ? "guitar" : null;
}

/** The presets of an instrument, with the menu's text for each: `Drop D (D A D G B E)`. */
export const presetsFor = (family: Family): Preset[] => PRESETS.filter((p) => p.family === family);

/** A key for a preset in a menu: its name and string count. */
export const presetKey = (p: Preset): string => `${p.id}:${p.strings.length}`;

/** The preset a tuning is, if it is one. */
export function matchPreset(strings: readonly number[]): Preset | null {
  const family = familyOf(strings);
  if (!family) return null;
  return presetsFor(family).find((p) => p.strings.length === strings.length && p.strings.every((s, i) => s === strings[i])) ?? null;
}

export const presetLetters = (p: Preset): string => letters(p.strings);

/**
 * Where the strings you have end up among the new ones: the old string `i` becomes string
 * `i + shift`. It is the one that puts the strings nearest to what they are tuned to, so a
 * 6-string guitar given the 7-string preset gets its new string below. Ties go to the shift
 * that keeps the highest strings together (strings are added and removed at the low end).
 */
export function alignShift(old: readonly number[], next: readonly number[]): number {
  const preferred = next.length - old.length;
  let best = preferred;
  let bestCost = Infinity;
  for (let shift = Math.min(0, preferred); shift <= Math.max(0, preferred); shift++) {
    let cost = 0;
    for (let i = 0; i < old.length; i++) {
      const j = i + shift;
      if (j >= 0 && j < next.length) cost += Math.abs(old[i] - next[j]);
    }
    if (cost < bestCost || (cost === bestCost && Math.abs(shift - preferred) < Math.abs(best - preferred))) {
      best = shift;
      bestCost = cost;
    }
  }
  return best;
}
