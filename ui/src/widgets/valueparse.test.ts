// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { VOLUME_MAX, VOLUME_MIN } from "../levels";
import { panValueText, parseGain, parsePan, parseVolume, volumeText } from "./valueparse";

describe("volume", () => {
  it("reads what people type", () => {
    expect(parseVolume("-3.5")).toBe(-3.5);
    expect(parseVolume("-3,5 dB")).toBe(-3.5);
    expect(parseVolume("−2")).toBe(-2);
    expect(parseVolume("+2")).toBe(2);
    expect(parseVolume("-inf")).toBe(VOLUME_MIN);
    expect(parseVolume("loud")).toBeNull();
  });

  it("clamps and rounds", () => {
    expect(parseVolume("20")).toBe(VOLUME_MAX);
    expect(parseVolume("-100")).toBe(VOLUME_MIN);
    expect(parseVolume("-1.26")).toBe(-1.3);
  });

  it("writes what it reads", () => {
    for (const db of [VOLUME_MIN, -80, -60, -12.5, 0, 3]) expect(parseVolume(volumeText(db))).toBe(db);
    expect(volumeText(VOLUME_MIN)).toBe("−∞");
  });
});

describe("gain", () => {
  it("reads, clamps and rounds", () => {
    expect(parseGain("3", 18)).toBe(3);
    expect(parseGain("-4,55 dB", 18)).toBe(-4.5);
    expect(parseGain("+20", 18)).toBe(18);
    expect(parseGain("-20", 18)).toBe(-18);
    expect(parseGain("-inf", 18)).toBeNull();
  });
});

describe("pan", () => {
  it("reads both sides in any order", () => {
    expect(parsePan("30 L")).toBe(-0.3);
    expect(parsePan("L30")).toBe(-0.3);
    expect(parsePan("45 right")).toBe(0.45);
    expect(parsePan("-30")).toBe(-0.3);
    expect(parsePan("+30")).toBe(0.3);
    expect(parsePan("centre")).toBe(0);
    expect(parsePan("150 R")).toBe(1);
    expect(parsePan("somewhere")).toBeNull();
  });

  it("writes what it reads", () => {
    for (const pan of [-1, -0.3, 0, 0.45, 1]) expect(parsePan(panValueText(pan))).toBe(pan);
    expect(panValueText(0.001)).toBe("0");
  });
});
