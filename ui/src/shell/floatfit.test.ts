// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, test } from "vitest";
import { fitFloat } from "./floatfit";

const size = { width: 680, height: 550 };

test("a panel with room around it stays where it is", () => {
  expect(fitFloat({ left: 300, top: 100 }, size, { width: 1400, height: 800 })).toEqual({ left: 300, top: 100, ...size });
});

test("one past an edge moves in and keeps its size", () => {
  expect(fitFloat({ left: 300, top: 100 }, size, { width: 700, height: 600 })).toEqual({ left: 20, top: 50, ...size });
  expect(fitFloat({ left: -40, top: -10 }, size, { width: 700, height: 600 })).toEqual({ left: 0, top: 0, ...size });
});

test("one larger than the room fills it", () => {
  expect(fitFloat({ left: 300, top: 100 }, size, { width: 500, height: 400 })).toEqual({ left: 0, top: 0, width: 500, height: 400 });
});
