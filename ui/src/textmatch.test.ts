// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { matchingTexts, splitAtMatch } from "./textmatch";

const texts = ["let ring", "with distortion", "clean", "distortion off", "a", "b", "c"].map((text) => ({ text, count: 1 }));
const found = (typed: string) => matchingTexts(texts, typed).map((t) => t.text);

describe("matchingTexts", () => {
  it("offers the most used while nothing is typed", () => {
    expect(found("")).toEqual(["let ring", "with distortion", "clean", "distortion off", "a"]);
  });

  it("puts what begins with the typed letters first", () => {
    expect(found("DIST")).toEqual(["distortion off", "with distortion"]);
  });

  it("doesn't offer what stands there already", () => {
    expect(found("clean ")).toEqual([]);
  });
});

describe("splitAtMatch", () => {
  it("cuts out what is typed", () => {
    expect(splitAtMatch("With distortion", "dis")).toEqual(["With ", "dis", "tortion"]);
    expect(splitAtMatch("clean", "")).toEqual(["clean", "", ""]);
    expect(splitAtMatch("clean", "x")).toEqual(["clean", "", ""]);
  });
});
