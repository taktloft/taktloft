// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it, vi } from "vitest";
import { type EditorApi, setEditorApi } from "../editor-api";
import { goToTrack, playingAt, selectTrack } from "./go-to-track";
import type { AppStore } from "./store";

function fakeApp(playback: unknown, shown = true): AppStore {
  return {
    state: { song: { tracks: [{ shown }, { shown }] }, playback },
    actions: { showTracks: vi.fn(async () => undefined) },
  } as unknown as AppStore;
}

function fakeEditor() {
  const calls: string[] = [];
  const api = {
    cursorAt: () => ({ track: 0, bar: 2 }),
    goTo: (track: number, bar: number) => (calls.push(`goTo ${track} ${bar}`), true),
    goToPlayhead: async (track: number, bar: number, offset: number) => (calls.push(`playhead ${track} ${bar} ${offset}`), true),
    onChange: () => () => undefined,
    onTargetChange: () => () => undefined,
  };
  setEditorApi(api as unknown as EditorApi);
  return calls;
}

const playing = { playing: true, status: { state: "playing", bar: 7, offset: 0.25, seconds: 1, x: 3 } };

describe("playingAt", () => {
  it("is where the music is while it plays", () => {
    expect(playingAt(fakeApp(playing))).toEqual({ bar: 7, offset: 0.25 });
  });

  it("is nothing when stopped, counting in, or paused", () => {
    expect(playingAt(fakeApp({ playing: false, status: { state: "stopped" } }))).toBeNull();
    expect(playingAt(fakeApp({ playing: true, status: { state: "countIn", beat: 1, beats: 4 } }))).toBeNull();
    expect(playingAt(fakeApp({ playing: false, status: playing.status }))).toBeNull();
  });
});

describe("goToTrack", () => {
  it("while playing goes to the playhead on that track, not to the cursor's bar", async () => {
    const calls = fakeEditor();
    expect(await goToTrack(fakeApp(playing), 1)).toBe(true);
    expect(calls).toEqual(["playhead 1 7 0.25"]);
  });

  it("when stopped keeps the cursor's bar", async () => {
    const calls = fakeEditor();
    await goToTrack(fakeApp({ playing: false, status: { state: "stopped" } }), 1);
    expect(calls).toEqual(["goTo 1 2"]);
  });

  it("with a bar goes there, also while playing", async () => {
    const calls = fakeEditor();
    await goToTrack(fakeApp(playing), 1, 4);
    expect(calls).toEqual(["goTo 1 4"]);
  });
});

describe("selectTrack", () => {
  const stopped = { playing: false, status: { state: "stopped" } };

  it("puts the cursor on the track, in its bar", async () => {
    const calls = fakeEditor();
    await selectTrack(fakeApp(stopped), 1);
    expect(calls).toEqual(["goTo 1 2"]);
  });

  it("leaves a cursor that is on the track already", async () => {
    const calls = fakeEditor();
    await selectTrack(fakeApp(stopped), 0);
    expect(calls).toEqual([]);
  });
});

// A second writer of the selected track could select it without the cursor: a half switch (#913).
describe("the selected track", () => {
  it("is written only where it follows the cursor", () => {
    const sources = import.meta.glob(["../**/*.{ts,tsx}", "!../**/*.test.ts", "!../paraglide/**"], {
      query: "?raw",
      import: "default",
      eager: true,
    }) as Record<string, string>;
    const writers = Object.entries(sources)
      // As a path (`"selection", "track"`) or in an object (`"selection", { track }`).
      .filter(([, text]) => /\bset\(\s*"selection",\s*(?:"track"|\{[^}]*\btrack\b)/.test(text))
      .map(([path]) => path);
    expect(writers).toEqual(["../main/cursor.ts"]);
  });
});
