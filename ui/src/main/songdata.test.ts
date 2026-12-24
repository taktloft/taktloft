// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { ownZoom, songView, viewAfter } from "./songdata";

describe("the view a song remembers", () => {
  it("is the horizontal line for a song nothing is known about", () => {
    expect(songView({})).toEqual({ mode: "horizontal", last: "page" });
  });

  it("is the remembered one, also over what the open song had", () => {
    expect(songView({ view: { mode: "grid", last: "grid" } }, "page")).toEqual({ mode: "grid", last: "grid" });
    expect(songView({ view: { mode: "horizontal", last: "spread" } })).toEqual({ mode: "horizontal", last: "spread" });
  });

  it("is the open song's where nothing is remembered", () => {
    expect(songView({}, "page")).toEqual({ mode: "page", last: "page" });
  });

  it("ignores what it doesn't know", () => {
    expect(songView({ view: { mode: "scroll3d", last: 7 } })).toEqual({ mode: "horizontal", last: "page" });
    expect(songView({ view: "page" })).toEqual({ mode: "horizontal", last: "page" });
    expect(songView({ view: { mode: "horizontal", last: "horizontal" } })).toEqual({ mode: "horizontal", last: "page" });
  });

  it("goes back to the zoom before the pages were fitted, unless the user zoomed", () => {
    const fitted = { zoom: 0.5, before: 1.25 };
    const view = songView({ view: { mode: "grid", last: "grid", fitted } });
    expect(view).toEqual({ mode: "grid", last: "grid", fitted });
    expect(ownZoom(view, 0.5)).toBe(1.25);
    expect(ownZoom(view, 0.625)).toBe(0.625);
    expect(ownZoom(songView({}), 0.5)).toBe(0.5);
    expect(songView({ view: { mode: "grid", fitted: { zoom: "small", before: 1 } } })).toEqual({ mode: "grid", last: "grid" });
  });

  it("keeps the last view that wasn't the horizontal line for V", () => {
    const grid = viewAfter({ mode: "horizontal", last: "page" }, "grid");
    expect(grid).toEqual({ mode: "grid", last: "grid" });
    expect(viewAfter(grid, "horizontal")).toEqual({ mode: "horizontal", last: "grid" });
  });
});
