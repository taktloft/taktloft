// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { choicesFrom, pagesFrom, paperName, sheets } from "./choices";

const FORMATS = ["print", "pdf", "audio"];

describe("remembered choices", () => {
  it("are all tracks in one file without any", () => {
    expect(choicesFrom(undefined, FORMATS, "print")).toEqual({ format: "print", without: [], files: "one", options: {} });
  });
  it("come back as they were", () => {
    const kept = { format: "pdf", without: ["7:1"], files: "both", options: { audio: { format: "mp3" } } };
    expect(choicesFrom(JSON.parse(JSON.stringify(kept)), FORMATS, "print")).toEqual(kept);
  });
  it("fall back where another version wrote something else", () => {
    const kept = { format: "scroll", without: [3, "7:1"], files: "zip", options: [1] };
    expect(choicesFrom(kept, FORMATS, "print")).toEqual({ format: "print", without: ["7:1"], files: "one", options: {} });
    expect(choicesFrom("x", FORMATS, "pdf").format).toBe("pdf");
  });
});

describe("what comes out", () => {
  const names = ["Guitar", "Bass", "Drums"];
  it("is one score of all tracks", () => {
    expect(sheets(names, [0, 1, 2], "one")).toEqual([{ part: null, tracks: null }]);
    expect(sheets(names, [0, 2], "one")).toEqual([{ part: null, tracks: [0, 2] }]);
  });
  it("is a part per track, after the score with both", () => {
    expect(sheets(names, [0, 2], "parts").map((s) => s.part)).toEqual(["Guitar", "Drums"]);
    expect(sheets(names, [0, 1, 2], "both").map((s) => s.tracks)).toEqual([null, [0], [1], [2]]);
  });
  it("is one part for one track, however it is asked for", () => {
    for (const files of ["one", "parts", "both"] as const) expect(sheets(names, [1], files)).toEqual([{ part: "Bass", tracks: [1] }]);
  });
  it("is the whole song if that has one track", () => {
    expect(sheets(["Guitar"], [0], "both")).toEqual([{ part: null, tracks: null }]);
  });
  it("is nothing without tracks", () => {
    expect(sheets(names, [], "both")).toEqual([]);
  });
});

describe("a choice of pages", () => {
  it("takes pages and ranges", () => {
    expect(pagesFrom("1-3, 5", 6)).toEqual([1, 2, 3, 5]);
    expect(pagesFrom("5; 2–3,3", 6)).toEqual([2, 3, 5]);
    expect(pagesFrom("4-", 6)).toEqual([4, 5, 6]);
    expect(pagesFrom("-2", 6)).toEqual([1, 2]);
  });
  it("refuses what isn't one", () => {
    for (const text of ["", " , ", "x", "0", "7", "3-1", "1-7", "-", "1 2", "1.5"]) expect(pagesFrom(text, 6), text).toBeNull();
  });
});

describe("the paper's name", () => {
  it("goes by the size, upright or not", () => {
    expect(paperName(210, 297)).toBe("A4");
    expect(paperName(279.4, 215.9)).toBe("Letter");
    expect(paperName(200, 200)).toBeNull();
  });
});
