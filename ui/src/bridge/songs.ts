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

// The answers about songs are generated from the workspace's Rust types (#458): songs.gen.ts.
/** What to write the notes as (`export_score`, #152). */
export interface ScoreExportRequest {
  /** The format's name in the engine (`FORMATS` in crates/workspace/src/app/export.rs). */
  format: string;
  /** One file with all tracks, one per track, or both. */
  files: "one" | "parts" | "both";
  /** Indices of the tracks; null: all. */
  tracks: number[] | null;
  /** The song's part of the file names, without extension. */
  name: string;
  /** Replace the files the last answer said exist, in the folder chosen then. */
  replace: boolean;
  /** The format's own options. */
  options: unknown;
}

export type { ExportReport, ExportStart, LastSessionKind, LastSessionSong, LastSessionSongs, PrintLayout, RecentFile, SongInfo } from "./songs.gen";
import type { ViewMode } from "./viewmodes";
import type { SongInfo, SongTabs as SongTabsAnswer } from "./songs.gen";

/** The songs of the window, one per tab, in tab order (`workspace::SongTabs`) with `active`
 * made a string: the host sends null when there are no songs (the start page), which is "" here. */
export type SongTabs = Omit<SongTabsAnswer, "active"> & { active: string };

/** The host sends null for `active` when there are no songs. */
export function fixTabs(tabs: SongTabsAnswer): SongTabs {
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
  mode: ViewMode;
  zoom: number;
  /** Scroll position in staff spaces. */
  x: number;
  y: number;
  /** The cursor, with IDs in their text form. */
  cursor: { staff: string; bar: string; beat: string | null; voice: number; string: number } | null;
  /** The shown tracks (indices), null for all. */
  tracks: number[] | null;
}

/** Where in a song one was: what comes back when its file is opened again (#206). The view mode
 *  and the zoom are remembered on their own (main/songdata.ts, shell/memory.ts). */
export type SongPlace = Pick<ViewState, "x" | "y" | "cursor" | "tracks">;
/** Its key in what is remembered about the song. */
export const PLACE_KEY = "place";

/** The zoom a saved view has in today's unit (a view saved before #350 counted from 8 px per
 *  staff space, now it is 6.4). */
export function viewZoom(state: ViewState): number {
  return (state.format ?? 1) >= VIEW_FORMAT ? state.zoom : state.zoom / ZOOM_BASE;
}

export interface SessionState {
  song: SongInfo;
  view: ViewState | null;
  /** What is remembered about the song outside its file. */
  data: SongData;
}

/** What Taktloft remembers about a song for the person using it, by subject
 * (`workspace::SongData`): kept outside the song's file, for the file's path. Read it with
 * `ui/src/main/songdata.ts`: another version may have written it. */
export type SongData = Readonly<Record<string, unknown>>;

/** How a save went. */
export interface SaveResult {
  /** `exists`: the file `name` belongs to another song and nothing was saved; ask, then save
   *  again with `replace`. */
  status: "saved" | "cancelled" | "exists";
  name: string;
}

/** File types the open dialog of a browser offers besides the native one: what the engine
 * imports (its `IMPORT_EXTENSIONS`; a test compares them). The native extension comes from the engine (`EditorInfo`). */
export const IMPORT_EXTENSIONS = [".gp", ".gpx", ".gp5", ".gp4", ".gp3", ".tg", ".mid", ".midi", ".mscz", ".mscx", ".musicxml", ".mxl", ".xml"];
