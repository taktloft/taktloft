// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the player's reads answer, as typed structs: the playback status, the audio export's
//! status, the mixer, the plugin list, the inserts and the tracks' sounds. They are serialized
//! to JSON (the hosts pass the text on), and their TypeScript types are generated from them
//! into `ui/src/bridge/sound.gen.ts` (`crate::typescript`, #444), so the UI can't drift from
//! them.
//!
//! A field whose TypeScript type is narrower than its Rust type (a name out of a fixed list)
//! says so with `#[ts(type = "…")]`; the named unions are written by `crate::typescript` from
//! the same lists the player uses.

use serde::Serialize;
use ts_rs::TS;

/// The words for what plays a track ([`crate::SoundChoice::kind`]), as the UI knows them.
pub const SOUND_KINDS: [&str; 4] = ["soundfont", "guitar", "kit", "plugin"];

/// The words for what Taktloft's own guitar sound plays a track as ([`TrackSound::model`]):
/// an electric guitar or a bass played from its pickup (a DI into the track's inserts), or an
/// acoustic guitar whose strings drive a wooden body (#344).
pub const GUITAR_MODELS: [&str; 4] = ["electric", "bass", "steel", "nylon"];

/// `value` rounded to `digits` decimals, as the answers print their levels.
pub(crate) fn rounded(value: impl Into<f64>, digits: i32) -> f64 {
    let scale = 10f64.powi(digits);
    (value.into() * scale).round() / scale
}

/// The peak levels since the last poll (linear; 1.0 is full scale).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct MeterFrame {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(
        optional,
        type = "Array<[number,number,[number,number],[number,number]]>"
    )]
    pub drums: Option<Vec<audio::DrumReading>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rms: Option<Vec<[f64; 2]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bus_rms: Option<Vec<[f64; 2]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub master_rms: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub buses: Option<Vec<[f64; 2]>>,
    /// Linear peak per track since the last poll (0..; above 1 clips).
    pub tracks: Vec<[f64; 2]>,
    pub master: [f64; 2],
}

/// Where playback is; `x` is in staff spaces from the system start (null where the bar has
/// none). While playing or counting in, `meters` (if the player reports any) adds the levels.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum PlaybackStatus {
    Stopped,
    CountIn {
        /// The beat that is counted, from 1, and how many a bar has.
        beat: u32,
        beats: u32,
        /// The bar of the count-in, from 1, and how many there are.
        bar: u32,
        bars: u32,
        speed: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        trainer: Option<TrainerStatus>,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        meters: Option<MeterFrame>,
    },
    Playing {
        bar: usize,
        offset: f64,
        /// Seconds from the start of the song (its own time, whatever the speed).
        seconds: f64,
        x: Option<f64>,
        /// The metronome's beat, from 1, and how many the bar has.
        beat: u32,
        beats: u32,
        /// The speed it plays at (1.0: as written).
        speed: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        trainer: Option<TrainerStatus>,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        meters: Option<MeterFrame>,
        /// The output isn't the one chosen.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        output: Option<OutputProblem>,
    },
}

/// Where the speed trainer is; everything counts from 1.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct TrainerStatus {
    pub step: u32,
    pub steps: u32,
    /// The pass at this speed; at the last speed it goes on past `passes`.
    pub pass: u32,
    pub passes: u32,
}

/// An output device to choose.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct OutputDevice {
    /// Names it lastingly; what is kept as the choice.
    pub id: String,
    pub name: String,
}

/// What of the chosen output couldn't be had.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct OutputProblem {
    /// `device`: it isn't there, the system's default plays. `exclusive`: it is shared.
    /// `buffer`: it doesn't take the buffer size and uses its own.
    #[ts(type = "\"device\" | \"exclusive\" | \"buffer\"")]
    pub kind: &'static str,
    /// The device chosen.
    pub wanted: String,
    /// The device that plays.
    pub device: String,
}

/// The audio output's settings (#203).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutput {
    pub devices: Vec<OutputDevice>,
    /// The name of the system's default device.
    pub default: Option<String>,
    /// Whether a device can play for Taktloft alone (WASAPI exclusive mode, on Windows).
    pub can_be_exclusive: bool,
    /// The rate the output opened at, once it has.
    pub sample_rate: Option<u32>,
    pub problem: Option<OutputProblem>,
}

/// An input device to choose (#202).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct AudioInput {
    /// Names it lastingly; what is kept as the choice.
    pub id: String,
    pub name: String,
    /// How many channels it records: an interface's sockets, each of which can be chosen.
    pub channels: u16,
}

/// The input devices there are.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct AudioInputs {
    pub devices: Vec<AudioInput>,
    /// The name of the system's default device.
    pub default: Option<String>,
}

/// What the tuner hears of one string.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct TunerString {
    /// How far it is above its pitch, in cents.
    pub cents: f64,
    /// Whether it sounds now; if not, this is what was last heard.
    pub sounding: bool,
}

/// What the tuner hears.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
pub struct TunerStatus {
    /// The device that is open.
    pub device: Option<String>,
    /// Why there is no sound: the input isn't there, the system doesn't let Taktloft record,
    /// another program has it, or anything else.
    #[ts(type = "\"missing\" | \"denied\" | \"busy\" | \"other\" | null")]
    pub problem: Option<&'static str>,
    /// The loudest sample since the last answer (1.0 is full scale).
    pub level: f64,
    /// Per string asked for, in that order.
    pub strings: Vec<Option<TunerString>>,
}

/// How the audio export goes.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum AudioExportStatus {
    /// No export has run.
    Idle,
    Running {
        progress: f64,
    },
    Done {
        files: Vec<String>,
    },
    Failed {
        error: String,
    },
    /// Another song came to the front, or the bars went, before it could begin.
    SongChanged,
    /// These files exist already, and nothing was written: ask, then send the request with
    /// `replace`.
    Exist {
        files: Vec<String>,
    },
    Cancelled,
}

/// One track's mixer settings.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TrackMix {
    /// Decibels: MIN_DB (-100) is silence.
    pub volume: f64,
    /// -1 (left) to 1 (right).
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
}

/// The mixer of the open song: one entry per track, and the master volume (decibels).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct MixState {
    pub master: f64,
    /// The metronome's clicks (a preference, not saved with the song).
    pub metronome: f64,
    pub tracks: Vec<TrackMix>,
}

/// An installed plugin that can be an insert.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct PluginEntry {
    /// What to pass to `addInsert`.
    pub key: String,
    pub name: String,
    pub vendor: String,
    /// "built-in": Taktloft's own (the amp).
    #[ts(type = r#""CLAP" | "VST3" | "built-in""#)]
    pub format: &'static str,
    #[ts(type = r#""effect" | "other""#)]
    pub kind: &'static str,
}

/// The installed plugins; `scanning` while the first scan or a rescan is running.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct PluginList {
    pub scanning: bool,
    /// Plugin files that failed to load in the last scan.
    pub failed: usize,
    pub skipped: Vec<String>,
    pub plugins: Vec<PluginEntry>,
}

/// The built-in amp's knobs: dials 0 to 10, `volume` in dB (-24 to +12).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct AmpKnobs {
    pub gain: f32,
    pub volume: f32,
    pub bass: f32,
    pub middle: f32,
    pub treble: f32,
}

/// The settings of a built-in amp insert.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct AmpSettings {
    #[ts(type = "AmpPreset")]
    pub preset: &'static str,
    #[serde(flatten)]
    pub knobs: AmpKnobs,
    /// The preset's own knobs (what a double-click goes back to).
    pub defaults: AmpKnobs,
}

/// One insert on a track or the master: a plugin or the built-in amp ("built-in", with its
/// settings in `amp`).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InsertInfo {
    pub id: u64,
    pub name: String,
    #[ts(type = r#""CLAP" | "VST3" | "built-in""#)]
    pub format: &'static str,
    pub amp: Option<AmpSettings>,
    pub bypass: bool,
    /// The plugin's reported latency in frames.
    pub latency: u32,
    /// The plugin has a window of its own.
    pub editor: bool,
    pub editor_open: bool,
    pub crashed: bool,
    pub sidechain: bool,
}

/// The inserts of the open song: per track and on the master, in processing order.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct InsertState {
    /// The answer to a change that undo can take back: the number of its step.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub step: Option<u64>,
    /// Mono channel ids, including instrument returns. Other strips are stereo.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mono: Option<Vec<usize>>,
    /// How many inserts a track has room for.
    pub max: usize,
    /// Plugins saved with the song that are no longer installed (left out).
    pub missing: Vec<String>,
    pub routing: String,
    pub buses: Vec<Vec<InsertInfo>>,
    pub master: Vec<InsertInfo>,
    pub tracks: Vec<Vec<InsertInfo>>,
}

/// An installed instrument plugin to choose as a track's sound.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct InstrumentPlugin {
    pub key: String,
    pub name: String,
    pub vendor: String,
    #[ts(type = r#""CLAP" | "VST3""#)]
    pub format: &'static str,
    /// Its categories say it is a drum instrument.
    pub drum: bool,
}

/// The instrument plugin a track plays on.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TrackPlugin {
    pub key: String,
    pub name: String,
    #[ts(type = r#""CLAP" | "VST3""#)]
    pub format: &'static str,
    pub editor: bool,
    pub editor_open: bool,
    pub crashed: bool,
}

/// What one track plays on.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TrackSound {
    /// The sound chosen for the track; until the user picks one, the track's default (the
    /// guitar sound for guitars and basses, the kit for drums, else the SoundFont; #482).
    #[ts(type = "SoundKind")]
    pub choice: &'static str,
    /// What plays after any fallback (the kit isn't loaded, a plugin isn't installed).
    #[ts(type = "SoundKind")]
    pub plays: &'static str,
    /// The choices this kind of track allows.
    #[ts(type = "Array<SoundKind>")]
    pub options: Vec<&'static str>,
    /// What Taktloft's own guitar sound plays the track as (the UI names the option and
    /// explains it by this, #344); null for tracks it can't play.
    #[ts(type = "GuitarModel | null")]
    pub model: Option<&'static str>,
    /// Share (0 to 1) of a drum track's notes the kit has sounds for; null for other tracks.
    pub coverage: Option<f64>,
    /// Name of a saved instrument plugin that isn't installed (the track plays its default).
    pub missing: Option<String>,
    pub plugin: Option<TrackPlugin>,
    /// The SoundFont presets the track can play while `choice` is `soundfont` (#487): its
    /// program in bank 0 and that program's variations in other banks, or on a drum track the
    /// kits (bank 128). Empty while the SoundFont loads.
    pub presets: Vec<SoundFontPreset>,
    /// The bank of the preset that plays (`model::Instrument::midi_bank`); on a drum track the
    /// kit, which is the preset's program (its bank is 128).
    pub bank: u8,
}

/// A preset of the SoundFont, by its bank and program, with the SoundFont's own name for it
/// (data, shown as it is; #487).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct SoundFontPreset {
    pub bank: u8,
    pub program: u8,
    pub name: String,
}

/// Every preset of the SoundFont that can be offered (the "… Expr." ones are left out,
/// `crate::presets`), sorted by bank and program; empty if it didn't load.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct SoundFontPresets {
    pub presets: Vec<SoundFontPreset>,
}

/// Whether the drum kit is there.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct KitInfo {
    #[ts(type = r#""ready" | "loading" | "missing" | "failed""#)]
    pub state: &'static str,
}

/// The sounds of the open song's tracks, and what could play them.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct SoundState {
    /// The answer to a change that undo can take back: the number of its step.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub step: Option<u64>,
    pub kit: KitInfo,
    /// A plugin scan is running.
    pub scanning: bool,
    pub instruments: Vec<InstrumentPlugin>,
    pub tracks: Vec<TrackSound>,
}

/// One instrument of the General MIDI catalogue (`model::instruments`, #483) that a new track
/// can have. The names are the UI's: they go with the keys of the message catalog.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct InstrumentEntry {
    /// The stable id, what `addTrack` takes (`InstrumentId` of the engine's types).
    pub id: &'static str,
    /// The family's id (`InstrumentFamilyId` of the engine's types): the 16 of General MIDI,
    /// and "drums".
    pub family: &'static str,
    /// The General MIDI program, 0 to 127 (0 for the drum kit).
    pub program: u8,
    /// Whether a new track of it plays Taktloft Guitar or Bass (guitars, electric basses): its sound
    /// choice is then "guitar" first. Acoustic guitars play it through their body (#344); the
    /// acoustic bass can play the DI but starts on the SoundFont (#512).
    pub di: bool,
    /// The built-in amp's preset a new track of it starts with (the one `amp::preset_for`
    /// picks for the program); null: no amp (acoustic and nylon guitars, acoustic bass, and
    /// everything the DI doesn't play).
    #[ts(type = "AmpPreset | null")]
    pub amp: Option<&'static str>,
}

/// An answer as JSON text.
pub(crate) fn to_json<T: Serialize>(value: &T) -> String {
    // The answers' types have string keys and no fallible `Serialize`, so this can't fail.
    serde_json::to_string(value).expect("the player's answers serialize to JSON")
}
