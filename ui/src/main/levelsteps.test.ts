// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createLevelSteps, type LevelStep, REST_MS } from "./levelsteps";

let steps: LevelStep<string>[];
let made: ReturnType<typeof createLevelSteps<string>>;
const volume = { track: 1, field: "volume" } as const;

beforeEach(() => {
  vi.useFakeTimers();
  steps = [];
  made = createLevelSteps<string>(
    async (step) => void steps.push(step),
    () => void made.commit(),
  );
});
afterEach(() => vi.useRealTimers());

test("a drag is one step from the value it started at, however long it is held", async () => {
  made.pointer(true);
  made.moves(volume, 0, () => "mixer");
  made.moves(volume, -3, () => "other");
  await vi.advanceTimersByTimeAsync(10 * REST_MS);
  made.moves(volume, -6, () => "other");
  expect(steps).toEqual([]);
  made.pointer(false);
  await vi.advanceTimersByTimeAsync(REST_MS);
  expect(steps).toEqual([{ ...volume, before: 0, origin: "mixer" }]);
  await vi.advanceTimersByTimeAsync(10 * REST_MS);
  expect(steps.length).toBe(1);
});

test("keys pressed one after another are one step, after a rest another", async () => {
  made.moves(volume, 0, () => "a");
  await vi.advanceTimersByTimeAsync(REST_MS - 1);
  made.moves(volume, 1, () => "a");
  await vi.advanceTimersByTimeAsync(REST_MS - 1);
  expect(steps).toEqual([]);
  await vi.advanceTimersByTimeAsync(1);
  made.moves(volume, 2, () => "b");
  await vi.advanceTimersByTimeAsync(REST_MS);
  expect(steps.map((s) => [s.before, s.origin])).toEqual([[0, "a"], [2, "b"]]);
});

test("another control, and whatever else changes the song, end it at once", async () => {
  made.moves(volume, 0, () => "a");
  made.moves({ track: 1, field: "pan" }, 0.5, () => "b");
  made.moves({ track: 2, field: "pan" }, 0.1, () => "c");
  await made.commit();
  expect(steps.map((s) => [s.track, s.field, s.before])).toEqual([[1, "volume", 0], [1, "pan", 0.5], [2, "pan", 0.1]]);
  await made.commit();
  expect(steps.length).toBe(3);
});

test("a step that fails doesn't stop the next", async () => {
  let fail = true;
  const seen: number[] = [];
  const failing = createLevelSteps<null>(
    async (step) => {
      if (fail) throw new Error("gone");
      seen.push(step.before);
    },
    () => undefined,
  );
  failing.moves(volume, 1, () => null);
  await failing.commit();
  fail = false;
  failing.moves(volume, 2, () => null);
  await failing.commit();
  expect(seen).toEqual([2]);
});
