// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the transport carries about sound (contract.ts): playback, the audio export, the mixer,
// plugins and inserts, the tracks' sounds and the free instruments to download.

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
export function exportParams(request: AudioExportRequest): Record<string, string> {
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
