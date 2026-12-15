// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the transport carries about sound (contract.ts): playback, the audio export, the mixer,
// plugins and inserts, the tracks' sounds and the free instruments to download. The answers'
// types are generated from the player's Rust types into sound.gen.ts (#444): change them there
// and run `cargo run -p docgen -- write`; this file adds only what is the UI's own.

import type { TrackMix } from "./sound.gen";
import type { Id } from "./protocol";

export type {
  AmpKnobs,
  AmpPreset,
  AmpSettings,
  AudioExportStatus,
  InsertInfo,
  InsertState,
  InstrumentEntry,
  InstrumentPlugin,
  MeterFrame,
  MixState,
  PlaybackStatus,
  PluginEntry,
  PluginList,
  SoundFontPreset,
  SoundFontPresets,
  SoundKind,
  SoundState,
  TrackMix,
  TrackPlugin,
  TrackSound,
} from "./sound.gen";
import type { AmpKnobs, AmpPreset } from "./sound.gen";

/** How to play (the player's settings). */
export interface PlaySettings {
  speed: number;
  metronome: boolean;
  countIn: boolean;
  /** Loop this span (see [`LoopSpan`]). */
  loop?: LoopSpan;
  /** Music that plays goes on where it is, with these settings' loop (turning the loop on or
   * off while playing); otherwise a play starts at the bar as usual. */
  keep?: boolean;
}

/**
 * What to loop: from the start of `from.beat` (the start of the bar without one) to the end of
 * `to.beat` (the end of the bar without one); bars are master bars, 0-based.
 */
export interface LoopSpan {
  from: { bar: number; beat: Id | null };
  to: { bar: number; beat: Id | null };
}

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

/** A change to one track (`track`), the master (`master`) or the metronome (`metronome`), in decibels. */
export type MixChange = Partial<TrackMix> & { master?: number; metronome?: number };

// Free instruments downloaded into the user's standard plugin folder (#383, #510)

/** A free instrument Taktloft can download (`downloads::Downloads::to_json`). */
export interface DownloadOffer {
  id: string;
  name: string;
  version: string;
  /** Bytes to download, and the same rounded for people. */
  size: number;
  megabytes: number;
  /** Installed by Taktloft, in the user's standard plugin folder. */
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
  /** Paths of other copies of the plugin that Taktloft didn't install and left as they are: its
   *  version may differ. Empty unless it is installed. */
  others: string[];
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
