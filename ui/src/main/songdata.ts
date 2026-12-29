// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What Taktloft remembers about a song outside its file (#144): `workspace::SongData` keeps a
// JSON value per subject for the file's path. This reads the subjects the UI writes, with a
// fallback for anything another version may have written.

import type { SongData } from "../bridge/songs";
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
