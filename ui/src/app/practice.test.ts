// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import {
  aboutTime,
  FIRST_TRAINER,
  inUnit,
  labelled,
  nudged,
  percentOf,
  type Speed,
  songPractice,
  speedRange,
  trainerLength,
  trainerSpeeds,
} from "./practice";

const percent = (value: number): Speed => ({ unit: "percent", value });
const bpm = (value: number): Speed => ({ unit: "bpm", value });

describe("songPractice", () => {
  it("reads what a song remembers", () => {
    const trainer = { on: true, from: 50, to: 90, step: 10, repeats: 3 };
    expect(songPractice({ practice: { speed: bpm(90), trainer } })).toEqual({ speed: bpm(90), trainer });
  });

  it("is empty for a song without one, and for nonsense", () => {
    const none = { speed: null, trainer: null };
    expect(songPractice({})).toEqual(none);
    expect(songPractice({ practice: 7 })).toEqual(none);
    expect(songPractice({ practice: { speed: { unit: "warp", value: 9 }, trainer: "on" } })).toEqual(none);
    expect(songPractice({ practice: { speed: bpm(-1) } })).toEqual(none);
  });

  it("puts numbers in range and fills in missing ones", () => {
    expect(songPractice({ practice: { speed: percent(900), trainer: { from: 1, step: 0, repeats: 1000 } } })).toEqual({
      speed: percent(300),
      trainer: { ...FIRST_TRAINER, from: 10, step: 1, repeats: 99 },
    });
  });
});

describe("the speed", () => {
  it("in BPM is relative to the song's tempo", () => {
    expect(percentOf(bpm(84), 112)).toBe(75);
    expect(percentOf(bpm(5), 112)).toBe(10);
    expect(percentOf(bpm(84), null)).toBe(100);
    expect(percentOf(percent(60), 112)).toBe(60);
    expect(speedRange("bpm", 112)).toEqual([12, 336]);
    expect(speedRange("percent", 112)).toEqual([10, 300]);
  });

  it("changes its unit without jumping", () => {
    expect(inUnit(percent(60), "bpm", 112)).toEqual(bpm(67));
    expect(inUnit(bpm(67), "percent", 112)).toEqual(percent(60));
    expect(inUnit(percent(60), "bpm", null)).toEqual(percent(60));
  });

  it("steps to the next multiple of five and stays in range", () => {
    expect(nudged(percent(60), 1, null)).toEqual(percent(65));
    expect(nudged(percent(60), -1, null)).toEqual(percent(55));
    expect(nudged(percent(62), 1, null)).toEqual(percent(65));
    expect(nudged(percent(62), -1, null)).toEqual(percent(60));
    expect(nudged(percent(300), 1, null)).toEqual(percent(300));
    expect(nudged(bpm(13), -1, 112)).toEqual(bpm(12));
  });
});

describe("the speed trainer", () => {
  it("goes in steps, the last one exactly to the end", () => {
    expect(trainerSpeeds(FIRST_TRAINER)).toEqual([60, 65, 70, 75, 80, 85, 90, 95, 100]);
    expect(trainerSpeeds({ ...FIRST_TRAINER, step: 15 })).toEqual([60, 75, 90, 100]);
    expect(trainerSpeeds({ ...FIRST_TRAINER, from: 100, to: 80, step: 15 })).toEqual([100, 85, 80]);
    expect(trainerSpeeds({ ...FIRST_TRAINER, from: 100 })).toEqual([100]);
  });

  it("knows how often and how long", () => {
    const { times, seconds } = trainerLength({ ...FIRST_TRAINER, from: 50, step: 50 }, 6);
    expect([times, seconds]).toEqual([4, 36]);
    expect(trainerLength(FIRST_TRAINER, 6).times).toBe(18);
  });

  it("rounds the time", () => {
    expect(aboutTime(3)).toEqual({ seconds: 10 });
    expect(aboutTime(56)).toEqual({ seconds: 60 });
    expect(aboutTime(144)).toEqual({ minutes: 2.5 });
    expect(aboutTime(645)).toEqual({ minutes: 11 });
  });

  it("labels as many stairs as there is room for", () => {
    const shown = (count: number) => Array.from({ length: count }, (_, k) => k).filter((k) => labelled(k, count, 9));
    expect(shown(9)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8]);
    expect(shown(12)).toEqual([0, 2, 4, 6, 8, 11]);
    expect(shown(291).length).toBeLessThanOrEqual(9);
    expect(shown(1)).toEqual([0]);
  });
});
