// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// How the UI talks to the engine. In the desktop app: Tauri's IPC, binary in both directions
// where it matters. In a browser (tools/devserver): HTTP to the same engine. The UI above
// this file doesn't know which.

import type { DrumGrid, DrumGridRequest, DrumGridSet, DrumGridWrite, Inspection, InspectorSet, LyricText, SectionList, Target } from "./api";
import { ProblemError } from "./api";
import { m } from "./i18n";
import type { AutomationData, LaneTarget, Rat, Shape } from "./automation/curve";
import { type Id, idText, parseIdText } from "./protocol";

export interface Config {
  /** Run the keystroke benchmark with this many keys after the first page, then report. */
  benchKeys: number;
  /** Time IPC round trips of different sizes after the first page, then report. */
  benchIpc: boolean;
  /** Put the cursor on the first note and report every key and what it did. */
  keyboardTest: boolean;
}

/** How to play (the player's settings). */
export interface PlaySettings {
  speed: number;
  metronome: boolean;
  countIn: boolean;
  /** Loop these master bars, first and last (0-based). */
  loop?: [number, number];
}

/** Where playback is (`player::status_json`); `x` in staff spaces from the system start. */
export type PlaybackStatus =
  | { state: "stopped" }
  | { state: "countIn"; beat: number; beats: number }
  | { state: "playing"; bar: number; offset: number; x: number | null };

/** The file formats of the audio export. */
export type AudioFormat = "wav" | "flac" | "mp3" | "ogg";

/** What to export as audio (`player::export::request_from`, issue #157). */
export interface AudioExportRequest {
  format: AudioFormat;
  /** WAV: 16, 24 or 32 (float); FLAC: 16 or 24. */
  bits: number;
  /** MP3: kbit/s. */
  kbps: number;
  /** Ogg Vorbis: 0 to 10. */
  quality: number;
  /** Master bars (0-based): the first, and the one it stops before (null: to the end). */
  from: number;
  until: number | null;
  metronome: boolean;
  countIn: boolean;
  /** One file per track instead of the mix. */
  perTrack: boolean;
  /** The metronome's part of a file name ("Song - Metronome.wav"). */
  metronomeName: string;
  /** The file name to suggest, without extension. */
  name: string;
}

/** How the audio export goes (`player::export::Job::status_json`). */
export type AudioExportStatus =
  | { state: "idle" }
  | { state: "running"; progress: number }
  | { state: "done"; files: string[] }
  | { state: "failed"; error: string }
  | { state: "cancelled" };

/** The request as the host's parameters: text for every value. */
function exportParams(request: AudioExportRequest): Record<string, string> {
  const flag = (b: boolean) => (b ? "1" : "0");
  const params: Record<string, string> = {
    format: request.format,
    bits: String(request.bits),
    kbps: String(request.kbps),
    quality: String(request.quality),
    from: String(request.from),
    metronome: flag(request.metronome),
    countIn: flag(request.countIn),
    perTrack: flag(request.perTrack),
    metronomeName: request.metronomeName,
    name: request.name,
  };
  if (request.until !== null) params.until = String(request.until);
  return params;
}

/** One track's mixer settings (`player::MixState::to_json`). */
export interface TrackMix {
  /** Decibels: MIN_DB (-60) is silence. */
  volume: number;
  /** -1 (left) to 1 (right). */
  pan: number;
  mute: boolean;
  solo: boolean;
}

/** The mixer of the open song: one entry per track, and the master volume (decibels). */
export interface MixState {
  master: number;
  /** The metronome's clicks (a preference, not saved with the song). */
  metronome: number;
  tracks: TrackMix[];
}

/** A change to one track (`track`), the master (`master`) or the metronome (`metronome`), in decibels. */
export type MixChange = Partial<TrackMix> & { master?: number; metronome?: number };

/** An installed plugin that can be an insert (`player::Catalog::to_json`). */
export interface PluginEntry {
  /** What to pass to `addInsert`. */
  key: string;
  name: string;
  vendor: string;
  /** "built-in": Taktloft's own (the amp). */
  format: "CLAP" | "VST3" | "built-in";
  kind: "effect" | "other";
}

/** The installed plugins; `scanning` while the first scan or a rescan is running. */
export interface PluginList {
  scanning: boolean;
  /** Plugin files that failed to load in the last scan. */
  failed: number;
  plugins: PluginEntry[];
}

/** The built-in amp's presets (`amp::Preset`). */
export type AmpPreset = "clean" | "crunch" | "high-gain" | "bass";

/** The built-in amp's knobs: dials 0 to 10, `volume` in dB (-24 to +12). */
export interface AmpKnobs {
  gain: number;
  volume: number;
  bass: number;
  middle: number;
  treble: number;
}

/** The settings of a built-in amp insert (`player::AmpSettings::to_json`). */
export interface AmpSettings extends AmpKnobs {
  preset: AmpPreset;
  /** The preset's own knobs (what a double-click goes back to). */
  defaults: AmpKnobs;
}

/** One insert on a track or the master (`player::Session::inserts_json`): a plugin or the
 *  built-in amp ("built-in", with its settings in `amp`). */
export interface InsertInfo {
  id: number;
  name: string;
  format: "CLAP" | "VST3" | "built-in";
  amp: AmpSettings | null;
  bypass: boolean;
  /** The plugin's reported latency in frames. */
  latency: number;
  /** The plugin has a window of its own. */
  editor: boolean;
  editorOpen: boolean;
}

/** The inserts of the open song: per track and on the master, in processing order. */
export interface InsertState {
  /** How many inserts a track has room for. */
  max: number;
  /** Plugins saved with the song that are no longer installed (left out). */
  missing: string[];
  master: InsertInfo[];
  tracks: InsertInfo[][];
}

// Sounds and instruments (M2)

/** What can play a track (`player::SoundChoice`). */
export type SoundKind = "auto" | "soundfont" | "guitar" | "kit" | "plugin";

/** An installed instrument plugin to choose as a track's sound. */
export interface InstrumentPlugin {
  key: string;
  name: string;
  vendor: string;
  format: "CLAP" | "VST3";
  /** Its categories say it is a drum instrument. */
  drum: boolean;
}

/** What one track plays on (`player::Session::sounds_json`). */
export interface TrackSound {
  /** What was chosen: "auto" until the user picks something. */
  choice: SoundKind;
  /** What plays after settling "auto" and any fallback. */
  plays: Exclude<SoundKind, "auto">;
  /** The choices this kind of track allows. */
  options: SoundKind[];
  /** Share (0 to 1) of a drum track's notes the kit has sounds for; null for other tracks. */
  coverage: number | null;
  /** Name of a saved instrument plugin that isn't installed (the track plays what "auto" picks). */
  missing: string | null;
  plugin: { key: string; name: string; format: "CLAP" | "VST3"; editor: boolean; editorOpen: boolean } | null;
}

export interface SoundState {
  kit: { state: "ready" | "loading" | "missing" | "failed" };
  /** A plugin scan is running. */
  scanning: boolean;
  instruments: InstrumentPlugin[];
  tracks: TrackSound[];
}

// Free instruments downloaded into Taktloft's own plugin folder (#383)

/** A free instrument Taktloft can download (`downloads::Downloads::to_json`). */
export interface DownloadOffer {
  id: string;
  name: string;
  version: string;
  /** Bytes to download, and the same rounded for people. */
  size: number;
  megabytes: number;
  /** In Taktloft's own plugin folder. */
  installed: boolean;
  /** Its catalog key once the plugin scan found it (also if the user installed it). */
  key: string | null;
  /** The user wants to be asked at start (not "Not now" this run, not "Don't ask again"). */
  ask: boolean;
  state: "idle" | "running" | "done" | "cancelled" | "failed";
  stage: "download" | "unpack" | null;
  done: number;
  total: number;
  cancelling: boolean;
  error: string | null;
}

export interface DownloadState {
  /** A plugin scan is running (an install is found once it ends). */
  scanning: boolean;
  offers: DownloadOffer[];
}

export type DownloadAnswer = "ask" | "later" | "never";

/** What can be done to an insert that is there. */
export type InsertAction =
  | { action: "remove" }
  | { action: "move"; to: number }
  | { action: "bypass"; on: boolean }
  | { action: "editor"; on: boolean }
  /** Sets the built-in amp: a preset (with its own knobs unless `knobs` come too) and knobs.
   *  `commit`: one undo step; otherwise a preview while a knob is dragged. */
  | { action: "amp"; preset?: AmpPreset; knobs?: Partial<AmpKnobs>; commit: boolean };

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
/**
 * Calls `drop` with the files dropped on `win` and `hover` while files are dragged over it.
 * Other drags (a panel by its tab, #105) are left alone.
 */
export function listenForFileDrops(win: Window, drop: (files: FileList) => void, hover: (over: boolean) => void): void {
  const hasFiles = (event: DragEvent) => event.dataTransfer?.types.includes("Files") ?? false;
  // dragenter and dragleave fire for every element crossed: count them.
  let depth = 0;
  win.addEventListener("dragenter", (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    if (depth++ === 0) hover(true);
  });
  win.addEventListener("dragleave", (event) => {
    if (!hasFiles(event)) return;
    if (--depth <= 0) {
      depth = 0;
      hover(false);
    }
  });
  win.addEventListener("dragover", (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = "copy";
  });
  win.addEventListener("drop", (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    depth = 0;
    hover(false);
    if (event.dataTransfer && event.dataTransfer.files.length > 0) drop(event.dataTransfer.files);
  });
}

/** Keeps files dropped on `win` from replacing the page (a pop-out window opens no songs). */
export function refuseFileDrops(win: Window): void {
  const refuse = (event: DragEvent) => {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "none";
  };
  win.addEventListener("dragover", refuse);
  win.addEventListener("drop", refuse);
}

/** WebView2's way to pass dropped files to the app, which reads their paths (Windows). */
interface WebView2 {
  postMessageWithAdditionalObjects(message: string, objects: ArrayLike<unknown>): void;
}

function webview2(): WebView2 | undefined {
  const chrome = (window as unknown as { chrome?: { webview?: Partial<WebView2> } }).chrome;
  return chrome?.webview?.postMessageWithAdditionalObjects ? (chrome.webview as WebView2) : undefined;
}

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

/** A write to a lane (`engine::automation::AutomationSet`). A point with an `id` keeps it. */
export type AutomationSet =
  | { op: "put"; target: LaneTarget; track?: string; points: AutomationPointSet[] }
  | { op: "remove"; lane: string };

export interface AutomationPointSet {
  id?: string;
  bar: number;
  offset: Rat;
  value: number;
  shape: Shape;
}

/** The track overview (`engine::Engine::overview`): where each track plays, and the sections. */
export interface Overview {
  bars: number;
  sections: { letter: string; name: string; firstBar: number; bars: number }[];
  /** `filled`: one character per bar, "1" where the track has notes. */
  tracks: { name: string; color: [number, number, number]; filled: string }[];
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
function fixTabs(tabs: SongTabs): SongTabs {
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

export interface Transport {
  readonly name: string;
  config(): Promise<Config>;
  atlas(): Promise<ArrayBuffer>;
  /** Starts a view `width` staff spaces wide: the page view (systems of that width) or the
   * horizontal one. With `keep`, the UI still holds view `keep` of this song (it was in the
   * back): if that view is still current, the answer has no reset and the UI goes on with it. */
  view(width: number, page: boolean, keep?: number): Promise<ArrayBuffer>;
  columns(from: number, to: number): Promise<ArrayBuffer>;
  /** Shows only `tracks` (all with null) and starts a new view, like `view`. */
  showTracks(tracks: number[] | null, width: number, page: boolean): Promise<ArrayBuffer>;
  startFile(): Promise<StartFile>;
  /** Asks the user for a song (the open dialog); null when cancelled. */
  chooseSong(): Promise<SongSource | null>;
  /** Opens a song in a new tab and brings it to the front (a song that is open already just
   * comes to the front); stops playback. An unchanged new song or the unchanged demo gives up
   * its tab. Throws `OpenFailure`. */
  open(source: SongSource): Promise<void>;
  /** The songs of the window. */
  songs(): Promise<SongTabs>;
  /** A new, empty song in a new tab, in front; `track` names its guitar track, `stylesheet` is
   *  the user's default stylesheet (JSON), if they saved one. */
  newSong(track: string, stylesheet?: string): Promise<SongTabs>;
  /** The demo song in a new tab, in front. */
  demoSong(): Promise<SongTabs>;
  /** The songs of the last session that can be restored (none once they are). */
  lastSession(): Promise<LastSessionSong[]>;
  /** Restores the songs of the last session in tabs; `missing` names those that couldn't. */
  restoreSession(): Promise<SongTabs>;
  /** Brings a song to the front; stops playback. */
  switchSong(id: string): Promise<SongTabs>;
  /** Closes a song's tab. Throws `Error("unsaved")` if it has unsaved changes and `discard`
   * isn't set (ask first). After the last tab there are no songs: the start page. */
  closeSong(id: string, discard: boolean, track: string): Promise<SongTabs>;
  /** Moves a tab to position `to`. */
  moveSong(id: string, to: number): Promise<SongTabs>;
  /** Saves the song: to its file, else (or with `asNew`) after asking for a name. A Guitar Pro
   * song is saved as a Taktloft file; the original is never written to. Throws with the reason. */
  save(asNew: boolean): Promise<SaveResult>;
  /** The open song: its name, file and whether it has unsaved changes. */
  songInfo(): Promise<SongInfo>;
  /** The open song and the view the last session kept of it. */
  sessionState(): Promise<SessionState>;
  /** Remembers the view of the open song for the next start. */
  setViewState(view: ViewState): Promise<void>;
  /** Calls `handler` when the window is being closed and the song has unsaved changes (the
   * desktop app; a browser warns by itself). The handler decides, then calls `quit`. */
  onCloseRequested(handler: () => void): void;
  /** Closes the app after the user decided about unsaved changes (desktop). */
  quit(): Promise<void>;
  /** The songs opened or saved last, the last first (empty in a browser without a session
   * folder). Each opens with `open({ path })`. */
  recentFiles(): Promise<RecentFile[]>;
  /** Takes a song out of the recent list; answers with the list. */
  forgetRecent(path: string): Promise<RecentFile[]>;
  /** Calls `drop` for a song dropped on the window, `hover` while files are dragged over it. */
  onDrop(drop: (source: SongSource) => void, hover: (over: boolean) => void): void;
  /** The window's title. */
  setTitle(title: string): void;
  edit(command: Uint8Array): Promise<ArrayBuffer>;
  /** Starts playback at master bar `bar` (0-based), at beat `beat` of it if given (the first
   * time that beat is played), else at the bar's start. */
  play(bar: number, settings: PlaySettings, beat?: Id | null): Promise<void>;
  pause(): Promise<void>;
  /** The beat of voice `voice` of staff `staff` that plays `offset` whole notes into master
   * bar `bar` (where a pause stopped), or null. */
  beatAt(bar: number, offset: number, staff: Id, voice: number): Promise<Id | null>;
  playback(): Promise<PlaybackStatus>;
  /** The mixer of the open song (starts from the file). */
  mixer(): Promise<MixState>;
  /** Changes the mixer; heard at once while playing. `track` is null for the master. */
  setMixer(track: number | null, change: MixChange): Promise<void>;
  /** The installed plugins; the first call starts a scan if there is no list yet. */
  plugins(): Promise<PluginList>;
  /** Scans for plugins again, in the background. */
  rescanPlugins(): Promise<void>;
  /** The plugin inserts of the open song (empty after opening another song). */
  inserts(): Promise<InsertState>;
  /** Puts a plugin (by its `key`) at the end of a track's inserts (`track` null: the master). */
  addInsert(track: number | null, plugin: string): Promise<InsertState>;
  /** Removes, moves, bypasses an insert or opens its window; throws with the reason. */
  changeInsert(id: number, change: InsertAction): Promise<InsertState>;
  /** What each track plays on, and what there is to choose from. */
  sounds(): Promise<SoundState>;
  /** Makes a track play `kind` (`plugin` is the instrument's `key`); throws with the reason.
   * Loading a plugin takes as long as it needs; music that plays goes on from the current bar. */
  setSound(track: number, kind: SoundKind, plugin?: string): Promise<SoundState>;
  /** Opens or closes the window of a track's instrument plugin. */
  soundEditor(track: number, open: boolean): Promise<SoundState>;
  /** Loads the song's instrument plugins that weren't installed when it opened (after a
   * download); the music stops. */
  restoreSounds(): Promise<SoundState>;
  /** The free instruments on offer, and how their downloads go. */
  downloads(): Promise<DownloadState>;
  /** Starts downloading one in the background; the plugins are scanned again once it is in. */
  downloadStart(id: string): Promise<DownloadState>;
  downloadCancel(id: string): Promise<DownloadState>;
  /** Takes a downloaded instrument out of Taktloft's plugin folder. */
  downloadRemove(id: string): Promise<DownloadState>;
  /** What the user said when asked at start. */
  downloadAnswer(id: string, answer: DownloadAnswer): Promise<DownloadState>;
  /** Starts exporting the song as audio, after asking where to save it (the desktop app); the
   * music stops. "cancelled" if the user didn't choose a file. Throws with the reason. */
  exportAudio(request: AudioExportRequest): Promise<"started" | "cancelled">;
  exportStatus(): Promise<AudioExportStatus>;
  /** Stops the export; its files are removed. */
  exportCancel(): Promise<void>;
  /** Hands over the files of a finished export: the desktop app has written them where the
   * user said; a browser downloads them. */
  deliverExport(files: string[]): Promise<void>;
  /** Measurements for whoever started the app (printed by the desktop app). */
  report(kind: string, data: unknown): Promise<void>;
  // Editing (M2)
  /** Copies a selection (binary, `encodeSelection`) into the engine's clipboard; `text` is the
   * ASCII tab for the system clipboard. Throws if there is nothing to copy. */
  copy(selection: Uint8Array): Promise<CopyResult>;
  /** The system clipboard's text, for paste; undefined when there is none or it can't be read
   * (then the engine pastes its own copy). */
  readClipboard(): Promise<string | undefined>;
  /** What the editor needs to know about the engine. */
  editorInfo(): Promise<EditorInfo>;
  /** What the inspector shows for the cursor or the selection. */
  inspect(target: Target): Promise<Inspection>;
  /** The song's lyrics per track, bar and line (the search finds bars by them). */
  lyrics(): Promise<LyricText[]>;
  /** Applies the inspector's changes as one undo step; the answer is an update. Throws `ProblemError`. */
  inspectSet(change: InspectorSet): Promise<ArrayBuffer>;
  drumGrid(request: DrumGridRequest): Promise<DrumGrid>;
  /** Sets or clears one hit; the answer is an update. Throws `ProblemError`. */
  drumGridSet(request: DrumGridSet): Promise<ArrayBuffer>;
  /** Several hits set or cleared as one undo step; the answer is the update. */
  drumGridWrite(request: DrumGridWrite): Promise<ArrayBuffer>;
  sections(): Promise<SectionList>;
  /** Which bars each track plays in, for the track overview. */
  overview(): Promise<Overview>;
  /** The automation lanes, the bars they sit on and the tempo changes (`Engine::automation`). */
  automation(): Promise<AutomationData>;
  /** One change to a lane as one undo step (`Engine::automation_set`); the answer is an update. */
  automationSet(request: AutomationSet): Promise<ArrayBuffer>;
}

/** The answer to `copy` (`Engine::copy`). */
export interface CopyResult {
  text: string;
  bars: number;
  staves: number;
  /** The instrument of each clip staff: 0 fretted, 1 drums, 2 pitched. */
  kinds: number[];
  /** The drum pieces the clip uses, by kit index. */
  pieces: { piece: number; name: string }[];
}

/** What the engine says about drawing the ghost rest (`editor_info`, issue #333): the atlas
 * glyph and width (em) of the rest of each note value, by `NoteValueName` index, the dot, and
 * the sizes rests are drawn at in standard notation and in tab. */
export interface GhostRestGlyphs {
  rests: number[];
  widths: number[];
  dot: number;
  music: number;
  tab: number;
}

export interface EditorInfo {
  /** The highest fret the keyboard accepts. */
  maxFret: number;
  /** The extension of Taktloft's own songs, without the dot. */
  nativeExtension: string;
  /** How to draw the ghost rest at the end slot (issue #333). */
  ghostRest: GhostRestGlyphs;
}

interface TauriGlobal {
  core: { invoke(command: string, args?: unknown, options?: unknown): Promise<unknown> };
  event: { listen<T>(event: string, handler: (event: { payload: T }) => void): Promise<() => void> };
  window: { getCurrentWindow(): { setTitle(title: string): Promise<void> } };
}

function isProblem(value: unknown): value is OpenProblem {
  return typeof value === "object" && value !== null && "kind" in value && "detail" in value;
}

class TauriTransport implements Transport {
  readonly name = "tauri";
  constructor(private readonly tauri: TauriGlobal) {}
  private async bytes(command: string, args?: unknown): Promise<ArrayBuffer> {
    const result = await this.tauri.core.invoke(command, args);
    if (result instanceof ArrayBuffer) return result;
    if (ArrayBuffer.isView(result)) return result.buffer as ArrayBuffer;
    // Older IPC paths deliver raw responses as arrays of numbers.
    return new Uint8Array(result as number[]).buffer;
  }
  async config(): Promise<Config> {
    return (await this.tauri.core.invoke("config")) as Config;
  }
  atlas() {
    return this.bytes("atlas");
  }
  view(width: number, page: boolean, keep?: number) {
    return this.bytes("view", keep === undefined ? { width, page } : { width, page, keep });
  }
  columns(from: number, to: number) {
    return this.bytes("columns", { from, to });
  }
  showTracks(tracks: number[] | null, width: number, page: boolean) {
    return this.bytes("tracks", { tracks, width, page });
  }
  async startFile(): Promise<StartFile> {
    return (await this.tauri.core.invoke("start_file")) as StartFile;
  }
  async chooseSong(): Promise<SongSource | null> {
    const path = (await this.tauri.core.invoke("open_dialog")) as string | null;
    return path === null ? null : { path };
  }
  private async tabs(command: string, args?: Record<string, unknown>): Promise<SongTabs> {
    return fixTabs(JSON.parse((await this.tauri.core.invoke(command, args)) as string) as SongTabs);
  }
  songs(): Promise<SongTabs> {
    return this.tabs("songs");
  }
  newSong(track: string, stylesheet?: string): Promise<SongTabs> {
    return this.tabs("new_song", { track, stylesheet: stylesheet ?? null });
  }
  demoSong(): Promise<SongTabs> {
    return this.tabs("demo_song");
  }
  async lastSession(): Promise<LastSessionSong[]> {
    return (JSON.parse((await this.tauri.core.invoke("last_session")) as string) as { songs: LastSessionSong[] }).songs;
  }
  restoreSession(): Promise<SongTabs> {
    return this.tabs("restore_session");
  }
  switchSong(id: string): Promise<SongTabs> {
    return this.tabs("switch_song", { id });
  }
  async closeSong(id: string, discard: boolean, track: string): Promise<SongTabs> {
    try {
      return await this.tabs("close_song", { id, discard, track });
    } catch (error) {
      throw new Error(String(error));
    }
  }
  moveSong(id: string, to: number): Promise<SongTabs> {
    return this.tabs("move_song", { id, to });
  }
  async open(source: SongSource): Promise<void> {
    if (!("path" in source)) throw new Error("the desktop app opens songs by path");
    try {
      await this.tauri.core.invoke("open_path", { path: source.path });
    } catch (error) {
      if (isProblem(error)) throw new OpenFailure(error);
      throw error;
    }
  }
  async save(asNew: boolean): Promise<SaveResult> {
    return (await this.tauri.core.invoke("save", { asNew })) as SaveResult;
  }
  async songInfo(): Promise<SongInfo> {
    return JSON.parse((await this.tauri.core.invoke("song_info")) as string) as SongInfo;
  }
  async sessionState(): Promise<SessionState> {
    const song = await this.songInfo();
    const view = JSON.parse((await this.tauri.core.invoke("view_state")) as string) as ViewState | null;
    return { song, view };
  }
  async setViewState(view: ViewState): Promise<void> {
    await this.tauri.core.invoke("set_view_state", { view: JSON.stringify(view) });
  }
  onCloseRequested(handler: () => void): void {
    void this.tauri.event.listen<null>("close-requested", () => handler());
  }
  async quit(): Promise<void> {
    await this.tauri.core.invoke("quit");
  }
  async recentFiles(): Promise<RecentFile[]> {
    return JSON.parse((await this.tauri.core.invoke("recent_files")) as string) as RecentFile[];
  }
  async forgetRecent(path: string): Promise<RecentFile[]> {
    return JSON.parse((await this.tauri.core.invoke("forget_recent", { path })) as string) as RecentFile[];
  }
  onDrop(drop: (source: SongSource) => void, hover: (over: boolean) => void): void {
    // The page gets no file paths; the app sends them as events. On Linux and macOS its own
    // handler of dropped files does it; on Windows that handler would take every drop away
    // from the page, panels by their tabs too (#105), so the page takes the drop and passes
    // the files to WebView2, which hands the app their paths (apps/desktop `dropped_paths`).
    void this.tauri.event.listen<string[]>("drop-files", (event) => {
      if (event.payload.length > 0) drop({ path: event.payload[0] });
    });
    void this.tauri.event.listen<boolean>("drag-files", (event) => hover(event.payload));
    const host = webview2();
    if (host) listenForFileDrops(window, (files) => host.postMessageWithAdditionalObjects("taktloft:drop-files", files), hover);
  }
  setTitle(title: string): void {
    document.title = title;
    void this.tauri.window.getCurrentWindow().setTitle(title);
  }
  edit(command: Uint8Array) {
    return this.bytes("edit", command);
  }
  async play(bar: number, settings: PlaySettings, beat?: Id | null) {
    await this.tauri.core.invoke("play", {
      bar,
      beat: beat ? idText(beat) : null,
      offset: null,
      speed: settings.speed,
      metronome: settings.metronome,
      countIn: settings.countIn,
      loopFrom: settings.loop?.[0] ?? null,
      loopTo: settings.loop?.[1] ?? null,
    });
  }
  async pause() {
    await this.tauri.core.invoke("pause");
  }
  async beatAt(bar: number, offset: number, staff: Id, voice: number): Promise<Id | null> {
    const beat = (await this.tauri.core.invoke("beat_at", { bar, offset, staff: idText(staff), voice })) as string | null;
    return beat ? parseIdText(beat) : null;
  }
  async playback(): Promise<PlaybackStatus> {
    return JSON.parse((await this.tauri.core.invoke("playback")) as string) as PlaybackStatus;
  }
  async mixer(): Promise<MixState> {
    return JSON.parse((await this.tauri.core.invoke("mixer")) as string) as MixState;
  }
  async setMixer(track: number | null, change: MixChange) {
    await this.tauri.core.invoke("set_mixer", {
      track,
      volume: change.volume ?? null,
      pan: change.pan ?? null,
      mute: change.mute ?? null,
      solo: change.solo ?? null,
      master: change.master ?? null,
      metronome: change.metronome ?? null,
    });
  }
  async plugins(): Promise<PluginList> {
    return JSON.parse((await this.tauri.core.invoke("plugins")) as string) as PluginList;
  }
  async rescanPlugins() {
    await this.tauri.core.invoke("rescan_plugins");
  }
  async inserts(): Promise<InsertState> {
    return JSON.parse((await this.tauri.core.invoke("inserts")) as string) as InsertState;
  }
  async addInsert(track: number | null, plugin: string): Promise<InsertState> {
    return JSON.parse((await this.tauri.core.invoke("insert_add", { track, plugin })) as string) as InsertState;
  }
  async changeInsert(id: number, change: InsertAction): Promise<InsertState> {
    const to = change.action === "move" ? change.to : null;
    const on = change.action === "bypass" || change.action === "editor" ? change.on : null;
    const amp =
      change.action === "amp" ? { preset: change.preset ?? null, knobs: change.knobs ?? null, commit: change.commit } : {};
    return JSON.parse(
      (await this.tauri.core.invoke("insert_change", { id, action: change.action, to, on, ...amp })) as string,
    ) as InsertState;
  }
  async sounds(): Promise<SoundState> {
    return JSON.parse((await this.tauri.core.invoke("sounds")) as string) as SoundState;
  }
  async setSound(track: number, kind: SoundKind, plugin?: string): Promise<SoundState> {
    return JSON.parse(
      (await this.tauri.core.invoke("set_sound", { track, kind, plugin: plugin ?? null })) as string,
    ) as SoundState;
  }
  async soundEditor(track: number, open: boolean): Promise<SoundState> {
    return JSON.parse((await this.tauri.core.invoke("sound_editor", { track, open })) as string) as SoundState;
  }
  async restoreSounds(): Promise<SoundState> {
    return JSON.parse((await this.tauri.core.invoke("restore_sounds")) as string) as SoundState;
  }
  private async downloadCommand(command: string, args?: Record<string, unknown>): Promise<DownloadState> {
    return JSON.parse((await this.tauri.core.invoke(command, args)) as string) as DownloadState;
  }
  async downloads(): Promise<DownloadState> {
    return this.downloadCommand("downloads_state");
  }
  async downloadStart(id: string): Promise<DownloadState> {
    return this.downloadCommand("download_start", { id });
  }
  async downloadCancel(id: string): Promise<DownloadState> {
    return this.downloadCommand("download_cancel", { id });
  }
  async downloadRemove(id: string): Promise<DownloadState> {
    return this.downloadCommand("download_remove", { id });
  }
  async downloadAnswer(id: string, answer: DownloadAnswer): Promise<DownloadState> {
    return this.downloadCommand("download_answer", { id, answer });
  }
  async exportAudio(request: AudioExportRequest): Promise<"started" | "cancelled"> {
    return (await this.tauri.core.invoke("export_audio", { options: exportParams(request) })) as "started" | "cancelled";
  }
  async exportStatus(): Promise<AudioExportStatus> {
    return JSON.parse((await this.tauri.core.invoke("export_status")) as string) as AudioExportStatus;
  }
  async exportCancel(): Promise<void> {
    await this.tauri.core.invoke("export_cancel");
  }
  async deliverExport(): Promise<void> {}
  async report(kind: string, data: unknown) {
    await this.tauri.core.invoke("report", { kind, data: JSON.stringify(data) });
  }
  // Editing (M2)
  async copy(selection: Uint8Array): Promise<CopyResult> {
    return JSON.parse((await this.tauri.core.invoke("copy", selection)) as string) as CopyResult;
  }
  async readClipboard(): Promise<string | undefined> {
    // Natively: WebKitGTK (Linux) refuses navigator.clipboard.readText().
    return ((await this.tauri.core.invoke("read_clipboard").catch(() => null)) as string | null) ?? undefined;
  }
  async editorInfo(): Promise<EditorInfo> {
    return (await this.tauri.core.invoke("editor_info")) as EditorInfo;
  }
  /** A command's error: the engine's refusal is JSON with a problem code. */
  private async call(command: string, args?: unknown): Promise<unknown> {
    try {
      return await this.tauri.core.invoke(command, args);
    } catch (error) {
      if (typeof error === "string" && error.startsWith('{"problem"')) {
        const refusal = JSON.parse(error) as { problem: number; detail: string };
        throw new ProblemError(refusal.problem, refusal.detail);
      }
      throw error;
    }
  }
  async lyrics(): Promise<LyricText[]> {
    return JSON.parse((await this.call("lyrics_text", {})) as string) as LyricText[];
  }
  async inspect(target: Target): Promise<Inspection> {
    return JSON.parse((await this.call("inspect", { request: JSON.stringify(target) })) as string) as Inspection;
  }
  async inspectSet(change: InspectorSet): Promise<ArrayBuffer> {
    return this.bytesFrom(await this.call("inspect_set", { request: JSON.stringify(change) }));
  }
  async drumGrid(request: DrumGridRequest): Promise<DrumGrid> {
    return JSON.parse((await this.call("drum_grid", { request: JSON.stringify(request) })) as string) as DrumGrid;
  }
  async drumGridSet(request: DrumGridSet): Promise<ArrayBuffer> {
    return this.bytesFrom(await this.call("drum_grid_set", { request: JSON.stringify(request) }));
  }
  async drumGridWrite(request: DrumGridWrite): Promise<ArrayBuffer> {
    return this.bytesFrom(await this.call("drum_grid_write", { request: JSON.stringify(request) }));
  }
  async sections(): Promise<SectionList> {
    return JSON.parse((await this.call("sections")) as string) as SectionList;
  }
  async overview(): Promise<Overview> {
    return JSON.parse((await this.call("overview")) as string) as Overview;
  }
  async automation(): Promise<AutomationData> {
    return JSON.parse((await this.call("automation")) as string) as AutomationData;
  }
  async automationSet(request: AutomationSet): Promise<ArrayBuffer> {
    return this.bytesFrom(await this.call("automation_set", { request: JSON.stringify(request) }));
  }
  private bytesFrom(result: unknown): ArrayBuffer {
    if (result instanceof ArrayBuffer) return result;
    if (ArrayBuffer.isView(result)) return result.buffer as ArrayBuffer;
    return new Uint8Array(result as number[]).buffer;
  }
}

class HttpTransport implements Transport {
  readonly name = "http";
  /** From the engine once `editorInfo` has been asked (the editor does at start). */
  private nativeExtension = "tlft";
  private async bytes(path: string, body?: Uint8Array): Promise<ArrayBuffer> {
    const response = await fetch(path, body ? { method: "POST", body: body as BodyInit } : undefined);
    if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`);
    return response.arrayBuffer();
  }
  async config(): Promise<Config> {
    const params = new URLSearchParams(location.search);
    return {
      benchKeys: Number(params.get("bench") ?? 0),
      benchIpc: params.has("ipc"),
      keyboardTest: params.has("keyboard"),
    };
  }
  atlas() {
    return this.bytes("api/atlas");
  }
  view(width: number, page: boolean, keep?: number) {
    return this.bytes(`api/view?width=${width}&page=${page ? 1 : 0}${keep === undefined ? "" : `&keep=${keep}`}`);
  }
  columns(from: number, to: number) {
    return this.bytes(`api/columns?from=${from}&to=${to}`);
  }
  async showTracks(tracks: number[] | null, width: number, page: boolean) {
    const list = tracks === null ? "" : `&tracks=${tracks.join(",")}`;
    const response = await fetch(`api/tracks?width=${width}&page=${page ? 1 : 0}${list}`, { method: "POST" });
    if (!response.ok) throw new Error(`api/tracks: ${response.status} ${await response.text()}`);
    return response.arrayBuffer();
  }
  async startFile(): Promise<StartFile> {
    return (await (await fetch("api/start")).json()) as StartFile;
  }
  chooseSong(): Promise<SongSource | null> {
    // A file input stands in for the open dialog; the browser shows its own.
    return new Promise((resolve) => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = [`.${this.nativeExtension}`, ...IMPORT_EXTENSIONS].join(",");
      input.addEventListener("change", () => {
        const file = input.files?.[0];
        resolve(file ? { file } : null);
      });
      input.addEventListener("cancel", () => resolve(null));
      input.click();
    });
  }
  private async tabs(path: string, body?: string): Promise<SongTabs> {
    const response = await fetch(path, path.startsWith("api/songs/") ? { method: "POST", body } : undefined);
    if (response.status === 409) throw new Error("unsaved");
    if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`);
    return fixTabs((await response.json()) as SongTabs);
  }
  songs(): Promise<SongTabs> {
    return this.tabs("api/songs");
  }
  newSong(track: string, stylesheet?: string): Promise<SongTabs> {
    return this.tabs(`api/songs/new?track=${encodeURIComponent(track)}`, stylesheet);
  }
  demoSong(): Promise<SongTabs> {
    return this.tabs("api/songs/demo");
  }
  async lastSession(): Promise<LastSessionSong[]> {
    return ((await (await fetch("api/last-session")).json()) as { songs: LastSessionSong[] }).songs;
  }
  restoreSession(): Promise<SongTabs> {
    return this.tabs("api/songs/restore");
  }
  switchSong(id: string): Promise<SongTabs> {
    return this.tabs(`api/songs/switch?id=${encodeURIComponent(id)}`);
  }
  closeSong(id: string, discard: boolean, track: string): Promise<SongTabs> {
    return this.tabs(`api/songs/close?id=${encodeURIComponent(id)}&discard=${discard ? 1 : 0}&track=${encodeURIComponent(track)}`);
  }
  moveSong(id: string, to: number): Promise<SongTabs> {
    return this.tabs(`api/songs/move?id=${encodeURIComponent(id)}&to=${to}`);
  }
  async open(source: SongSource): Promise<void> {
    if (!("file" in source)) return this.openRecent(source.path);
    const name = source.file.name;
    let bytes: ArrayBuffer;
    try {
      bytes = await source.file.arrayBuffer();
    } catch (error) {
      throw new OpenFailure({ kind: "unreadable", name, detail: String(error) });
    }
    const response = await fetch(`api/open?name=${encodeURIComponent(name)}`, {
      method: "POST",
      body: bytes,
    });
    if (response.ok) return;
    const problem = (await response.json().catch(() => null)) as Partial<OpenProblem> | null;
    throw new OpenFailure({
      kind: problem?.kind ?? "unsupported",
      name,
      detail: problem?.detail ?? `${response.status}`,
    });
  }
  async save(asNew: boolean): Promise<SaveResult> {
    let name: string | null = null;
    if (asNew) {
      const info = await this.songInfo();
      name = window.prompt(m.saveAsPrompt(), info.file ? (info.file.split(/[\\/]/).pop() ?? "") : "");
      if (name === null) return { status: "cancelled", name: "" };
    }
    for (;;) {
      const query = name === null ? "" : `?name=${encodeURIComponent(name)}`;
      const response = await fetch(`api/save${query}`, { method: "POST" });
      if (response.status === 409) {
        // The song has no file yet: the browser has no save dialog, so it asks for a name.
        const need = (await response.json()) as { suggest: string };
        name = window.prompt(m.saveAsPrompt(), need.suggest);
        if (name === null) return { status: "cancelled", name: "" };
        continue;
      }
      if (!response.ok) {
        const refusal = (await response.json().catch(() => null)) as { detail?: string } | null;
        throw new Error(refusal?.detail ?? `${response.status}`);
      }
      const saved = decodeURIComponent(response.headers.get("X-Taktloft-Name") ?? name ?? "song");
      // The browser keeps the file too: a download.
      const url = URL.createObjectURL(await response.blob());
      const link = document.createElement("a");
      link.href = url;
      link.download = saved;
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 10_000);
      return { status: "saved", name: saved };
    }
  }
  async songInfo(): Promise<SongInfo> {
    return (await (await fetch("api/song")).json()) as SongInfo;
  }
  async sessionState(): Promise<SessionState> {
    return (await (await fetch("api/session")).json()) as SessionState;
  }
  async setViewState(view: ViewState): Promise<void> {
    await fetch("api/view-state", { method: "POST", body: JSON.stringify(view) });
  }
  onCloseRequested(): void {
    // A browser asks by itself (`beforeunload`, see session.ts).
  }
  async quit(): Promise<void> {}
  /** A song of the recent list: the devserver reads it by its path (only those). */
  private async openRecent(path: string): Promise<void> {
    const response = await fetch(`api/open-recent?path=${encodeURIComponent(path)}`, { method: "POST" });
    if (response.ok) return;
    const problem = (await response.json().catch(() => null)) as Partial<OpenProblem> | null;
    throw new OpenFailure({
      kind: problem?.kind ?? "unreadable",
      name: path.split(/[\\/]/).pop() ?? path,
      detail: problem?.detail ?? `${response.status}`,
    });
  }
  async recentFiles(): Promise<RecentFile[]> {
    return (await (await fetch("api/recent")).json()) as RecentFile[];
  }
  async forgetRecent(path: string): Promise<RecentFile[]> {
    return (await (await fetch(`api/recent/forget?path=${encodeURIComponent(path)}`, { method: "POST" })).json()) as RecentFile[];
  }
  onDrop(drop: (source: SongSource) => void, hover: (over: boolean) => void): void {
    listenForFileDrops(window, (files) => drop({ file: files[0] }), hover);
  }
  setTitle(title: string): void {
    document.title = title;
  }
  edit(command: Uint8Array) {
    return this.bytes("api/edit", command);
  }
  async play(bar: number, settings: PlaySettings, beat?: Id | null) {
    const params = new URLSearchParams({
      bar: String(bar),
      ...(beat ? { beat: idText(beat) } : {}),
      speed: String(settings.speed),
      metronome: settings.metronome ? "1" : "0",
      countIn: settings.countIn ? "1" : "0",
    });
    if (settings.loop) {
      params.set("loopFrom", String(settings.loop[0]));
      params.set("loopTo", String(settings.loop[1]));
    }
    const response = await fetch(`api/play?${params}`, { method: "POST" });
    if (!response.ok) throw new Error(await response.text());
  }
  async pause() {
    await fetch("api/pause", { method: "POST" });
  }
  async beatAt(bar: number, offset: number, staff: Id, voice: number): Promise<Id | null> {
    const params = new URLSearchParams({ bar: String(bar), offset: String(offset), staff: idText(staff), voice: String(voice) });
    const response = await fetch(`api/beat-at?${params}`);
    if (!response.ok) return null;
    const { beat } = (await response.json()) as { beat: string | null };
    return beat ? parseIdText(beat) : null;
  }
  async playback(): Promise<PlaybackStatus> {
    const response = await fetch("api/playback");
    return (await response.json()) as PlaybackStatus;
  }
  async mixer(): Promise<MixState> {
    const response = await fetch("api/mixer");
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as MixState;
  }
  async setMixer(track: number | null, change: MixChange) {
    const params = new URLSearchParams();
    if (track !== null) params.set("track", String(track));
    if (change.volume !== undefined) params.set("volume", String(change.volume));
    if (change.pan !== undefined) params.set("pan", String(change.pan));
    if (change.mute !== undefined) params.set("mute", change.mute ? "1" : "0");
    if (change.solo !== undefined) params.set("solo", change.solo ? "1" : "0");
    if (change.master !== undefined) params.set("master", String(change.master));
    if (change.metronome !== undefined) params.set("metronome", String(change.metronome));
    await fetch(`api/mixer?${params}`, { method: "POST" });
  }
  async plugins(): Promise<PluginList> {
    const response = await fetch("api/plugins");
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as PluginList;
  }
  async rescanPlugins() {
    await fetch("api/plugins/scan", { method: "POST" });
  }
  async inserts(): Promise<InsertState> {
    const response = await fetch("api/inserts");
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as InsertState;
  }
  private async insertRequest(path: string): Promise<InsertState> {
    const response = await fetch(path, { method: "POST" });
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as InsertState;
  }
  async addInsert(track: number | null, plugin: string): Promise<InsertState> {
    const where = track === null ? "master" : String(track);
    return this.insertRequest(`api/inserts/add?track=${where}&plugin=${encodeURIComponent(plugin)}`);
  }
  async changeInsert(id: number, change: InsertAction): Promise<InsertState> {
    const extra =
      change.action === "move"
        ? `&to=${change.to}`
        : change.action === "bypass"
          ? `&on=${change.on ? 1 : 0}`
          : change.action === "editor"
            ? `&open=${change.on ? 1 : 0}`
            : change.action === "amp"
              ? (change.preset ? `&preset=${change.preset}` : "") +
                Object.entries(change.knobs ?? {})
                  .map(([name, value]) => `&${name}=${value}`)
                  .join("") +
                `&commit=${change.commit ? 1 : 0}`
              : "";
    return this.insertRequest(`api/inserts/${change.action}?id=${id}${extra}`);
  }
  async sounds(): Promise<SoundState> {
    const response = await fetch("api/sounds");
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as SoundState;
  }
  private async soundRequest(path: string): Promise<SoundState> {
    const response = await fetch(path, { method: "POST" });
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as SoundState;
  }
  async setSound(track: number, kind: SoundKind, plugin?: string): Promise<SoundState> {
    const key = plugin === undefined ? "" : `&plugin=${encodeURIComponent(plugin)}`;
    return this.soundRequest(`api/sounds/set?track=${track}&kind=${kind}${key}`);
  }
  async soundEditor(track: number, open: boolean): Promise<SoundState> {
    return this.soundRequest(`api/sounds/editor?track=${track}&open=${open ? 1 : 0}`);
  }
  async restoreSounds(): Promise<SoundState> {
    return this.soundRequest("api/sounds/restore");
  }
  async downloads(): Promise<DownloadState> {
    const response = await fetch("api/downloads");
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as DownloadState;
  }
  private async downloadRequest(action: string, id: string, extra = ""): Promise<DownloadState> {
    const response = await fetch(`api/downloads/${action}?id=${encodeURIComponent(id)}${extra}`, { method: "POST" });
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as DownloadState;
  }
  async downloadStart(id: string): Promise<DownloadState> {
    return this.downloadRequest("start", id);
  }
  async downloadCancel(id: string): Promise<DownloadState> {
    return this.downloadRequest("cancel", id);
  }
  async downloadRemove(id: string): Promise<DownloadState> {
    return this.downloadRequest("remove", id);
  }
  async downloadAnswer(id: string, answer: DownloadAnswer): Promise<DownloadState> {
    return this.downloadRequest("answer", id, `&answer=${answer}`);
  }
  async exportAudio(request: AudioExportRequest): Promise<"started" | "cancelled"> {
    // The browser has no save dialog: the files are downloaded when they are done.
    const response = await fetch(`api/export?${new URLSearchParams(exportParams(request))}`, { method: "POST" });
    if (!response.ok) throw new Error(await response.text());
    return "started";
  }
  async exportStatus(): Promise<AudioExportStatus> {
    return (await (await fetch("api/export/status")).json()) as AudioExportStatus;
  }
  async exportCancel(): Promise<void> {
    await fetch("api/export/cancel", { method: "POST" });
  }
  async deliverExport(files: string[]): Promise<void> {
    for (let n = 0; n < files.length; n++) {
      const response = await fetch(`api/export/file?n=${n}`);
      if (!response.ok) continue;
      const name = decodeURIComponent(response.headers.get("X-Taktloft-Name") ?? `export-${n}`);
      const url = URL.createObjectURL(await response.blob());
      const link = document.createElement("a");
      link.href = url;
      link.download = name;
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 10_000);
    }
  }
  async report(kind: string, data: unknown) {
    await fetch(`api/report?kind=${encodeURIComponent(kind)}`, { method: "POST", body: JSON.stringify(data) });
  }
  // Editing (M2)
  async copy(selection: Uint8Array): Promise<CopyResult> {
    const response = await fetch("api/copy", { method: "POST", body: selection as BodyInit });
    if (!response.ok) throw new Error(`api/copy: ${response.status} ${await response.text()}`);
    return (await response.json()) as CopyResult;
  }
  async readClipboard(): Promise<string | undefined> {
    try {
      return await navigator.clipboard.readText();
    } catch {
      return undefined;
    }
  }
  async editorInfo(): Promise<EditorInfo> {
    const response = await fetch("api/editor-info");
    if (!response.ok) throw new Error(`api/editor-info: ${response.status}`);
    const info = (await response.json()) as EditorInfo;
    this.nativeExtension = info.nativeExtension;
    return info;
  }
  /** POSTs JSON; a refusal (422) becomes a `ProblemError`. */
  private async post(path: string, body?: unknown): Promise<Response> {
    const response = await fetch(path, { method: "POST", body: body === undefined ? undefined : JSON.stringify(body) });
    if (response.status === 422) {
      const refusal = (await response.json()) as { problem: number; detail: string };
      throw new ProblemError(refusal.problem, refusal.detail);
    }
    if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`);
    return response;
  }
  async lyrics(): Promise<LyricText[]> {
    return (await (await fetch("api/lyrics")).json()) as LyricText[];
  }
  async inspect(target: Target): Promise<Inspection> {
    return (await (await this.post("api/inspect", target)).json()) as Inspection;
  }
  async inspectSet(change: InspectorSet): Promise<ArrayBuffer> {
    return (await this.post("api/inspect/set", change)).arrayBuffer();
  }
  async drumGrid(request: DrumGridRequest): Promise<DrumGrid> {
    return (await (await this.post("api/drums", request)).json()) as DrumGrid;
  }
  async drumGridSet(request: DrumGridSet): Promise<ArrayBuffer> {
    return (await this.post("api/drums/set", request)).arrayBuffer();
  }
  async drumGridWrite(request: DrumGridWrite): Promise<ArrayBuffer> {
    return (await this.post("api/drums/write", request)).arrayBuffer();
  }
  async overview(): Promise<Overview> {
    const response = await fetch("api/overview");
    if (!response.ok) throw new Error(`api/overview: ${response.status}`);
    return (await response.json()) as Overview;
  }
  async automation(): Promise<AutomationData> {
    const response = await fetch("api/automation");
    if (!response.ok) throw new Error(`api/automation: ${response.status}`);
    return (await response.json()) as AutomationData;
  }
  async automationSet(request: AutomationSet): Promise<ArrayBuffer> {
    return (await this.post("api/automation/set", request)).arrayBuffer();
  }
  async sections(): Promise<SectionList> {
    const response = await fetch("api/sections");
    if (!response.ok) throw new Error(`api/sections: ${response.status}`);
    return (await response.json()) as SectionList;
  }
}

export function connect(): Transport {
  const tauri = (window as unknown as { __TAURI__?: TauriGlobal }).__TAURI__;
  return tauri ? new TauriTransport(tauri) : new HttpTransport();
}
