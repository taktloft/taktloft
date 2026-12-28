// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import type { InstrumentBeat, InstrumentNotes } from "../bridge/api";
import { otherSounds, PADS, usualSound } from "./kit";
import {
  fretX,
  keyAt,
  keyRange,
  type NeckShape,
  neckFret,
  neckPlace,
  noteName,
  notesAtCursor,
  notesPlaying,
  placeOnStrings,
  roomFor,
  sameShown,
  stringY,
  whitesBelow,
} from "./model";

const TUNING = [40, 45, 50, 55, 59, 64];
let ids = 0;
const beat = (start: number, end: number, midi: number[], more: Partial<InstrumentBeat> = {}): InstrumentBeat => ({
  staff: "s",
  bar: `b${Math.floor(start)}`,
  column: Math.floor(start),
  voice: 0,
  id: `e${ids++}`,
  start,
  end,
  repeated: false,
  notes: midi.map((m) => ({ id: `n${ids++}`, midi: m, string: null, fret: null, dead: false })),
  ...more,
});
const data = (beats: InstrumentBeat[], kind: InstrumentNotes["kind"] = "pitched"): InstrumentNotes => ({
  kind,
  tuning: kind === "fretted" ? TUNING : [],
  capo: 0,
  pieces: [],
  bars: [0, 1, 2].map((index) => ({ index, start: index, key: 0 })),
  beats,
});
const midis = (shown: ReturnType<typeof notesPlaying>) => shown.map((s) => (s.own ? s.note.midi : -s.note.midi));
const at = (column: number, id: string | null, voice = 0) => ({ column, bar: `b${column}`, voice, beat: id });

describe("the notes at the cursor", () => {
  const first = beat(0, 0.5, [60, 64]);
  const second = beat(0.5, 1, [65]);
  const bass = beat(0, 1, [36], { voice: 1 });
  const all = data([first, second, bass]);

  it("are the beat's, and those of other voices that still sound", () => {
    expect(midis(notesAtCursor(all, "s", at(0, first.id)))).toEqual([60, 64, -36]);
    expect(midis(notesAtCursor(all, "s", at(0, second.id)))).toEqual([65, -36]);
    expect(midis(notesAtCursor(all, "s", at(0, bass.id, 1)))).toEqual([-60, -64, 36]);
  });

  it("at the end slot are only the other voices', where the next beat starts", () => {
    const short = data([first, bass]);
    expect(midis(notesAtCursor(short, "s", at(0, null)))).toEqual([-36]);
    expect(notesAtCursor(all, "s", at(0, null))).toEqual([]);
    expect(notesAtCursor(all, "s", at(2, null))).toEqual([]);
    expect(notesAtCursor(all, "s", { ...at(9, null) })).toEqual([]);
  });

  it("in a bar with a simile sign are what it repeats, not the beat's own", () => {
    const again = beat(1, 1.5, [60], { repeated: true, id: first.id });
    expect(midis(notesAtCursor(data([first, again]), "s", at(1, null)))).toEqual([-60]);
  });

  it("of a drum kit are only the hits of that moment, and a grace note's only on it", () => {
    const grace = beat(0, 0, [38]);
    const kit = data([grace, first, second, bass], "drums");
    expect(midis(notesAtCursor(kit, "s", at(0, second.id)))).toEqual([65]);
    expect(midis(notesAtCursor(kit, "s", at(0, first.id)))).toEqual([60, 64, -36]);
    expect(midis(notesAtCursor(kit, "s", at(0, grace.id)))).toEqual([38, -60, -64, -36]);
  });
});

describe("the notes that sound", () => {
  const long = beat(1, 2, [40]);
  it("are found by the bar and the place in it", () => {
    const song = data([beat(0, 1, [50]), long]);
    expect(midis(notesPlaying(song, 0, 0.99))).toEqual([50]);
    expect(midis(notesPlaying(song, 1, 0))).toEqual([40]);
    expect(notesPlaying(song, 2, 0)).toEqual([]);
    expect(notesPlaying(song, 7, 0)).toEqual([]);
  });

  it("light a drum briefly", () => {
    const kit = data([long], "drums");
    expect(midis(notesPlaying(kit, 1, 0.1))).toEqual([40]);
    expect(notesPlaying(kit, 1, 0.13)).toEqual([]);
  });

  it("are the same from frame to frame until one changes", () => {
    const song = data([long, beat(1.5, 2, [47])]);
    const now = notesPlaying(song, 1, 0.1);
    expect(sameShown(now, notesPlaying(song, 1, 0.4))).toBe(true);
    expect(sameShown(now, notesPlaying(song, 1, 0.5))).toBe(false);
  });
});

it("names notes by the key", () => {
  expect([noteName(61), noteName(61, 2), noteName(61, -1), noteName(60, -3)]).toEqual(["C♯", "C♯", "D♭", "C"]);
});

describe("the neck", () => {
  const shapes: NeckShape[] = [];
  for (const strings of [1, 4, 6, 8]) {
    for (const capo of [0, 3]) for (const left of [false, true]) shapes.push({ width: 900, height: 180, strings, frets: 24, capo, left });
  }

  it("finds every place where it is drawn", () => {
    for (const n of shapes) {
      for (let string = 0; string < n.strings; string++) {
        for (let fret = 0; fret + n.capo <= n.frets; fret++) {
          const x = fret === 0 ? fretX(n, 0) : fretX(n, neckFret(n, fret));
          expect(neckPlace(n, x, stringY(n, string))).toEqual({ string, fret });
        }
      }
    }
  });

  it("has nothing to play behind the capo", () => {
    const n = { width: 900, height: 180, strings: 6, frets: 24, capo: 3, left: false };
    expect(neckPlace(n, fretX(n, 1), 20)).toBeNull();
    expect(neckPlace(n, fretX(n, 3), 20)?.fret).toBe(0);
  });

  it("has the lowest string at the bottom and mirrors for the left hand", () => {
    const n = { width: 900, height: 180, strings: 6, frets: 24, capo: 0, left: false };
    expect(stringY(n, 0)).toBeGreaterThan(stringY(n, 5));
    expect(fretX(n, 1)).toBeLessThan(fretX(n, 12));
    expect(fretX({ ...n, left: true }, 1)).toBeCloseTo(900 - fretX(n, 1));
  });

  it("puts a pitch on the free string with the lowest fret", () => {
    const none = new Set<number>();
    expect(placeOnStrings(64, TUNING, 0, none)).toEqual({ string: 5, fret: 0 });
    expect(placeOnStrings(64, TUNING, 0, new Set([5]))).toEqual({ string: 4, fret: 5 });
    expect(placeOnStrings(66, TUNING, 2, none)).toEqual({ string: 5, fret: 0 });
    expect(placeOnStrings(39, TUNING, 0, none)).toBeNull();
    expect(placeOnStrings(89, TUNING, 0, none)).toBeNull();
  });
});

describe("the keyboard", () => {
  it("has a piano's keys, or those the neck reaches, and more where a note needs it", () => {
    expect(keyRange({ kind: "pitched", tuning: [], capo: 0 }, [])).toEqual([21, 108]);
    expect(keyRange({ kind: "pitched", tuning: [], capo: 0 }, [10, 109])).toEqual([9, 110]);
    expect(keyRange({ kind: "fretted", tuning: TUNING, capo: 0 }, [])).toEqual([36, 96]);
  });

  it("finds every key where it is drawn", () => {
    const range: [number, number] = [21, 108];
    for (let midi = 21; midi <= 108; midi++) {
      const black = [1, 3, 6, 8, 10].includes(midi % 12);
      const x = (whitesBelow(21, midi) + (black ? 0 : 0.5)) * 20;
      expect(keyAt(range, 20, 100, x, black ? 30 : 90)).toBe(midi);
    }
    expect(keyAt(range, 20, 100, 5000, 90)).toBeNull();
  });
});

describe("the drum kit", () => {
  it("has each sound on one pad", () => {
    const sounds = PADS.flatMap((p) => p.sounds.map((s) => s.midi));
    expect(new Set(sounds).size).toBe(sounds.length);
  });

  it("enters what the track's kit has, and lists what no pad has", () => {
    const kick = PADS.find((p) => p.id === "kick");
    expect(kick && usualSound(kick, new Set([35]))).toBe(35);
    expect(kick && usualSound(kick, new Set())).toBe(36);
    const cowbell = { midi: 56, name: "Cowbell (hit)" };
    expect(otherSounds([{ midi: 38, name: "Snare (hit)" }, cowbell, cowbell])).toEqual([{ midi: 56, name: "Cowbell" }]);
  });
});

describe("the room for a drawing", () => {
  const least = { width: 100, height: 50 };
  const room = (width: number, height: number) => Object.values(roomFor({ width, height, bar: 10 }, least));

  it("is all of it where the drawing fits", () => {
    expect(room(100, 50)).toEqual([100, 50]);
  });
  it("leaves out only the scrollbar that is needed", () => {
    expect(room(99, 60)).toEqual([99, 50]);
    expect(room(110, 49)).toEqual([100, 49]);
  });
  it("leaves out both where one makes the other needed", () => {
    expect(room(99, 59)).toEqual([89, 49]);
    expect(room(109, 49)).toEqual([99, 39]);
  });
});
