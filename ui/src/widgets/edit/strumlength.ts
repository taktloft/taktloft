// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// How long a strum takes (#367), in ticks of 960 a quarter note: the slider's places and the
// words for a length.

/** The longest strum: a quarter note. */
export const QUARTER = 960;
/** The shortest one the slider has. */
const SHORTEST = 10;
/** The slider's places, from 0. An even step in time per place would leave a millimetre for
 * all the short strums, so each place is the same factor longer than the one before. */
export const PLACES = 200;
/** Where the slider stands while a strum has its natural length: about what that is. */
const NATURAL = 38;

const NOTES = [4, 8, 16, 32, 64, 128, 256].map((value) => ({ value, ticks: (4 * QUARTER) / value }));

/** The slider's place for a length (null: natural), unrounded. */
export function placeOf(ticks: number | null): number {
  const within = Math.min(QUARTER, Math.max(SHORTEST, ticks ?? NATURAL));
  return (PLACES * Math.log(within / SHORTEST)) / Math.log(QUARTER / SHORTEST);
}

/** The length at a place. The place nearest to a note value has exactly that. */
export function ticksAt(place: number): number {
  const note = NOTES.find(({ ticks }) => Math.round(placeOf(ticks)) === place);
  return note?.ticks ?? Math.round(SHORTEST * (QUARTER / SHORTEST) ** (place / PLACES));
}

/** The note value nearest to a length ("1/32"), with "≈" when it isn't exactly that. */
export function noteValueOf(ticks: number): string {
  const distance = (note: { ticks: number }) => Math.abs(Math.log(note.ticks / Math.max(1, ticks)));
  const nearest = NOTES.reduce((a, b) => (distance(b) < distance(a) ? b : a));
  return `${nearest.ticks === ticks ? "" : "≈ "}1/${nearest.value}`;
}

/** A length in milliseconds at a tempo. */
export function milliseconds(ticks: number, quartersPerMinute: number): number {
  return Math.round((ticks / QUARTER) * (60000 / quartersPerMinute));
}
