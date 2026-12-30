// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The guitar engine (`crates/guitar`, ADR 0005) as an instrument of the audio graph.
//!
//! The guitar doesn't play MIDI notes: it plays string actions (pluck, legato, glide,
//! vibrato, release) that `guitar::score` compiles from the score on the playback compiler's
//! timeline. They reach the audio thread as a [`Sequence`] of [`EventKind::Action`] events
//! whose table ([`GuitarActions`]) travels with the sequence, so a cue swaps both between
//! blocks and the old table goes back to the main thread to be freed. Nothing allocates on
//! the audio thread.

use std::any::Any;
use std::sync::Arc;

use audio::{Actions, Event, EventKind, Processor, Sequence};
use guitar::{Action, Guitar, Setup};

/// Level of the guitar's DI in the mix, against the SoundFont's guitars (measured on the
/// test files, see `knowledge/guitar-physical-model.md`, "In the player").
pub const GUITAR_GAIN: f32 = 0.78;

/// Events one block can hold besides the graph's own limit: an all-notes-off adds two per
/// string.
const SCRATCH: usize = 512 + 2 * 10;

/// The action table of a guitar sequence: the string and what it does, by event index.
#[derive(Debug, Default)]
pub struct GuitarActions(pub Vec<(u8, Action)>);

/// Level of an amped guitar in the mix, per preset: the presets are calibrated to the same
/// loudness on the guitar engine's étude, but a part's loudness differs by the amount of
/// distortion, so each preset is trimmed to sit where the clean DI (and with it the
/// SoundFont's guitars) sits on the test files. Measured as BS.1770 loudness of the alphaTab
/// fixtures' guitar tracks through the player (`audiocheck transport --offline`, with and
/// without `--no-amp`); the amped tracks were 5.4 dB (clean), 13.0 (crunch), 9.7 to 11.1
/// (high gain) and 10.9 (bass) louder before the trim. See ADR 0005, "Built-in amp".
pub fn amp_gain(preset: amp::Preset) -> f32 {
    GUITAR_GAIN * amp_trim(preset)
}

/// The part of [`amp_gain`] that belongs to the amp: since the amp is an insert (#382) the
/// guitar track keeps [`GUITAR_GAIN`] and the amp insert trims its output by this, so a track
/// with the amp is exactly as loud as it was when the amp was part of the instrument.
pub fn amp_trim(preset: amp::Preset) -> f32 {
    let trim_db = match preset {
        amp::Preset::Clean => -5.4,
        amp::Preset::Crunch => -13.0,
        amp::Preset::HighGain => -10.6,
        amp::Preset::Bass => -10.9,
    };
    10f32.powf(trim_db / 20.0)
}

/// Mono DI from the string model, sent to both channels: Taktloft Guitar DI. The amp is an
/// insert of the track ([`crate::ampinsert`]); its latency is compensated by the sequence
/// ([`sequence`]'s `lead`).
pub struct GuitarInstrument {
    guitar: Guitar,
    strings: u8,
    scratch: Vec<guitar::Event>,
    mono: Vec<f32>,
    /// Expression changes of the block: (frame, gain), in order. Never grows past its capacity.
    levels: Vec<(u32, f32)>,
    /// The gain now and the one it glides to.
    gain: f32,
    target: f32,
    /// Per-sample step of the glide to a new gain, from the sample rate.
    smoothing: f32,
}

/// How long the gain takes to settle on a new expression value, in seconds: slow enough not
/// to click, fast enough to follow a fade written as steps.
const GAIN_GLIDE: f32 = 0.004;

impl GuitarInstrument {
    pub fn new(setup: &Setup, sample_rate: u32) -> GuitarInstrument {
        let guitar = Guitar::new(setup, sample_rate);
        GuitarInstrument {
            strings: guitar.string_count() as u8,
            guitar,
            scratch: Vec::with_capacity(SCRATCH),
            mono: vec![0.0; audio::MAX_BLOCK],
            levels: Vec::with_capacity(SCRATCH),
            gain: 1.0,
            target: 1.0,
            smoothing: 1.0 - (-1.0 / (GAIN_GLIDE * sample_rate as f32)).exp(),
        }
    }

    fn push(&mut self, event: guitar::Event) {
        if self.scratch.len() < self.scratch.capacity() {
            self.scratch.push(event);
        } else {
            // A full block: apply it at once rather than allocate.
            self.guitar.apply(&event);
        }
    }
}

impl Processor for GuitarInstrument {
    fn name(&self) -> &str {
        "guitar"
    }

    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        self.process_actions(events, None, left, right);
    }

    fn process_actions(
        &mut self,
        events: &[Event],
        actions: Option<&Actions>,
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let table = actions.and_then(|a| a.downcast_ref::<GuitarActions>());
        self.scratch.clear();
        self.levels.clear();
        for event in events {
            match event.kind {
                EventKind::Action { index } => {
                    if let Some(&(string, action)) = table.and_then(|t| t.0.get(index as usize)) {
                        self.push(guitar::Event {
                            frame: event.frame,
                            string,
                            action,
                        });
                    }
                }
                EventKind::Expression { value, .. } => {
                    let level = (event.frame, value.clamp(0.0, 1.0));
                    if self.levels.len() < self.levels.capacity() {
                        self.levels.push(level);
                    } else {
                        // A full block: the last change is the one that counts.
                        self.target = level.1;
                    }
                }
                EventKind::AllNotesOff => {
                    self.levels.push((event.frame, 1.0));
                    for string in 0..self.strings {
                        for action in [
                            Action::Vibrato {
                                depth: 0.0,
                                rate: 0.0,
                            },
                            Action::Release,
                        ] {
                            self.push(guitar::Event {
                                frame: event.frame,
                                string,
                                action,
                            });
                        }
                    }
                }
                // MIDI notes are for the SoundFont and plugins, and so are pitch bends: the
                // guitar gets its bends, slides, vibrato and whammy as glide and vibrato
                // actions on the strings.
                EventKind::NoteOn { .. }
                | EventKind::NoteOff { .. }
                | EventKind::PitchBend { .. }
                | EventKind::Sustain { .. }
                | EventKind::Preset { .. } => {}
            }
        }
        let frames = left.len().min(self.mono.len());
        let mono = &mut self.mono[..frames];
        self.guitar.process(&self.scratch, mono);
        // Expression is the track's volume knob, before the amp.
        if self.gain != 1.0 || self.target != 1.0 || !self.levels.is_empty() {
            let mut next = 0;
            for (i, x) in mono.iter_mut().enumerate() {
                while next < self.levels.len() && self.levels[next].0 as usize <= i {
                    self.target = self.levels[next].1;
                    next += 1;
                }
                self.gain += (self.target - self.gain) * self.smoothing;
                *x *= self.gain;
            }
            if (self.target - self.gain).abs() < 1e-4 {
                self.gain = self.target;
            }
        }
        left[..frames].copy_from_slice(mono);
        right[..frames].copy_from_slice(mono);
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

/// A guitar performance as a sequence: its events at their frames, the actions as the
/// table. With `looping` = (end, wrap) frames, the events from `end` on are dropped, every
/// string is damped just before `end`, and playback goes back to `wrap`; without, the
/// sequence lasts until `frames` or its last event.
///
/// `lead` frames of latency (the amp inserts') are cancelled by starting every event that much
/// earlier, so the amped track sounds when the others do; events within `lead` of the start
/// play at frame 0. In a loop, the events at the start of the loop (`wrap..wrap + lead`) are
/// repeated at the end of the previous pass and the damping moves up by `lead`, so a note on
/// the loop's first beat sounds in every pass.
pub fn sequence(
    performance: &guitar::score::Performance,
    frames: u64,
    looping: Option<(u64, u64)>,
    lead: u64,
) -> Sequence {
    sequence_events(
        performance.setup.tuning.len() as u8,
        &performance.events,
        &[],
        frames,
        looping,
        Ahead { lead, earliest: 0 },
    )
}

/// A guitar's events: (frame, string, action), sorted by frame.
pub type StringEvents = Vec<(u64, u8, Action)>;

/// How fast a plucked string's chased note fades: a note struck `age` seconds before the
/// play position is picked up again at `exp(-age / CHASE_DECAY)` of its velocity.
const CHASE_DECAY: f32 = 2.5;
/// The quietest a chased note starts, as a share of the velocity it was struck with.
const CHASE_FLOOR: f32 = 0.35;

/// A string sounding before the play position.
#[derive(Clone, Copy)]
struct Held {
    /// The struck note (its Pluck, with the pitch it has moved to), and when.
    note: Action,
    at: u64,
    vibrato: Option<Action>,
    /// The swell under way: when it started, from and to which velocity, over how many frames.
    swell: Option<(u64, f32, f32, u32)>,
    /// The velocity factor of its swells so far.
    swelled: f32,
}

impl Held {
    /// Takes the swell under way as far as it is at `frame` into account; returns what is left
    /// of it.
    fn end_swell(&mut self, frame: u64) -> Option<Action> {
        let (start, from, to, frames) = self.swell.take()?;
        let done = (frame.saturating_sub(start)).min(u64::from(frames)) as u32;
        let now = if done >= frames {
            to
        } else {
            from + (to - from) * done as f32 / frames as f32
        };
        self.swelled *= now / from;
        (done < frames).then_some(Action::Swell {
            from: now,
            to,
            frames: frames - done,
        })
    }
}

/// The events of a performance from frame `start` on, as if playing began there: the
/// strings that were struck before `start` and not damped since get their note again, at
/// frame 0, quieter by the time that has passed (a string rings down). The events from
/// `start` on follow, moved so that `start` is frame 0. A hammer-on, pull-off or slide
/// before `start` moves the chased note's pitch; vibrato and a hairpin's swell go on.
pub fn resume(events: &[(u64, u8, Action)], start: u64, sample_rate: u32) -> StringEvents {
    let strings = events
        .iter()
        .map(|e| usize::from(e.1) + 1)
        .max()
        .unwrap_or(0);
    let mut held: Vec<Option<Held>> = vec![None; strings];
    let split = events.partition_point(|e| e.0 < start);
    for &(frame, string, action) in &events[..split] {
        let slot = &mut held[usize::from(string)];
        if let Action::Pluck { .. } = action {
            *slot = Some(Held {
                note: action,
                at: frame,
                vibrato: None,
                swell: None,
                swelled: 1.0,
            });
            continue;
        }
        let Some(held) = slot else {
            continue;
        };
        match action {
            Action::Legato { pitch, .. } | Action::Glide { to: pitch, .. } => {
                if let Action::Pluck { pitch: p, .. } = &mut held.note {
                    *p = pitch;
                }
                if matches!(action, Action::Legato { .. }) {
                    held.end_swell(frame);
                }
            }
            Action::Vibrato { depth, .. } => held.vibrato = (depth > 0.0).then_some(action),
            Action::Swell { from, to, frames } => {
                held.end_swell(frame);
                held.swell = Some((frame, from, to, frames));
            }
            Action::Release | Action::Scrape { .. } => *slot = None,
            Action::Pluck { .. } | Action::Knock { .. } => {}
        }
    }
    let mut out = Vec::with_capacity(events.len() - split + 3 * strings);
    for (string, slot) in held.into_iter().enumerate() {
        let Some(mut held) = slot else {
            continue;
        };
        let rest = held.end_swell(start);
        let age = (start - held.at) as f32 / sample_rate as f32;
        let scale = (-age / CHASE_DECAY).exp().max(CHASE_FLOOR);
        if let Action::Pluck { velocity, .. } = &mut held.note {
            *velocity = (*velocity * scale * held.swelled).min(1.0);
        }
        let actions = [Some(held.note), held.vibrato, rest];
        out.extend(
            actions
                .into_iter()
                .flatten()
                .map(|action| (0, string as u8, action)),
        );
    }
    out.extend(events[split..].iter().map(|&(f, s, a)| (f - start, s, a)));
    out
}

/// How much ahead of their time the events of a guitar are played, to cancel the latency of its
/// amps.
#[derive(Clone, Copy, Debug)]
pub struct Ahead {
    pub lead: u64,
    /// Nothing is played before this frame: where music that goes on is cued again (what comes
    /// before it would never be heard).
    pub earliest: u64,
}

impl Ahead {
    fn of(self, frame: u64) -> u64 {
        frame.saturating_sub(self.lead).max(self.earliest)
    }
}

/// [`sequence`] from the events themselves, for a guitar of `strings` strings.
pub fn sequence_events(
    strings: u8,
    events_in: &[(u64, u8, Action)],
    levels_in: &[(u64, f32)],
    frames: u64,
    looping: Option<(u64, u64)>,
    ahead: Ahead,
) -> Sequence {
    let lead = ahead.lead;
    let mut table = Vec::with_capacity(events_in.len() + 2 * usize::from(strings));
    let mut events = Vec::with_capacity(table.capacity());
    let end = looping.map_or(u64::MAX, |(end, _)| end);
    // Expression changes (a fade), early by `lead` like the actions: the gain comes before
    // the amp, too.
    let mut levels: Vec<(u64, f32)> = levels_in
        .iter()
        .filter(|l| l.0 < end)
        .map(|&(frame, value)| (ahead.of(frame), value))
        .collect();
    for &(frame, string, action) in events_in {
        if frame >= end {
            break;
        }
        events.push((ahead.of(frame), table.len() as u32));
        table.push((string, action));
    }
    let length = match looping {
        Some((end, wrap)) => {
            let at = end.saturating_sub(1).saturating_sub(lead);
            for string in 0..strings {
                for action in [
                    Action::Vibrato {
                        depth: 0.0,
                        rate: 0.0,
                    },
                    Action::Release,
                ] {
                    events.push((at, table.len() as u32));
                    table.push((string, action));
                }
            }
            if !levels.is_empty() {
                // A fade doesn't carry over the loop.
                levels.push((at, 1.0));
            }
            if lead > 0 {
                // The loop's first levels, early enough for the next pass.
                let first = levels_in.partition_point(|l| l.0 < wrap);
                for &(frame, value) in &levels_in[first..] {
                    if frame >= wrap + lead || frame >= end {
                        break;
                    }
                    if ahead.of(frame) >= wrap {
                        continue;
                    }
                    levels.push(((end + frame - wrap).saturating_sub(lead).max(at + 1), value));
                }
                // The loop's first events, early enough for the next pass.
                let first = events_in.partition_point(|e| e.0 < wrap);
                for &(frame, string, action) in &events_in[first..] {
                    if frame >= wrap + lead || frame >= end {
                        break;
                    }
                    // Events that start the loop at the earliest frame (clamped there)
                    // replay by themselves, a little late (less than `lead`) but once.
                    if ahead.of(frame) >= wrap {
                        continue;
                    }
                    let early = (end + frame - wrap).saturating_sub(lead).max(at + 1);
                    events.push((early, table.len() as u32));
                    table.push((string, action));
                }
            }
            end
        }
        None => frames.max(events.last().map_or(1, |e| e.0 + 1)),
    };
    Sequence::with_actions(
        events,
        Arc::new(GuitarActions(table)),
        length,
        looping.map(|(_, wrap)| wrap),
    )
    .with_expression(levels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use guitar::{Attack, Kind, Mute, Touch};

    const RATE: u32 = 48_000;
    const BLOCK: usize = 256;

    fn setup() -> Setup {
        Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64])
    }

    fn pluck(pitch: f32) -> Action {
        Action::Pluck {
            pitch,
            velocity: 0.8,
            attack: Attack::Pick,
            mute: Mute::Open,
            harmonic: 1,
            upstroke: false,
            touch: Touch::default(),
        }
    }

    /// Plays `actions` (second, action on string 4; indices in the table are their order)
    /// plus `controls` (second, event) for `seconds`, through the instrument's events.
    fn play(actions: &[(f64, Action)], controls: &[(f64, EventKind)], seconds: f64) -> Vec<f32> {
        let table = GuitarActions(actions.iter().map(|&(_, a)| (4, a)).collect());
        let at = |t: f64| (t * f64::from(RATE)).round() as usize;
        let mut all: Vec<(usize, EventKind)> = actions
            .iter()
            .enumerate()
            .map(|(i, &(t, _))| (at(t), EventKind::Action { index: i as u32 }))
            .chain(controls.iter().map(|&(t, k)| (at(t), k)))
            .collect();
        all.sort_by_key(|e| e.0);
        let mut instrument = GuitarInstrument::new(&setup(), RATE);
        let mut out = vec![0.0; at(seconds)];
        let mut right = vec![0.0; BLOCK];
        for (b, chunk) in out.chunks_mut(BLOCK).enumerate() {
            let start = b * BLOCK;
            let events: Vec<Event> = all
                .iter()
                .filter(|e| e.0 >= start && e.0 < start + chunk.len())
                .map(|&(f, kind)| Event {
                    frame: (f - start) as u32,
                    kind,
                })
                .collect();
            let n = chunk.len();
            instrument.process_actions(&events, Some(&table), chunk, &mut right[..n]);
        }
        out
    }

    /// Fundamental by autocorrelation, searched between 250 and 520 Hz.
    fn frequency(x: &[f32]) -> f64 {
        let (lo, hi) = (RATE as usize / 520, RATE as usize / 250);
        let corr = |lag: usize| -> f64 {
            x[..x.len() - lag]
                .iter()
                .zip(&x[lag..])
                .map(|(a, b)| f64::from(a * b))
                .sum()
        };
        let best = (lo..hi)
            .max_by(|&a, &b| corr(a).total_cmp(&corr(b)))
            .unwrap();
        f64::from(RATE) / best as f64
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn a_glide_raises_the_pitch_of_the_string() {
        // A bend of a whole tone (the engine's own glide, which the score compiler emits for
        // bends, slides and the whammy bar) raises the frequency by about 12 %.
        let out = play(
            &[
                (0.0, pluck(66.0)),
                (
                    0.2,
                    Action::Glide {
                        to: 68.0,
                        frames: 4800,
                        stepped: false,
                    },
                ),
            ],
            &[],
            1.0,
        );
        let before = frequency(&out[RATE as usize / 10..RATE as usize / 5]);
        let after = frequency(&out[RATE as usize * 6 / 10..RATE as usize * 8 / 10]);
        let ratio = after / before;
        assert!((ratio - 2f64.powf(2.0 / 12.0)).abs() < 0.04, "{ratio}");
    }

    #[test]
    fn expression_is_a_gain_on_the_sound() {
        let note = [(0.0, pluck(66.0))];
        let loud = play(&note, &[], 0.6);
        let half = play(
            &note,
            &[(
                0.0,
                EventKind::Expression {
                    channel: 0,
                    value: 0.5,
                },
            )],
            0.6,
        );
        let window = RATE as usize / 10..RATE as usize / 2;
        let ratio = rms(&half[window.clone()]) / rms(&loud[window]);
        assert!((ratio - 0.5).abs() < 0.02, "{ratio}");
        // A fade out to nothing silences the string.
        let faded = play(
            &note,
            &[(
                0.1,
                EventKind::Expression {
                    channel: 0,
                    value: 0.0,
                },
            )],
            0.6,
        );
        assert!(rms(&faded[RATE as usize / 4..RATE as usize / 2]) < 1e-4);
    }

    #[test]
    fn a_stop_brings_the_expression_back_to_full() {
        let out = play(
            &[(0.0, pluck(66.0)), (0.5, pluck(66.0))],
            &[
                (
                    0.0,
                    EventKind::Expression {
                        channel: 0,
                        value: 0.0,
                    },
                ),
                (0.4, EventKind::AllNotesOff),
            ],
            0.9,
        );
        assert!(rms(&out[RATE as usize / 10..RATE as usize / 4]) < 1e-4);
        assert!(rms(&out[RATE as usize * 11 / 20..RATE as usize * 4 / 5]) > 1e-3);
    }
}
