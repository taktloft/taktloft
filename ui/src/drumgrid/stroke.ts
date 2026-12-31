// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Which tiles a stroke in Paint mode takes (issue #912): the one it starts on, then in each lane
// those whose line (their left edge, where the diamond sits) it crosses. In a lane it passes
// without crossing a line it takes the tile it came in by, so a stroke straight down takes every
// lane. No screen here: points and lines are in px on the canvas.

import type { Spot } from "./model";

export interface Point {
  x: number;
  y: number;
}
/** What the stroke runs over. */
export interface Ground {
  /** The lines, from left to right, each with its tile (`at`, as in Spot); -1: the song's end. */
  lines: readonly { x: number; at: number }[];
  /** The lanes' upper edges, from top to bottom, and how high a lane is. */
  tops: readonly number[];
  height: number;
}

export function createStroke(ground: Ground, start: Spot, from: Point) {
  const { lines, tops, height } = ground;
  const key = (s: Spot) => `${s.row}:${s.at}`;
  const taken = new Map([[key(start), start]]);
  /** The line the pointer is right of. */
  let col = lines.findIndex((l) => l.at === start.at);
  // Within the tile that was pressed: on its edge, the pointer can be a fraction of a pixel beside it.
  // The whole stroke goes along by that.
  const inside = (v: number, low: number, high: number) => Math.max(low, Math.min(v, high - 0.01));
  let last: Point = {
    x: inside(from.x, lines[col]?.x ?? from.x, lines[col + 1]?.x ?? Infinity),
    y: inside(from.y, tops[start.row] ?? from.y, (tops[start.row] ?? from.y) + height),
  };
  const by = { x: last.x - from.x, y: last.y - from.y };
  let row = start.row;
  /** Which way the stroke came into the lane: 1 down, -1 up. */
  let came = 0;
  /** The tile it came in by, until it crosses a line there. */
  let loose: Spot | null = null;

  const take = (s: Spot) => {
    if (s.at >= 0 && !taken.has(key(s))) taken.set(key(s), s);
  };
  function cross(line: number, right: boolean): void {
    col = right ? line : line - 1;
    const at = lines[line]!.at;
    if (row < 0 || at < 0) return;
    loose = null;
    take({ row, at });
  }
  function change(edge: number, down: boolean): void {
    const way = down ? 1 : -1;
    // Out again on the side it came in: it only touched the lane.
    if (loose && way === came) take(loose);
    row = tops.findIndex((top) => (down ? top : top + height) === edge);
    came = way;
    const at = lines[col]?.at ?? -1;
    loose = row < 0 || at < 0 ? null : { row, at };
  }

  return {
    /** Goes on straight to `point`, however far that is. */
    move(point: Point): void {
      const to = { x: point.x + by.x, y: point.y + by.y };
      const { x, y } = last;
      const steps: { t: number; run: () => void }[] = [];
      const between = (a: number, b: number, at: number) => (a < b ? a < at && at <= b : b < at && at <= a);
      for (const edge of new Set(tops.flatMap((top) => [top, top + height]))) {
        if (between(y, to.y, edge)) steps.push({ t: (edge - y) / (to.y - y), run: () => change(edge, to.y > y) });
      }
      lines.forEach((l, k) => {
        if (between(x, to.x, l.x)) steps.push({ t: (l.x - x) / (to.x - x), run: () => cross(k, to.x > x) });
      });
      for (const step of steps.sort((a, b) => a.t - b.t)) step.run();
      last = to;
    },
    /** The tiles so far, the first one first. */
    tiles: (): Spot[] => (loose && !taken.has(key(loose)) ? [...taken.values(), loose] : [...taken.values()]),
  };
}
