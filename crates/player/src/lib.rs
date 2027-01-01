// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The transport (plan §10.3): plays a score on the audio device and says where it is.
//!
//! ```text
//!  Score ──Performance::compile──▶ notes in seconds ──timeline──▶ one Sequence per track
//!                                                                      │ Engine::cue
//!  status() ◀── performance seconds ◀── frames played − output latency ◀┘
//! ```
//!
//! Every play compiles the score as it is now, so edits made while stopped are always heard.
//! The *timeline* is what the sequences play: an optional one-bar count-in, then the score
//! from the chosen bar at the chosen speed, either to the end or into a loop that repeats a
//! range of bars. Guitars and basses play on the guitar engine (`crates/guitar`, ADR 0005),
//! compiled on the same timeline ([`guitar`]); drum tracks play the Taktloft Rock Kit
//! (`crates/sampler`, ADR 0006) when it is loaded, every other track gets a SoundFont
//! instrument, or an instrument plugin if the user chose one ([`sounds`]); a last track plays
//! the metronome and the count-in on wood blocks.
//!
//! The guitar engine is the guitar's instrument and plays its DI ("Taktloft Guitar DI"). The
//! built-in amp (`crates/amp`, ADR 0005) is an insert of the track, "Taktloft Amp"
//! ([`ampinsert`], issue #382), with a preset and Gain, Volume, Bass, Middle and Treble: a
//! guitar track gets it as its first insert when the song has no chain for it, with the
//! preset [`amp::preset_for`] picks from the amp and pedals in the file's effect chain, else
//! from the General MIDI program; acoustic and nylon guitars get none. The amps' latency is
//! cancelled by starting the track's guitar events that many frames early
//! ([`Inserts::latency`]); every track keeps its place in time without delaying the others.
//! Offline renders ([`render`]) put the same amp in unless [`Settings::no_amp_tracks`] says
//! not to.
//!
//! Plugin inserts (VST3 and CLAP effects on a track or the master) are kept by the player
//! like the mixer: they belong to the open song and survive every play and graph rebuild
//! ([`inserts`]). They can be added, removed, reordered and bypassed while the music plays.
//!
//! Not yet: note chasing (a note that started before the play position stays silent),
//! changing the score while it plays.
//!
//! The mixer (volume, pan, mute and solo per track, master volume) is a [`MixState`] that
//! belongs to the song, not to a play: it starts from the file ([`initial_mix`]), is changed
//! live through [`Player::set_mix`], and survives every re-compile and graph rebuild.

mod ampinsert;
pub mod api;
mod audition;
mod catalog;
pub mod export;
pub mod guitar;
pub mod guitar_score;
mod inserts;
pub mod instruments;
mod mix;
mod offline;
mod output;
mod pedal;
mod plan;
mod player;
pub mod presets;
mod replace;
pub mod saved;
mod session;
mod sounds;
mod timeline;
mod trainer;
mod transport;
mod tuner_input;
pub mod typescript;

pub use ampinsert::{AMP_FORMAT, AMP_KEY, AMP_NAME, AmpSettings};
pub use audition::Audition;
pub use catalog::{Catalog, PATH_VARIABLE, key as plugin_key};
pub use inserts::{InsertView, Inserts, InstrumentView};
pub use mix::{
    MAX_DB, MixState, MixUpdate, TrackMix, initial_mix, update_from, volume_db_from_fader,
};
pub use offline::{Rendered, Sounds, render};
/// The window plugin editors belong to (the app's main window; issue #322).
pub use plugins::{Turn, desktop_host};
pub use plugins::{WindowId as NativeWindowId, set_editor_owner as set_plugin_window_owner};

pub use audio::{
    DeviceInfo, FakeDevice, FakeInput, FakeInputs, FakeOutputs, FakeString, OutputRequest,
    device_choices, strum,
};
pub use output::{Fallback, OutputChoice, OutputState};
pub use player::Player;
pub use saved::{SavedInsert, SavedSong, SavedSound, SongKey, hash_bytes, migrate_old_settings};
pub use session::{
    FONT_FILE, FONT_VARIABLE, KIT_FILE, KIT_VARIABLE, KnobSetting, Session, Turned, find_kit,
    find_soundfont, settings_from, status_json,
};
pub use sounds::{KIT_COVERAGE, SoundChoice};
pub use trainer::{Practice, SPEEDS, Trainer, TrainerPlace};
pub use tuner::pitch;
pub use tuner_input::{InputChoice, Tuner, TunerRequest};

use std::ops::Range;

use playback::Cursor;

/// The sample rate plugins are loaded at while there is no audio device.
const FALLBACK_RATE: u32 = 48_000;

/// General MIDI drum channel.
const DRUM_CHANNEL: u8 = 9;
/// The channels of a SoundFont track beyond its own (0) that notes with bends or fades play
/// on, so a bend doesn't move the other notes of the track: all but the drum channel.
const EFFECT_CHANNELS: [u8; 14] = [1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15];
/// Seconds an effect channel stays taken after its note ends, for the sound's release.
const EFFECT_RELEASE: f64 = 0.5;
/// How loud a velocity is on the bundled SoundFont: the gain is the velocity to this power, so
/// *f* is 7.4 dB louder than *p* (measured over its programs, median 1.66; #390). The font
/// gives its instruments a softer curve than the standard's.
const SOUNDFONT_VELOCITY_POWER: f64 = 2.0 * 800.0 / 960.0;
/// The same for instrument plugins: the standard curve of General MIDI and SoundFonts, which
/// CC 11 follows too (8.9 dB from *p* to *f*). What a plugin really does can't be asked.
const PLUGIN_VELOCITY_POWER: f64 = 2.0;
/// Seconds between the pitch-bend and expression events of a curve.
const CONTROL_STEP: f64 = 0.005;

/// The level of the drum kit's track, so that its drums are as loud as the SoundFont's General
/// MIDI kit on the same songs (measured with `audiocheck transport --offline`, ADR 0006).
pub const KIT_GAIN: f32 = 0.33;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Audio(#[from] audio::Error),
    #[error(transparent)]
    Synth(#[from] synth::Error),
    #[error("the score has no bar {0}")]
    NoBar(usize),
    #[error("{0}")]
    Plugin(String),
    /// Writing an export failed.
    #[error("{0}")]
    Export(String),
    /// What was to be exported is no longer there: another song is open, or the bars are gone.
    #[error("the song has changed")]
    SongChanged,
    /// The export would replace these files, and the user hasn't said that it may.
    #[error("{} file(s) of the export exist already", .0.len())]
    Exist(Vec<std::path::PathBuf>),
    /// The export was cancelled.
    #[error("cancelled")]
    Cancelled,
}

/// Where the time of the last play went, until its first block was handed to the device
/// (plan §16, "play → first sound"). Parts that didn't run are zero.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayTimes {
    /// Waiting for the SoundFont to finish loading ([`Session::play`]).
    pub font_wait: std::time::Duration,
    /// Waiting for the drum kit to finish loading.
    pub kit_wait: std::time::Duration,
    /// Compiling the score into what plays ([`Plan`]).
    pub compile: std::time::Duration,
    /// Opening the output device (only when the graph is built anew).
    pub device: std::time::Duration,
    /// Building the instruments: the guitar engine, amps and SoundFont channels.
    pub instruments: std::time::Duration,
    /// Starting the device's stream with the new graph.
    pub stream: std::time::Duration,
    /// Turning the compiled score into the tracks' sequences.
    pub sequences: std::time::Duration,
}

/// The audio callback's counters (see [`Player::audio_stats`]).
#[derive(Clone, Debug)]
pub struct AudioStats {
    pub snapshot: StatsSnapshot,
    pub sample_rate: f64,
    /// The kinds of errors the driver has reported since the device opened.
    pub errors: Vec<&'static str>,
}

pub use audio::{MASTER, StatsSnapshot};

/// How to play.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Playback speed: 1.0 is the written tempo ([`SPEEDS`]).
    pub speed: f64,
    /// The speed trainer, which sets the speed instead (#198). It needs a loop: without one the
    /// whole song repeats.
    pub trainer: Option<Trainer>,
    pub metronome: bool,
    /// Bars counted in before the music starts (#201).
    pub count_in: u32,
    /// The count-in makes no sound; the UI shows it.
    pub silent_count_in: bool,
    /// Repeat these master bars (first..=last as a range of indices) until stopped.
    pub looping: Option<Range<usize>>,
    /// Where the loop starts: whole notes into its first bar (0: at the bar's start).
    pub loop_start: f64,
    /// Where the loop ends: whole notes into its last bar (`None`: at the bar's end).
    pub loop_end: Option<f64>,
    /// Guitar and bass tracks that an offline render ([`render`]) plays without the built-in
    /// amp insert (the player's own tracks have the amps their chains have).
    pub no_amp_tracks: Vec<usize>,
    /// What each track plays on, by track; tracks beyond the list (or left at
    /// [`SoundChoice::Auto`]) play their default (`sounds::default_choice`, #482).
    pub sounds: Vec<SoundChoice>,
    /// The mixer to play with; `None` keeps the player's (which starts from the file).
    pub mix: Option<MixState>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            speed: 1.0,
            trainer: None,
            metronome: false,
            count_in: 0,
            silent_count_in: false,
            looping: None,
            loop_start: 0.0,
            loop_end: None,
            no_amp_tracks: Vec::new(),
            sounds: Vec::new(),
            mix: None,
        }
    }
}

/// What plays a track.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::enum_variant_names)]
enum Sound {
    /// The SoundFont's preset `bank`:`program`; on a drum track the kit `bank` (the program in
    /// bank 128, see `model::Instrument::midi_bank`) and `program` is unused.
    SoundFont { program: u8, bank: u8, drums: bool },
    /// The guitar engine's DI, for guitars and basses (the amp is an insert).
    Guitar(::guitar::Setup),
    /// The Taktloft Rock Kit ([`sampler::KitInstrument`]), for drum tracks; kit keys.
    Kit,
    /// The instrument plugin loaded for the track ([`Inserts::load_instrument`]).
    Plugin { track: usize },
}

/// Where a play starts: `offset` whole notes into master bar `bar`, in pass `occurrence`
/// of it (an index into the performance's bars; `None`: the first time the bar is played).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayFrom {
    pub bar: usize,
    pub offset: f64,
    pub occurrence: Option<usize>,
}

impl PlayFrom {
    /// The start of the first pass of master bar `bar`.
    pub fn bar(bar: usize) -> PlayFrom {
        PlayFrom {
            bar,
            ..PlayFrom::default()
        }
    }
}

/// What the player is doing, for the UI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Stopped,
    /// Beat `beat` (1-based) of the `beats` a bar has, in bar `bar` of the `bars` of the
    /// count-in.
    CountIn {
        beat: u32,
        beats: u32,
        bar: u32,
        bars: u32,
    },
    Playing(Cursor),
}

/// The levels the level meters show: the loudest sample of every score track and of the master's
/// left and right output since the last reading (linear; 1.0 is full scale).
#[derive(Clone, Debug, PartialEq)]
pub struct Meters {
    pub drums: Vec<audio::DrumReading>,
    pub rms: Vec<[f32; 2]>,
    pub bus_rms: Vec<[f32; 2]>,
    pub master_rms: [f32; 2],
    pub buses: Vec<[f32; 2]>,
    pub tracks: Vec<[f32; 2]>,
    pub master: [f32; 2],
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod send_check {
    fn is_send<T: Send>() {}

    #[test]
    fn a_session_can_live_behind_a_mutex() {
        is_send::<super::Session>();
    }
}
