// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the transport carries about songs (contract.ts): opening, saving, the tabs, the start
// page, the recent files and the view kept between sessions.

/** Why a song couldn't be opened (the UI words the message from the catalog). */
export interface OpenProblem {
  /** `unreadable`: the file can't be read; `unsupported`: not a song we open; `newer`: made
   * with a newer version of Taktloft. */
  kind: "unreadable" | "unsupported" | "newer";
  /** The file name. */
  name: string;
  /** The reason in technical terms (from the operating system or the importer). */
  detail: string;
}

export class OpenFailure extends Error {
  constructor(readonly problem: OpenProblem) {
    super(`${problem.name}: ${problem.detail}`);
  }
}

/** A song the user chose: a path (desktop app) or a file's contents (browser). */
export type SongSource = { path: string } | { file: File };

/** The file name of a source, for messages and the window title. */
export function sourceName(source: SongSource): string {
  return "file" in source ? source.file.name : (source.path.split(/[\\/]/).pop() ?? source.path);
}

/** The file opened at start: its name (none for the demo song), or why it couldn't be. */
export interface StartFile {
  /** The file's name, or the names of the songs that came back with unsaved changes. */
  name: string | null;
  error: OpenProblem | null;
  /** Songs and their unsaved changes came back from the last session. */
  restored: boolean;
  /** How many songs came back with unsaved changes (absent from older hosts). */
  restored_songs?: number;
  /** Songs of the last session that could not be brought back (file names). */
  missing: string[];
}

/** The open song (`workspace::Workspace::info_json`). */
export interface SongInfo {
  id: string;
  /** The file's name, else the song's title; empty for a new song without a title. */
  name: string;
  /** The Taktloft file it is saved in, if any. */
  file: string | null;
  /** The Guitar Pro file it was imported from, if it is an import. */
  imported: string | null;
  /** It has changes no file has. */
  dirty: boolean;
}

/** The songs of the window, one per tab, in tab order (`workspace::Tabs::json`). */
export interface SongTabs {
  /** The song in front: every other request is about it. Empty when there are no songs (the
   * start page; the host sends null). */
  active: string;
  songs: SongInfo[];
  /** After restoring the last session: the songs that couldn't come back. */
  missing?: string[];
}

/** A song of the last session the start page offers (`workspace::LastSession::json`). */
export interface LastSessionSong {
  /** The file name, else the title (empty for a new song without one). */
  name: string;
  kind: "file" | "imported" | "demo" | "new";
  /** Whether it has unsaved changes (they come back from the autosave journal). */
  unsaved: boolean;
}

/** A song opened or saved recently (`workspace::RecentFiles::json`). */
export interface RecentFile {
  path: string;
  name: string;
  folder: string;
  /** When it was opened or saved last, seconds since 1970 (0: not known). */
  opened: number;
  /** False when the file is gone. */
  exists: boolean;
}

/** The host sends null for `active` when there are no songs. */
export function fixTabs(tabs: SongTabs): SongTabs {
  return { ...tabs, active: tabs.active ?? "" };
}

/** The version of `ViewState`: 2 counts the zoom from the score's new 100 % (#350), which is
 *  `ZOOM_BASE` of what 100 % was before. */
export const VIEW_FORMAT = 2;
export const ZOOM_BASE = 0.8;

/** What the UI keeps of the view between sessions (opaque to the engine). */
export interface ViewState {
  /** Absent in what versions before #350 saved. */
  format?: number;
  mode: "horizontal" | "page";
  zoom: number;
  /** Scroll position in staff spaces. */
  x: number;
  y: number;
  /** The cursor, with IDs in their text form. */
  cursor: { staff: string; bar: string; beat: string | null; voice: number; string: number } | null;
  /** The shown tracks (indices), null for all. */
  tracks: number[] | null;
}

/** The zoom a saved view has in today's unit (a view saved before #350 counted from 8 px per
 *  staff space, now it is 6.4). */
export function viewZoom(state: ViewState): number {
  return (state.format ?? 1) >= VIEW_FORMAT ? state.zoom : state.zoom / ZOOM_BASE;
}

export interface SessionState {
  song: SongInfo;
  view: ViewState | null;
}

/** How a save went. */
export interface SaveResult {
  status: "saved" | "cancelled";
  name: string;
}

/** File types the open dialog of a browser offers besides the native one: what the importer
 * reads (Guitar Pro 5–8). The native extension comes from the engine (`EditorInfo`). */
export const IMPORT_EXTENSIONS = [".gp", ".gpx", ".gp5"];
