// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The transport of the desktop app: Tauri's IPC.

import type { BeatText, DrumGrid, DrumGridRequest, DrumGridSet, DrumGridWrite, Inspection, InspectorSet, InstrumentNotes, InstrumentRequest, LyricText, SectionList, StatusInfo, Target } from "./api";
import { ProblemError } from "./api";
import type { AutomationData } from "./automation";
import type { AutomationSet, Config, CopyResult, EditorInfo, History, Overview, Transport } from "./contract";
import { listenForFileDrops } from "./filedrops";
import { type Id, idText, parseIdText } from "./protocol";
import type { UpdateState } from "./updates";
import { kindArguments, type LayoutKind } from "./viewmodes";
import {
  type ExportReport,
  type ExportStart,
  fixTabs,
  OpenFailure,
  type OpenProblem,
  type PrintLayout,
  type RecentFile,
  type SaveResult,
  type ScoreExportRequest,
  type SessionState,
  type SongData,
  type SongInfo,
  type SongSource,
  type SongTabs,
  type StartFile,
  type ViewState,
} from "./songs";
import type { LastSessionSongs, SongTabs as SongTabsAnswer } from "./songs.gen";
import {
  type AudioExportRequest,
  type AmpPreset,
  type AudioExportStatus,
  type DownloadAnswer,
  type DownloadState,
  exportParams,
  type InsertAction,
  type InsertState,
  type InstrumentEntry,
  type MixChange,
  type AudioInputs,
  type AudioOutput,
  type TunerRequest,
  type TunerStatus,
  type MixState,
  type OutputChoice,
  type PlaybackStatus,
  type PlaySettings,
  type PluginList,
  type SoundKind,
  type SoundFontPresets,
  type SoundState,
} from "./sound";

/** WebView2's way to pass dropped files to the app, which reads their paths (Windows). */
interface WebView2 {
  postMessageWithAdditionalObjects(message: string, objects: ArrayLike<unknown>): void;
}

function webview2(): WebView2 | undefined {
  const chrome = (window as unknown as { chrome?: { webview?: Partial<WebView2> } }).chrome;
  return chrome?.webview?.postMessageWithAdditionalObjects ? (chrome.webview as WebView2) : undefined;
}

export interface TauriGlobal {
  core: { invoke(command: string, args?: unknown, options?: unknown): Promise<unknown> };
  event: { listen<T>(event: string, handler: (event: { payload: T }) => void): Promise<() => void> };
  window: { getCurrentWindow(): { setTitle(title: string): Promise<void> } };
}

function isProblem(value: unknown): value is OpenProblem {
  return typeof value === "object" && value !== null && "kind" in value && "detail" in value;
}

export class TauriTransport implements Transport {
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
  view(width: number, kind: LayoutKind, room: number, keep?: number) {
    return this.bytes("view", keep === undefined ? { width, ...kindArguments(kind), room } : { width, ...kindArguments(kind), room, keep });
  }
  columns(from: number, to: number) {
    return this.bytes("columns", { from, to });
  }
  async setChecks(bars: boolean, notes: boolean) {
    await this.tauri.core.invoke("set_checks", { bars, notes });
  }
  async setAudition(on: boolean) {
    await this.tauri.core.invoke("set_audition", { on });
  }
  showTracks(tracks: number[] | null, width: number, kind: LayoutKind, room: number) {
    return this.bytes("tracks", { tracks, width, ...kindArguments(kind), room });
  }
  async startFile(): Promise<StartFile> {
    return (await this.tauri.core.invoke("start_file")) as StartFile;
  }
  async chooseSong(): Promise<SongSource | null> {
    const path = (await this.tauri.core.invoke("open_dialog")) as string | null;
    return path === null ? null : { path };
  }
  private async tabs(command: string, args?: Record<string, unknown>): Promise<SongTabs> {
    return fixTabs(JSON.parse((await this.tauri.core.invoke(command, args)) as string) as SongTabsAnswer);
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
  async lastSession(): Promise<LastSessionSongs> {
    return JSON.parse((await this.tauri.core.invoke("last_session")) as string) as LastSessionSongs;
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
  async save(asNew: boolean, replace = false): Promise<SaveResult> {
    return (await this.tauri.core.invoke("save", { asNew, replace })) as SaveResult;
  }
  async songInfo(): Promise<SongInfo> {
    return JSON.parse((await this.tauri.core.invoke("song_info")) as string) as SongInfo;
  }
  async sessionState(): Promise<SessionState> {
    const song = await this.songInfo();
    const view = JSON.parse((await this.tauri.core.invoke("view_state")) as string) as ViewState | null;
    return { song, view, data: await this.songData() };
  }
  async songData(): Promise<SongData> {
    return (await this.tauri.core.invoke("song_data")) as SongData;
  }
  async setSongData(key: string, value: unknown): Promise<void> {
    await this.tauri.core.invoke("set_song_data", { key, value: JSON.stringify(value) });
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
  async softwareRendering(): Promise<boolean> {
    return (await this.tauri.core.invoke("software_rendering")) as boolean;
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
      silentCountIn: settings.silentCountIn,
      trainerFrom: settings.trainer?.from ?? null,
      trainerTo: settings.trainer?.to ?? null,
      trainerStep: settings.trainer?.step ?? null,
      trainerRepeats: settings.trainer?.repeats ?? null,
      trainerAt: settings.trainer?.at ?? null,
      keep: settings.keep ? 1 : null,
      loopFrom: settings.loop?.from.bar ?? null,
      loopFromBeat: settings.loop?.from.beat ? idText(settings.loop.from.beat) : null,
      loopTo: settings.loop?.to.bar ?? null,
      loopToBeat: settings.loop?.to.beat ? idText(settings.loop.to.beat) : null,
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
  async audioOutput(): Promise<AudioOutput> {
    return JSON.parse((await this.tauri.core.invoke("audio_output")) as string) as AudioOutput;
  }
  async setAudioOutput(choice: OutputChoice): Promise<AudioOutput> {
    const { device, exclusive, buffer } = choice;
    const args = { id: device?.id ?? null, name: device?.name ?? null, exclusive, buffer };
    return JSON.parse((await this.tauri.core.invoke("set_audio_output", args)) as string) as AudioOutput;
  }
  async testSound(): Promise<AudioOutput> {
    return JSON.parse((await this.tauri.core.invoke("test_sound")) as string) as AudioOutput;
  }
  async audioInputs(): Promise<AudioInputs> {
    return (await this.tauri.core.invoke("audio_inputs")) as AudioInputs;
  }
  async tuner({ input, strings, a4, one }: TunerRequest): Promise<TunerStatus> {
    return (await this.tauri.core.invoke("tuner", { ...input, strings, a4, one })) as TunerStatus;
  }
  async tunerStop(): Promise<void> {
    await this.tauri.core.invoke("tuner_stop");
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
  async mixerStep(track: number | null, before: MixChange, routing = false): Promise<number | null> {
    const args = { track, routing, volume: before.volume ?? null, pan: before.pan ?? null, master: before.master ?? null };
    return ((await this.tauri.core.invoke("mixer_step", args)) as { step: number | null }).step;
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
  async addInsert(track: number | null, plugin: string, preset?: AmpPreset): Promise<InsertState> {
    return JSON.parse((await this.tauri.core.invoke("insert_add", { track, plugin, preset: preset ?? null })) as string) as InsertState;
  }
  async saveChain(track: number | null) {
    await this.tauri.core.invoke("insert_change", { action: "saveChain", track });
  }
  async loadChain(track: number | null, chain: string): Promise<InsertState> {
    return JSON.parse((await this.tauri.core.invoke("insert_change", { action: "loadChain", track, chain })) as string) as InsertState;
  }
  async pluginParameters(track:number,id:number):Promise<[number,string,number,boolean][]>{
    return JSON.parse(await this.tauri.core.invoke("insert_change",{action:"parameters",track,id}) as string)
  }
  async changeInsert(id: number, change: InsertAction): Promise<InsertState> {
    const to = change.action === "copy" || change.action === "move" ? change.to : null;
    const on = change.action === "bypass" || change.action === "editor" ? change.on : null;
    const amp =
      change.action === "amp" ? { preset: change.preset ?? null, knobs: change.knobs ?? null, commit: change.commit } : {};
    return JSON.parse(
      (await this.tauri.core.invoke("insert_change", { id, track: change.action === "copy" || change.action === "soloOnly" ? change.track : null, action: change.action, to, on, routing: change.action==="route"?change.routing:null, hold: change.action === "route" && change.hold === true, ...amp })) as string,
    ) as InsertState;
  }
  async sounds(): Promise<SoundState> {
    return JSON.parse((await this.tauri.core.invoke("sounds")) as string) as SoundState;
  }
  async soundFontPresets(): Promise<SoundFontPresets> {
    return JSON.parse((await this.tauri.core.invoke("soundfont_presets")) as string) as SoundFontPresets;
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
  async joinMixer(on: boolean): Promise<void> {
    await this.tauri.core.invoke("join_mixer", { on });
  }
  private async downloadCommand(command: string, args?: Record<string, unknown>): Promise<DownloadState> {
    return JSON.parse((await this.tauri.core.invoke(command, args)) as string) as DownloadState;
  }
  async updateState(): Promise<UpdateState> {
    return (await this.tauri.core.invoke("update_state")) as UpdateState;
  }
  async updateCheck(prereleases: boolean): Promise<UpdateState> {
    return (await this.tauri.core.invoke("update_check", { prereleases })) as UpdateState;
  }
  async updateDownload(): Promise<UpdateState> {
    return (await this.tauri.core.invoke("update_download")) as UpdateState;
  }
  async updateCancel(): Promise<UpdateState> {
    return (await this.tauri.core.invoke("update_cancel")) as UpdateState;
  }
  async updateInstall(): Promise<void> {
    try {
      await this.tauri.core.invoke("update_install");
    } catch (error) {
      throw new Error(typeof error === "string" ? error : error instanceof Error ? error.message : String(error));
    }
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
  async printLayout(tracks: number[] | null): Promise<PrintLayout> {
    return (await this.tauri.core.invoke("print_layout", { tracks })) as PrintLayout;
  }
  async printPage(tracks: number[] | null, page: number): Promise<Blob> {
    const svg = (await this.tauri.core.invoke("print_page", { tracks, page })) as ArrayBuffer;
    return new Blob([svg], { type: "image/svg+xml" });
  }
  async printDone(): Promise<void> {
    await this.tauri.core.invoke("print_done");
  }
  async printWindow(width: number, height: number): Promise<boolean | null> {
    return (await this.tauri.core.invoke("print_window", { width, height })) as boolean | null;
  }
  async exportIssues(format: string, tracks: number[] | null, staves: string | null): Promise<ExportReport> {
    return (await this.tauri.core.invoke("export_issues", { format, tracks, staves })) as ExportReport;
  }
  async exportScore(request: ScoreExportRequest): Promise<ExportStart> {
    return (await this.tauri.core.invoke("export_score", { ...request })) as ExportStart;
  }
  async exportAudio(request: AudioExportRequest, replace: boolean): Promise<"started" | "cancelled"> {
    return (await this.tauri.core.invoke("export_audio", { options: exportParams(request, replace) })) as "started" | "cancelled";
  }
  async exportStatus(): Promise<AudioExportStatus> {
    return JSON.parse((await this.tauri.core.invoke("export_status")) as string) as AudioExportStatus;
  }
  async exportCancel(): Promise<void> {
    await this.tauri.core.invoke("export_cancel");
  }
  async deliverExport(): Promise<void> {}
  readonly opensExports = true;
  async openExport(what: "file" | "folder"): Promise<void> {
    await this.tauri.core.invoke("export_open", { what });
  }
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
  async instruments(): Promise<InstrumentEntry[]> {
    return (await this.tauri.core.invoke("instruments")) as InstrumentEntry[];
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
  async texts(): Promise<BeatText[]> {
    return JSON.parse((await this.call("beat_texts", {})) as string) as BeatText[];
  }
  async statusBar(target: Target): Promise<StatusInfo> {
    return JSON.parse((await this.call("status_bar", { request: JSON.stringify(target) })) as string) as StatusInfo;
  }

  async inspect(target: Target): Promise<Inspection> {
    return JSON.parse((await this.call("inspect", { request: JSON.stringify(target) })) as string) as Inspection;
  }
  async inspectSet(change: InspectorSet): Promise<ArrayBuffer> {
    return this.bytesFrom(await this.call("inspect_set", { request: JSON.stringify(change) }));
  }
  async instrumentNotes(request: InstrumentRequest): Promise<InstrumentNotes> {
    return JSON.parse((await this.call("instrument_notes", { request: JSON.stringify(request) })) as string) as InstrumentNotes;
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
  async history(): Promise<History> {
    return JSON.parse((await this.call("history")) as string) as History;
  }

  async overview(): Promise<Overview> {
    return JSON.parse((await this.call("overview")) as string) as Overview;
  }
  async automationGrid(from:number,to:number):Promise<[number,number][][]>{
    return JSON.parse(await this.call("automation",{from,to}) as string)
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
