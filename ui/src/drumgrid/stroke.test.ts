// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { createStroke, type Point } from "./stroke";

// Eight tiles of 80 px, then the song's end; lanes of 20 px, with a group's band before the fourth.
const ground = { lines: [0, 1, 2, 3, 4, 5, 6, 7, -1].map((at, k) => ({ x: k * 80, at })), tops: [0, 20, 40, 70, 90], height: 20 };
const rowAt = (y: number) => ground.tops.findIndex((top) => y >= top && y < top + 20);
/** The tiles of a stroke through these points, as "lane:tile". */
function stroke(...points: [number, number][]) {
  const [first, ...rest] = points.map(([x, y]): Point => ({ x, y }));
  const s = createStroke(ground, { row: rowAt(first!.y), at: Math.floor(first!.x / 80) }, first!);
  for (const p of rest) s.move(p);
  return s.tiles().map((t) => `${t.row}:${t.at}`).sort().join(" ");
}

describe("a stroke in Paint", () => {
  it("takes the tile it starts on, wherever in it that is", () => {
    expect(stroke([150, 10])).toBe("0:1");
    expect(stroke([150, 10], [100, 15])).toBe("0:1");
  });
  it("takes one tile a line on a diagonal, not the one before it too", () => {
    // Crosses the lines at 160, 240 and 320, each in another lane.
    expect(stroke([90, 2], [330, 59])).toBe("0:1 0:2 1:3 2:4");
    expect(stroke([90, 10], [170, 30], [250, 50])).toBe("0:1 1:2 2:3");
  });
  it("does so in every direction", () => {
    // The same path backwards, then both mirrored at the lane in the middle.
    expect(stroke([330, 59], [90, 2])).toBe("0:2 1:3 2:4");
    expect(stroke([90, 58], [330, 1])).toBe("0:4 1:3 2:1 2:2");
    expect(stroke([330, 1], [90, 58])).toBe("0:4 1:3 2:2");
  });
  it("starts in the tile that was pressed, also right on its edge", () => {
    // The press belongs to lane 1, tile 2; the pointer is a fraction above and left of it.
    const s = createStroke(ground, { row: 1, at: 2 }, { x: 159.7, y: 19.6 });
    s.move({ x: 159.7, y: 50 });
    expect(s.tiles().map((t) => `${t.row}:${t.at}`)).toEqual(["1:2", "2:2"]);
    const up = createStroke(ground, { row: 1, at: 1 }, { x: 160.3, y: 40.4 });
    up.move({ x: 159.8, y: 5 });
    expect(up.tiles().map((t) => `${t.row}:${t.at}`)).toEqual(["1:1", "0:1"]);
  });
  it("takes the tiles whose line it crosses, to the right and to the left", () => {
    expect(stroke([10, 10], [170, 10])).toBe("0:0 0:1 0:2");
    // The line of tile 1 is not reached.
    expect(stroke([250, 10], [100, 10])).toBe("0:2 0:3");
    expect(stroke([250, 10], [70, 10])).toBe("0:1 0:2 0:3");
  });
  it("takes every lane straight up or down, across a band", () => {
    expect(stroke([100, 10], [100, 95])).toBe("0:1 1:1 2:1 3:1 4:1");
    expect(stroke([100, 95], [100, 10])).toBe("0:1 1:1 2:1 3:1 4:1");
  });
  it("skips no lane on a steep diagonal", () => {
    expect(stroke([100, 10], [170, 95])).toBe("0:1 1:1 2:1 3:2 4:2");
  });
  it("moves the hit of a lane to the line it crosses there", () => {
    expect(stroke([100, 10], [100, 30])).toBe("0:1 1:1");
    expect(stroke([100, 10], [100, 30], [170, 30])).toBe("0:1 1:2");
  });
  it("leaves out a lane it only touched, and crossings between the lanes", () => {
    expect(stroke([100, 15], [120, 22], [140, 15], [170, 15])).toBe("0:1 0:2");
    expect(stroke([100, 55], [100, 65], [170, 65], [170, 75])).toBe("2:1 3:2");
  });
  it("takes nothing past the song's end", () => {
    expect(stroke([600, 10], [700, 10], [700, 30])).toBe("0:7");
    expect(stroke([600, 10], [700, 10], [700, 30], [500, 30])).toBe("0:7 1:7");
  });
  it("is the same in one move as in many", () => {
    for (const [a, b] of [[[90, 2], [500, 99]], [[610, 95], [20, 3]], [[30, 92], [420, 8]]] as const) {
      const steps = Array.from({ length: 98 }, (_, k): [number, number] => [a[0] + ((b[0] - a[0]) * k) / 97, a[1] + ((b[1] - a[1]) * k) / 97]);
      expect(stroke(...steps)).toBe(stroke([a[0], a[1]], [b[0], b[1]]));
    }
  });
});
