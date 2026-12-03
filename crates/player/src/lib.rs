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
//! changing the score while it plays, saving plugin state with the song, delay compensation
//! for plugins.
//!
//! The mixer (volume, pan, mute and solo per track, master volume) is a [`MixState`] that
//! belongs to the song, not to a play: it starts from the file ([`initial_mix`]), is changed
//! live through [`Player::set_mix`], and survives every re-compile and graph rebuild.

mod ampinsert;
mod catalog;
pub mod export;
pub mod guitar;
mod inserts;
mod mix;
mod offline;
pub mod saved;
mod session;
mod sounds;

pub use ampinsert::{AMP_FORMAT, AMP_KEY, AMP_NAME, AmpSettings};
pub use catalog::{Catalog, PATH_VARIABLE, key as plugin_key};
pub use inserts::{InsertView, Inserts, InstrumentView};
pub use mix::{
    MAX_DB, MixState, MixUpdate, TrackMix, initial_mix, update_from, volume_db_from_fader,
};
pub use offline::{Rendered, Sounds, render};
/// The window plugin editors belong to (the app's main window; issue #322).
pub use plugins::{WindowId as NativeWindowId, set_editor_owner as set_plugin_window_owner};

pub use saved::{SavedInsert, SavedSong, SavedSound, SongKey, hash_bytes, migrate_old_settings};
pub use session::{
    FONT_FILE, FONT_VARIABLE, KIT_FILE, KIT_VARIABLE, Session, find_kit, find_soundfont,
    json_string, settings_from, status_json,
};
pub use sounds::{KIT_COVERAGE, SoundChoice};

use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

use audio::{
    Automation, Control, ControlKind, Engine, Graph, Knot as AutomationKnot,
    Lane as AutomationLane, Mixer, NewInstrument, Note, Output, OutputRequest, Param, Processor,
    Sequence, Track,
};
use model::Score;
use playback::automation::{Target as AutomationTarget, window};
use playback::{Click, Cursor, Performance};
use synth::{ChannelProgram, SoundFont, SoundFontInstrument};
use timing::Rational;

use crate::guitar::{GUITAR_GAIN, GuitarInstrument};
use crate::sounds::{Available, resolve};

/// The sample rate plugins are loaded at while there is no audio device.
const FALLBACK_RATE: u32 = 48_000;

/// General MIDI drum channel.
const DRUM_CHANNEL: u8 = 9;
/// The channels of a SoundFont track beyond its own (0) that notes with bends or fades play
/// on, so a bend doesn't move the other notes of the track: all but the drum channel.
const EFFECT_CHANNELS: [u8; 14] = [1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15];
/// Seconds an effect channel stays taken after its note ends, for the sound's release.
const EFFECT_RELEASE: f64 = 0.5;
/// Seconds between the pitch-bend and expression events of a curve.
const CONTROL_STEP: f64 = 0.005;

/// A note on the timeline with where it came from.
struct Placed {
    note: Note,
    source: playback::PlayedNote,
    /// The part of the note that plays, in seconds from its start (a note picked up while
    /// sounding starts later than it was written).
    window: (f64, f64),
}
/// Metronome sounds: General MIDI hi and low wood block.
const CLICK_ACCENT: u8 = 76;
const CLICK: u8 = 77;
/// Seconds the player keeps going after the last bar, so the last notes ring out.
const TAIL: f64 = 2.0;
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
    /// Playback speed: 1.0 is the written tempo.
    pub speed: f64,
    pub metronome: bool,
    /// One bar of clicks before the music starts.
    pub count_in: bool,
    /// Repeat these master bars (first..=last as a range of indices) until stopped.
    pub looping: Option<Range<usize>>,
    /// Tracks (indices into the score's tracks) that play on the SoundFont although they are
    /// guitars or basses: the way back if the guitar engine doesn't suit a track.
    pub soundfont_tracks: Vec<usize>,
    /// Guitar and bass tracks that an offline render ([`render`]) plays without the built-in
    /// amp insert (the player's own tracks have the amps their chains have).
    pub no_amp_tracks: Vec<usize>,
    /// What each track plays on, by track; tracks beyond the list (or left at
    /// [`SoundChoice::Auto`]) get what the player picks.
    pub sounds: Vec<SoundChoice>,
    /// The mixer to play with; `None` keeps the player's (which starts from the file).
    pub mix: Option<MixState>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            speed: 1.0,
            metronome: false,
            count_in: false,
            looping: None,
            soundfont_tracks: Vec::new(),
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
    SoundFont {
        program: u8,
        drums: bool,
    },
    /// The guitar engine's DI, for guitars and basses (the amp is an insert).
    Guitar(::guitar::Setup),
    /// The Taktloft Rock Kit ([`sampler::KitInstrument`]), for drum tracks; kit keys.
    Kit,
    /// The instrument plugin loaded for the track ([`Inserts::load_instrument`]).
    Plugin {
        track: usize,
    },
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
    /// Beat `beat` (1-based) of `beats` of the count-in.
    CountIn {
        beat: u32,
        beats: u32,
    },
    Playing(Cursor),
}

/// What the sequences play, and how their time maps back to the score.
#[derive(Clone, Debug)]
struct Timeline {
    performance: Performance,
    /// The occurrences played: from the start occurrence to the end of the song or the loop.
    occurrences: Range<usize>,
    /// The occurrences of the looped bars.
    loop_occurrences: Option<Range<usize>>,
    /// Performance seconds where the music starts.
    from: f64,
    /// Seconds on the sequences' clock (the engine's position) where this timeline begins:
    /// 0 for a play, the frame a re-cue takes effect at for a re-cue.
    origin: f64,
    count_in: f64,
    count_in_beats: u32,
    speed: f64,
    /// Looped range in performance seconds.
    looping: Option<(f64, f64)>,
    /// Performance seconds where the music stops when it doesn't play to the end of the song
    /// (an export of some bars; never with a loop).
    stop: Option<f64>,
    /// Seconds on the sequences' clock after which playback stops (without a loop).
    end: f64,
}

/// How much of a note must be left at the play position for it to be picked up there.
const MIN_CHASE: f64 = 0.005;
/// How many bars before the play position the guitar engine looks for notes still ringing.
const CHASE_BARS: usize = 4;

impl Timeline {
    /// Performance seconds at clock seconds `t` (after the count-in).
    fn performance_seconds(&self, t: f64) -> f64 {
        let t = t - self.origin - self.count_in;
        match self.looping {
            Some((start, end)) => {
                let intro = (start - self.from) / self.speed;
                let section = (end - start) / self.speed;
                if t < intro || section <= 0.0 {
                    self.from + t * self.speed
                } else {
                    start + ((t - intro) % section) * self.speed
                }
            }
            None => self.from + t * self.speed,
        }
    }

    fn status(&self, t: f64) -> Status {
        let t_local = t - self.origin;
        if t_local < self.count_in {
            let beat_length = self.count_in / f64::from(self.count_in_beats.max(1));
            let beat = (t_local.max(0.0) / beat_length) as u32 + 1;
            return Status::CountIn {
                beat: beat.min(self.count_in_beats),
                beats: self.count_in_beats,
            };
        }
        let seconds = self.performance_seconds(t);
        match self.performance.locate(seconds) {
            Some(cursor) => Status::Playing(cursor),
            // During the tail after the last bar, the cursor stays at the end.
            None if self.looping.is_none() && t < self.end => {
                let last = self.performance.bars.len().saturating_sub(1);
                self.performance.bars.last().map_or(Status::Stopped, |o| {
                    Status::Playing(Cursor {
                        occurrence: last,
                        bar: o.bar,
                        offset: o.length.to_f64(),
                    })
                })
            }
            None => Status::Stopped,
        }
    }

    /// Clock seconds of performance seconds `s` before any loop wraps.
    fn at(&self, s: f64) -> f64 {
        self.origin + self.count_in + (s - self.from) / self.speed
    }

    /// Whether playing starts inside the looped bars rather than at their start: the music
    /// then plays on to the loop's end once, and the whole section follows as its own copy
    /// in the sequence, which is what the loop repeats.
    fn starts_inside_loop(&self) -> bool {
        self.looping
            .is_some_and(|(start, _)| self.from > start + 1e-9)
    }

    /// The volume and pan curves of the song on the sequences' clock, cut and looped like the
    /// sequences are: from where the music starts (a curve holds its value there during the
    /// count-in), to the loop's end, and the loop's section once more when playing starts
    /// inside it. Cutting a straight-line curve keeps it exact (ADR 0008).
    fn automation(&self, sample_rate: f64) -> Automation {
        let mut lanes = Vec::new();
        for curve in &self.performance.automation {
            let (track, param) = match curve.target {
                AutomationTarget::MasterVolume => (audio::MASTER, Param::Volume),
                AutomationTarget::TrackVolume(track) => (track, Param::Volume),
                AutomationTarget::TrackPan(track) => (track, Param::Pan),
            };
            let end = self.looping.map(|(_, end)| end).or(self.stop);
            let place = |knots: Vec<playback::automation::Knot>, base: f64, lo: f64| {
                knots
                    .into_iter()
                    .map(move |k| AutomationKnot {
                        seconds: base + (k.seconds - lo) / self.speed,
                        value: k.value,
                    })
                    .collect::<Vec<_>>()
            };
            let base = self.at(self.from);
            let mut knots = place(window(&curve.knots, self.from, end), base, self.from);
            if let Some((start, end)) = self.looping
                && self.starts_inside_loop()
            {
                // The section as a copy of its own, which the loop repeats.
                let base_b = self.at(end);
                knots.extend(place(window(&curve.knots, start, Some(end)), base_b, start));
            }
            lanes.push(AutomationLane {
                track,
                param,
                knots,
            });
        }
        match (self.looping, self.starts_inside_loop()) {
            (Some((start, end)), true) => {
                let base_b = self.at(end);
                Automation::looped(
                    lanes,
                    base_b + (end - start) / self.speed,
                    base_b,
                    sample_rate,
                )
            }
            (Some((start, end)), false) => {
                Automation::looped(lanes, self.at(end), self.at(start), sample_rate)
            }
            (None, _) => Automation::once(lanes, sample_rate),
        }
    }

    /// The notes of a timeline on `channel` as they sound: those from the start position to
    /// the end of the loop, and the section after the loop's end if playback starts inside
    /// the loop. Also the loop (start, end) and where the section's repeat is (clock
    /// second, performance seconds it lasts).
    #[allow(clippy::type_complexity)]
    fn place_notes(
        &self,
        notes: &[playback::PlayedNote],
        channel: u8,
        clicks: bool,
    ) -> (Vec<Placed>, Option<(f64, f64)>, Option<(f64, f64)>) {
        let lower = self.from
            - if clicks {
                self.count_in * self.speed
            } else {
                0.0
            }
            - 1e-9;
        let (upto, section) = match self.looping {
            Some((start, end)) => (end, Some((start, end))),
            None => (self.stop.unwrap_or(f64::INFINITY), None),
        };
        // A note placed where performance second `lo` is at clock second `base`, cut at `hi`.
        let place = |n: &playback::PlayedNote, lo: f64, hi: f64, base: f64| {
            let start_p = if clicks { n.start } else { n.start.max(lo) };
            let end_p = (n.start + n.length).min(hi);
            let start = base + (start_p - lo) / self.speed;
            Placed {
                note: Note {
                    start,
                    length: (base + (end_p - lo) / self.speed - start).max(0.001),
                    channel,
                    key: n.key,
                    velocity: n.velocity,
                },
                source: *n,
                // The part of the note that sounds, in seconds from its start.
                window: (start_p - n.start, end_p - n.start),
            }
        };
        let base = self.at(self.from);
        // Before the start only the count-in sounds: not the metronome's clicks of the beats
        // before a start inside a bar (or inside a loop).
        let early = |n: &playback::PlayedNote| {
            n.start >= self.from - 1e-9 || (n.id == COUNT_IN_ID && n.start >= lower)
        };
        let mut mapped: Vec<Placed> = notes
            .iter()
            .filter(|n| n.start < upto && (early(n) || (!clicks && chased(n, self.from))))
            .map(|n| place(n, self.from, upto, base))
            .collect();
        let mut section_end = None;
        if let Some((start, end)) = section
            && self.starts_inside_loop()
        {
            let base_b = self.at(end);
            // Count-in clicks can't be in the section here: a loop starts at its first bar.
            mapped.extend(
                notes
                    .iter()
                    .filter(|n| {
                        n.start < end && (n.start >= start || (!clicks && chased(n, start)))
                    })
                    .map(|n| place(n, start, end, base_b)),
            );
            section_end = Some((base_b, end - start));
        }
        (mapped, section, section_end)
    }

    /// The sequence of one part: its notes on the timeline, on `channel`. Notes before the
    /// start are left out, but those still sounding there start at it ([`chased`]); the
    /// clicks of the count-in lie before the start and stay (`clicks`).
    ///
    /// With `curves` (a SoundFont part's [`playback::Part::curves`]), notes that bend or fade
    /// get pitch-bend and expression events sampled from their curve. Those controls act on a
    /// whole MIDI channel, so such a note goes on a free effect channel of the track's
    /// instrument (one of [`EFFECT_CHANNELS`], with the same program, as Guitar Pro does)
    /// and only falls back to `channel` when all of them are busy.
    fn sequence(
        &self,
        notes: &[playback::PlayedNote],
        curves: &[playback::NoteCurve],
        channel: u8,
        clicks: bool,
        sample_rate: f64,
    ) -> Sequence {
        let (mut mapped, section, section_end) = self.place_notes(notes, channel, clicks);
        let mut controls = Vec::new();
        if !curves.is_empty() {
            self.control_curves(&mut mapped, curves, &mut controls);
        }
        let notes: Vec<Note> = mapped.iter().map(|m| m.note).collect();
        match (section, section_end) {
            (Some(_), Some((base_b, span))) => {
                let length = base_b + span / self.speed;
                Sequence::looped_with(&notes, &controls, length, base_b, sample_rate)
            }
            (Some((start, end)), None) => {
                Sequence::looped_with(&notes, &controls, self.at(end), self.at(start), sample_rate)
            }
            (None, _) => Sequence::once_with(&notes, &controls, sample_rate),
        }
    }

    /// Gives the notes with a pitch or volume curve an effect channel and samples their
    /// curves into `controls`: a value every [`CONTROL_STEP`] seconds while it changes.
    fn control_curves(
        &self,
        mapped: &mut [Placed],
        curves: &[playback::NoteCurve],
        controls: &mut Vec<Control>,
    ) {
        let mut order: Vec<usize> = (0..mapped.len())
            .filter(|&i| {
                mapped[i]
                    .source
                    .curve
                    .and_then(|c| curves.get(c as usize))
                    .is_some_and(|c| c.bends() || c.fades())
            })
            .collect();
        order.sort_by(|&a, &b| mapped[a].note.start.total_cmp(&mapped[b].note.start));
        // When each effect channel is free again.
        let mut free = [f64::NEG_INFINITY; 16];
        for i in order {
            let placed = &mut mapped[i];
            let Some(curve) = placed.source.curve.and_then(|c| curves.get(c as usize)) else {
                continue;
            };
            let note = &mut placed.note;
            if let Some(&channel) = EFFECT_CHANNELS
                .iter()
                .find(|&&c| free[usize::from(c)] <= note.start)
            {
                free[usize::from(channel)] = note.start + note.length + EFFECT_RELEASE;
                note.channel = channel;
            }
            let (from, to) = placed.window;
            let step = CONTROL_STEP * self.speed;
            let at = |t: f64| note.start + (t - from) / self.speed;
            let (mut bend, mut level) = (None, None);
            let mut t = from;
            loop {
                let cents = (curve.pitch_at(t) * 100.0).round() as i32;
                if bend != Some(cents) {
                    bend = Some(cents);
                    controls.push(Control {
                        time: at(t),
                        channel: note.channel,
                        kind: ControlKind::PitchBend(cents as f32 / 100.0),
                    });
                }
                let steps = (curve.volume_at(t) * 127.0).round() as i32;
                if level != Some(steps) {
                    level = Some(steps);
                    controls.push(Control {
                        time: at(t),
                        channel: note.channel,
                        kind: ControlKind::Expression(steps as f32 / 127.0),
                    });
                }
                if t >= to {
                    break;
                }
                t = (t + step).min(to);
            }
        }
    }

    /// The loudness of a guitar or bass track's fades (in, out, swell) as (frame, factor)
    /// changes on the timeline: each fading note's volume curve sampled every
    /// [`CONTROL_STEP`] seconds, and back to 1 where the note ends. The notes of a chord
    /// share their beat's fade, so equal neighbours are dropped.
    fn fade_levels(
        &self,
        notes: &[playback::PlayedNote],
        curves: &[playback::NoteCurve],
        sample_rate: f64,
    ) -> Vec<(u64, f32)> {
        if !curves.iter().any(playback::NoteCurve::fades) {
            return Vec::new();
        }
        let (mapped, _, _) = self.place_notes(notes, 0, false);
        let mut levels: Vec<(f64, f32)> = Vec::new();
        for placed in &mapped {
            let Some(curve) = placed
                .source
                .curve
                .and_then(|c| curves.get(c as usize))
                .filter(|c| c.fades())
            else {
                continue;
            };
            let start = placed.note.start;
            let (from, to) = placed.window;
            let step = CONTROL_STEP * self.speed;
            let mut t = from;
            loop {
                let at = start + (t - from) / self.speed;
                levels.push((at, (curve.volume_at(t) * 127.0).round() as f32 / 127.0));
                if t >= to {
                    break;
                }
                t = (t + step).min(to);
            }
            levels.push((start + placed.note.length, 1.0));
        }
        levels.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out: Vec<(u64, f32)> = Vec::with_capacity(levels.len());
        for (time, value) in levels {
            if out.last().is_none_or(|l| l.1 != value) {
                out.push(((time.max(0.0) * sample_rate).round() as u64, value));
            }
        }
        out
    }

    /// The events of a guitar or bass track for occurrences `occurrences`, played from
    /// performance second `at` (inside the first of them): the track compiled a few bars
    /// earlier, so that strings struck before `at` and still ringing are picked up there
    /// ([`guitar::resume`]). Frames count from `at`; also the frames the part lasts.
    fn guitar_part(
        &self,
        score: &Score,
        track: usize,
        sample_rate: f64,
        occurrences: Range<usize>,
        at: f64,
    ) -> Option<(guitar::StringEvents, u64)> {
        let p = &self.performance;
        let back = occurrences.start.saturating_sub(CHASE_BARS);
        let origin = *p.bar_seconds.get(back)?;
        let clock = |position: Rational| (p.tempo.seconds(position) - origin) / self.speed;
        let options = ::guitar::score::Options {
            humanize: true,
            seed: track as u32 + 1,
            tail: 0.0,
        };
        let compiled = ::guitar::score::compile_occurrences(
            score,
            track,
            p.bars.get(back..occurrences.end)?,
            &clock,
            sample_rate as u32,
            &options,
        )
        .ok()?;
        let start = (((at - origin) / self.speed).max(0.0) * sample_rate).round() as u64;
        let events = guitar::resume(&compiled.events, start, sample_rate as u32);
        Some((events, compiled.frames.saturating_sub(start)))
    }

    /// The sequence of a guitar or bass track on the guitar engine: the track compiled on
    /// this timeline (same occurrences, tempo map and speed as every other track).
    fn guitar_sequence(
        &self,
        score: &Score,
        track: usize,
        part_notes: &[playback::PlayedNote],
        part_curves: &[playback::NoteCurve],
        sample_rate: f64,
        lead: usize,
    ) -> Sequence {
        let frame = |seconds: f64| (seconds.max(0.0) * sample_rate).round() as u64;
        let Some(strings) = score
            .tracks
            .get(track)
            .and_then(::guitar::score::setup)
            .map(|s| s.tuning.len() as u8)
        else {
            return Sequence::default();
        };
        let Some((part, part_frames)) = self.guitar_part(
            score,
            track,
            sample_rate,
            self.occurrences.clone(),
            self.from,
        ) else {
            return Sequence::default();
        };
        let base = frame(self.at(self.from));
        let levels = self.fade_levels(part_notes, part_curves, sample_rate);
        let mut events: guitar::StringEvents =
            part.iter().map(|&(f, s, a)| (f + base, s, a)).collect();
        let lead = lead as u64;
        match self.looping {
            None => {
                guitar::sequence_events(strings, &events, &levels, base + part_frames, None, lead)
            }
            Some((start, end)) if self.starts_inside_loop() => {
                let end_frame = frame(self.at(end));
                let Some(loop_bars) = self.loop_occurrences.clone() else {
                    return Sequence::default();
                };
                events.retain(|e| e.0 < end_frame);
                let length = end_frame + frame((end - start) / self.speed);
                if let Some((section, _)) =
                    self.guitar_part(score, track, sample_rate, loop_bars, start)
                {
                    events.extend(section.iter().map(|&(f, s, a)| (f + end_frame, s, a)));
                }
                events.retain(|e| e.0 < length);
                guitar::sequence_events(
                    strings,
                    &events,
                    &levels,
                    length,
                    Some((length, end_frame)),
                    lead,
                )
            }
            Some((start, end)) => guitar::sequence_events(
                strings,
                &events,
                &levels,
                base + part_frames,
                Some((frame(self.at(end)), frame(self.at(start)))),
                lead,
            ),
        }
    }

    /// Count-in and metronome clicks as notes.
    fn clicks(&self, count_in: &[Click], metronome: &[Click]) -> Vec<playback::PlayedNote> {
        let note = |start: f64, accent: bool| playback::PlayedNote {
            id: model::Id {
                origin: 0,
                counter: 0,
            },
            start,
            length: 0.05,
            key: if accent { CLICK_ACCENT } else { CLICK },
            velocity: if accent { 0.9 } else { 0.7 },
            string: None,
            articulation: None,
            curve: None,
        };
        // The count-in comes before `from` in performance seconds.
        let mut notes: Vec<_> = count_in
            .iter()
            .map(|c| playback::PlayedNote {
                id: COUNT_IN_ID,
                ..note(self.from + (c.start - self.count_in) * self.speed, c.accent)
            })
            .collect();
        notes.extend(metronome.iter().map(|c| note(c.start, c.accent)));
        notes
    }
}

/// The id the count-in's clicks carry, to tell them from the metronome's.
const COUNT_IN_ID: model::Id = model::Id {
    origin: 0,
    counter: 1,
};

/// Whether `note` started before performance second `at` and still sounds there.
fn chased(note: &playback::PlayedNote, at: f64) -> bool {
    note.start < at - 1e-9 && note.start + note.length > at + MIN_CHASE
}

/// The levels the level meters show: the loudest sample of every score track and of the master's
/// left and right output since the last reading (linear; 1.0 is full scale).
#[derive(Clone, Debug, PartialEq)]
pub struct Meters {
    pub tracks: Vec<f32>,
    pub master: [f32; 2],
}

/// Plays scores on one output device.
pub struct Player {
    font: Arc<SoundFont>,
    /// The drum kit drum tracks play on, once it has loaded.
    kit: Option<Arc<sampler::Kit>>,
    request: OutputRequest,
    engine: Option<Engine>,
    sample_rate: f64,
    /// What plays each graph track, to know when the graph must be rebuilt.
    instruments: Vec<Sound>,
    /// The latency of each instrument in frames (the amps'), to compensate in the sequences.
    latencies: Vec<usize>,
    timeline: Option<Timeline>,
    /// The mixer of the song being played; kept across plays and graph rebuilds.
    mix: MixState,
    /// The running graph's controls (its channels: one per score track, then the metronome).
    mixer: Option<Arc<Mixer>>,
    /// The plugin inserts of the song; kept across plays and graph rebuilds.
    inserts: Inserts,
    /// How the music playing now was started, to cue it again after an edit.
    active: Option<(PlayFrom, Settings)>,
    /// A timeline cued ([`Player::recue`]) that takes over when the engine's position reaches
    /// its frame.
    next: Option<(Timeline, u64)>,
    /// Seconds the last re-cue took to compile, to schedule the next one far enough ahead.
    recue_cost: f64,
    /// Where the time of the last play went.
    times: PlayTimes,
}

impl Player {
    /// A player that opens the device on the first play.
    pub fn new(font: Arc<SoundFont>, request: OutputRequest) -> Player {
        Player {
            font,
            kit: None,
            request,
            engine: None,
            sample_rate: 48_000.0,
            instruments: Vec::new(),
            latencies: Vec::new(),
            timeline: None,
            mix: MixState::default(),
            mixer: None,
            inserts: Inserts::new(),
            active: None,
            next: None,
            recue_cost: 0.0,
            times: PlayTimes::default(),
        }
    }

    /// When the first block after the last play is heard (see [`Engine::first_sound`]), and
    /// the driver's output latency in seconds (0 if it doesn't report one). `None` until the
    /// audio thread has played that block.
    pub fn first_sound(&self) -> Option<(Instant, f64)> {
        let engine = self.engine.as_ref()?;
        Some((engine.first_sound()?, engine.output_latency()))
    }

    /// Where the time of the last play went (see [`PlayTimes`]).
    pub fn play_times(&self) -> PlayTimes {
        self.times
    }

    /// What the running graph's tracks play on, as text for reports: e.g. `16 guitar engine
    /// (8 high-gain, 4 crunch, 4 clean DI), 2 SoundFont`; a guitar is named by the first amp
    /// insert of its chain. The metronome isn't counted.
    pub fn instruments_summary(&self) -> String {
        let mut amps: Vec<(String, usize)> = Vec::new();
        let (mut guitars, mut soundfont, mut kits, mut plugins) = (0, 0, 0, 0);
        for (track, sound) in self.instruments.iter().enumerate() {
            match sound {
                Sound::Guitar(_) => {
                    guitars += 1;
                    let preset = self.inserts.amps(track).first().map(|(_, s)| s.preset);
                    let name = preset.map_or_else(
                        || "clean DI".to_string(),
                        |p| match p {
                            amp::Preset::Clean => "clean amp".to_string(),
                            amp::Preset::Crunch => "crunch".to_string(),
                            amp::Preset::HighGain => "high-gain".to_string(),
                            amp::Preset::Bass => "bass amp".to_string(),
                        },
                    );
                    match amps.iter_mut().find(|(n, _)| *n == name) {
                        Some((_, count)) => *count += 1,
                        None => amps.push((name, 1)),
                    }
                }
                Sound::SoundFont { .. } => soundfont += 1,
                Sound::Kit => kits += 1,
                Sound::Plugin { .. } => plugins += 1,
            }
        }
        let amps: Vec<String> = amps.iter().map(|(n, c)| format!("{c} {n}")).collect();
        let mut text = format!(
            "{guitars} guitar engine ({}), {soundfont} SoundFont",
            amps.join(", ")
        );
        if kits > 0 {
            text.push_str(&format!(", {kits} drum kit"));
        }
        if plugins > 0 {
            text.push_str(&format!(", {plugins} instrument plugin"));
        }
        text
    }

    /// Hands the player the drum kit (or none) that drum tracks play on. The next play uses
    /// it; a graph that is running with another kit is stopped.
    pub fn set_kit(&mut self, kit: Option<Arc<sampler::Kit>>) {
        let same = match (&self.kit, &kit) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.release_engine();
            self.kit = kit;
        }
    }

    /// What the plans choose from now: the kit's keys and the tracks with an instrument plugin.
    pub(crate) fn available(&self) -> Available {
        Available {
            kit_keys: self.kit.as_ref().map(|kit| kit.keys()),
            plugin_tracks: self.inserts.instrument_tracks(),
        }
    }

    /// How the music playing now was started: where and with which settings (without the
    /// mixer).
    pub fn active(&self) -> Option<&(PlayFrom, Settings)> {
        self.active.as_ref()
    }

    /// The audio callback's counters so far, the sample rate and the errors the driver
    /// reported; `None` while no device is open. Subtract an earlier snapshot
    /// ([`StatsSnapshot::since`]) for an interval.
    pub fn audio_stats(&self) -> Option<AudioStats> {
        let engine = self.engine.as_ref()?;
        Some(AudioStats {
            snapshot: engine.stats().snapshot(),
            sample_rate: engine.sample_rate(),
            errors: engine.reported_errors(),
        })
    }

    /// The song's plugin inserts.
    pub fn inserts(&self) -> &Inserts {
        &self.inserts
    }

    /// Takes in the inserts the audio thread has handed back (removed ones, whose plugins
    /// are shut down here).
    fn reclaim(&mut self) {
        if let Some(engine) = &mut self.engine {
            for insert in engine.take_removed() {
                self.inserts.returned(insert);
            }
        }
    }

    /// The sample rate plugins have to be activated for: the running engine's, else what the
    /// device offers.
    /// The sample rate plugins are loaded at: the device's. Without a device (unplugged, or a
    /// machine without sound), 48 kHz, so that inserts can still be set up; they are loaded
    /// again at the device's rate when music plays.
    fn plugin_rate(&mut self) -> Result<u32, Error> {
        if self.engine.is_some() {
            return Ok(self.sample_rate as u32);
        }
        Ok(Output::open(&self.request).map_or(FALLBACK_RATE, |o| o.sample_rate()))
    }

    /// Puts plugin `info` at `index` of the chain of `track` (0-based, or [`audio::MASTER`]),
    /// one of `tracks` tracks. While the music plays it is heard at once, without the audio
    /// thread allocating. Returns the insert's id. Loading takes as long as the plugin needs
    /// (hundreds of milliseconds).
    pub fn add_insert(
        &mut self,
        tracks: usize,
        track: usize,
        index: usize,
        info: &plugins::PluginInfo,
    ) -> Result<u64, Error> {
        if track != MASTER && track >= tracks {
            return Err(Error::Plugin(format!("the song has no track {track}")));
        }
        self.reclaim();
        let rate = self.plugin_rate()?;
        if self.engine.is_none() && self.inserts.rate().is_some_and(|r| r != rate) {
            self.inserts.reload(rate);
        }
        let insert = self
            .inserts
            .load(track, index, info, rate)
            .map_err(Error::Plugin)?;
        self.place(track, index, insert)
    }

    /// Puts the built-in amp with `settings` at `index` of the chain of `track` (as
    /// [`Player::add_insert`]). Returns the insert's id.
    pub fn add_amp(
        &mut self,
        tracks: usize,
        track: usize,
        index: usize,
        settings: AmpSettings,
    ) -> Result<u64, Error> {
        if track != MASTER && track >= tracks {
            return Err(Error::Plugin(format!("the song has no track {track}")));
        }
        self.reclaim();
        let rate = self.plugin_rate()?;
        if self.engine.is_none() && self.inserts.rate().is_some_and(|r| r != rate) {
            self.inserts.reload(rate);
        }
        let insert = self
            .inserts
            .load_amp(track, index, settings, rate)
            .map_err(Error::Plugin)?;
        self.place(track, index, insert)
    }

    /// Gives the built-in amp `id` new settings: heard at once while the music plays,
    /// smoothed, without rebuilding anything.
    pub fn set_amp(&mut self, id: u64, settings: AmpSettings) -> Result<(), Error> {
        self.reclaim();
        self.inserts.set_amp(id, settings).map_err(Error::Plugin)
    }

    /// Puts a loaded insert into the running graph, or parks it.
    fn place(&mut self, track: usize, index: usize, insert: audio::Insert) -> Result<u64, Error> {
        let id = insert.id;
        match &mut self.engine {
            Some(engine) => {
                if let Err(back) = engine.add_insert(track, index, insert) {
                    self.inserts.park(back);
                    self.inserts.remove(id);
                    return Err(Error::Plugin("the audio engine is busy, try again".into()));
                }
            }
            None => self.inserts.park(insert),
        }
        Ok(id)
    }

    /// Each track's lead in frames: its instrument's latency and its amps'.
    fn leads(&self) -> Vec<usize> {
        self.latencies
            .iter()
            .enumerate()
            .map(|(track, l)| l + self.inserts.latency(track))
            .collect()
    }

    /// Takes insert `id` out of the song; its plugin is shut down (when the audio thread has
    /// let go of it, if the music plays).
    pub fn remove_insert(&mut self, id: u64) -> bool {
        self.reclaim();
        self.inserts.close_editor(id);
        let Some((track, parked)) = self.inserts.remove(id) else {
            return false;
        };
        if !parked
            && !self
                .engine
                .as_mut()
                .is_some_and(|engine| engine.remove_insert(track, id))
        {
            // No engine to take it back from (or its queue is full): the processor is lost
            // with the graph, the plugin is shut down without it.
            self.inserts.returned_lost(id);
        }
        true
    }

    /// Moves insert `id` to position `to` of its chain.
    pub fn move_insert(&mut self, id: u64, to: usize) -> bool {
        let Some(track) = self.inserts.reorder(id, to) else {
            return false;
        };
        let to = self.inserts.find(id).map_or(to, |(_, i)| i);
        if let Some(engine) = &mut self.engine {
            engine.move_insert(track, id, to);
        }
        true
    }

    pub fn set_insert_bypass(&mut self, id: u64, bypass: bool) -> bool {
        self.inserts.set_bypass(id, bypass)
    }

    pub fn open_insert_editor(&mut self, id: u64) -> Result<(), Error> {
        self.inserts.open_editor(id).map_err(Error::Plugin)
    }

    pub fn close_insert_editor(&mut self, id: u64) {
        self.inserts.close_editor(id);
    }

    /// Makes plugin `info` the instrument of `track` (a track of a song with `tracks` tracks),
    /// replacing the one it has; `None` unloads it. The audio engine is stopped (the next play
    /// opens it again with the new instrument) and the plugin loaded at the sample rate the
    /// device offers, which takes as long as the plugin needs.
    pub fn set_instrument_plugin(
        &mut self,
        tracks: usize,
        track: usize,
        info: Option<&plugins::PluginInfo>,
    ) -> Result<(), Error> {
        if track >= tracks {
            return Err(Error::Plugin(format!("the song has no track {track}")));
        }
        self.reclaim();
        self.release_engine();
        self.inserts.remove_instrument(track);
        let Some(info) = info else {
            return Ok(());
        };
        let rate = self.plugin_rate()?;
        if self.inserts.rate().is_some_and(|r| r != rate) {
            self.inserts.reload(rate);
        }
        self.inserts
            .load_instrument(track, info, rate)
            .map(|_| ())
            .map_err(Error::Plugin)
    }

    /// Another song has been opened: its inserts start empty. Stops the engine (the next
    /// play opens it again).
    pub fn reset_inserts(&mut self) {
        self.release_engine();
        self.inserts.clear();
    }

    /// Stops the engine and parks the inserts of its graph.
    fn release_engine(&mut self) {
        let Some(engine) = self.engine.take() else {
            return;
        };
        self.mixer = None;
        match engine.stop_with_removed() {
            Ok((mut graph, removed)) => {
                for insert in removed {
                    self.inserts.returned(insert);
                }
                for (_, insert) in graph.take_inserts() {
                    self.inserts.park(insert);
                }
                // Instrument plugins go back to their host; the other instruments are freed.
                for (track, instrument) in graph.take_instruments() {
                    if matches!(self.instruments.get(track), Some(Sound::Plugin { .. })) {
                        self.inserts.park_instrument(track, instrument);
                    }
                }
            }
            // The audio thread didn't answer: its graph, and the plugins' processors, are
            // gone.
            Err(_) => self.inserts.clear(),
        }
    }

    /// The levels since the last call (which resets them); `None` while no engine runs. The
    /// metronome's channel is left out.
    pub fn meters(&self) -> Option<Meters> {
        let mixer = self.mixer.as_ref()?;
        let mut tracks = Vec::with_capacity(mixer.len());
        let master = mixer.take_peaks(&mut tracks);
        tracks.pop();
        Some(Meters { tracks, master })
    }

    /// Replaces the mixer; takes effect at once (smoothed) if the engine runs, and is what
    /// the next play starts with otherwise.
    pub fn set_mix(&mut self, mix: &MixState) {
        self.mix = mix.clone();
        if let Some(mixer) = &self.mixer {
            self.mix.apply_to(mixer);
        }
    }

    pub fn mix(&self) -> &MixState {
        &self.mix
    }

    /// Gets everything ready that a play of `score` with `settings` needs and that doesn't
    /// depend on where it starts: the mixer, the instruments and the running (paused) device
    /// stream. A play right after it only compiles and cues the music. Does nothing when
    /// the engine already has these instruments.
    pub fn prepare(&mut self, score: &Score, settings: &Settings) -> Result<(), Error> {
        // Only the instruments are needed, and what plays a track depends on the track alone:
        // no need to compile the whole song (it takes a while for a long one, with the
        // player locked).
        let available = self.available();
        let instruments: Vec<Sound> = (0..score.tracks.len())
            .map(|track| resolve(score, track, settings, &available))
            .collect();
        if let Some(mix) = &settings.mix {
            self.mix = mix.clone();
        } else if self.mix.tracks.len() != instruments.len() {
            self.mix = initial_mix(score);
        }
        if self.engine.is_none() || instruments != self.instruments {
            self.start_engine(&instruments)?;
        }
        Ok(())
    }

    /// Starts playing `score` at master bar `from_bar` (its first occurrence).
    pub fn play(
        &mut self,
        score: &Score,
        from_bar: usize,
        settings: &Settings,
    ) -> Result<(), Error> {
        self.play_from(score, PlayFrom::bar(from_bar), settings)
    }

    /// Starts playing `score` at `from`: a beat inside a bar plays from that beat on (notes
    /// that still sound there are picked up), after the count-in if there is one.
    pub fn play_from(
        &mut self,
        score: &Score,
        from: PlayFrom,
        settings: &Settings,
    ) -> Result<(), Error> {
        self.times = PlayTimes::default();
        let started = Instant::now();
        let plan = Plan::build(score, Origin::Start(from), settings, &self.available())?;
        self.times.compile = started.elapsed();
        if let Some(mix) = &settings.mix {
            self.mix = mix.clone();
        } else if self.mix.tracks.len() != plan.instruments.len() {
            self.mix = initial_mix(score);
        }
        if self.engine.is_none() || plan.instruments != self.instruments {
            self.start_engine(&plan.instruments)?;
        }
        let started = Instant::now();
        let sequences = plan.sequences(score, self.sample_rate, &self.leads());
        let automation = plan.automation(self.sample_rate);
        self.times.sequences = started.elapsed();
        // A running graph takes the mixer as it is now (a play may come with a new one).
        if let Some(mixer) = &self.mixer {
            self.mix.apply_to(mixer);
        }
        let engine = self.engine.as_mut().expect("engine started above");
        engine.pause();
        engine.cue(sequences, automation, 0);
        engine.play();
        self.timeline = Some(plan.timeline);
        self.next = None;
        self.active = Some((
            from,
            Settings {
                mix: None,
                ..settings.clone()
            },
        ));
        Ok(())
    }

    /// The song was edited while it plays: compiles `score` again and swaps it into the
    /// running music at the play position, so the edit is heard from there on. Notes that
    /// are sounding at that moment start again there (the old ones are released), so
    /// nothing is doubled and nothing falls silent. Does nothing (false) when nothing plays,
    /// or when the edit changed what the tracks play on (the next play opens the graph
    /// again). The compile runs on the calling thread, the swap on the audio thread between
    /// two blocks, at a frame chosen far enough ahead for the compile to be done.
    pub fn recue(&mut self, score: &Score) -> Result<bool, Error> {
        let Some((from, settings)) = self.active.clone() else {
            return Ok(false);
        };
        match self.cue_again(score, &settings, false)? {
            Recued::Yes => Ok(true),
            Recued::No => Ok(false),
            // Still in the count-in: nothing is lost by starting from the top.
            Recued::CountingIn => self.play_from(score, from, &settings).map(|()| true),
        }
    }

    /// The sounds of the tracks changed while the music plays (`sounds`, by track: the amp
    /// switched on or off, the SoundFont chosen instead of the guitar engine, ...): the new
    /// instruments take over in the running graph at the play position, together with the
    /// music cued for them, so playback goes on where it is, without a break. False when that
    /// can't be done: nothing plays, the count-in is still on, or an instrument plugin comes
    /// or goes (the graph has to be built anew; the caller starts again where the music is).
    pub fn swap_sounds(&mut self, score: &Score, sounds: &[SoundChoice]) -> Result<bool, Error> {
        let Some((from, settings)) = self.active.clone() else {
            return Ok(false);
        };
        let settings = Settings {
            sounds: sounds.to_vec(),
            ..settings
        };
        let swapped = self.cue_again(score, &settings, true)? == Recued::Yes;
        if swapped {
            self.active = Some((from, settings));
        }
        Ok(swapped)
    }

    /// Cues `score` with `settings` again at the play position (see [`Player::recue`]).
    /// With `swap`, tracks whose instrument changes get the new one at the same frame.
    fn cue_again(
        &mut self,
        score: &Score,
        settings: &Settings,
        swap: bool,
    ) -> Result<Recued, Error> {
        self.reclaim();
        let available = self.available();
        let font = self.font.clone();
        let kit = self.kit.clone();
        let Some(engine) = &mut self.engine else {
            return Ok(Recued::No);
        };
        let rate = self.sample_rate;
        let amp_leads: Vec<usize> = (0..self.latencies.len())
            .map(|track| self.inserts.latency(track))
            .collect();
        let started = std::time::Instant::now();
        let now = engine.position() as f64 / rate;
        let current = match &self.next {
            Some((next, at)) if engine.position() >= *at => next,
            _ => match &self.timeline {
                Some(timeline) => timeline,
                None => return Ok(Recued::No),
            },
        };
        if now - current.origin < current.count_in {
            return Ok(Recued::CountingIn);
        }
        // The new instruments and the latencies with them, made once.
        let mut swapped: Option<(Vec<NewInstrument>, Vec<usize>)> = None;
        let mut margin = self.recue_cost * 1.5 + 0.03;
        for attempt in 0..3 {
            let at = engine.position() + (margin * rate) as u64;
            let clock = at as f64 / rate;
            // The timeline in force at `at`: a re-cue that hasn't taken effect yet may be it.
            let timeline = match &self.next {
                Some((next, next_at)) if at >= *next_at => next,
                _ => self.timeline.as_ref().ok_or(Error::NoBar(0))?,
            };
            let seconds = timeline.performance_seconds(clock);
            let Some(cursor) = timeline.performance.locate(seconds) else {
                return Ok(Recued::No);
            };
            let plan = Plan::build(
                score,
                Origin::Resume {
                    occurrence: cursor.occurrence,
                    bar: cursor.bar,
                    offset: cursor.offset,
                    clock,
                },
                settings,
                &available,
            )?;
            if plan.instruments != self.instruments && swapped.is_none() {
                if !swap || !swappable(&self.instruments, &plan.instruments) {
                    return Ok(Recued::No);
                }
                let mut instruments = Vec::new();
                let mut latencies = self.latencies.clone();
                let changed = plan.instruments.iter().zip(&self.instruments).enumerate();
                for (track, (new, _)) in changed.filter(|(_, (new, old))| new != old) {
                    let name = format!("track {}", track + 1);
                    let (made, latency) =
                        build_track(&font, kit.as_ref(), name, new, rate as u32, |_| None)?;
                    if let Some(l) = latencies.get_mut(track) {
                        *l = latency;
                    }
                    instruments.push(NewInstrument {
                        track,
                        instrument: made.instrument,
                        gain: made.gain,
                    });
                }
                swapped = Some((instruments, latencies));
            }
            let latencies = swapped.as_ref().map_or(&self.latencies, |(_, l)| l);
            let leads: Vec<usize> = latencies
                .iter()
                .enumerate()
                .map(|(i, l)| l + amp_leads.get(i).copied().unwrap_or(0))
                .collect();
            let sequences = plan.sequences(score, rate, &leads);
            let automation = plan.automation(rate);
            let cost = started.elapsed().as_secs_f64();
            self.recue_cost = cost.max(0.5 * self.recue_cost + 0.5 * cost);
            if engine.position() < at || attempt == 2 {
                let busy = || Error::Plugin("the audio engine is busy, try again".into());
                match swapped.take() {
                    Some((instruments, latencies)) => {
                        engine
                            .cue_with(sequences, automation, at, instruments)
                            .map_err(|_| busy())?;
                        self.instruments = plan.instruments.clone();
                        self.latencies = latencies;
                    }
                    None => {
                        if !engine.cue_at(sequences, automation, at) {
                            return Err(busy());
                        }
                    }
                }
                self.next = Some((plan.timeline, at));
                return Ok(Recued::Yes);
            }
            // The compile took longer than the time allowed for it: look further ahead.
            margin = cost * 2.0 + 0.05;
        }
        Ok(Recued::No)
    }

    pub fn pause(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.pause();
        }
        self.timeline = None;
        self.next = None;
        self.active = None;
    }

    /// Where playback is. Stops the device's graph once the music has ended.
    pub fn status(&mut self) -> Status {
        self.reclaim();
        let Some(engine) = &mut self.engine else {
            return Status::Stopped;
        };
        if self.timeline.is_none() {
            return Status::Stopped;
        }
        let position = engine.position();
        if let Some((_, at)) = &self.next
            && position >= *at
            && let Some((next, _)) = self.next.take()
        {
            self.timeline = Some(next);
        }
        let Some(timeline) = &self.timeline else {
            return Status::Stopped;
        };
        let t = position as f64 / self.sample_rate - engine.output_latency();
        if timeline.looping.is_none() && t >= timeline.end {
            engine.pause();
            self.timeline = None;
            self.next = None;
            self.active = None;
            return Status::Stopped;
        }
        timeline.status(t)
    }

    fn start_engine(&mut self, instruments: &[Sound]) -> Result<(), Error> {
        // The old graph's instruments are freed here, on this thread; its inserts are kept.
        self.release_engine();
        let started = Instant::now();
        let output = Output::open(&self.request)?;
        eprintln!("audio output: {}", output.description());
        self.times.device = started.elapsed();
        let started = Instant::now();
        let sample_rate = output.sample_rate();
        if self.inserts.rate().is_some_and(|r| r != sample_rate) {
            self.inserts.reload(sample_rate);
        }
        self.inserts.drop_beyond(instruments.len());
        let mixer = mixer_for(&self.mix, instruments.len());
        let inserts = &mut self.inserts;
        let (mut tracks, latencies) = tracks(
            &self.font,
            self.kit.as_ref(),
            instruments,
            sample_rate,
            |track| inserts.take_instrument(track),
        )?;
        for (i, track) in tracks.iter_mut().enumerate().take(instruments.len()) {
            track.inserts = self.inserts.take_parked(i);
        }
        let master = self.inserts.take_parked(MASTER);
        let graph = Graph::new_mixed(tracks, master, mixer.clone());
        self.times.instruments = started.elapsed();
        let started = Instant::now();
        self.engine = match Engine::start(&output, graph) {
            Ok(engine) => Some(engine),
            Err(e) => {
                // The graph, with the plugins' processors, went with the failed start.
                self.inserts.clear();
                return Err(e.into());
            }
        };
        self.times.stream = started.elapsed();
        self.mixer = Some(mixer);
        self.sample_rate = f64::from(sample_rate);
        self.instruments = instruments.to_vec();
        self.latencies = latencies;
        Ok(())
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // Plugins are deactivated on this side, with their processors back from the engine.
        self.release_engine();
    }
}

/// The audio mixer for `tracks` score tracks plus the metronome, set to `mix`. The metronome
/// is not affected by solo.
fn mixer_for(mix: &MixState, tracks: usize) -> Arc<Mixer> {
    let mixer = Arc::new(Mixer::new(tracks + 1));
    mixer.set_solo_exempt(tracks, true);
    mix.apply_to(&mixer);
    mixer
}

/// The graph's tracks: one per score track, then the metronome; and each track's latency in
/// frames.
fn tracks(
    font: &Arc<SoundFont>,
    kit: Option<&Arc<sampler::Kit>>,
    instruments: &[Sound],
    sample_rate: u32,
    mut plugin: impl FnMut(usize) -> Option<Box<dyn Processor>>,
) -> Result<(Vec<Track>, Vec<usize>), Error> {
    let mut latencies = Vec::with_capacity(instruments.len());
    let mut tracks = Vec::with_capacity(instruments.len() + 1);
    for (i, sound) in instruments.iter().enumerate() {
        let name = format!("track {}", i + 1);
        let (t, latency) = build_track(font, kit, name, sound, sample_rate, &mut plugin)?;
        tracks.push(t);
        latencies.push(latency);
    }
    let metronome = Sound::SoundFont {
        program: 0,
        drums: true,
    };
    let none = |_| None;
    tracks.push(build_track(font, kit, "metronome".into(), &metronome, sample_rate, none)?.0);
    Ok((tracks, latencies))
}

/// The graph track that plays `sound` (with no sequence yet), and its latency in frames.
/// `plugin` hands over the processor of a track's instrument plugin.
fn build_track(
    font: &Arc<SoundFont>,
    kit: Option<&Arc<sampler::Kit>>,
    name: String,
    sound: &Sound,
    sample_rate: u32,
    mut plugin: impl FnMut(usize) -> Option<Box<dyn Processor>>,
) -> Result<(Track, usize), Error> {
    {
        let latency = 0;
        let (instrument, gain): (Box<dyn Processor>, f32) = match sound {
            Sound::Guitar(setup) => (
                Box::new(GuitarInstrument::new(setup, sample_rate)),
                GUITAR_GAIN,
            ),
            &Sound::SoundFont { program, drums } => {
                // Melodic tracks get their program on the effect channels too, which notes
                // with bends play on.
                let programs: Vec<ChannelProgram> = if drums {
                    vec![ChannelProgram {
                        channel: DRUM_CHANNEL,
                        bank: 128,
                        program: 0,
                    }]
                } else {
                    std::iter::once(0)
                        .chain(EFFECT_CHANNELS)
                        .map(|channel| ChannelProgram {
                            channel,
                            bank: 0,
                            program,
                        })
                        .collect()
                };
                let instrument = SoundFontInstrument::new(&name, font, sample_rate, &programs)?;
                (Box::new(instrument), 1.0)
            }
            Sound::Kit => match kit {
                Some(kit) => (
                    Box::new(sampler::KitInstrument::new(kit, sample_rate)),
                    KIT_GAIN,
                ),
                // A plan only picks the kit when there is one.
                None => (Box::new(audio::Silence), 1.0),
            },
            &Sound::Plugin { track } => match plugin(track) {
                Some(processor) => (processor, 1.0),
                None => {
                    eprintln!("the instrument plugin of track {} isn't loaded", track + 1);
                    (Box::new(audio::Silence), 1.0)
                }
            },
        };
        let track = Track {
            name,
            instrument,
            inserts: Vec::new(),
            sequence: Sequence::default(),
            gain,
        };
        Ok((track, latency))
    }
}

/// What one play needs: the timeline, the instruments and the clicks.
struct Plan {
    timeline: Timeline,
    /// What plays each track.
    instruments: Vec<Sound>,
    /// Count-in and metronome, in performance seconds.
    clicks: Vec<playback::PlayedNote>,
}

/// Whether a running graph can go from instruments `old` to `new` by swapping instruments:
/// the same tracks, and no instrument plugin among those that change (a plugin's processor
/// belongs to its host, which a graph is built with).
fn swappable(old: &[Sound], new: &[Sound]) -> bool {
    let plugin = |s: &Sound| matches!(s, Sound::Plugin { .. });
    old.len() == new.len()
        && old
            .iter()
            .zip(new)
            .all(|(o, n)| o == n || !plugin(o) && !plugin(n))
}

/// What [`Player::cue_again`] did.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Recued {
    Yes,
    /// Nothing plays, or the music can't be cued again without building the graph anew.
    No,
    /// The count-in is still on: the caller starts again.
    CountingIn,
}

/// Where a plan starts playing.
#[derive(Clone, Copy, Debug)]
enum Origin {
    /// A play: from a beat (or the start) of a bar, after the count-in if there is one.
    Start(PlayFrom),
    /// Where the playhead was: occurrence `occurrence` of master bar `bar`, `offset` whole
    /// notes into it. The music goes on at once (no count-in), on the engine's clock from
    /// `clock` seconds.
    Resume {
        occurrence: usize,
        bar: usize,
        offset: f64,
        clock: f64,
    },
}

impl Plan {
    /// A plan with no kit and no instrument plugins to choose from.
    #[cfg(test)]
    fn new(score: &Score, from_bar: usize, settings: &Settings) -> Result<Plan, Error> {
        Plan::with(score, from_bar, settings, &Available::default())
    }

    fn with(
        score: &Score,
        from_bar: usize,
        settings: &Settings,
        available: &Available,
    ) -> Result<Plan, Error> {
        Plan::build(
            score,
            Origin::Start(PlayFrom::bar(from_bar)),
            settings,
            available,
        )
    }

    fn build(
        score: &Score,
        origin: Origin,
        settings: &Settings,
        available: &Available,
    ) -> Result<Plan, Error> {
        Plan::build_until(score, origin, settings, available, None)
    }

    /// Like [`Plan::build`], stopping before master bar `until` (an index; `None`: at the end
    /// of the song) unless a loop is on: the bars from the start to `until`, once, as an
    /// export plays them. Without repeats in between, the first time `until - 1` is played
    /// is the last bar.
    fn build_until(
        score: &Score,
        origin: Origin,
        settings: &Settings,
        available: &Available,
        until: Option<usize>,
    ) -> Result<Plan, Error> {
        let performance = Performance::compile(score);
        let (mut from_occurrence, mut start_offset, resumed) = match origin {
            Origin::Start(PlayFrom {
                bar,
                offset,
                occurrence,
            }) => {
                // The pass asked for, if it is one of that bar; else the first.
                let occurrence = occurrence
                    .filter(|&o| performance.bars.get(o).is_some_and(|b| b.bar == bar))
                    .or_else(|| performance.first_occurrence(bar))
                    .ok_or(Error::NoBar(bar))?;
                (occurrence, offset, None)
            }
            Origin::Resume {
                occurrence,
                bar,
                offset,
                clock,
            } => {
                // The edit may have moved the bar: look for it if it isn't where it was.
                let occurrence = if performance
                    .bars
                    .get(occurrence)
                    .is_some_and(|o| o.bar == bar)
                {
                    occurrence
                } else {
                    performance.first_occurrence(bar).ok_or(Error::NoBar(bar))?
                };
                (occurrence, offset, Some(clock))
            }
        };
        let speed = settings.speed.clamp(0.1, 4.0);
        let looping = settings.looping.as_ref().and_then(|range| {
            let first = performance.first_occurrence(range.start)?;
            let last = (first..performance.bars.len())
                .find(|&i| performance.bars[i].bar + 1 >= range.end)
                .unwrap_or(performance.bars.len() - 1);
            Some(first..last + 1)
        });
        // The occurrence the music stops at (exclusive), when it stops before the end.
        let stop = until.filter(|_| looping.is_none()).map(|end| {
            (from_occurrence..performance.bars.len())
                .find(|&i| performance.bars[i].bar + 1 >= end)
                .map_or(performance.bars.len(), |last| last + 1)
        });
        // Playing from outside the loop starts at the loop.
        if let Some(range) = &looping
            && !range.contains(&from_occurrence)
        {
            from_occurrence = range.start;
            start_offset = 0.0;
        }
        let mut from = performance.bar_seconds[from_occurrence];
        if start_offset > 0.0 {
            let occurrence = &performance.bars[from_occurrence];
            let offset = Rational::new(
                (start_offset.clamp(0.0, occurrence.length.to_f64()) * 7680.0).round() as i64,
                7680,
            );
            from = performance.tempo.seconds(occurrence.start + offset);
        }
        let (count_in, count_in_length) = if settings.count_in && resumed.is_none() {
            let (clicks, length) = performance.count_in(from_occurrence);
            let clicks: Vec<Click> = clicks
                .into_iter()
                .map(|c| Click {
                    start: c.start / speed,
                    accent: c.accent,
                })
                .collect();
            (clicks, length / speed)
        } else {
            (Vec::new(), 0.0)
        };
        let metronome = if settings.metronome {
            let end = looping
                .as_ref()
                .map_or(stop.unwrap_or(performance.bars.len()), |r| r.end);
            // A loop's whole section, for the copy of it that follows a start inside it.
            let first = looping
                .as_ref()
                .map_or(from_occurrence, |r| r.start.min(from_occurrence));
            performance.metronome(first..end)
        } else {
            Vec::new()
        };
        let instruments = performance
            .parts
            .iter()
            .map(|p| resolve(score, p.track, settings, available))
            .collect();
        let occurrences = from_occurrence
            ..looping
                .as_ref()
                .map_or(stop.unwrap_or(performance.bars.len()), |range| range.end);
        let stop = stop.map(|o| performance.bar_seconds[o]);
        let origin = resumed.unwrap_or(0.0);
        let loop_occurrences = looping.clone();
        let timeline = Timeline {
            occurrences,
            loop_occurrences,
            origin,
            count_in_beats: count_in.len() as u32,
            looping: looping.map(|r| {
                (
                    performance.bar_seconds[r.start],
                    performance.bar_seconds[r.end],
                )
            }),
            end: origin
                + count_in_length
                + (stop.unwrap_or(performance.seconds()) - from) / speed
                + TAIL,
            stop,
            from,
            count_in: count_in_length,
            speed,
            performance,
        };
        let clicks = timeline.clicks(&count_in, &metronome);
        Ok(Plan {
            timeline,
            instruments,
            clicks,
        })
    }

    /// The volume and pan curves that go with [`Plan::sequences`].
    fn automation(&self, sample_rate: f64) -> Automation {
        self.timeline.automation(sample_rate)
    }

    /// One sequence per track, then the clicks.
    fn sequences(&self, score: &Score, sample_rate: f64, latencies: &[usize]) -> Vec<Sequence> {
        let t = &self.timeline;
        let mut sequences: Vec<Sequence> = t
            .performance
            .parts
            .iter()
            .zip(&self.instruments)
            .enumerate()
            .map(|(i, (p, sound))| match sound {
                Sound::Guitar(..) => {
                    let lead = latencies.get(i).copied().unwrap_or(0);
                    t.guitar_sequence(score, p.track, &p.notes, &p.curves, sample_rate, lead)
                }
                // General MIDI keys: the SoundFont and plugins know no chokes.
                Sound::SoundFont { .. } | Sound::Plugin { .. } => {
                    let channel = if p.drums { DRUM_CHANNEL } else { 0 };
                    if p.drums {
                        let notes: Vec<playback::PlayedNote> = p
                            .notes
                            .iter()
                            .filter(|n| !n.articulation.is_some_and(playback::drums::is_choke))
                            .copied()
                            .collect();
                        t.sequence(&notes, &[], channel, false, sample_rate)
                    } else {
                        // The SoundFont and instrument plugins get the bends and fades as
                        // pitch-bend and expression events (a plugin applies them if it takes
                        // MIDI, or maps them as VST3 parameters).
                        let curves = &p.curves[..];
                        t.sequence(&p.notes, curves, channel, false, sample_rate)
                    }
                }
                // Kit keys: the articulations, chokes included.
                Sound::Kit => {
                    let notes: Vec<playback::PlayedNote> = p
                        .notes
                        .iter()
                        .map(|n| playback::PlayedNote {
                            key: n.articulation.unwrap_or(n.key),
                            ..*n
                        })
                        .collect();
                    t.sequence(&notes, &[], DRUM_CHANNEL, false, sample_rate)
                }
            })
            .collect();
        sequences.push(t.sequence(&self.clicks, &[], DRUM_CHANNEL, true, sample_rate));
        sequences
    }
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
