// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { inputOptions, inputValue, parseInput } from "./audioinput";

const STATE = {
  devices: [
    { id: "m", name: "Microphone", channels: 1 },
    { id: "u", name: "USB interface", channels: 2 },
  ],
  default: "Microphone",
};
const labels = (state: typeof STATE | null, chosen: string) => inputOptions(state, chosen).map((o) => o.label());

describe("the inputs to choose from", () => {
  it("has every socket of an interface, and none and the default first", () => {
    expect(labels(STATE, "system")).toEqual(["No input", "System default (Microphone)", "Microphone", "USB interface, input 1", "USB interface, input 2"]);
  });

  it("keeps the chosen one that isn't connected", () => {
    const gone = inputValue({ id: "x", name: "Box", channel: 3 });
    expect(labels(STATE, gone).at(-1)).toBe("Box, input 4 (not connected)");
    // Before the devices are known nothing is missing.
    expect(labels(null, gone)).toEqual(["No input", "System default", "Box, input 4"]);
    const there = inputValue({ id: "u", name: "USB interface", channel: 1 });
    expect(labels(STATE, there)).toHaveLength(5);
  });

  it("reads back what it stores, and nothing else", () => {
    const input = { id: "a", name: "A, b", channel: null };
    expect(parseInput(inputValue(input))).toEqual(input);
    for (const value of ["system", "none", "", "[]", "[1,2]", "{"]) expect(parseInput(value)).toBeNull();
    expect(parseInput('["a","b",-1]')?.channel).toBeNull();
  });
});
