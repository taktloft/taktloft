// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What can be done to a track as a whole (#575): add a track above or below it, move it up or
// down, give it another instrument, remove it. The track overview's context menu on a track
// name offers all six; the search (Ctrl+K) finds them too (`TRACK_COMMANDS`). Both act on the track the cursor is
// on, the menu after it has put the cursor there.

import { goToTrack } from "../../app/go-to-track";
import type { AppStore } from "../../app/store";
import { m } from "../../i18n";
import { editorApi } from "../../editor-api";
import { openAddTrack, openChangeInstrument } from "./addtrack";
import { change } from "./inspection";

export type TrackAction = "addBelow" | "addAbove" | "moveUp" | "moveDown" | "changeInstrument" | "remove";

export interface TrackActionInfo {
  id: TrackAction;
  label: () => string;
}

/** The actions in the order of the context menu. */
export const TRACK_ACTIONS: readonly TrackActionInfo[] = [
  { id: "addBelow", label: () => m.trackActionAddBelow() },
  { id: "addAbove", label: () => m.trackActionAddAbove() },
  { id: "moveUp", label: () => m.trackActionMoveUp() },
  { id: "moveDown", label: () => m.trackActionMoveDown() },
  { id: "changeInstrument", label: () => m.inspectorChangeInstrument() },
  { id: "remove", label: () => m.inspectorRemoveTrack() },
];

/** The keymap commands (no keys by default, so the search finds them and the user can give
 * them one) and the action each runs. "Change instrument…" is in the search already, as a
 * setting of the Edit panel's Track tab. */
export const TRACK_COMMANDS: Readonly<Record<string, TrackAction>> = {
  trackAddBelow: "addBelow",
  trackAddAbove: "addAbove",
  trackMoveUp: "moveUp",
  trackMoveDown: "moveDown",
  trackRemove: "remove",
};

/** Whether an action makes no sense for track `index` of `count` (the first can't move up). */
export function trackActionDisabled(action: TrackAction, index: number, count: number): boolean {
  switch (action) {
    case "moveUp":
      return index <= 0;
    case "moveDown":
      return index >= count - 1;
    case "remove":
      return count <= 1;
    default:
      return false;
  }
}

/** The track the cursor is on, with the IDs of all tracks in order (read from the engine, so
 * they are not older than the last edit). */
async function cursorTrack(app: AppStore): Promise<{ index: number; ids: string[] } | null> {
  const index = editorApi().cursorAt()?.track;
  const ids = (await app.transport.overview()).tracks.map((t) => t.id);
  if (index === undefined || index < 0 || index >= ids.length) {
    app.actions.showMessage(m.inspectorNoTarget());
    return null;
  }
  return { index, ids };
}

/** Does `action` to the track at the cursor. The dialogs (add, change instrument) open and
 * finish on their own; a move or a removal is one undo step. */
export async function runTrackAction(app: AppStore, action: TrackAction): Promise<void> {
  if (action === "changeInstrument") return openChangeInstrument(app);
  const at = await cursorTrack(app);
  if (!at) return;
  const { index, ids } = at;
  if (trackActionDisabled(action, index, ids.length)) return;
  switch (action) {
    case "addAbove":
    case "addBelow":
      openAddTrack(app, { id: ids[index], index, place: action === "addAbove" ? "above" : "below" });
      return;
    case "moveUp":
    case "moveDown": {
      // `before` is the track the moved one goes in front of: the one above it for "up", the one
      // after the next for "down" (none: the end).
      const before = action === "moveUp" ? ids[index - 1] : (ids[index + 2] ?? null);
      await change(app, { moveTrack: { track: ids[index], before } }, true);
      await goToTrack(app, action === "moveUp" ? index - 1 : index + 1);
      app.actions.focusScore();
      return;
    }
    case "remove":
      await change(app, { removeTrack: ids[index] }, true);
      return;
  }
}
