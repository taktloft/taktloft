// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The speed trainer (#198): the loop plays a few times at one speed, then at the next, up to
//! the last one, where it stays.
//!
//! Every step is a timeline of its own. As soon as one has begun, the next is compiled and
//! cued for the exact frame where the last pass of this one ends ([`audio::Cue::at`]). There
//! the music goes on as at any loop border: nothing is cut off, because the looped sequences
//! end their notes themselves ([`audio::Cue::keep_notes`]).

use std::ops::RangeInclusive;

use crate::plan::{Origin, Plan};
use crate::player::Player;
use crate::timeline::Timeline;
use crate::{Error, Settings};

/// The speeds there are: 1.0 is the written tempo.
pub const SPEEDS: RangeInclusive<f64> = 0.1..=3.0;
/// The smallest step of the trainer.
const SMALLEST_STEP: f64 = 0.01;

/// How the speed changes from one pass of the loop to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trainer {
    /// The speeds it begins and ends with; the second may be the slower one.
    pub from: f64,
    pub to: f64,
    /// How much the speed changes at a time.
    pub step: f64,
    /// How often the loop plays at each speed.
    pub repeats: u32,
    /// The step to go to (0 is the first). `None`: where it is, or the first for a new play.
    pub at: Option<u32>,
}

impl Trainer {
    /// How many speeds there are.
    pub fn steps(&self) -> u32 {
        let span = (speed_in_range(self.to) - speed_in_range(self.from)).abs();
        (span / self.step.max(SMALLEST_STEP) - 1e-6).ceil().max(0.0) as u32 + 1
    }

    /// The speed of step `step`: the last one is exactly [`Trainer::to`].
    pub fn speed(&self, step: u32) -> f64 {
        let (from, to) = (speed_in_range(self.from), speed_in_range(self.to));
        if step + 1 >= self.steps() {
            return to;
        }
        let change = f64::from(step) * self.step.max(SMALLEST_STEP);
        if to < from {
            from - change
        } else {
            from + change
        }
    }

    /// Whether both train the same, wherever they are.
    pub(crate) fn same_plan(&self, other: &Trainer) -> bool {
        Trainer { at: None, ..*self } == Trainer { at: None, ..*other }
    }
}

pub(crate) fn speed_in_range(speed: f64) -> f64 {
    speed.clamp(*SPEEDS.start(), *SPEEDS.end())
}

/// Where the trainer is on a timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Training {
    pub(crate) trainer: Trainer,
    pub(crate) step: u32,
    /// Passes at this speed that were over before the timeline began.
    pub(crate) passes: u32,
}

/// Where the trainer is, for the UI; everything counts from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrainerPlace {
    pub step: u32,
    pub steps: u32,
    /// The pass at this speed; at the last speed it goes on past [`TrainerPlace::passes`].
    pub pass: u32,
    pub passes: u32,
}

/// The speed and the beat, for the UI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Practice {
    pub speed: f64,
    /// The metronome's beat of the bar that plays, from 1, and how many the bar has.
    pub beat: u32,
    pub beats: u32,
    pub trainer: Option<TrainerPlace>,
}

impl Settings {
    /// The speed to play at now.
    pub(crate) fn speed_now(&self) -> f64 {
        match &self.trainer {
            Some(trainer) => trainer.speed(trainer.at.unwrap_or(0)),
            None => speed_in_range(self.speed),
        }
    }

    /// The same, for music that goes on where it is: the trainer too.
    pub(crate) fn going_on(mut self) -> Settings {
        if let Some(trainer) = &mut self.trainer {
            trainer.at = None;
        }
        self
    }
}

impl Timeline {
    /// The loop on the engine's clock, in frames at `sample_rate`: where it ends the first
    /// time it wraps, and where it goes back to. A sequence and the curves round the same way.
    pub(crate) fn loop_frames(&self, sample_rate: f64) -> Option<(u64, u64)> {
        let (start, end) = self.looping?;
        let frame = |seconds: f64| (seconds.max(0.0) * sample_rate).round() as u64;
        let border = self.at(end);
        Some(if self.starts_inside_loop() {
            (frame(border + (end - start) / self.speed), frame(border))
        } else {
            (frame(border), frame(self.at(start)))
        })
    }

    /// The frame where the first pass of the loop ends, and how long a whole one is.
    fn passes(&self, sample_rate: f64) -> Option<(u64, u64)> {
        let (length, wrap) = self.loop_frames(sample_rate)?;
        let first = if self.starts_inside_loop() {
            wrap
        } else {
            length
        };
        Some((first, length.saturating_sub(wrap).max(1)))
    }

    /// How many passes of the loop are over at `frame`.
    pub(crate) fn passes_over(&self, frame: u64, sample_rate: f64) -> u32 {
        self.passes(sample_rate).map_or(0, |(first, section)| {
            frame
                .checked_sub(first)
                .map_or(0, |after| (after / section) as u32 + 1)
        })
    }

    /// Where the trainer's next step begins: at the end of this one's last pass, or, if that is
    /// before `earliest`, at the end of the first pass after it.
    pub(crate) fn next_step(&self, sample_rate: f64, earliest: u64) -> Option<(Trainer, u64)> {
        let training = self.training?;
        let trainer = training.trainer;
        if training.step + 1 >= trainer.steps() {
            return None;
        }
        let (first, section) = self.passes(sample_rate)?;
        let left = trainer.repeats.saturating_sub(training.passes).max(1);
        let planned = first + u64::from(left - 1) * section;
        let late = earliest.saturating_sub(planned).div_ceil(section);
        let next = Trainer {
            at: Some(training.step + 1),
            ..trainer
        };
        Some((next, planned + late * section))
    }

    /// The speed and the beat at clock seconds `t`.
    pub(crate) fn practice(&self, t: f64, sample_rate: f64) -> Practice {
        let seconds = self.performance_seconds(t).max(0.0);
        let (beat, beats) = self
            .performance
            .locate(seconds)
            .map_or((1, 1), |cursor| self.performance.beat_at(&cursor));
        let trainer = self.training.map(|training| {
            let frame = (t.max(0.0) * sample_rate) as u64;
            TrainerPlace {
                step: training.step + 1,
                steps: training.trainer.steps(),
                pass: training.passes + self.passes_over(frame, sample_rate) + 1,
                passes: training.trainer.repeats.max(1),
            }
        });
        Practice {
            speed: self.speed,
            beat,
            beats,
            trainer,
        }
    }
}

impl Player {
    /// Cues the trainer's next step for the end of this one, unless that is done.
    pub(crate) fn cue_next_step(&mut self) -> Result<(), Error> {
        if self.next.is_some() {
            return Ok(());
        }
        let available = self.available();
        let leads = self.leads();
        let rate = self.sample_rate;
        let (Some(engine), Some(timeline), Some(song), Some((_, settings))) =
            (&mut self.engine, &self.timeline, &self.song, &self.active)
        else {
            return Ok(());
        };
        // Until then the position is still that of the music before.
        if engine.first_sound().is_none() {
            return Ok(());
        }
        let margin = ((self.recue_cost * 1.5 + 0.03) * rate) as u64;
        let Some((trainer, at)) = timeline.next_step(rate, engine.position() + margin) else {
            return Ok(());
        };
        let Some(occurrence) = timeline.loop_occurrences.as_ref().map(|o| o.start) else {
            return Ok(());
        };
        let settings = Settings {
            trainer: Some(trainer),
            ..settings.clone()
        };
        let started = std::time::Instant::now();
        let origin = Origin::Resume {
            occurrence,
            bar: timeline
                .performance
                .bars
                .get(occurrence)
                .map_or(0, |o| o.bar),
            offset: settings.loop_start,
            clock: at as f64 / rate,
        };
        let mut plan = Plan::build(song, origin, &settings, &available)?;
        plan.timeline.seamless = true;
        let sequences = plan.sequences(song, rate, &leads);
        let automation = plan.automation(rate);
        let cost = started.elapsed().as_secs_f64();
        self.recue_cost = cost.max(0.5 * self.recue_cost + 0.5 * cost);
        // Too late after all, or the engine is busy: the next look at the status tries again.
        if engine.position() < at && engine.cue_seamless(sequences, automation, at) {
            self.next = Some((plan.timeline, at));
        }
        Ok(())
    }

    /// The timeline cued last takes over once the music has reached it.
    pub(crate) fn take_over(&mut self) {
        let Some(position) = self.engine.as_ref().map(audio::Engine::position) else {
            return;
        };
        let Some((timeline, _)) = self.next.take_if(|(_, at)| position >= *at) else {
            return;
        };
        if let (Some(training), Some((_, settings))) = (timeline.training, &mut self.active) {
            settings.trainer = Some(Trainer {
                at: Some(training.step),
                ..training.trainer
            });
        }
        self.timeline = Some(timeline);
    }

    /// The speed and the beat now; `None` when nothing plays.
    pub fn practice(&self) -> Option<Practice> {
        let engine = self.engine.as_ref()?;
        let timeline = self.timeline.as_ref()?;
        let t = engine.position() as f64 / self.sample_rate - engine.output_latency();
        Some(timeline.practice(t, self.sample_rate))
    }
}
