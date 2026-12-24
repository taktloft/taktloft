// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, it, vi } from "vitest";
import { createLatest } from "./latest";

it("runs at once, then once more for everything asked meanwhile", async () => {
  vi.useFakeTimers();
  let value = 0;
  const seen: number[] = [];
  const ask = createLatest(async () => {
    seen.push(value);
    if (value === 1) throw new Error("the engine said no");
  }, 100);
  for (value = 1; value < 5; value++) ask();
  expect(seen).toEqual([1]);
  await vi.advanceTimersByTimeAsync(99);
  expect(seen).toEqual([1]);
  await vi.advanceTimersByTimeAsync(1);
  expect(seen).toEqual([1, 5]);
  await vi.advanceTimersByTimeAsync(500);
  expect(seen).toEqual([1, 5]);
  vi.useRealTimers();
});
