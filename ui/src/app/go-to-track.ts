// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Puts the cursor on a track: what a click on a track's name does in the track overview, the
// mixer and the Song tab's track list, as beside the score (#511, #526, #527).

import { editorApi } from "../editor-api";
import type { AppStore } from "./store";

/** Puts the cursor on a track in a bar (the cursor's bar if none is given) and scrolls the
 * score there. A track that is hidden in the score is shown first (the others stay as they
 * are). */
export async function goToTrack(app: AppStore, track: number, bar = editorApi().cursorAt()?.bar ?? 0): Promise<boolean> {
  const tracks = app.state.song.tracks;
  if (tracks[track] && !tracks[track].shown) {
    const shown = tracks.flatMap((t, i) => (t.shown || i === track ? [i] : []));
    await app.actions.showTracks(shown.length === tracks.length ? null : shown);
  }
  app.actions.selectTrack(track);
  return editorApi().goTo(track, bar);
}
