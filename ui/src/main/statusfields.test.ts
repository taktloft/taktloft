// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import type { StatusCursor, StatusInfo, StatusSelection } from "../bridge/api";
import { barFill, clock, fitFields, statusFields } from "./statusfields";

const cursor: StatusCursor = {
  voice: 0,
  beat: 3,
  beats: 8,
  grace: null,
  duration: { value: "eighth", dots: 0, tuplet: null, outerTuplet: null },
  rest: false,
  string: 2,
  note: { fret: 7, pitch: "F#4", piece: null, dead: false },
  filled: [1, 1],
  signature: [4, 4],
};

const selection: StatusSelection = {
  firstBar: 11,
  lastBar: 13,
  beats: 18,
  notes: 24,
  tracks: 2,
  lowest: "E2",
  highest: "G4",
  seconds: 6.2,
};

const info = (over: Partial<StatusInfo>): StatusInfo => ({
  track: { index: 0, name: "Guitar 1", kind: "fretted" },
  bar: 11,
  bars: 84,
  cursor,
  selection: null,
  ...over,
});

const texts = (of: StatusInfo, enabled: (setting: string) => boolean = () => true) =>
  statusFields(of, enabled).map((f) => `${f.caption} ${f.value}`.trim());

describe("the overview's fields", () => {
  it("says where the cursor is and what is under it", () => {
    expect(texts(info({}), (s) => s !== "statusFill")).toEqual([
      "Guitar 1",
      "Bar 12 of 84",
      "Beat 3 of 8",
      "String 2, fret 7 (F#4)",
      "Eighth note",
      "Voice 1",
    ]);
  });

  it("says which beat a grace note belongs to", () => {
    const beat = (over: Partial<StatusCursor>) => texts(info({ cursor: { ...cursor, ...over } }))[2];
    expect(beat({ grace: "before" })).toBe("Beat grace note before 3 of 8");
    expect(beat({ grace: "on" })).toBe("Beat grace note on 3 of 8");
    expect(beat({ grace: "before", beat: 9 })).toBe("Beat grace note before the bar line");
    expect(beat({ beat: null })).toBe("Beat end of bar");
  });

  it("counts a selection", () => {
    expect(texts(info({ cursor: null, selection }))).toEqual([
      "Bars 3 (12–14)",
      "Beats 18",
      "Notes 24",
      "Tracks 2",
      "Range E2–G4",
      "Length 0:06",
    ]);
  });

  it("leaves out what is switched off, and a range without pitched notes", () => {
    const drums = { ...selection, firstBar: 0, lastBar: 0, lowest: null, highest: null };
    expect(texts(info({ cursor: null, selection: drums }), (s) => s !== "statusNotes")).toEqual(["Bars 1 (1)", "Beats 18", "Tracks 2", "Length 0:06"]);
  });

  it("names open and dead strings, drums, and the end of the bar", () => {
    const at = (over: Partial<StatusCursor>, setting: string) => texts(info({ cursor: { ...cursor, ...over } }), (s) => s === setting);
    expect(at({ note: { fret: 0, pitch: "E2", piece: null, dead: false }, string: 6 }, "statusNote")).toEqual(["String 6, open (E2)"]);
    expect(at({ note: { fret: 3, pitch: null, piece: null, dead: true } }, "statusNote")).toEqual(["String 2, dead"]);
    expect(at({ note: null }, "statusNote")).toEqual(["String 2"]);
    expect(at({ string: null, note: { fret: null, pitch: null, piece: "Snare", dead: false } }, "statusNote")).toEqual(["Drum Snare"]);
    expect(at({ string: null, note: null }, "statusNote")).toEqual([]);
    expect(at({ beat: null }, "statusBeat")).toEqual(["Beat end of bar"]);
    expect(at({ rest: true, duration: { value: "quarter", dots: 1, tuplet: null, outerTuplet: null } }, "statusValue")).toEqual(["Quarter note, dotted (rest)"]);
    const nested = { value: "sixteenth", dots: 0, tuplet: [3, 2], outerTuplet: null } as const;
    const shown = (duration: object) => at({ rest: false, duration: { ...nested, ...duration } as never }, "statusValue");
    expect(shown({})).toEqual(["Sixteenth note, 3:2"]);
    expect(shown({ outerTuplet: [5, 4] })).toEqual(["Sixteenth note, 3:2 in 5:4"]);
  });

  it("writes times and bar fill in the bar's own unit", () => {
    expect(clock(65.4)).toBe("1:05");
    expect(barFill([3, 4], [4, 4])).toBe("3/4 of 4/4");
    expect(barFill([1, 2], [6, 8])).toBe("4/8 of 6/8");
    expect(barFill([3, 16], [4, 4])).toBe("3/16 of 4/4");
  });
});

describe("a narrow bar", () => {
  const ids = ["track", "bar", "beat", "voice"] as const;

  it("shows everything that fits", () => {
    expect(fitFields(ids, [50, 50, 50, 50], 200, 30)).toEqual([true, true, true, true]);
  });

  it("keeps the most important fields beside the +n button", () => {
    expect(fitFields(ids, [50, 50, 50, 50], 140, 30)).toEqual([false, true, true, false]);
    expect(fitFields(ids, [50, 50, 50, 50], 20, 30)).toEqual([false, false, false, false]);
  });
});
