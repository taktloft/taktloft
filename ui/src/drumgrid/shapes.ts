// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The shapes a selection's velocities can get (issue #888), without the panel: ramps, accents on
// the beats, slight variation. They change hits that are there, and never add or clear one.

import { DYNAMIC_NAMES, type DynamicName } from "../bridge/api";
import { type Change, type GridHit, louder, onHit } from "./hits";
import { TICKS, tickOf } from "./model";

export type Shape = "up" | "down" | "beats" | "vary";

/** A ramp over hits that are (nearly) equally loud goes over this many levels. */
const SPAN = 4;

/** The length of a bar's beat in ticks: a dotted one in 6/8 and the like, a quarter in 7/8. */
export function beatOf([count, unit]: readonly [number, number]): number {
  const pulse = TICKS / unit;
  if (unit < 8) return pulse;
  return count % 3 === 0 ? 3 * pulse : TICKS / 4;
}

/** The levels a ramp goes between: the softest and the loudest of the hits; if those are nearly
 * the same, `SPAN` levels around them. */
function range(hits: readonly GridHit[]): [number, number] {
  const levels = hits.map((h) => DYNAMIC_NAMES.indexOf(h.dynamic));
  const [low, high] = [Math.min(...levels), Math.max(...levels)];
  if (high - low >= SPAN - 1) return [low, high];
  const from = Math.max(0, Math.min(DYNAMIC_NAMES.length - 1 - SPAN, Math.round((low + high - SPAN) / 2)));
  return [from, from + SPAN];
}

/** The changes that give `hits` (each with its time through the song, `ticks`) a shape.
 * `random`: 0 to 1, as Math.random. */
export function shapeChanges(
  shape: Shape,
  hits: ReadonlyArray<GridHit & { ticks: number }>,
  signature: (bar: number) => readonly [number, number],
  random: () => number,
): Change[] {
  const changes: Change[] = [];
  const set = (h: GridHit, dynamic: DynamicName, accent = h.accent, ghost = h.ghost) => {
    if (dynamic !== h.dynamic || accent !== h.accent || ghost !== h.ghost) changes.push(onHit(h, { dynamic, accent, ghost }));
  };
  if (shape === "up" || shape === "down") {
    const times = hits.map((h) => h.ticks);
    const [first, last] = [Math.min(...times), Math.max(...times)];
    if (!(last > first)) return [];
    const [low, high] = range(hits);
    for (const h of hits) {
      const along = (h.ticks - first) / (last - first);
      set(h, DYNAMIC_NAMES[Math.round(low + (high - low) * (shape === "up" ? along : 1 - along))]!);
    }
  } else if (shape === "beats") {
    const forte = DYNAMIC_NAMES.indexOf("f");
    for (const h of hits) {
      const t = tickOf(h) / beatOf(signature(h.bar));
      if (Math.abs(t - Math.round(t)) < 1e-6) set(h, DYNAMIC_NAMES[Math.max(forte, DYNAMIC_NAMES.indexOf(h.dynamic))]!, true, false);
    }
  } else {
    // A level softer or louder, or as it was; at least one hit changes.
    for (const h of hits) set(h, louder(h.dynamic, Math.floor(random() * 3) - 1));
    const h = hits[0];
    if (h && changes.length === 0) set(h, louder(h.dynamic, h.dynamic === "ppp" ? 1 : -1));
  }
  return changes;
}
