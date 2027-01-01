// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The `Transport` interface, which tauri.ts and http.ts implement, and what it carries about
// the engine itself and editing.

import type { BeatText, DrumGrid, DrumGridRequest, DrumGridSet, DrumGridWrite, History, Inspection, InspectorSet, InstrumentNotes, InstrumentRequest, LyricText, Overview, SectionList, StatusInfo, Target } from "./api";
import type { AutomationData, LaneTarget, Rat, Shape } from "./automation";
import type { Id } from "./protocol";
import type { UpdateState } from "./updates";
import type { LayoutKind } from "./viewmodes";
import type { ExportReport, ExportStart, LastSessionSongs, PrintLayout, RecentFile, SaveResult, ScoreExportRequest, SessionState, SongData, SongInfo, SongSource, SongTabs, StartFile, ViewState } from "./songs";
import type {
  AmpPreset,
  AudioExportRequest,
  AudioExportStatus,
  DownloadAnswer,
  DownloadState,
  InsertAction,
  InsertState,
  InstrumentEntry,
  MixChange,
  AudioInputs,
  AudioOutput,
  TunerRequest,
  TunerStatus,
  MixState,
  OutputChoice,
  PlaybackStatus,
  PlaySettings,
  PluginList,
  SoundFontPresets,
  SoundKind,
  SoundState,
} from "./sound";

/** The track overview (`Engine::overview`): where each track plays, and the sections. */
export type { Overview };
export type { History };

export interface Config {
  /** Run the keystroke benchmark with this many keys after the first page, then report. */
  benchKeys: number;
  /** Time IPC round trips of different sizes after the first page, then report. */
  benchIpc: boolean;
  /** Put the cursor on the first note and report every key and what it did. */
  keyboardTest: boolean;
  /** The app's version (`1.2.3`), which picks the handbook its help links open (#597); `0.0.0`
   *  or empty for a build that is no release. */
  version: string;
}

/** A write to a lane (`engine::automation::AutomationSet`). A point with an `id` keeps it. */
export type AutomationSet = (
  | { op: "put"; target: LaneTarget; track?: string; points: AutomationPointSet[] }
  | { op: "remove"; lane: string }
) & {
  /** The song's revision it was worked out from: refused if the song has changed since (#904). */
  revision?: number;
};

export interface AutomationPointSet {
  id?: string;
  bar: number;
  offset: Rat;
  value: number;
  shape: Shape;
}

export interface Transport {
  readonly name: string;
  config(): Promise<Config>;
  atlas(): Promise<ArrayBuffer>;
  /** Starts a view `width` staff spaces wide: the horizontal one, the page view (systems of that
   * width) or the pages on the song's paper. With `keep`, the UI still holds view `keep` of this song (it was in the
   * back): if that view is still current, the answer has no reset and the UI goes on with it.
   * Every track is at least `room` staff spaces tall (room for the controls beside its name, #571). */
  view(width: number, kind: LayoutKind, room: number, keep?: number): Promise<ArrayBuffer>;
  columns(from: number, to: number): Promise<ArrayBuffer>;
  /** What the score marks as probably wrong (#203), from the next view on. */
  setChecks(bars: boolean, notes: boolean): Promise<void>;
  /** Whether an edit is heard from now on (#768): the changed beat, once, on its track. */
  setAudition(on: boolean): Promise<void>;
  /** Shows only `tracks` (all with null) and starts a new view, like `view`. */
  showTracks(tracks: number[] | null, width: number, kind: LayoutKind, room: number): Promise<ArrayBuffer>;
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
  /** The songs of the last session that can be restored (none once they are), and whether the
   *  last run ended to install an update: then they are brought back without asking (#661). */
  lastSession(): Promise<LastSessionSongs>;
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
  save(asNew: boolean, replace?: boolean): Promise<SaveResult>;
  /** The open song: its name, file and whether it has unsaved changes. */
  songInfo(): Promise<SongInfo>;
  /** The open song and the view the last session kept of it. */
  sessionState(): Promise<SessionState>;
  /** Remembers the view of the open song for the next start. */
  setViewState(view: ViewState): Promise<void>;
  /** What is remembered about the open song for the person using it, by subject (`songdata.ts`);
   * the song and its file don't change by it. */
  songData(): Promise<SongData>;
  /** Remembers `value` about the open song under `key` (null forgets it). */
  setSongData(key: string, value: unknown): Promise<void>;
  /** Calls `handler` when the window is being closed and the song has unsaved changes (the
   * desktop app; a browser warns by itself). The handler decides, then calls `quit`. */
  onCloseRequested(handler: () => void): void;
  /** Closes the app after the user decided about unsaved changes (desktop). */
  quit(): Promise<void>;
  /** The songs opened or saved last, the last first (empty in a browser without a session
   * folder). Each opens with `open({ path })`. */
  recentFiles(): Promise<RecentFile[]>;
  /** The page has no WebGL2 (#423): the desktop app on Linux starts again once with software
   * rendering. True if it is restarting (the window closes), false if that can't help. */
  softwareRendering(): Promise<boolean>;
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
  /** The output devices and what is wrong with the choice (#203). */
  audioOutput(): Promise<AudioOutput>;
  /** Plays there from now on; music that plays goes on there. */
  setAudioOutput(choice: OutputChoice): Promise<AudioOutput>;
  /** Plays a few notes on the output; fails while music plays. */
  testSound(): Promise<AudioOutput>;
  /** The input devices (#202). */
  audioInputs(): Promise<AudioInputs>;
  /** What the tuner hears. The first call opens the input; it closes when nobody asks any more. */
  tuner(request: TunerRequest): Promise<TunerStatus>;
  tunerStop(): Promise<void>;
  /** The mixer of the open song (starts from the file). */
  mixer(): Promise<MixState>;
  /** Changes the mixer; heard at once while playing. `track` is null for the master. */
  setMixer(track: number | null, change: MixChange): Promise<void>;
  /** A volume or pan was let go: its change since `before` (one value) becomes an undo step.
   * The answer is the step's number, null if nothing changed (#863). `routing`: what was
   * changed with `hold` instead (`InsertAction`, #867). */
  mixerStep(track: number | null, before: MixChange, routing?: boolean): Promise<number | null>;
  /** The installed plugins; the first call starts a scan if there is no list yet. */
  plugins(): Promise<PluginList>;
  /** Scans for plugins again, in the background. */
  rescanPlugins(): Promise<void>;
  /** The plugin inserts of the open song (empty after opening another song). */
  inserts(): Promise<InsertState>;
  /** Puts a plugin (by its `key`) at the end of a track's inserts (`track` null: the master).
   * The built-in amp starts with `preset` if given (else the one its track's sound calls for),
   * without a second undo step (the Add Track dialog, #484). */
  addInsert(track: number | null, plugin: string, preset?: AmpPreset): Promise<InsertState>;
  /** Removes, moves, bypasses an insert or opens its window; throws with the reason. */
  saveChain(track: number | null): Promise<void>;
  loadChain(track: number | null, chain: string): Promise<InsertState>;
  pluginParameters(track:number,id:number):Promise<[number,string,number,boolean][]>;
  changeInsert(id: number, change: InsertAction): Promise<InsertState>;
  /** What each track plays on, and what there is to choose from. */
  sounds(): Promise<SoundState>;
  /** The SoundFont's presets a track can be given (bank, program, name; #487), for the Add
   * Track dialog's variations and kits. Waits for the SoundFont. A track's own variation or
   * kit is an edit: `{ track: { bank } }`. */
  soundFontPresets(): Promise<SoundFontPresets>;
  /** Makes a track play `kind` (`plugin` is the instrument's `key`); throws with the reason.
   * Loading a plugin takes as long as it needs; music that plays goes on from the current bar. */
  setSound(track: number, kind: SoundKind, plugin?: string): Promise<SoundState>;
  /** Opens or closes the window of a track's instrument plugin. */
  soundEditor(track: number, open: boolean): Promise<SoundState>;
  /** Loads the song's instrument plugins that weren't installed when it opened (after a
   * download); the music stops. */
  restoreSounds(): Promise<SoundState>;
  /** While on, the sound and amp changes join the undo step of the next edit, so one undo
   * takes them back with it. Turn it on, make the edit, change the sound and amp, turn it off. */
  joinMixer(on: boolean): Promise<void>;
  /** The free instruments on offer, and how their downloads go. */
  downloads(): Promise<DownloadState>;
  /** Starts downloading one in the background; the plugins are scanned again once it is in. */
  downloadStart(id: string): Promise<DownloadState>;
  downloadCancel(id: string): Promise<DownloadState>;
  /** Takes a downloaded instrument out of Taktloft's plugin folder. */
  downloadRemove(id: string): Promise<DownloadState>;
  /** What the user said when asked at start. */
  downloadAnswer(id: string, answer: DownloadAnswer): Promise<DownloadState>;
  /** In-app updates (#252): where they are. Without a host that updates, `unsupported` says so. */
  updateState(): Promise<UpdateState>;
  /** Looks for a newer release; `prereleases`: in the pre-release channel too. Never throws:
   * a failed look is the state's `error`. */
  updateCheck(prereleases: boolean): Promise<UpdateState>;
  /** Starts downloading the update on offer in the background; poll `updateState`. */
  updateDownload(): Promise<UpdateState>;
  updateCancel(): Promise<UpdateState>;
  /** Installs the downloaded update and starts the new version; the songs are closed as when
   * the window closes, so ask about unsaved changes first. Returns only by throwing why not. */
  updateInstall(): Promise<void>;
  /** The pages of a song for print and their preview: the tracks at these indices (null: all). */
  printLayout(tracks: number[] | null): Promise<PrintLayout>;
  /** One of them (0-based) as an SVG drawing. */
  printPage(tracks: number[] | null, page: number): Promise<Blob>;
  /** The pages aren't needed any more. */
  printDone(): Promise<void>;
  /** Opens the system's print window for this page on paper of this size (millimetres), where
   * the page can't do that itself. Whether it was printed; null: use `window.print()`. */
  printWindow(width: number, height: number): Promise<boolean | null>;
  /** What of the tracks at these indices (null: all) a file of this format can't hold as it is,
   * with these staves (MusicXML's option; null: those the song shows). */
  exportIssues(format: string, tracks: number[] | null, staves: string | null): Promise<ExportReport>;
  /** Starts writing the notes as files, after asking where to (the desktop app). */
  exportScore(request: ScoreExportRequest): Promise<ExportStart>;
  /** Starts exporting the song as audio, after asking where to save it (the desktop app); the
   * music stops. "cancelled" if the user didn't choose a file. Throws with the reason. */
  /** `replace`: the answer to the status `exist`; goes on with the file chosen then. */
  exportAudio(request: AudioExportRequest, replace: boolean): Promise<"started" | "cancelled">;
  exportStatus(): Promise<AudioExportStatus>;
  /** Stops the export; its files are removed. */
  exportCancel(): Promise<void>;
  /** Hands over the files of a finished export: the desktop app has written them where the
   * user said; a browser downloads them. */
  deliverExport(files: string[]): Promise<void>;
  /** Whether `openExport` works: the desktop app can, a page in a browser can't. */
  readonly opensExports: boolean;
  /** Opens the file the finished export wrote, or its folder. */
  openExport(what: "file" | "folder"): Promise<void>;
  /** Measurements for whoever started the app (printed by the desktop app). */
  report(kind: string, data: unknown): Promise<void>;
  // Editing (M2)
  /** Copies a selection (binary, `encodeSelection`) into the engine's clipboard; `text` is the
   * ASCII tab for the system clipboard. Throws if there is nothing to copy. */
  copy(selection: Uint8Array): Promise<CopyResult>;
  /** The system clipboard's text, for paste; undefined when there is none or it can't be read
   * (then the engine pastes its own copy). `own`: the text this window copied last; where
   * another one's is there with MusicXML beside it, that is the answer. */
  readClipboard(own?: string): Promise<string | undefined>;
  /** What the editor needs to know about the engine. */
  editorInfo(): Promise<EditorInfo>;
  /** The General MIDI instruments a new track can have: id, family, program, and the DI and
   * amp preset it starts with. The same for every song; the names are the UI's own. */
  instruments(): Promise<InstrumentEntry[]>;
  /** What the inspector shows for the cursor or the selection. */
  inspect(target: Target): Promise<Inspection>;
  /** What the status bar shows for the cursor or the selection. */
  statusBar(target: Target): Promise<StatusInfo>;
  /** The song's lyrics per track, bar and line (the search finds bars by them). */
  lyrics(): Promise<LyricText[]>;
  /** The free texts of the song, the most used first. */
  texts(): Promise<BeatText[]>;
  /** Applies the inspector's changes as one undo step; the answer is an update. Throws `ProblemError`. */
  inspectSet(change: InspectorSet): Promise<ArrayBuffer>;
  drumGrid(request: DrumGridRequest): Promise<DrumGrid>;
  /** Sets or clears one hit; the answer is an update. Throws `ProblemError`. */
  drumGridSet(request: DrumGridSet): Promise<ArrayBuffer>;
  /** Several hits set or cleared as one undo step; the answer is the update. */
  drumGridWrite(request: DrumGridWrite): Promise<ArrayBuffer>;
  /** The instrument of a staff and the notes of some of its bars (the instrument panel, #192). */
  instrumentNotes(request: InstrumentRequest): Promise<InstrumentNotes>;
  sections(): Promise<SectionList>;
  /** The latest steps to undo and to redo (the menus of the two buttons, #865). */
  history(): Promise<History>;
  /** Which bars each track plays in, for the track overview. */
  overview(): Promise<Overview>;
  /** The automation lanes, the bars they sit on and the tempo changes (`Engine::automation`). */
  automationGrid(from:number,to:number):Promise<[number,number][][]>;
  automation(): Promise<AutomationData>;
  /** One change to a lane as one undo step (`Engine::automation_set`); the answer is an update. */
  automationSet(request: AutomationSet): Promise<ArrayBuffer>;
}

/** The answer to `copy` (`Engine::copy`). */
export interface CopyResult {
  /** ASCII tab, for the system clipboard. */
  text: string;
  /** The same as MusicXML, for the system clipboard next to the text; empty for a large selection. */
  musicxml: string;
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
