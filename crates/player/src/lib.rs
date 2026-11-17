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
//! compiled on the same timeline ([`guitar`]); every other track gets a SoundFont instrument;
//! a last track plays the metronome and the count-in on wood blocks.
//!
//! The guitar's DI plays through the built-in amp (`crates/amp`, ADR 0005) that the track's
//! sound calls for: [`amp::preset_for`] picks clean, crunch, high gain or bass from the amp
//! and pedals in the file's effect chain, else from the General MIDI program; acoustic and
//! nylon guitars stay as they are. The amp runs inside [`guitar::GuitarInstrument`] on the
//! mono DI (so the track's insert slots stay free for plugins), and the cabinet's latency is
//! cancelled by starting the track's guitar events that many frames early; every track keeps
//! its place in time without delaying the others. [`Settings::no_amp_tracks`] turns it off.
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

mod catalog;
pub mod guitar;
mod inserts;
mod mix;
mod offline;
mod session;

pub use catalog::{Catalog, PATH_VARIABLE, key as plugin_key};
pub use inserts::{InsertView, Inserts};
pub use mix::{
    MAX_DB, MixState, MixUpdate, TrackMix, initial_mix, update_from, volume_db_from_fader,
};
pub use offline::{Rendered, render};

pub use session::{
    FONT_FILE, FONT_VARIABLE, Session, find_soundfont, json_string, settings_from, status_json,
};

use std::ops::Range;
use std::sync::Arc;

use audio::{
    Engine, Graph, MASTER, Mixer, Note, Output, OutputRequest, Processor, Sequence, Track,
};
use model::Score;
use playback::{Click, Cursor, Performance};
use synth::{ChannelProgram, SoundFont, SoundFontInstrument};
use timing::Rational;

use crate::guitar::{GUITAR_GAIN, GuitarInstrument, amp_gain};

/// General MIDI drum channel.
const DRUM_CHANNEL: u8 = 9;
/// Metronome sounds: General MIDI hi and low wood block.
const CLICK_ACCENT: u8 = 76;
const CLICK: u8 = 77;
/// Seconds the player keeps going after the last bar, so the last notes ring out.
const TAIL: f64 = 2.0;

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
}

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
    /// Guitar and bass tracks that play the guitar engine's DI without the built-in amp.
    pub no_amp_tracks: Vec<usize>,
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
            mix: None,
        }
    }
}

/// What plays a track.
#[derive(Clone, Debug, PartialEq)]
enum Sound {
    SoundFont {
        program: u8,
        drums: bool,
    },
    /// The guitar engine, for guitars and basses, with the amp preset the track's sound calls
    /// for (none: the clean DI).
    Guitar(::guitar::Setup, Option<amp::Preset>),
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
    /// Performance seconds where the music starts.
    from: f64,
    count_in: f64,
    count_in_beats: u32,
    speed: f64,
    /// Looped range in performance seconds.
    looping: Option<(f64, f64)>,
    /// Timeline seconds after which playback stops (without a loop).
    end: f64,
}

impl Timeline {
    /// Performance seconds at timeline seconds `t` (after the count-in).
    fn performance_seconds(&self, t: f64) -> f64 {
        let t = t - self.count_in;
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
        if t < self.count_in {
            let beat_length = self.count_in / f64::from(self.count_in_beats.max(1));
            let beat = (t.max(0.0) / beat_length) as u32 + 1;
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

    /// Timeline seconds of performance seconds `s` before any loop wraps.
    fn at(&self, s: f64) -> f64 {
        self.count_in + (s - self.from) / self.speed
    }

    /// The sequence of one part: its notes on the timeline, on `channel`. Notes before the
    /// start are left out, unless `count_in` (the clicks of the count-in lie there).
    fn sequence(
        &self,
        notes: &[playback::PlayedNote],
        channel: u8,
        count_in: bool,
        sample_rate: f64,
    ) -> Sequence {
        let lower = if count_in {
            f64::NEG_INFINITY
        } else {
            self.from - 1e-9
        };
        let (upto, loop_from) = match self.looping {
            Some((start, end)) => (end, Some(self.at(start))),
            None => (f64::INFINITY, None),
        };
        let mapped: Vec<Note> = notes
            .iter()
            .filter(|n| n.start >= lower && n.start < upto)
            .map(|n| {
                let end = (n.start + n.length).min(upto);
                let start = self.at(n.start);
                Note {
                    start,
                    length: (self.at(end) - start).max(0.001),
                    channel,
                    key: n.key,
                    velocity: n.velocity,
                }
            })
            .collect();
        match loop_from {
            Some(loop_from) => Sequence::looped(&mapped, self.at(upto), loop_from, sample_rate),
            None => Sequence::once(&mapped, sample_rate),
        }
    }

    /// The sequence of a guitar or bass track on the guitar engine: the track compiled on
    /// this timeline (same occurrences, tempo map and speed as every other track).
    fn guitar_sequence(
        &self,
        score: &Score,
        track: usize,
        sample_rate: f64,
        lead: usize,
    ) -> Sequence {
        let p = &self.performance;
        let clock = |position: Rational| self.at(p.tempo.seconds(position));
        let options = ::guitar::score::Options {
            humanize: true,
            seed: track as u32 + 1,
            tail: 0.0,
        };
        let Ok(compiled) = ::guitar::score::compile_occurrences(
            score,
            track,
            &p.bars[self.occurrences.clone()],
            &clock,
            sample_rate as u32,
            &options,
        ) else {
            return Sequence::default();
        };
        let frame = |seconds: f64| (seconds.max(0.0) * sample_rate).round() as u64;
        let looping = self
            .looping
            .map(|(start, end)| (frame(self.at(end)), frame(self.at(start))));
        guitar::sequence(&compiled, compiled.frames, looping, lead as u64)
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
        };
        // The count-in comes before `from` in performance seconds.
        let mut notes: Vec<_> = count_in
            .iter()
            .map(|c| note(self.from + (c.start - self.count_in) * self.speed, c.accent))
            .collect();
        notes.extend(metronome.iter().map(|c| note(c.start, c.accent)));
        notes
    }
}

/// Plays scores on one output device.
pub struct Player {
    font: Arc<SoundFont>,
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
}

impl Player {
    /// A player that opens the device on the first play.
    pub fn new(font: Arc<SoundFont>, request: OutputRequest) -> Player {
        Player {
            font,
            request,
            engine: None,
            sample_rate: 48_000.0,
            instruments: Vec::new(),
            latencies: Vec::new(),
            timeline: None,
            mix: MixState::default(),
            mixer: None,
            inserts: Inserts::new(),
        }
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
    fn plugin_rate(&mut self) -> Result<u32, Error> {
        if self.engine.is_some() {
            return Ok(self.sample_rate as u32);
        }
        Ok(Output::open(&self.request)?.sample_rate())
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
            }
            // The audio thread didn't answer: its graph, and the plugins' processors, are
            // gone.
            Err(_) => self.inserts.clear(),
        }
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

    /// Starts playing `score` at master bar `from_bar` (its first occurrence).
    pub fn play(
        &mut self,
        score: &Score,
        from_bar: usize,
        settings: &Settings,
    ) -> Result<(), Error> {
        let plan = Plan::new(score, from_bar, settings)?;
        if let Some(mix) = &settings.mix {
            self.mix = mix.clone();
        } else if self.mix.tracks.len() != plan.instruments.len() {
            self.mix = initial_mix(score);
        }
        if self.engine.is_none() || plan.instruments != self.instruments {
            self.start_engine(&plan.instruments)?;
        }
        let sequences = plan.sequences(score, self.sample_rate, &self.latencies);
        // A running graph takes the mixer as it is now (a play may come with a new one).
        if let Some(mixer) = &self.mixer {
            self.mix.apply_to(mixer);
        }
        let engine = self.engine.as_mut().expect("engine started above");
        engine.pause();
        engine.cue(sequences, 0);
        engine.play();
        self.timeline = Some(plan.timeline);
        Ok(())
    }

    pub fn pause(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.pause();
        }
        self.timeline = None;
    }

    /// Where playback is. Stops the device's graph once the music has ended.
    pub fn status(&mut self) -> Status {
        self.reclaim();
        let (Some(engine), Some(timeline)) = (&mut self.engine, &self.timeline) else {
            return Status::Stopped;
        };
        let frames = engine.position() as f64;
        let t = frames / self.sample_rate - engine.output_latency();
        if timeline.looping.is_none() && t >= timeline.end {
            engine.pause();
            self.timeline = None;
            return Status::Stopped;
        }
        timeline.status(t)
    }

    fn start_engine(&mut self, instruments: &[Sound]) -> Result<(), Error> {
        // The old graph's instruments are freed here, on this thread; its inserts are kept.
        self.release_engine();
        let output = Output::open(&self.request)?;
        let sample_rate = output.sample_rate();
        if self.inserts.rate().is_some_and(|r| r != sample_rate) {
            self.inserts.reload(sample_rate);
        }
        self.inserts.drop_beyond(instruments.len());
        let mixer = mixer_for(&self.mix, instruments.len());
        let (mut tracks, latencies) = tracks(&self.font, instruments, sample_rate)?;
        for (i, track) in tracks.iter_mut().enumerate().take(instruments.len()) {
            track.inserts = self.inserts.take_parked(i);
        }
        let master = self.inserts.take_parked(MASTER);
        let graph = Graph::new_mixed(tracks, master, mixer.clone());
        self.engine = match Engine::start(&output, graph) {
            Ok(engine) => Some(engine),
            Err(e) => {
                // The graph, with the plugins' processors, went with the failed start.
                self.inserts.clear();
                return Err(e.into());
            }
        };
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
    instruments: &[Sound],
    sample_rate: u32,
) -> Result<(Vec<Track>, Vec<usize>), Error> {
    let mut latencies = Vec::with_capacity(instruments.len());
    let mut tracks = Vec::with_capacity(instruments.len() + 1);
    let track = |name: String, sound: &Sound| -> Result<(Track, usize), Error> {
        let mut latency = 0;
        let (instrument, gain): (Box<dyn Processor>, f32) = match sound {
            Sound::Guitar(setup, preset) => {
                // An amp that can't be built (a rate it doesn't support) leaves the DI clean.
                let amp = preset.and_then(|p| amp::BuiltinAmp::new(p, sample_rate).ok());
                let gain = amp.as_ref().map_or(GUITAR_GAIN, |a| amp_gain(a.preset()));
                let instrument = GuitarInstrument::with_amp(setup, sample_rate, amp);
                latency = instrument.latency();
                (Box::new(instrument), gain)
            }
            &Sound::SoundFont { program, drums } => {
                let program = if drums {
                    ChannelProgram {
                        channel: DRUM_CHANNEL,
                        bank: 128,
                        program: 0,
                    }
                } else {
                    ChannelProgram {
                        channel: 0,
                        bank: 0,
                        program,
                    }
                };
                let instrument = SoundFontInstrument::new(&name, font, sample_rate, &[program])?;
                (Box::new(instrument), 1.0)
            }
        };
        let track = Track {
            name,
            instrument,
            inserts: Vec::new(),
            sequence: Sequence::default(),
            gain,
        };
        Ok((track, latency))
    };
    for (i, sound) in instruments.iter().enumerate() {
        let (t, latency) = track(format!("track {}", i + 1), sound)?;
        tracks.push(t);
        latencies.push(latency);
    }
    tracks.push(
        track(
            "metronome".into(),
            &Sound::SoundFont {
                program: 0,
                drums: true,
            },
        )?
        .0,
    );
    Ok((tracks, latencies))
}

/// What one play needs: the timeline, the instruments and the clicks.
struct Plan {
    timeline: Timeline,
    /// What plays each track.
    instruments: Vec<Sound>,
    /// Count-in and metronome, in performance seconds.
    clicks: Vec<playback::PlayedNote>,
}

impl Plan {
    fn new(score: &Score, from_bar: usize, settings: &Settings) -> Result<Plan, Error> {
        let performance = Performance::compile(score);
        let mut from_occurrence = performance
            .first_occurrence(from_bar)
            .ok_or(Error::NoBar(from_bar))?;
        let speed = settings.speed.clamp(0.1, 4.0);
        let looping = settings.looping.as_ref().and_then(|range| {
            let first = performance.first_occurrence(range.start)?;
            let last = (first..performance.bars.len())
                .find(|&i| performance.bars[i].bar + 1 >= range.end)
                .unwrap_or(performance.bars.len() - 1);
            Some(first..last + 1)
        });
        // Playing from outside the loop starts at the loop.
        if let Some(range) = &looping
            && !range.contains(&from_occurrence)
        {
            from_occurrence = range.start;
        }
        let from = performance.bar_seconds[from_occurrence];
        let (count_in, count_in_length) = if settings.count_in {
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
            let end = looping.as_ref().map_or(performance.bars.len(), |r| r.end);
            performance.metronome(from_occurrence..end)
        } else {
            Vec::new()
        };
        let instruments = performance
            .parts
            .iter()
            .map(|p| {
                let setup = (!settings.soundfont_tracks.contains(&p.track))
                    .then(|| score.tracks.get(p.track).and_then(::guitar::score::setup))
                    .flatten();
                match setup {
                    Some(setup) => {
                        let track = &score.tracks[p.track];
                        let preset = (!settings.no_amp_tracks.contains(&p.track))
                            .then(|| {
                                amp::preset_for(
                                    track.instrument.gp_sound.effects.iter().map(String::as_str),
                                    track.instrument.midi_program,
                                )
                            })
                            .flatten();
                        Sound::Guitar(setup, preset)
                    }
                    None => Sound::SoundFont {
                        program: p.program,
                        drums: p.drums,
                    },
                }
            })
            .collect();
        let occurrences = from_occurrence
            ..looping
                .as_ref()
                .map_or(performance.bars.len(), |range| range.end);
        let timeline = Timeline {
            occurrences,
            count_in_beats: count_in.len() as u32,
            looping: looping.map(|r| {
                (
                    performance.bar_seconds[r.start],
                    performance.bar_seconds[r.end],
                )
            }),
            end: count_in_length + (performance.seconds() - from) / speed + TAIL,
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
                    t.guitar_sequence(score, p.track, sample_rate, lead)
                }
                Sound::SoundFont { drums, .. } => {
                    let channel = if *drums { DRUM_CHANNEL } else { 0 };
                    t.sequence(&p.notes, channel, false, sample_rate)
                }
            })
            .collect();
        sequences.push(t.sequence(&self.clicks, DRUM_CHANNEL, true, sample_rate));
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
