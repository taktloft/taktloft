// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Puts the cursor on a track: what a click on a track's name does in the track overview, the
// mixer and the Song tab's track list, as beside the score (#511, #526, #527).

import { editorApi } from "../editor-api";
import type { AppStore } from "./store";

/** Where the music is while it plays (bar 0-based, `offset` in whole notes into it), else null:
 * stopped, paused, or counting in. */
export function playingAt(app: AppStore): { bar: number; offset: number } | null {
  const { playing, status } = app.state.playback;
  return playing && status.state === "playing" ? { bar: status.bar, offset: status.offset } : null;
}

/** Shows a track that is hidden in the score (the others stay as they are). False if there is no
 * such track. */
export async function showTrack(app: AppStore, track: number): Promise<boolean> {
  const tracks = app.state.song.tracks;
  if (!tracks[track]) return false;
  if (!tracks[track].shown) {
    const shown = tracks.flatMap((t, i) => (t.shown || i === track ? [i] : []));
    await app.actions.showTracks(shown.length === tracks.length ? null : shown);
  }
  return true;
}

/** Puts the cursor on a track and scrolls the score there. A track that is hidden in the
 * score is shown first (the others stay as they are).
 *
 * `bar` (0-based) is where the cursor goes. Without it, the cursor goes where the music is
 * while it plays, so that switching track doesn't throw the user back behind the playhead; the
 * playback isn't touched (#716). When it isn't playing, the cursor stays in the bar it is in. */
export async function goToTrack(app: AppStore, track: number, bar?: number): Promise<boolean> {
  await showTrack(app, track);
  app.actions.selectTrack(track);
  const at = bar === undefined ? playingAt(app) : null;
  if (at && (await editorApi().goToPlayhead(track, at.bar, at.offset))) return true;
  return editorApi().goTo(track, bar ?? editorApi().cursorAt()?.bar ?? 0);
}
