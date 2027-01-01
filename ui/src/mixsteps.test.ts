// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { InsertAction, InsertState } from "./bridge/transport";
import { createRoutingWriter, HOLD_MS } from "./mixsteps";

interface Values {
  a?: number;
  b?: number;
}

/** A host that keeps the routing and notes what it is asked; each answer takes a moment. */
function host() {
  let routing = "{}";
  const log: string[] = [];
  const later = () => new Promise<void>((done) => setTimeout(done, 5));
  const state = () => ({ routing }) as InsertState;
  const transport = {
    async inserts() {
      await later();
      return state();
    },
    async changeInsert(_: number, change: InsertAction) {
      await later();
      if (change.action !== "route") throw new Error(change.action);
      routing = change.routing;
      log.push((change.hold ? "hold " : "step ") + routing);
      return state();
    },
    async mixerStep(_: unknown, __: unknown, held?: boolean) {
      await later();
      log.push(held ? "rest" : "level");
      return 7;
    },
  };
  const moved: string[] = [];
  const writer = createRoutingWriter(
    transport,
    { run: (work) => work(), noted: () => undefined, moves: (key) => moved.push(key) },
    async (work) => void (await work()),
  );
  const set = (key: keyof Values, value: number) => (r: object) => void Object.assign(r, { [key]: value });
  return { writer, log, moved, set, undo: (to: string) => (routing = to) };
}

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test("changes at the same time don't lose each other", async () => {
  const { writer, log, set } = host();
  const both = Promise.all([writer.edit(set("a", 1)), writer.edit(set("b", 2))]);
  await vi.runAllTimersAsync();
  await both;
  expect(log).toEqual(['step {"a":1}', 'step {"a":1,"b":2}']);
});

test("a change starts from what the song has now, and writes nothing if nothing changes", async () => {
  const { writer, log, set, undo } = host();
  undo('{"b":5}');
  void writer.edit(set("a", 1));
  void writer.edit(set("a", 1));
  await vi.runAllTimersAsync();
  expect(log).toEqual(['step {"b":5,"a":1}']);
});

test("a fader that moves is written now and then, with its latest value", async () => {
  const { writer, log, moved, set } = host();
  const written = vi.fn();
  void writer.move("a", set("a", 1)).then(written);
  void writer.move("a", set("a", 2)).then(written);
  await vi.advanceTimersByTimeAsync(HOLD_MS - 1);
  expect(log).toEqual([]);
  await vi.runAllTimersAsync();
  expect(log).toEqual(['hold {"a":2}']);
  expect(written).toHaveBeenCalledTimes(2);
  expect(moved).toEqual(["a", "a"]);
});

test("a fader at rest is written before its step, and the next one's movement after it", async () => {
  const { writer, log, set } = host();
  void writer.move("a", set("a", 1));
  const step = writer.rested("a");
  void writer.move("b", set("b", 2));
  await vi.runAllTimersAsync();
  expect(await step).toBe(7);
  expect(log).toEqual(['hold {"a":1}', "rest", 'hold {"a":1,"b":2}']);
});
