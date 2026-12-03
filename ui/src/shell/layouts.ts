// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The layouts Taktloft remembers for the user (#350), in localStorage (the webview's storage in
// the desktop app), never in the song file:
//
// - the personal default: the layout, interface size and score zoom the user saved as the one
//   songs start with that have none of their own;
// - the layout of each song, by the file it was opened from, written whenever it changes and
//   brought back the next time the file is opened. The last `MAX_SONGS` songs are kept.
//
// A layout is the arrangement of the panels (dockview's own JSON, see layout.ts), the interface
// size (percent, as in the settings) and the score zoom (a factor, 1 = 100 %).

import type { SerializedDockview } from "dockview-core";
import { LAYOUT_VERSION } from "./layout";

export interface Layout {
  /** The panels; absent when only the focus layout (every panel out of sight) has been seen. */
  dock?: SerializedDockview;
  uiSize: number;
  zoom: number;
}

interface Stored extends Layout {
  /** The version of the panel layout in `dock` (`LAYOUT_VERSION`): an older one is left out. */
  dockVersion?: number;
  /** When it was written (ms); the oldest songs go first. */
  at?: number;
}

export const DEFAULT_KEY = "layoutDefault";
export const SONGS_KEY = "songLayouts";
const MAX_SONGS = 50;

function read(key: string): unknown {
  try {
    const text = localStorage.getItem(key);
    return text ? (JSON.parse(text) as unknown) : null;
  } catch {
    return null;
  }
}

function write(key: string, value: unknown): void {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Only a preference.
  }
}

/** A stored layout that can be used, or null. */
function usable(value: unknown): Layout | null {
  const layout = value as Stored | null;
  if (!layout || typeof layout !== "object") return null;
  if (!Number.isFinite(layout.uiSize) || !Number.isFinite(layout.zoom) || layout.zoom <= 0) return null;
  const dock = layout.dockVersion === LAYOUT_VERSION && layout.dock?.panels?.["score"] ? layout.dock : undefined;
  return { dock, uiSize: layout.uiSize, zoom: layout.zoom };
}

function stamped(layout: Layout): Stored {
  return { ...layout, dockVersion: LAYOUT_VERSION, at: Date.now() };
}

// ---- The personal default ---------------------------------------------------------------------

export function personalDefault(): Layout | null {
  return usable(read(DEFAULT_KEY));
}

export function savePersonalDefault(layout: Layout): void {
  write(DEFAULT_KEY, stamped(layout));
}

export function forgetPersonalDefault(): void {
  write(DEFAULT_KEY, null);
}

// ---- The layout of each song ------------------------------------------------------------------

/** What identifies a song for the layouts: the file it is saved in, else the one it was imported
 *  from; null for a song that has no file yet. */
export function songKey(song: { file: string | null; imported: string | null }): string | null {
  return song.file ?? song.imported;
}

function songs(): Record<string, Stored> {
  const value = read(SONGS_KEY) as Record<string, Stored> | null;
  return value && typeof value === "object" && !Array.isArray(value) ? value : {};
}

export function songLayout(key: string): Layout | null {
  return usable(songs()[key]);
}

export function saveSongLayout(key: string, layout: Layout): void {
  const all = songs();
  all[key] = stamped(layout);
  const keys = Object.keys(all);
  if (keys.length > MAX_SONGS) {
    keys
      .sort((a, b) => (all[a].at ?? 0) - (all[b].at ?? 0))
      .slice(0, keys.length - MAX_SONGS)
      .forEach((old) => delete all[old]);
  }
  write(SONGS_KEY, all);
}
