// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the tuner's panel shows, without the panel: how far a string is off, in words and as a
// place on its bar.

import { noteName } from "../widgets/edit/tunings";

/** The strings of a guitar in standard tuning, for a song without a stringed instrument. */
export const GUITAR: readonly number[] = [40, 45, 50, 55, 59, 64];

/** Within this many cents a string is in tune. */
export const IN_TUNE = 5;
/** The ends of the bar are this many cents off. */
export const RANGE = 50;

/** Up: the string is too low and has to be tuned up. */
export type Turn = "ok" | "up" | "down";

export interface Deviation {
  /** Whole cents with their sign: `+21`, `−14`, `0`. */
  text: string;
  turn: Turn;
  /** Where on the bar, in percent from its left end. */
  place: number;
}

export function deviation(cents: number): Deviation {
  const whole = Math.round(cents);
  const text = whole > 0 ? `+${whole}` : whole < 0 ? `−${-whole}` : "0";
  const place = 50 + (50 * Math.max(-RANGE, Math.min(RANGE, cents))) / RANGE;
  return { text, turn: Math.abs(whole) <= IN_TUNE ? "ok" : whole < 0 ? "up" : "down", place };
}

/** `F♯1` in two parts: the note's name and its octave. */
export function nameParts(midi: number): { name: string; octave: string } {
  const [, name = "", octave = ""] = /^(\D+?)(-?\d+)$/.exec(noteName(midi)) ?? [];
  return { name, octave };
}

/** How much of the level's bar is filled, in percent: 60 dB of it. */
export const levelPercent = (level: number): number => (level <= 0 ? 0 : Math.max(0, Math.min(100, 100 + (20 * Math.log10(level) * 100) / 60)));
