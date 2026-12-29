// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { STYLE_DEFAULTS } from "../bridge/api";
import { changesTo, findSettings, keysOf, STYLE_GROUPS, STYLE_SUBJECTS, withDefaults } from "./stylesheet";

describe("the settings of page and style", () => {
  it("has every setting of the stylesheet exactly once", () => {
    const keys = STYLE_GROUPS.flatMap((group) => group.settings.flatMap(keysOf));
    expect([...keys].sort()).toEqual(Object.keys(STYLE_DEFAULTS).sort());
  });

  it("has settings for every subject", () => {
    for (const { id } of STYLE_SUBJECTS) expect(STYLE_GROUPS.some((group) => group.subject === id)).toBe(true);
  });

  it("finds settings by parts of their name, group and subject", () => {
    const keys = (query: string) => findSettings(query).flatMap((group) => group.settings.map((s) => s.key));
    expect(keys("bar numb")).toEqual(["sizeBarNumbers", "barNumbering"]);
    expect(keys("NUMB bar notation")).toEqual(["barNumbering"]);
    expect(keys("margins")).toEqual(["marginTop"]);
    expect(keys("nothing like it")).toEqual([]);
    expect(keys("  ")).toEqual([]);
  });
});

describe("the user's default", () => {
  it("is Taktloft's where the user has none", () => {
    expect(withDefaults(undefined)).toEqual(STYLE_DEFAULTS);
    expect(withDefaults("no json")).toEqual(STYLE_DEFAULTS);
    expect(withDefaults("null")).toEqual(STYLE_DEFAULTS);
  });

  it("keeps known settings of the right type", () => {
    const style = withDefaults(JSON.stringify({ paper: "letter", marginTop: "wide", later: 3 }));
    expect(style).toEqual({ ...STYLE_DEFAULTS, paper: "letter" });
  });

  it("says what has to change to get there", () => {
    const style = { ...STYLE_DEFAULTS, landscape: true, staffSize: 5 };
    expect(changesTo(style, STYLE_DEFAULTS)).toEqual({ landscape: false, staffSize: 7 });
    expect(changesTo(style, STYLE_DEFAULTS, ["staffSize", "paper"])).toEqual({ staffSize: 7 });
    expect(changesTo(STYLE_DEFAULTS, STYLE_DEFAULTS)).toEqual({});
  });
});
