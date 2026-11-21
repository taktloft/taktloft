// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the automation panel knows about lanes: the shapes of the curves between points (a
// copy of `model::CurveShape::ease`, ADR 0008 decision 2; the same values are checked in
// Rust and in scripts/automation.mjs against ease-fixture.json), the JSON of
// `Engine::automation`, and the arithmetic of positions. No imports: node loads this file
// for the test.

export type Shape = "step" | "linear" | "exponential" | "sCurve";

/** In the order of the engine's table. */
export const SHAPES: readonly Shape[] = ["step", "linear", "exponential", "sCurve"];

const E4M1 = Math.expm1(4);

/** The share of the way from one value to the next at `u` (0 to 1) between two points. */
export function ease(shape: Shape, u: number): number {
  if (u <= 0) return 0;
  if (u >= 1) return 1;
  switch (shape) {
    case "step":
      return 0;
    case "linear":
      return u;
    case "exponential":
      return Math.expm1(4 * u) / E4M1;
    case "sCurve":
      return u * u * (3 - 2 * u);
  }
}

/** The value `u` of the way from `from` to `to`, in the lane's own unit. */
export function interpolate(shape: Shape, from: number, to: number, u: number): number {
  return from + (to - from) * ease(shape, u);
}

export type Rat = [number, number];

export interface LanePoint {
  id: string;
  /** The master bar's index. */
  bar: number;
  barId: string;
  /** Whole notes into the bar. */
  offset: Rat;
  value: number;
  shape: Shape;
}

export type LaneTarget = "masterVolume" | "trackVolume" | "trackPan";

export interface Lane {
  id: string;
  target: LaneTarget;
  /** The track's ID, null for the master. */
  track: string | null;
  trackIndex: number | null;
  unit: "dB" | "pan";
  min: number;
  max: number;
  points: LanePoint[];
}

export interface TempoPoint {
  id: string;
  bar: number;
  offset: Rat;
  beatsPerMinute: number;
  quartersPerMinute: number;
  beatUnit: Rat;
  ramp: boolean;
}

/** `Engine::automation`. */
export interface AutomationData {
  /** The length of each master bar in whole notes. */
  bars: Rat[];
  barIds: string[];
  /** The track IDs, by index. */
  tracks: string[];
  /** Each master bar's time signature: the denominator is the beat. */
  signatures: Rat[];
  tempo: TempoPoint[];
  lanes: Lane[];
}

/** The song's bars on a line of musical time (whole notes). */
export class Timeline {
  readonly starts: number[] = [];
  readonly lengths: number[] = [];
  /** The length of a beat in each bar, in whole notes. */
  readonly beats: number[] = [];
  readonly end: number;

  constructor(bars: readonly Rat[], signatures: readonly Rat[]) {
    let at = 0;
    bars.forEach(([n, d], i) => {
      this.starts.push(at);
      const length = n / d;
      this.lengths.push(length);
      this.beats.push(1 / (signatures[i]?.[1] ?? 4));
      at += length;
    });
    this.end = at;
  }

  get bars(): number {
    return this.starts.length;
  }

  /** Musical time of a place in a bar. */
  time(bar: number, offset: Rat): number {
    return (this.starts[bar] ?? this.end) + offset[0] / offset[1];
  }

  /** The place of a musical time: the bar and the offset into it, as a number. */
  place(time: number): { bar: number; offset: number } {
    let lo = 0;
    let hi = this.bars - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (this.starts[mid] <= time) lo = mid;
      else hi = mid - 1;
    }
    return { bar: lo, offset: time - this.starts[lo] };
  }

  /** The horizontal position of a time in bars: whole bars are one unit wide, whatever their
   *  length, and a place inside a bar is a share of it. */
  pos(time: number): number {
    const { bar, offset } = this.place(time);
    return bar + offset / this.lengths[bar];
  }

  /** The time at a horizontal position (the inverse of `pos`). */
  timeAt(pos: number): number {
    const bar = Math.min(Math.max(Math.floor(pos), 0), this.bars - 1);
    return this.starts[bar] + (pos - bar) * this.lengths[bar];
  }
}

function gcd(a: number, b: number): number {
  while (b) [a, b] = [b, a % b];
  return Math.abs(a);
}

/** A time within a bar as a fraction of whole notes, rounded to 1/1920 (like the tempo). */
export function rat(offset: number): Rat {
  const n = Math.max(Math.round(offset * 1920), 0);
  if (n === 0) return [0, 1];
  const g = gcd(n, 1920);
  return [n / g, 1920 / g];
}

/** A musical time as the place the engine wants: a bar index and an offset into it. */
export function toPlace(timeline: Timeline, time: number): { bar: number; offset: Rat } {
  let { bar, offset } = timeline.place(Math.min(Math.max(time, 0), timeline.end));
  const length = timeline.lengths[bar];
  if (offset >= length - 1e-9 && bar < timeline.bars - 1) {
    bar += 1;
    offset = 0;
  }
  return { bar, offset: rat(offset) };
}

/** The snap grids of the panel. */
export type Grid = "bar" | "beat" | "eighth" | "sixteenth" | "off";
export const GRIDS: readonly Grid[] = ["bar", "beat", "eighth", "sixteenth", "off"];

/** Rounds a musical time to the grid within its bar (at most the bar's end, which is the
 *  next bar's start, which `toPlace` turns into that bar's start). */
export function snap(timeline: Timeline, time: number, grid: Grid): number {
  if (grid === "off") return time;
  const { bar, offset } = timeline.place(time);
  const length = timeline.lengths[bar];
  const step = grid === "bar" ? length : grid === "beat" ? timeline.beats[bar] : grid === "eighth" ? 1 / 8 : 1 / 16;
  const snapped = Math.round(offset / step) * step;
  return timeline.starts[bar] + Math.min(snapped, length);
}

/** A point as the panel draws and compares it: where (musical time), what, and the curve to the next. */
export interface Knot {
  time: number;
  value: number;
  shape: Shape;
}

/** The value of a lane at a musical time, from its points in order (the first value holds
 *  before the first point, the last after the last). */
export function valueAt(points: readonly Knot[], time: number): number | null {
  if (points.length === 0) return null;
  let previous = points[0];
  if (time < previous.time) return previous.value;
  for (let i = 1; i < points.length; i++) {
    const next = points[i];
    if (time < next.time) {
      return interpolate(previous.shape, previous.value, next.value, (time - previous.time) / (next.time - previous.time));
    }
    previous = next;
  }
  return previous.value;
}

/** The polyline (points as "x,y" for an SVG path) of a lane: the real shapes, sampled in
 *  musical time. `x` maps a time to pixels, `y` a value. */
export function curvePath(points: readonly Knot[], x: (time: number) => number, y: (value: number) => number, end: number): string {
  if (points.length === 0) return "";
  const out: string[] = [`M0,${y(points[0].value)}`];
  for (let i = 0; i < points.length; i++) {
    const p = points[i];
    out.push(`L${x(p.time)},${y(p.value)}`);
    const next = points[i + 1];
    if (!next) break;
    if (p.shape === "step") {
      out.push(`L${x(next.time)},${y(p.value)}`);
    } else if (p.shape !== "linear") {
      const steps = 20;
      for (let k = 1; k < steps; k++) {
        const u = k / steps;
        out.push(`L${x(p.time + (next.time - p.time) * u)},${y(interpolate(p.shape, p.value, next.value, u))}`);
      }
    }
  }
  const last = points[points.length - 1];
  out.push(`L${x(end)},${y(last.value)}`);
  return out.join(" ");
}
