// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Where hits land when they are moved, copied or repeated (issue #879), without the panel. A hit
// keeps its exact time where the beat it lands in can have it: a straight beat has straight
// times, a triplet beat those of its triplets, and a beat without other hits takes either. Else
// it goes to the nearest time the beat can have. Hits never merge: two on one place refuse the
// move.

import type { DrumGrid as Grid } from "../bridge/api";
import { type Change, type GridHit, onHit, pieceOf } from "./hits";
import { type BarLayout, type Lane, QUARTER, TICKS, straightOf, tickOf } from "./model";

/** A hit and where it goes: the lane, and the time through the song in ticks. */
export interface Landing {
  hit: GridHit;
  lane: Pick<Lane, "piece" | "add">;
  ticks: number;
}

/** The song's bars as the grid has them: their layouts, and where each starts in ticks. */
export interface Line {
  layouts: readonly BarLayout[];
  starts: readonly number[];
  /** The grid's step: 1/`step` of a whole note. */
  step: number;
}

const EPS = 1e-6;
const isWhole = (n: number) => Math.abs(n - Math.round(n)) < EPS;

/** Which hit it is: a voice has a sound once at a time. */
export const hitId = (h: GridHit) => `${h.bar}:${h.at[0] / h.at[1]}:${h.piece}:${h.voice}`;

/** The steps (1/d) a straight beat's times can have, the coarsest first. */
const STRAIGHT = [4, 8, 16, 32, 64, 128];
/** The triplet cells of a quarter, the coarsest first. */
const TRIPLET = [3, 6, 12, 24];
const straightStep = (offsets: readonly number[]) => STRAIGHT.find((d) => offsets.every((t) => isWhole((t * d) / TICKS)));
const tripletCells = (offsets: readonly number[], most = 24) => TRIPLET.find((n) => n <= most && offsets.every((t) => isWhole((t * n) / QUARTER)));
/** The triplet cells of the beat a hit comes from (0: it is a straight hit). */
const cellsOf = (h: GridHit) => (h.at[1] % 3 === 0 ? (tripletCells([tickOf(h) % QUARTER]) ?? 0) : 0);

/** How the beat `q` of a bar is written once `landing` is in it, next to `others` (hits that
 * stay): the step 1/d its times are counted in. */
function beatStep(grid: Grid, line: Line, bar: number, q: number, landing: readonly { hit: GridHit; offset: number }[], others: readonly number[]): number {
  const division = grid.bars[bar]?.division?.[q];
  const straight = Math.max(16, straightOf(line.step));
  const offsets = landing.map((l) => l.offset);
  const own = straightStep(offsets);
  // A bar in eighths has no triplet beats.
  if (division === undefined) return own ?? straight;
  const cells = line.layouts[bar]?.beats[q]?.division ?? 0;
  const most = Math.max(...landing.map((l) => cellsOf(l.hit)), division >= 3 ? division : 0, 3);
  const struck = others.some((t) => t > EPS);
  if (struck && (division >= 3 || straightStep(others) === undefined)) {
    // A triplet beat: finer cells only for hits that have them already.
    return 4 * Math.max(tripletCells([...others, ...offsets], most) ?? tripletCells(others) ?? 3, division >= 3 ? division : 3);
  }
  if (struck) return own ?? straight;
  if (own) return own;
  const triplet = tripletCells(offsets, most);
  if (triplet) return 4 * triplet;
  return cells >= 3 ? 4 * cells : straight;
}

/** The changes that take the hits to where they land, and (but for a copy) from where they were;
 * null if one would be outside the song or two would come together. A hit that is there already
 * is replaced. */
export function landingChanges(grid: Grid, line: Line, list: readonly Landing[], copy: boolean): Change[] | null {
  const leaving = new Set(copy ? [] : list.map((l) => hitId(l.hit)));
  const beats = new Map<string, { bar: number; q: number; landing: Array<Landing & { offset: number }>; others: number[]; there: GridHit[] }>();
  let bar = 0;
  for (const l of [...list].sort((a, b) => a.ticks - b.ticks)) {
    if (l.ticks < -EPS) return null;
    while (bar < line.layouts.length && l.ticks >= line.starts[bar]! + line.layouts[bar]!.ticks - EPS) bar++;
    if (bar >= line.layouts.length) return null;
    const at = l.ticks - line.starts[bar]!;
    const q = Math.floor((at + EPS) / QUARTER);
    const key = `${bar}:${q}`;
    let beat = beats.get(key);
    if (!beat) beats.set(key, (beat = { bar, q, landing: [], others: [], there: [] }));
    beat.landing.push({ ...l, offset: at - q * QUARTER });
  }
  for (const h of grid.hits) {
    if (leaving.has(hitId(h))) continue;
    const t = tickOf(h);
    const q = Math.floor((t + EPS) / QUARTER);
    const beat = beats.get(`${h.bar}:${q}`);
    beat?.others.push(t - q * QUARTER);
    beat?.there.push(h);
  }
  const clears: Change[] = copy ? [] : list.map((l) => ({ ...onHit(l.hit, {}), hit: null }));
  const sets: Change[] = [];
  const taken = new Map<string, Landing[]>();
  for (const { bar: k, q, landing, others, there } of beats.values()) {
    const d = beatStep(grid, line, k, q, landing, others);
    const size = TICKS / d;
    const last = Math.ceil((Math.min((q + 1) * QUARTER, line.layouts[k]!.ticks) - q * QUARTER) / size) - 1;
    for (const l of landing) {
      const cell = Math.max(0, Math.min(last, Math.floor(l.offset / size + 0.5 + EPS)));
      const index = (q * QUARTER) / size + cell;
      const place = `${k}:${index}:${d}:${pieceOf(l.lane)}`;
      const before = taken.get(place) ?? [];
      // The same sound at the same time in two voices stays two hits; others don't fit.
      if (before.some((b) => Math.abs(b.ticks - l.ticks) > EPS || b.hit.voice === l.hit.voice)) return null;
      taken.set(place, [...before, l]);
      const { bar: from, at, piece, voice } = l.hit;
      const own = pieceOf(l.lane) === piece || landing.some((o) => o !== l && pieceOf(o.lane) === pieceOf(l.lane) && Math.abs(o.ticks - l.ticks) < EPS);
      // On its own lane a hit keeps its voice; on another it goes where the track has that sound.
      if (own) {
        const lies = (h: GridHit) => h.piece === pieceOf(l.lane) && h.voice !== voice && Math.abs(tickOf(h) - index * size) < EPS;
        clears.push(...there.filter(lies).map((h) => ({ ...onHit(h, {}), hit: null })));
      }
      sets.push({ ...onHit(l.hit, {}), lane: l.lane, bar: k, step: [1, d], index, voice: own ? voice : undefined, existing: false, from: { bar: from, at, piece, voice } });
    }
  }
  return [...clears, ...sets];
}
