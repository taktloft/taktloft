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
  AudioInputs,
  AudioOutput,
  InsertInfo,
  InsertState,
  InstrumentEntry,
  InstrumentPlugin,
  MeterFrame,
  MixState,
  OutputProblem,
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
  TunerStatus,
  TunerString,
} from "./sound.gen";
import type { AmpKnobs, AmpPreset } from "./sound.gen";

/** How to play (the player's settings). */
export interface PlaySettings {
  speed: number;
  metronome: boolean;
  /** How many bars are counted in (0 to 4), and whether that is only shown. */
  countIn: number;
  silentCountIn: boolean;
  /** The speed trainer (`player::Trainer`), which then sets the speed; its speeds are factors. */
  trainer?: TrainerSettings;
  /** Loop this span (see [`LoopSpan`]). */
  loop?: LoopSpan;
  /** Music that plays goes on where it is, with these settings; otherwise a play starts at the
   * bar as usual. */
  keep?: boolean;
}

export interface TrainerSettings {
  from: number;
  to: number;
  step: number;
  repeats: number;
  /** The step to go to, from 0; without: where the trainer is, or the first. */
  at?: number;
}

/** Where to play (#203): `device` null is the system's default, `buffer` 0 the device's own. */
export interface OutputChoice {
  device: { id: string; name: string } | null;
  exclusive: boolean;
  buffer: number;
}

/** A chosen input (#202): the device, and which of its channels (from 0; null: all together). */
export interface InputChoice {
  id: string;
  name: string;
  channel: number | null;
}

/** What the tuner is to listen to. */
export interface TunerRequest {
  /** Null is the system's default. */
  input: InputChoice | null;
  /** The strings' pitches as MIDI notes. */
  strings: number[];
  /** The concert pitch (A4) in Hz. */
  a4: number;
  /** Listen for one string at a time instead of all at once. */
  one: boolean;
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
export function exportParams(request: AudioExportRequest, replace: boolean): Record<string, string> {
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
    replace: flag(replace),
  };
  if (request.until !== null) params.until = String(request.until);
  return params;
}

/** A change to one track (`track`), the master (`master`) or the metronome (`metronome`), in decibels. */
export type MixChange = Partial<TrackMix> & { master?: number; metronome?: number };

// Free instruments downloaded into the user's standard plugin folder (#383, #510)

// `DownloadOffer` and `DownloadState` come from the downloads crate (#458): downloads.gen.ts.
export type { DownloadOffer, DownloadState, OfferStage, OfferState } from "./downloads.gen";

export type DownloadAnswer = "ask" | "later" | "never";

/** What can be done to an insert that is there. */
export type InsertAction =
  /** `hold`: a fader that still moves; `mixerStep` makes it one undo step when it rests. */
  | { action:"route"; routing:string; hold?: boolean }
  | { action: "soloOnly"; track: number }
  | { action: "remove" }
  | { action: "copy"; track:number|null; to:number }
  | { action: "move"; to: number }
  | { action: "bypass"; on: boolean }
  | { action: "editor"; on: boolean }
  /** Sets the built-in amp: a preset (with its own knobs unless `knobs` come too) and knobs.
   *  `commit`: one undo step; otherwise a preview while a knob is dragged. */
  | { action: "amp"; preset?: AmpPreset; knobs?: Partial<AmpKnobs>; commit: boolean };
