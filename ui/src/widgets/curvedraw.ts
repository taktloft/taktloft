// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What a gesture on a curve in the score makes of the curve's points. It is worked out twice: from
// the points shown, for the preview, and from those the song has, for what is written (#908).

import type { UiPoint } from "./curvepoints";
import type { Shape } from "../bridge/automation";
import type { Knot } from "./curve";

export interface Gesture {
  /** The tool: "pen", "erase", a shape, or a wave. */
  mode: string;
  /** A switch: its values are 0 and 1. */
  binary: boolean;
  /** How often a wave repeats. */
  cycles: number;
  /** The point that is dragged; none: the gesture draws. */
  point?: UiPoint | undefined;
  start: Knot;
  end: Knot;
}
/** A value as a height from 0 to 1, and back. */
export interface Scale {
  pos(value: number): number;
  from(height: number): number;
}

const NEAR = 1 / 1920;

/** The point of `points` that `shown` is: by its ID, or by its time if the song hadn't given it one
 * yet; undefined: it is gone. */
export function same(points: readonly UiPoint[], shown: UiPoint): UiPoint | undefined {
  return points.find((p) => (shown.id ? p.id === shown.id : Math.abs(p.time - shown.time) <= NEAR));
}

/** `points` in order, one at a time each (the later one in the list). */
export function tidy(points: readonly UiPoint[]): UiPoint[] {
  const unique = new Map(points.map((p) => [Math.round(p.time * 1920), p] as const));
  return [...unique.values()].sort((a, b) => a.time - b.time);
}

/** The points after the gesture; null: its point is gone. */
export function drawn(points: readonly UiPoint[], g: Gesture, scale: Scale): UiPoint[] | null {
  const { mode, end } = g;
  const fresh = ({ time, value, shape }: Knot): UiPoint => ({ id: "", time, value, shape });
  if (g.point || mode === "pen") {
    const old = g.point && same(points, g.point);
    if (g.point && !old) return null;
    const next = points.filter((p) => p !== old && Math.abs(p.time - end.time) > NEAR);
    next.push(old ? { ...old, time: end.time, value: end.value } : fresh(end));
    return next.sort((a, b) => a.time - b.time);
  }
  const [a, b] = g.start.time <= end.time ? [g.start, end] : [end, g.start];
  const next = points.filter((p) => p.time < a.time || p.time > b.time);
  const width = b.time - a.time;
  if (mode === "erase") return next;
  if (g.binary && mode === "square") {
    const n = g.cycles * 2;
    for (let j = 0; j <= n; ++j) next.push(fresh({ time: a.time + (j / n) * width, value: j % 2 ? b.value : a.value, shape: "step" }));
  } else if (["step", "linear", "exponential", "sCurve"].includes(mode)) next.push(fresh({ ...a, shape: mode as Shape }), fresh(b));
  else {
    const n = mode === "log" ? 32 : g.cycles * 32;
    for (let j = 0; j <= n; j++) {
      const u = j / n;
      next.push(fresh({
        time: a.time + u * width,
        value: scale.from(Math.max(0, Math.min(1, scale.pos(a.value) + (scale.pos(b.value) - scale.pos(a.value)) * wave(mode, u, u * g.cycles)))),
        shape: mode === "square" || (mode === "saw" && j % 32 === 31) ? "step" : "linear",
      }));
    }
  }
  return next.sort((p, q) => p.time - q.time);
}

/** How far a wave is from its start to its end value, `u` of its way along, `z` in cycles. */
function wave(mode: string, u: number, z: number): number {
  const f = z % 1;
  if (mode === "log") return Math.log1p(u * Math.expm1(4)) / 4;
  if (mode === "sin") return (1 - Math.cos(z * 2 * Math.PI)) / 2;
  if (mode === "triangle") return 1 - Math.abs(2 * f - 1);
  if (mode === "square") return f < 0.5 ? 0 : 1;
  return f;
}
