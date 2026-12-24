// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What Taktloft remembers about a song outside its file (#144): `workspace::SongData` keeps a
// JSON value per subject for the file's path. This reads the subjects the UI writes, with a
// fallback for anything another version may have written.

import { PLACE_KEY, type SessionState, type SongData, type SongPlace } from "../bridge/songs";
import { asViewMode, type ViewMode } from "../bridge/viewmodes";

/** The key of the view a song was last shown in. */
export const VIEW_KEY = "view";

export interface Fitted {
  zoom: number;
  before: number;
  /** The user asked for a page's width or a whole page (the zoom's menu). Without it, the
   *  arrangement of the pages was fitted, which only makes them smaller. */
  what?: "width" | "page";
}

/** The view a song is shown in, and the one V switches to from the horizontal line. */
export interface SongView {
  mode: ViewMode;
  last: Exclude<ViewMode, "horizontal">;
  /** The pages were fitted into the view: the zoom they got, and the one before, which the next
   *  view gets back if the user didn't zoom since. */
  fitted?: Fitted;
}

/** The view of a song nothing is remembered about. */
export const FIRST_VIEW: SongView = { mode: "horizontal", last: "page" };

/** The view `data` remembers; without one, `opened`: the mode an open song has (its session
 *  keeps it), else the horizontal line. */
export function songView(data: SongData, opened?: unknown): SongView {
  const kept = data[VIEW_KEY];
  const view = typeof kept === "object" && kept !== null ? (kept as Record<string, unknown>) : {};
  const mode = asViewMode(view.mode) ?? asViewMode(opened) ?? FIRST_VIEW.mode;
  const last = asViewMode(view.last);
  const { zoom, before, what } = (view.fitted ?? {}) as Record<string, unknown>;
  const asked: Pick<Fitted, "what"> = what === "width" || what === "page" ? { what } : {};
  const fitted: Pick<SongView, "fitted"> =
    typeof zoom === "number" && typeof before === "number" && zoom > 0 && before > 0 ? { fitted: { zoom, before, ...asked } } : {};
  if (mode !== "horizontal") return { mode, last: mode, ...fitted };
  return { mode, last: last && last !== "horizontal" ? last : FIRST_VIEW.last };
}

/** Where the song was left: what its open song has, else what `PLACE_KEY` remembers; null for
 *  the start of the song. The cursor's bar and beat may be gone from the file since: the view
 *  checks that. */
export function songPlace(state: SessionState | null): SongPlace | null {
  if (!state) return null;
  if (state.view) return state.view;
  const kept = state.data[PLACE_KEY];
  if (typeof kept !== "object" || kept === null) return null;
  const { x, y, cursor, tracks } = kept as Record<string, unknown>;
  if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
  return {
    x: x as number,
    y: y as number,
    cursor: asCursor(cursor),
    tracks: Array.isArray(tracks) && tracks.every((t) => Number.isInteger(t) && t >= 0) ? (tracks as number[]) : null,
  };
}

function asCursor(kept: unknown): SongPlace["cursor"] {
  if (typeof kept !== "object" || kept === null) return null;
  const { staff, bar, beat, voice, string } = kept as Record<string, unknown>;
  const known =
    typeof staff === "string" &&
    typeof bar === "string" &&
    (beat === null || typeof beat === "string") &&
    Number.isInteger(voice) &&
    Number.isInteger(string);
  return known ? (kept as SongPlace["cursor"]) : null;
}

/** How the pages are fitted, unless the user zoomed since. `now` is the zoom shown. */
export function stillFitted(view: SongView, now: number): Fitted | null {
  return view.fitted && Math.abs(view.fitted.zoom - now) < 1e-6 ? view.fitted : null;
}

/** The zoom the next view starts from: the user's, not one that only fitted pages into the
 *  view. */
export function ownZoom(view: SongView, now: number): number {
  return stillFitted(view, now)?.before ?? now;
}

/** The zoom fitted pages get when the view has another size; `fits`: the one at which they
 *  fit now. */
export function refittedZoom(fitted: Fitted, fits: number): number {
  return fitted.what ? fits : Math.min(fitted.before, fits);
}

/** The view after the user chose `mode`. */
export function viewAfter(view: SongView, mode: ViewMode): SongView {
  return { mode, last: mode === "horizontal" ? view.last : mode };
}
