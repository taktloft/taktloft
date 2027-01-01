// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, test } from "vitest";
import { besidePlace, type Box, destination, type Origin } from "./replayplace";

const origin = (panel: string): Origin => ({
  panel,
  element: new WeakRef({} as HTMLElement),
  section: null,
  track: null,
  signature: "",
  index: 0,
  tab: panel === "inspector" ? "track" : null,
});

test("what is in the score is shown there, whatever panel changed it", () => {
  expect(destination({ kind: "addNotes" }, origin("drumgrid"))).toBeNull();
  expect(destination({ kind: "noteEffects" }, origin("inspector"))).toBeNull();
  expect(destination({ kind: "removeTrack" }, origin("inspector"))).toBeNull();
  expect(destination({ kind: "tempo" }, origin("inspector"))).toBeNull();
  expect(destination({ kind: "tempo" }, null)).toBeNull();
});

test("a setting is shown where it was made, else at home", () => {
  for (const panel of ["mixer", "overview", "headers", "inspector"]) {
    expect(destination({ kind: "volume" }, origin(panel))?.panel).toBe(panel);
  }
  expect(destination({ kind: "tempo" }, origin("automation"))?.panel).toBe("automation");
  expect(destination({ kind: "volume" }, null)).toEqual({ panel: "mixer", tab: null, origin: null });
  // Turned in the plugin's own window: what was in hand in Taktloft's has nothing to do with it.
  expect(destination({ kind: "knobs" }, origin("inspector"))).toEqual({ panel: "mixer", tab: null, origin: null });
  expect(destination({ kind: "capo" }, origin("score"))).toEqual({ panel: "inspector", tab: "track", origin: null });
});

const room = { width: 1000, height: 600 };
const box = (left: number, top: number, right: number, bottom: number): Box => ({ left, top, right, bottom });
const covers = (at: { left: number; top: number }, place: Box) =>
  at.left < place.right && at.left + 200 > place.left && at.top < place.bottom && at.top + 40 > place.top;

test("the tag is beside the place and inside the window", () => {
  expect(besidePlace(box(100, 100, 150, 120), 200, 40, room)).toEqual({ left: 100, top: 132 });
  for (const place of [
    box(900, 560, 960, 590), // the bottom right corner: above
    box(0, 0, 30, 590), // as high as the window: to the right
    box(960, 0, 1000, 600), // to the left
  ]) {
    const at = besidePlace(place, 200, 40, room);
    expect(covers(at, place)).toBe(false);
    expect(at.left).toBeGreaterThanOrEqual(0);
    expect(at.top).toBeGreaterThanOrEqual(0);
    expect(at.left + 200).toBeLessThanOrEqual(1000);
    expect(at.top + 40).toBeLessThanOrEqual(600);
  }
});

test("without a free spot it stays in the window", () => {
  const at = besidePlace(box(0, 0, 1000, 600), 200, 40, room);
  expect(at.top).toBeGreaterThanOrEqual(0);
  expect(at.top + 40).toBeLessThanOrEqual(600);
});
