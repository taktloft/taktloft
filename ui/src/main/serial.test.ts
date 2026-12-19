// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { createSerial } from "./serial";

/** A promise with its resolve function outside. */
function deferred<T = void>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => (resolve = done));
  return { promise, resolve };
}

describe("createSerial", () => {
  it("runs a task given while another runs after it, not alongside or never", async () => {
    const serial = createSerial();
    const log: string[] = [];
    const first = deferred();
    const a = serial.run(async () => {
      log.push("a start");
      await first.promise;
      log.push("a end");
      return 1;
    });
    const b = serial.run(async () => {
      log.push("b");
      return 2;
    });
    await new Promise((done) => setTimeout(done, 0));
    expect(log).toEqual(["a start"]);
    first.resolve();
    expect(await a).toBe(1);
    expect(await b).toBe(2);
    expect(log).toEqual(["a start", "a end", "b"]);
  });

  it("holds every task until it is ready", async () => {
    const ready = deferred();
    const serial = createSerial(ready.promise);
    let ran = false;
    const task = serial.run(async () => {
      ran = true;
    });
    await new Promise((done) => setTimeout(done, 0));
    expect(ran).toBe(false);
    ready.resolve();
    await task;
    expect(ran).toBe(true);
  });

  it("goes on after a task fails; the error goes to that task's caller", async () => {
    const serial = createSerial();
    const failing = serial.run(() => Promise.reject(new Error("no")));
    const next = serial.run(async () => "yes");
    await expect(failing).rejects.toThrow("no");
    expect(await next).toBe("yes");
  });

  it("keeps the order of many tasks", async () => {
    const serial = createSerial();
    const order: number[] = [];
    await Promise.all(
      [3, 1, 2, 0].map((wait, i) =>
        serial.run(async () => {
          await new Promise((done) => setTimeout(done, wait));
          order.push(i);
        }),
      ),
    );
    expect(order).toEqual([0, 1, 2, 3]);
  });
});
