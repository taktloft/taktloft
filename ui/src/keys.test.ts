// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { digitKey, keyProblem, matchesKey, recordKey } from "./keys";

/** A key event: what the key types, which key it is, and the modifiers ("CSA"). */
const event = (key: string, code: string, modifiers = ""): KeyboardEvent =>
  ({
    key,
    code,
    ctrlKey: modifiers.includes("C"),
    shiftKey: modifiers.includes("S"),
    altKey: modifiers.includes("A"),
    metaKey: false,
    getModifierState: () => false,
  }) as unknown as KeyboardEvent;

describe("Alt with a digit (#238)", () => {
  it("is a shortcut, with a letter or sign it isn't", () => {
    expect(keyProblem("Alt+Digit1")).toBeNull();
    expect(keyProblem("Alt+1")).toBe("altCharacter");
    expect(keyProblem("Alt+L")).toBe("altCharacter");
    expect(keyProblem("Ctrl+Alt+Digit1")).toBe("altGr");
  });

  it("is known by the key's place, whatever it types", () => {
    for (const typed of ["1", "¡", "&"]) expect(matchesKey(event(typed, "Digit1", "A"), "Alt+Digit1")).toBe(true);
    expect(matchesKey(event("1", "Digit1"), "Alt+Digit1")).toBe(false);
    expect(matchesKey(event("1", "Digit1", "CA"), "Alt+Digit1")).toBe(false);
    expect(matchesKey(event("2", "Digit2", "A"), "Alt+Digit1")).toBe(false);
  });

  it("isn't the number pad, which types character codes with Alt", () => {
    expect(digitKey(event("1", "Numpad1", "A"))).toBeUndefined();
    expect(digitKey(event("1", "Numpad1", "C"))).toBe("Digit1");
    expect(recordKey(event("1", "Numpad1", "A"))).toEqual({ problem: "altCharacter" });
  });

  it("can be recorded", () => {
    expect(recordKey(event("¡", "Digit1", "A"))).toEqual({ spec: "Alt+Digit1" });
    expect(recordKey(event("&", "Digit1", "C"))).toEqual({ spec: "Ctrl+Digit1" });
    expect(recordKey(event("1", "Digit1"))).toEqual({ spec: "1" });
    expect(recordKey(event("l", "KeyL", "A"))).toEqual({ problem: "altCharacter" });
  });
});
