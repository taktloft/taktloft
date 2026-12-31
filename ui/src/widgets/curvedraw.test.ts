// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, test } from "vitest";
import type { UiPoint } from "./curvepoints";
import { drawn, type Gesture, same, tidy } from "./curvedraw";

const at = (id: string, time: number, value: number, shape: UiPoint["shape"] = "linear"): UiPoint => ({ id, time, value, shape });
const points = [at("a", 0, 0), at("b", 1, 0.5, "sCurve"), at("c", 2, 1)];
const scale = { pos: (v: number) => v, from: (h: number) => h };
const draw = (g: Partial<Gesture>, list = points) =>
  drawn(list, { mode: "pen", binary: false, cycles: 1, start: at("", 0.5, 0), end: at("", 1.5, 1), ...g }, scale);
const short = (list: UiPoint[] | null) => list?.map((p) => `${p.id}@${p.time}=${p.value} ${p.shape}`);

test("the pen adds a point, or takes the place of the one there", () => {
  expect(short(draw({}))).toEqual(["a@0=0 linear", "b@1=0.5 sCurve", "@1.5=1 linear", "c@2=1 linear"]);
  expect(short(draw({ end: at("", 1, 0.2) }))).toEqual(["a@0=0 linear", "@1=0.2 linear", "c@2=1 linear"]);
});

test("a dragged point goes where the pointer is and keeps its ID and shape; one that is gone stays so", () => {
  const point = at("b", 0.7, 0.1);
  expect(short(draw({ point, end: at("", 3, 0.2) }))).toEqual(["a@0=0 linear", "c@2=1 linear", "b@3=0.2 sCurve"]);
  expect(draw({ point: at("gone", 1, 0.5) })).toBeNull();
  // One the song has not answered for yet is found by its time.
  expect(same(points, at("", 2, 0))?.id).toBe("c");
  expect(same(points, at("", 1.5, 0))).toBeUndefined();
});

test("a stroke replaces what is between its ends, in either direction", () => {
  const line = ["a@0=0 linear", "@0.5=0 exponential", "@1.5=1 linear", "c@2=1 linear"];
  expect(short(draw({ mode: "exponential" }))).toEqual(line);
  expect(short(draw({ mode: "exponential", start: at("", 1.5, 1), end: at("", 0.5, 0) }))).toEqual(line);
  expect(short(draw({ mode: "erase" }))).toEqual(["a@0=0 linear", "c@2=1 linear"]);
  const saw = draw({ mode: "saw" })!;
  expect(saw).toHaveLength(35);
  expect(saw[17]).toMatchObject({ time: 1, value: 0.5 });
  expect(short(draw({ mode: "square", binary: true }))).toEqual(["a@0=0 linear", "@0.5=0 step", "@1=1 step", "@1.5=0 step", "c@2=1 linear"]);
});

test("tidy keeps one point a time, the later one of the list", () => {
  expect(short(tidy([at("c", 2, 1), at("a", 0, 0), at("b", 2, 0.5)]))).toEqual(["a@0=0 linear", "b@2=0.5 linear"]);
});
