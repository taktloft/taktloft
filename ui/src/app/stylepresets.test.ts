// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { STYLE_DEFAULTS } from "../bridge/api";
import { presetsFrom, sameName, type StylePreset, styleInUse, withoutPreset, withPreset } from "./stylepresets";

const preset = (name: string, change: Partial<StylePreset["style"]> = {}): StylePreset => ({ name, style: { ...STYLE_DEFAULTS, ...change } });
const names = (presets: readonly StylePreset[]) => presets.map((p) => p.name);

describe("stored presets", () => {
  it("come back as they were", () => {
    const presets = [preset("A5", { paper: "a5" }), preset("Large", { staffSize: 9 })];
    expect(presetsFrom(JSON.stringify(presets))).toEqual(presets);
  });

  it("are none where nothing or something else is stored", () => {
    for (const text of [null, "", "no json", "null", "{}", "3"]) expect(presetsFrom(text)).toEqual([]);
  });

  it("leave out what isn't a preset, and fill in settings they don't know", () => {
    const stored = [null, 3, { name: "", style: {} }, { name: "x" }, { name: "y", style: null }, { name: "Old", style: { paper: "a5", later: 1 } }, { name: "old", style: {} }];
    expect(presetsFrom(JSON.stringify(stored))).toEqual([preset("Old", { paper: "a5" })]);
  });
});

describe("the list of presets", () => {
  it("is by name, numbers by their value", () => {
    const list = ["Copy 10", "band", "Copy 2", "Äolsharfe"].reduce<StylePreset[]>((all, name) => withPreset(all, preset(name)), []);
    expect(names(list)).toEqual(["Äolsharfe", "band", "Copy 2", "Copy 10"]);
  });

  it("has a name once, whatever its capitals", () => {
    const list = withPreset([preset("Large print")], preset(" LARGE print ", { staffSize: 9 }));
    expect(list).toEqual([preset("LARGE print", { staffSize: 9 })]);
    expect(sameName("a", "b")).toBe(false);
  });

  it("loses only the one that is deleted", () => {
    expect(names(withoutPreset([preset("A"), preset("B")], "a"))).toEqual(["B"]);
  });
});

describe("the page and style in use", () => {
  const a5 = { ...STYLE_DEFAULTS, paper: "a5" as const };
  const named = [
    { id: "preset:A5", style: a5 },
    { id: "preset:Same", style: a5 },
    { id: "factory", style: STYLE_DEFAULTS },
  ];

  it("is the one with the same settings", () => {
    expect(styleInUse(a5, named, undefined)).toEqual({ id: "preset:A5", changed: false });
    expect(styleInUse(STYLE_DEFAULTS, named, "preset:A5")).toEqual({ id: "factory", changed: false });
  });

  it("is the one that was chosen, if two are the same", () => {
    expect(styleInUse(a5, named, "preset:Same")).toEqual({ id: "preset:Same", changed: false });
  });

  it("stays the last one after a change", () => {
    const changed = { ...a5, marginTop: 40 };
    expect(styleInUse(changed, named, "preset:A5")).toEqual({ id: "preset:A5", changed: true });
    expect(styleInUse(changed, named, undefined)).toBeNull();
    expect(styleInUse(changed, named, "preset:Deleted")).toBeNull();
  });
});
