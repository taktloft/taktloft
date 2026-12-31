// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { expect, test } from "vitest";
import type { AutomationData } from "../bridge/automation";
import { changeOf } from "./curvepoints";

const song = {
  revision: 7,
  bars: [[1, 1], [3, 4], [1, 1]],
  barIds: ["a", "b", "c"],
  tracks: ["t0", "t1"],
  signatures: [[4, 4], [3, 4], [4, 4]],
  tempo: [
    { id: "x", bar: 0, offset: [0, 1], beatsPerMinute: 120, quartersPerMinute: 120, beatUnit: [1, 4], ramp: false },
    { id: "y", bar: 1, offset: [1, 4], beatsPerMinute: 60, quartersPerMinute: 90, beatUnit: [3, 8], ramp: false },
  ],
  lanes: [{
    id: "l", target: "trackVolume", track: "t1", trackIndex: 1, unit: "dB", min: -100, max: 10,
    points: [
      { id: "p", bar: 0, barId: "a", offset: [0, 1], value: 0, shape: "linear" },
      { id: "q", bar: 2, barId: "c", offset: [1, 2], value: -6, shape: "step" },
    ],
  }],
} as unknown as AutomationData;
const volume = { kind: "lane", target: "trackVolume", trackId: "t1" } as const;
const tempo = { kind: "tempo", trackId: null } as const;

test("a lane is written with all its points, in order, at the song's revision", () => {
  expect(changeOf(song, volume, (points) => points.map((p) => (p.id === "p" ? { ...p, time: 3, value: -1.2345678 } : p)))).toEqual({
    revision: 7,
    automation: {
      op: "put", target: "trackVolume", track: "t1",
      points: [
        { id: "q", bar: 2, offset: [1, 2], value: -6, shape: "step" },
        // Past the end: the end.
        { id: "p", bar: 2, offset: [1, 1], value: -1.23457, shape: "linear" },
      ],
    },
  });
});

test("nothing is written if nothing changes, or the track is gone", () => {
  expect(changeOf(song, volume, (points) => points.map((p) => ({ ...p })))).toBeNull();
  expect(changeOf(song, volume, () => null)).toBeNull();
  expect(changeOf(song, tempo, (points) => points)).toBeNull();
  const add = (track: string) => changeOf(song, { ...volume, trackId: track }, () => [{ id: "", time: 0, value: 1, shape: "linear" }]);
  expect(add("gone")).toBeNull();
  expect(add("t0")).toMatchObject({ automation: { op: "put", track: "t0", points: [{ id: undefined, value: 1 }] } });
});

test("a lane left without points is removed; one that isn't there stays so", () => {
  expect(changeOf(song, volume, () => [])).toEqual({ revision: 7, automation: { op: "remove", lane: "l" } });
  expect(changeOf(song, { ...volume, trackId: "t0" }, () => [])).toBeNull();
});

test("of the tempo only the points that change are written, in one step", () => {
  expect(changeOf(song, tempo, (points) => points.filter((p) => p.id !== "x").map((p) => ({ ...p, value: 120, shape: "linear" })))).toEqual({
    revision: 7, bar: "a",
    set: { tempoEdits: [
      { change: "x", bar: "a", tempo: null },
      { change: "y", bar: "b", offset: [1, 4], tempo: { beatsPerMinute: 80, beatUnit: [3, 8], ramp: true } },
    ] },
  });
  expect(changeOf(song, tempo, (points) => [...points, { id: "", time: 1.5, value: 100, shape: "step", unit: [1, 4] }])).toEqual({
    revision: 7, bar: "b",
    set: { tempo: { beatsPerMinute: 100, beatUnit: [1, 4], ramp: false }, tempoOffset: [1, 2] },
  });
});
