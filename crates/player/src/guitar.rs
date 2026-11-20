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

use amp::BuiltinAmp;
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
    let trim_db = match preset {
        amp::Preset::Clean => -5.4,
        amp::Preset::Crunch => -13.0,
        amp::Preset::HighGain => -10.6,
        amp::Preset::Bass => -10.9,
    };
    GUITAR_GAIN * 10f32.powf(trim_db / 20.0)
}

/// Below this peak (about −100 dBFS) a released amp counts as silent.
const SILENT: f32 = 1e-5;

/// Mono DI from the string model, through the built-in amp when the track has one, sent to
/// both channels. The amp is part of the instrument, so the track's insert slots stay free for
/// plugins; its latency ([`GuitarInstrument::latency`]) is compensated by the sequence
/// ([`sequence`]'s `lead`).
pub struct GuitarInstrument {
    guitar: Guitar,
    amp: Option<BuiltinAmp>,
    /// All notes were released: forget the amp's state once its output has died away.
    settling: bool,
    strings: u8,
    scratch: Vec<guitar::Event>,
    mono: Vec<f32>,
}

impl GuitarInstrument {
    pub fn new(setup: &Setup, sample_rate: u32) -> GuitarInstrument {
        GuitarInstrument::with_amp(setup, sample_rate, None)
    }

    /// With the amp the DI plays through (built off the audio thread).
    pub fn with_amp(setup: &Setup, sample_rate: u32, amp: Option<BuiltinAmp>) -> GuitarInstrument {
        let guitar = Guitar::new(setup, sample_rate);
        GuitarInstrument {
            strings: guitar.string_count() as u8,
            guitar,
            amp,
            settling: false,
            scratch: Vec::with_capacity(SCRATCH),
            mono: vec![0.0; audio::MAX_BLOCK],
        }
    }

    /// Samples the sound is late by (the amp's), which events must start early to cancel.
    pub fn latency(&self) -> usize {
        self.amp.as_ref().map_or(0, BuiltinAmp::latency)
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
                EventKind::AllNotesOff => {
                    self.settling = self.amp.is_some();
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
                // MIDI notes are for the SoundFont.
                EventKind::NoteOn { .. }
                | EventKind::NoteOff { .. }
                | EventKind::PitchBend { .. }
                | EventKind::Expression { .. } => {}
            }
        }
        let frames = left.len().min(self.mono.len());
        let mono = &mut self.mono[..frames];
        self.guitar.process(&self.scratch, mono);
        if let Some(amp) = &mut self.amp {
            amp.process(mono);
            // After a stop or a seek the old sound must not leak into what plays next: once it
            // has died away, the amp starts from rest again.
            if self.settling && mono.iter().all(|x| x.abs() < SILENT) {
                amp.reset();
                self.settling = false;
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
/// `lead` frames of latency (the amp's) are cancelled by starting every event that much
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
        frames,
        looping,
        lead,
    )
}

/// A guitar's events: (frame, string, action), sorted by frame.
pub type StringEvents = Vec<(u64, u8, Action)>;

/// How fast a plucked string's chased note fades: a note struck `age` seconds before the
/// play position is picked up again at `exp(-age / CHASE_DECAY)` of its velocity.
const CHASE_DECAY: f32 = 2.5;
/// The quietest a chased note starts, as a share of the velocity it was struck with.
const CHASE_FLOOR: f32 = 0.35;

/// The events of a performance from frame `start` on, as if playing began there: the
/// strings that were struck before `start` and not damped since get their note again, at
/// frame 0, quieter by the time that has passed (a string rings down). The events from
/// `start` on follow, moved so that `start` is frame 0. A hammer-on, pull-off or slide
/// before `start` moves the chased note's pitch; vibrato stays on.
pub fn resume(events: &[(u64, u8, Action)], start: u64, sample_rate: u32) -> StringEvents {
    let strings = events
        .iter()
        .map(|e| usize::from(e.1) + 1)
        .max()
        .unwrap_or(0);
    // The struck note (its Pluck, with the pitch it has moved to), when, and vibrato.
    let mut held: Vec<Option<(Action, u64, Option<Action>)>> = vec![None; strings];
    let split = events.partition_point(|e| e.0 < start);
    for &(frame, string, action) in &events[..split] {
        let slot = &mut held[usize::from(string)];
        match action {
            Action::Pluck { .. } => *slot = Some((action, frame, None)),
            Action::Legato { pitch, .. } | Action::Glide { to: pitch, .. } => {
                if let Some((Action::Pluck { pitch: p, .. }, _, _)) = slot {
                    *p = pitch;
                }
            }
            Action::Vibrato { depth, .. } => {
                if let Some((_, _, vibrato)) = slot {
                    *vibrato = (depth > 0.0).then_some(action);
                }
            }
            Action::Release => *slot = None,
        }
    }
    let mut out = Vec::with_capacity(events.len() - split + 2 * strings);
    for (string, slot) in held.iter().enumerate() {
        let Some((mut action, at, vibrato)) = *slot else {
            continue;
        };
        let age = (start - at) as f32 / sample_rate as f32;
        let scale = (-age / CHASE_DECAY).exp().max(CHASE_FLOOR);
        if let Action::Pluck { velocity, .. } = &mut action {
            *velocity *= scale;
        }
        out.push((0, string as u8, action));
        if let Some(vibrato) = vibrato {
            out.push((0, string as u8, vibrato));
        }
    }
    out.extend(events[split..].iter().map(|&(f, s, a)| (f - start, s, a)));
    out
}

/// [`sequence`] from the events themselves, for a guitar of `strings` strings.
pub fn sequence_events(
    strings: u8,
    events_in: &[(u64, u8, Action)],
    frames: u64,
    looping: Option<(u64, u64)>,
    lead: u64,
) -> Sequence {
    let mut table = Vec::with_capacity(events_in.len() + 2 * usize::from(strings));
    let mut events = Vec::with_capacity(table.capacity());
    let end = looping.map_or(u64::MAX, |(end, _)| end);
    for &(frame, string, action) in events_in {
        if frame >= end {
            break;
        }
        events.push((frame.saturating_sub(lead), table.len() as u32));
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
            if lead > 0 {
                // The loop's first events, early enough for the next pass.
                let first = events_in.partition_point(|e| e.0 < wrap);
                for &(frame, string, action) in &events_in[first..] {
                    if frame >= wrap + lead || frame >= end {
                        break;
                    }
                    // Events that start the loop at frame 0 (clamped there) replay by
                    // themselves, a little late (less than `lead`) but once.
                    if frame.saturating_sub(lead) >= wrap {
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
}
