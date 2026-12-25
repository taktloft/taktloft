// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import type { SessionState } from "../bridge/songs";
import { ownZoom, refittedZoom, songPlace, songView, stillFitted, viewAfter } from "./songdata";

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

  it("fits the pages again until the user zooms", () => {
    const view = songView({ view: { mode: "pages", fitted: { zoom: 0.8, before: 1, what: "width" } } });
    expect(stillFitted(view, 0.8)).toEqual({ zoom: 0.8, before: 1, what: "width" });
    expect(stillFitted(view, 0.9)).toBeNull();
    // Pages the arrangement made smaller don't get larger than the user had them.
    expect(refittedZoom({ zoom: 0.8, before: 1 }, 0.6)).toBe(0.6);
    expect(refittedZoom({ zoom: 0.8, before: 1 }, 1.4)).toBe(1);
    expect(refittedZoom({ zoom: 0.8, before: 1, what: "page" }, 1.4)).toBe(1.4);
  });

  it("keeps the last view that wasn't the horizontal line for V", () => {
    const grid = viewAfter({ mode: "horizontal", last: "page" }, "grid");
    expect(grid).toEqual({ mode: "grid", last: "grid" });
    expect(viewAfter(grid, "horizontal")).toEqual({ mode: "horizontal", last: "grid" });
  });
});

describe("where a song was left", () => {
  const cursor = { staff: "1-2", bar: "1-3", beat: null, voice: 0, string: 2 };
  const place = { x: 120.5, y: 3, cursor, tracks: [0, 2] };
  const state = (data: Record<string, unknown>, view: unknown = null) => ({ song: {}, view, data }) as unknown as SessionState;

  it("is the start for a song nothing is known about", () => {
    expect(songPlace(null)).toBeNull();
    expect(songPlace(state({}))).toBeNull();
  });

  it("is the open song's, else the one remembered with the file", () => {
    expect(songPlace(state({ place }))).toEqual(place);
    const open = { mode: "page", zoom: 1, x: 1, y: 2, cursor: null, tracks: null };
    expect(songPlace(state({ place }, open))).toEqual(open);
  });

  it("ignores what it doesn't know", () => {
    expect(songPlace(state({ place: "bar 7" }))).toBeNull();
    expect(songPlace(state({ place: { ...place, x: "far" } }))).toBeNull();
    expect(songPlace(state({ place: { ...place, cursor: { ...cursor, bar: 3 }, tracks: [1, "2"] } }))).toEqual({ ...place, cursor: null, tracks: null });
  });
});
