// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The transport of a browser: HTTP to the same engine (tools/devserver).

import type { BeatText, DrumGrid, DrumGridRequest, DrumGridSet, DrumGridWrite, Inspection, InspectorSet, InstrumentNotes, InstrumentRequest, LyricText, SectionList, StatusInfo, Target } from "./api";
import { ProblemError } from "./api";
import { m } from "../i18n";
import type { AutomationData } from "./automation";
import type { LayoutKind } from "./viewmodes";
import type { AutomationSet, Config, CopyResult, EditorInfo, History, Overview, Transport } from "./contract";
import { readMusicXml } from "./clipboard";
import { listenForFileDrops } from "./filedrops";
import { type Id, idText, parseIdText } from "./protocol";
import { NO_UPDATES, type UpdateState } from "./updates";
import {
  type ExportReport,
  type ExportStart,
  fixTabs,
  IMPORT_EXTENSIONS,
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

/** Parameters for an address. The server reads a "+" as it is, so a space can't be one. */
const queryText = (params: Record<string, string>): string => String(new URLSearchParams(params)).replaceAll("+", "%20");

/** A choice of tracks as a parameter; none stands for all. */
const trackParams = (tracks: number[] | null): string => (tracks ? `tracks=${tracks.join(",")}` : "");

/** A change of the mixer as the query of its request. */
function mixParams(track: number | null, change: MixChange): URLSearchParams {
  const params = new URLSearchParams();
  if (track !== null) params.set("track", String(track));
  if (change.volume !== undefined) params.set("volume", String(change.volume));
  if (change.pan !== undefined) params.set("pan", String(change.pan));
  if (change.mute !== undefined) params.set("mute", change.mute ? "1" : "0");
  if (change.solo !== undefined) params.set("solo", change.solo ? "1" : "0");
  if (change.master !== undefined) params.set("master", String(change.master));
  if (change.metronome !== undefined) params.set("metronome", String(change.metronome));
  return params;
}

export class HttpTransport implements Transport {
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
      // The development server is no release; `?version=1.2.3` tries the links of a release.
      version: params.get("version") ?? "",
    };
  }
  atlas() {
    return this.bytes("api/atlas");
  }
  view(width: number, kind: LayoutKind, room: number, keep?: number) {
    return this.bytes(`api/view?width=${width}&${kind}=1&room=${room}${keep === undefined ? "" : `&keep=${keep}`}`);
  }
  columns(from: number, to: number) {
    return this.bytes(`api/columns?from=${from}&to=${to}`);
  }
  async setChecks(bars: boolean, notes: boolean) {
    await fetch(`api/checks?bars=${bars ? 1 : 0}&notes=${notes ? 1 : 0}`, { method: "POST" });
  }
  async setAudition(on: boolean) {
    await fetch(`api/audition?on=${on ? 1 : 0}`, { method: "POST" });
  }
  async showTracks(tracks: number[] | null, width: number, kind: LayoutKind, room: number) {
    const list = tracks === null ? "" : `&tracks=${tracks.join(",")}`;
    const response = await fetch(`api/tracks?width=${width}&${kind}=1&room=${room}${list}`, { method: "POST" });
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
    return fixTabs((await response.json()) as SongTabsAnswer);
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
  async lastSession(): Promise<LastSessionSongs> {
    return (await (await fetch("api/last-session")).json()) as LastSessionSongs;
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
  async save(asNew: boolean, replace = false): Promise<SaveResult> {
    let name: string | null = null;
    // The server keeps the name the question was about.
    if (asNew && !replace) {
      const info = await this.songInfo();
      name = window.prompt(m.saveAsPrompt(), info.file ? (info.file.split(/[\\/]/).pop() ?? "") : "");
      if (name === null) return { status: "cancelled", name: "" };
    }
    for (;;) {
      const query = replace ? "?replace=1" : name === null ? "" : `?name=${encodeURIComponent(name)}`;
      const response = await fetch(`api/save${query}`, { method: "POST" });
      if (response.status === 409) {
        const need = (await response.json()) as { suggest: string } | SaveResult;
        if ("status" in need) return need;
        // The song has no file yet: the browser has no save dialog, so it asks for a name.
        // Also when it has forgotten the question that `replace` answers.
        replace = false;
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
  async songData(): Promise<SongData> {
    return (await (await fetch("api/song-data")).json()) as SongData;
  }
  async setSongData(key: string, value: unknown): Promise<void> {
    await fetch(`api/song-data?key=${encodeURIComponent(key)}`, { method: "POST", body: JSON.stringify(value) });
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
  async softwareRendering(): Promise<boolean> {
    // A browser chooses its own way of drawing.
    return false;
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
      countIn: String(settings.countIn),
      silentCountIn: settings.silentCountIn ? "1" : "0",
    });
    if (settings.trainer) {
      const { from, to, step, repeats, at } = settings.trainer;
      params.set("trainerFrom", String(from));
      params.set("trainerTo", String(to));
      params.set("trainerStep", String(step));
      params.set("trainerRepeats", String(repeats));
      if (at !== undefined) params.set("trainerAt", String(at));
    }
    if (settings.keep) params.set("keep", "1");
    if (settings.loop) {
      params.set("loopFrom", String(settings.loop.from.bar));
      if (settings.loop.from.beat) params.set("loopFromBeat", idText(settings.loop.from.beat));
      params.set("loopTo", String(settings.loop.to.bar));
      if (settings.loop.to.beat) params.set("loopToBeat", idText(settings.loop.to.beat));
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
  private async output(path: string, init?: RequestInit): Promise<AudioOutput> {
    const response = await fetch(path, init);
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as AudioOutput;
  }
  audioOutput(): Promise<AudioOutput> {
    return this.output("api/audio-output");
  }
  setAudioOutput(choice: OutputChoice): Promise<AudioOutput> {
    const params = new URLSearchParams({
      ...(choice.device ? { id: choice.device.id, name: choice.device.name } : {}),
      exclusive: choice.exclusive ? "1" : "0",
      buffer: String(choice.buffer),
    });
    return this.output(`api/audio-output?${params}`, { method: "POST" });
  }
  testSound(): Promise<AudioOutput> {
    return this.output("api/audio-output/test", { method: "POST" });
  }
  async audioInputs(): Promise<AudioInputs> {
    const response = await fetch("api/audio-inputs");
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as AudioInputs;
  }
  async tuner({ input, strings, a4, one }: TunerRequest): Promise<TunerStatus> {
    const params = new URLSearchParams({ strings: strings.join(","), a4: String(a4), one: one ? "1" : "0" });
    if (input) {
      params.set("id", input.id);
      params.set("name", input.name);
      if (input.channel !== null) params.set("channel", String(input.channel));
    }
    const response = await fetch(`api/tuner?${params}`);
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as TunerStatus;
  }
  async tunerStop(): Promise<void> {
    await fetch("api/tuner/stop", { method: "POST", keepalive: true });
  }
  async mixer(): Promise<MixState> {
    const response = await fetch("api/mixer");
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as MixState;
  }
  async setMixer(track: number | null, change: MixChange) {
    await fetch(`api/mixer?${mixParams(track, change)}`, { method: "POST" });
  }
  async mixerStep(track: number | null, before: MixChange, routing = false): Promise<number | null> {
    const params = mixParams(track, before);
    if (routing) params.set("routing", "1");
    const response = await fetch(`api/mixer/step?${params}`, { method: "POST" });
    if (!response.ok) throw new Error(await response.text());
    return ((await response.json()) as { step: number | null }).step;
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
  async addInsert(track: number | null, plugin: string, preset?: AmpPreset): Promise<InsertState> {
    const where = track === null ? "master" : String(track);
    const start = preset ? `&preset=${preset}` : "";
    return this.insertRequest(`api/inserts/add?track=${where}&plugin=${encodeURIComponent(plugin)}${start}`);
  }
  async saveChain(track: number | null) {
    const response = await fetch(`api/inserts/saveChain?track=${track ?? "master"}&download=1`, { method: "POST" });
    if (!response.ok) throw new Error(await response.text());
    const link = document.createElement("a");
    link.href = URL.createObjectURL(await response.blob());
    link.download = "Taktloft.tlchain";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
  }
  async loadChain(track: number | null, chain: string): Promise<InsertState> {
    const response = await fetch(`api/inserts/loadChain?track=${track ?? "master"}`, { method: "POST", body:chain });
    if (!response.ok) throw new Error(await response.text());
    return response.json();
  }
  async pluginParameters(track:number,id:number):Promise<[number,string,number,boolean][]>{
   const r=await fetch(`api/inserts/parameters?track=${track}&id=${id}`,{method:"POST"});
   if(!r.ok)throw new Error(await r.text());
   return r.json();
  }
  async changeInsert(id: number, change: InsertAction): Promise<InsertState> {
    if (change.action === "soloOnly") return this.insertRequest(`api/inserts/soloOnly?track=${change.track}`);
    if (change.action === "route") {
      const response = await fetch(`api/inserts/route${change.hold ? "?hold=1" : ""}`, { method:"POST", body:change.routing });
      if (!response.ok) throw new Error(await response.text());
      return response.json();
    }
    const extra =
      change.action === "copy" ? `&to=${change.to}&track=${change.track??"master"}` : change.action === "move"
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
  async soundFontPresets(): Promise<SoundFontPresets> {
    const response = await fetch("api/sounds/presets");
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as SoundFontPresets;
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
  async joinMixer(on: boolean): Promise<void> {
    const response = await fetch(`api/mixer/join?on=${on ? 1 : 0}`, { method: "POST" });
    if (!response.ok) throw new Error(await response.text());
  }
  private async updateRequest(path: string, method = "POST"): Promise<UpdateState> {
    try {
      const response = await fetch(path, { method });
      return response.ok ? ((await response.json()) as UpdateState) : NO_UPDATES;
    } catch {
      return NO_UPDATES;
    }
  }
  updateState(): Promise<UpdateState> {
    return this.updateRequest("api/update", "GET");
  }
  updateCheck(prereleases: boolean): Promise<UpdateState> {
    return this.updateRequest(`api/update/check?prereleases=${prereleases ? 1 : 0}`);
  }
  updateDownload(): Promise<UpdateState> {
    return this.updateRequest("api/update/download");
  }
  updateCancel(): Promise<UpdateState> {
    return this.updateRequest("api/update/cancel");
  }
  async updateInstall(): Promise<void> {
    const response = await fetch("api/update/install", { method: "POST" });
    if (!response.ok) throw new Error(await response.text());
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
  async printLayout(tracks: number[] | null): Promise<PrintLayout> {
    const response = await fetch(`api/print?${trackParams(tracks)}`);
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as PrintLayout;
  }
  async printPage(tracks: number[] | null, page: number): Promise<Blob> {
    const response = await fetch(`api/print/page?page=${page}&${trackParams(tracks)}`);
    if (!response.ok) throw new Error(await response.text());
    return new Blob([await response.arrayBuffer()], { type: "image/svg+xml" });
  }
  async printDone(): Promise<void> {
    await fetch("api/print/done", { method: "POST" });
  }
  async printWindow(): Promise<boolean | null> {
    return null;
  }
  async exportIssues(format: string, tracks: number[] | null, staves: string | null): Promise<ExportReport> {
    const response = await fetch(`api/export/issues?${queryText({ format, ...(staves ? { staves } : {}) })}&${trackParams(tracks)}`);
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as ExportReport;
  }
  async exportScore({ format, files, tracks, name, replace, options }: ScoreExportRequest): Promise<ExportStart> {
    const query = `${queryText({ format, files, name, replace: replace ? "1" : "0" })}&${trackParams(tracks)}`;
    const response = await fetch(`api/export/score?${query}`, { method: "POST", body: JSON.stringify(options) });
    if (!response.ok) throw new Error(await response.text());
    return (await response.json()) as ExportStart;
  }
  async exportAudio(request: AudioExportRequest, replace: boolean): Promise<"started" | "cancelled"> {
    // The browser has no save dialog: the files are downloaded when they are done.
    const response = await fetch(`api/export?${queryText(exportParams(request, replace))}`, { method: "POST" });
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
  readonly opensExports = false;
  async openExport(): Promise<void> {}
  async report(kind: string, data: unknown) {
    await fetch(`api/report?kind=${encodeURIComponent(kind)}`, { method: "POST", body: JSON.stringify(data) });
  }
  // Editing (M2)
  async copy(selection: Uint8Array): Promise<CopyResult> {
    const response = await fetch("api/copy", { method: "POST", body: selection as BodyInit });
    if (!response.ok) throw new Error(`api/copy: ${response.status} ${await response.text()}`);
    return (await response.json()) as CopyResult;
  }
  async readClipboard(own?: string): Promise<string | undefined> {
    const same = (a: string, b = "") => a.replaceAll("\r\n", "\n").trimEnd() === b.trimEnd();
    try {
      const text = await navigator.clipboard.readText();
      return same(text, own) ? text : ((await readMusicXml()) ?? text);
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
  async instruments(): Promise<InstrumentEntry[]> {
    const response = await fetch("api/instruments");
    if (!response.ok) throw new Error(`api/instruments: ${response.status}`);
    return (await response.json()) as InstrumentEntry[];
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
  async texts(): Promise<BeatText[]> {
    return (await (await fetch("api/texts")).json()) as BeatText[];
  }
  async statusBar(target: Target): Promise<StatusInfo> {
    return (await (await this.post("api/status-bar", target)).json()) as StatusInfo;
  }

  async inspect(target: Target): Promise<Inspection> {
    return (await (await this.post("api/inspect", target)).json()) as Inspection;
  }
  async inspectSet(change: InspectorSet): Promise<ArrayBuffer> {
    return (await this.post("api/inspect/set", change)).arrayBuffer();
  }
  async instrumentNotes(request: InstrumentRequest): Promise<InstrumentNotes> {
    return (await (await this.post("api/instrument", request)).json()) as InstrumentNotes;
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
  async history(): Promise<History> {
    const response = await fetch("api/history");
    if (!response.ok) throw new Error(`api/history: ${response.status}`);
    return (await response.json()) as History;
  }

  async overview(): Promise<Overview> {
    const response = await fetch("api/overview");
    if (!response.ok) throw new Error(`api/overview: ${response.status}`);
    return (await response.json()) as Overview;
  }
  async automationGrid(from:number,to:number):Promise<[number,number][][]>{
    const r=await fetch(`api/automation?from=${from}&to=${to}`);if(!r.ok)throw new Error(await r.text());return r.json();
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
