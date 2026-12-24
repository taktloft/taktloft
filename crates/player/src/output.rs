// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The output device the player plays on (#203): choosing another one while the music plays,
//! going on elsewhere when the device is gone, and the test sound.
//!
//! What the user chose ([`OutputChoice`]) stays the request; what can't be had falls back step
//! by step to the system's default ([`audio::OutputRequest::attempts`]), and the
//! [`OutputState`] says so. The device chosen is tried again whenever the output opens.

use audio::{Engine, Event, EventKind, Graph, Note, Output, Processor, Sequence, Track};
use model::Score;

use crate::player::Player;
use crate::{Error, PlayFrom, Settings, Status};

pub use audio::Fallback;

/// The output the user chose; everything left out is the system's default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutputChoice {
    /// The device's lasting ID ([`audio::DeviceInfo::id`]).
    pub id: Option<String>,
    /// Its name, to say which one is missing.
    pub name: Option<String>,
    /// Windows: the device for Taktloft alone (WASAPI exclusive mode).
    pub exclusive: bool,
    pub buffer_frames: Option<u32>,
}

/// The output that opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputState {
    pub device: String,
    pub sample_rate: u32,
    /// What had to be given up of the choice.
    pub fallback: Option<Fallback>,
}

impl Player {
    /// The output that opened last; `None` before the first.
    pub fn output(&self) -> Option<&OutputState> {
        self.output.as_ref()
    }

    /// The output the user chose.
    pub fn output_choice(&self) -> OutputChoice {
        OutputChoice {
            id: self.request.id.clone(),
            name: self.request.device.clone(),
            exclusive: self.request.exclusive,
            buffer_frames: self.request.buffer_frames,
        }
    }

    /// Runs `open` on what was asked for, then on what comes closest, until one works. Gives
    /// back the first failure if none does.
    fn first_output<T>(
        &mut self,
        mut open: impl FnMut(&mut Player, &Output) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut failure = None;
        for (request, fallback) in self.request.attempts() {
            let started = std::time::Instant::now();
            let opened = Output::open(&request)
                .inspect(|_| self.times.device = started.elapsed())
                .map_err(Error::from)
                .and_then(|output| open(self, &output).map(|made| (made, output)));
            match opened {
                Ok((made, output)) => {
                    eprintln!("audio output: {}", output.description());
                    self.output = Some(OutputState {
                        device: output.device_name().to_string(),
                        sample_rate: output.sample_rate(),
                        fallback,
                    });
                    return Ok(made);
                }
                // Only the device can be another one; the rest fails on every device.
                Err(error @ Error::Audio(_)) => {
                    eprintln!("audio output: {error}");
                    failure.get_or_insert(error);
                }
                Err(error) => return Err(error),
            }
        }
        Err(failure.unwrap_or_else(|| audio::Error::NoDevice("(default)".into()).into()))
    }

    /// Starts an engine on the first output that takes it.
    pub(crate) fn start_engine(&mut self, instruments: &[crate::Sound]) -> Result<(), Error> {
        self.release_engine();
        self.first_output(|player, output| player.start_engine_on(output, instruments))
    }

    /// The sample rate of the output that would play now.
    pub(crate) fn output_rate(&mut self) -> Option<u32> {
        self.first_output(|_, output| Ok(output.sample_rate())).ok()
    }

    /// Whether the running engine has to be started again before music plays on it: its device
    /// is gone, or the device the user chose, which was missing, is there again.
    pub(crate) fn output_stale(&self) -> bool {
        self.output_lost()
            || (self.engine.is_some()
                && matches!(&self.output, Some(o) if o.fallback == Some(Fallback::Device))
                && Output::open(&self.request).is_ok())
    }

    /// Whether the device went away while the engine ran.
    pub fn output_lost(&self) -> bool {
        self.engine.as_ref().is_some_and(Engine::lost)
    }

    /// Where the music plays now and with which settings, to go on from there after the graph
    /// has been built anew. During the count-in: where it was started.
    pub(crate) fn play_place(&mut self) -> Option<(PlayFrom, Settings)> {
        let status = self.status();
        let (from, settings) = self.active.clone()?;
        match status {
            Status::Playing(cursor) => Some((
                PlayFrom {
                    bar: cursor.bar,
                    offset: cursor.offset,
                    occurrence: Some(cursor.occurrence),
                },
                Settings {
                    count_in: false,
                    ..settings
                },
            )),
            Status::CountIn { .. } => Some((from, settings)),
            Status::Stopped => None,
        }
    }

    /// Plays on another output from now on. Music that plays goes on there from where it is.
    pub fn set_output(&mut self, score: &Score, choice: OutputChoice) -> Result<(), Error> {
        if choice == self.output_choice() {
            return Ok(());
        }
        self.request.id = choice.id;
        self.request.device = choice.name;
        self.request.exclusive = choice.exclusive;
        self.request.buffer_frames = choice.buffer_frames;
        self.output = None;
        self.restart_output(score)
    }

    /// Opens the output again (its device is gone, or another one was chosen); music that
    /// plays goes on from where it is, else the engine is ready for the next play.
    pub fn restart_output(&mut self, score: &Score) -> Result<(), Error> {
        let running = self.engine.is_some();
        let place = self.play_place();
        let instruments = self.instruments.clone();
        self.release_engine();
        let done = match place {
            Some((from, settings)) => self.play_from(score, from, &settings),
            None if running => self.start_engine(&instruments),
            None => self.first_output(|_, _| Ok(())),
        };
        if done.is_err() {
            self.pause();
        }
        done
    }

    /// Plays a few notes on the output, so the user hears whether it is the right one. Not
    /// while the music plays.
    pub fn test_sound(&mut self) -> Result<(), Error> {
        if self.status() != Status::Stopped {
            return Err(audio::Error::Busy.into());
        }
        self.release_engine();
        self.test = Some(self.first_output(|_, output| {
            let rate = f64::from(output.sample_rate());
            let track = Track {
                name: "test sound".to_string(),
                instrument: Box::new(Plucks::new(rate as f32)),
                sequence: Sequence::default(),
                inserts: Vec::new(),
                gain: 1.0,
            };
            let graph = Graph::with_workers(vec![track], Vec::new(), 0);
            let mut engine =
                Engine::start(output, graph).map_err(|failed| Error::Audio(failed.error))?;
            let sequence = Sequence::once(&TEST_NOTES, rate);
            engine.cue(vec![sequence], audio::Automation::default(), 0);
            engine.play();
            Ok(engine)
        })?);
        Ok(())
    }
}

const fn note(start: f64, key: u8) -> Note {
    Note {
        start,
        length: 2.0,
        channel: 0,
        key,
        velocity: 0.8,
    }
}

/// E minor, plucked from the low string up.
const TEST_NOTES: [Note; 4] = [
    note(0.05, 40),
    note(0.25, 47),
    note(0.45, 52),
    note(0.65, 55),
];

/// Plucked strings that need no SoundFont: decaying partials, one voice per note.
pub(crate) struct Plucks {
    sample_rate: f32,
    /// What a voice keeps of its level from one sample to the next.
    decay: f32,
    voices: [Pluck; 4],
    next: usize,
}

#[derive(Clone, Copy, Default)]
struct Pluck {
    /// Cycles per sample, and cycles so far.
    step: f32,
    phase: f32,
    level: f32,
}

impl Plucks {
    pub(crate) fn new(sample_rate: f32) -> Plucks {
        Plucks {
            sample_rate,
            // Down by 60 dB in 1.5 s.
            decay: 0.001_f32.powf(1.0 / (1.5 * sample_rate)),
            voices: [Pluck::default(); 4],
            next: 0,
        }
    }

    fn event(&mut self, event: EventKind) {
        match event {
            EventKind::NoteOn { key, velocity, .. } => {
                let hertz = 440.0 * 2.0_f32.powf((f32::from(key) - 69.0) / 12.0);
                self.voices[self.next] = Pluck {
                    step: hertz / self.sample_rate,
                    phase: 0.0,
                    level: velocity * 0.2,
                };
                self.next = (self.next + 1) % self.voices.len();
            }
            EventKind::AllNotesOff => self.voices = [Pluck::default(); 4],
            _ => {}
        }
    }

    fn sample(&mut self) -> f32 {
        let mut sum = 0.0;
        for voice in &mut self.voices {
            let turn = voice.phase * std::f32::consts::TAU;
            sum +=
                voice.level * (turn.sin() + 0.5 * (2.0 * turn).sin() + 0.25 * (3.0 * turn).sin());
            voice.phase = (voice.phase + voice.step).fract();
            voice.level *= self.decay;
        }
        sum
    }
}

impl Processor for Plucks {
    fn name(&self) -> &str {
        "test sound"
    }

    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        let mut events = events.iter().peekable();
        for (frame, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            while let Some(event) = events.next_if(|e| e.frame as usize <= frame) {
                self.event(event.kind);
            }
            *l = self.sample();
            *r = *l;
        }
    }

    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any + Send> {
        self
    }
}
