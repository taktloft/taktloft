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

/// Mono DI from the string model, sent to both channels.
pub struct GuitarInstrument {
    guitar: Guitar,
    strings: u8,
    scratch: Vec<guitar::Event>,
    mono: Vec<f32>,
}

impl GuitarInstrument {
    pub fn new(setup: &Setup, sample_rate: u32) -> GuitarInstrument {
        let guitar = Guitar::new(setup, sample_rate);
        GuitarInstrument {
            strings: guitar.string_count() as u8,
            guitar,
            scratch: Vec::with_capacity(SCRATCH),
            mono: vec![0.0; audio::MAX_BLOCK],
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
                EventKind::NoteOn { .. } | EventKind::NoteOff { .. } => {}
            }
        }
        let frames = left.len().min(self.mono.len());
        let mono = &mut self.mono[..frames];
        self.guitar.process(&self.scratch, mono);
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
pub fn sequence(
    performance: &guitar::score::Performance,
    frames: u64,
    looping: Option<(u64, u64)>,
) -> Sequence {
    let strings = performance.setup.tuning.len() as u8;
    let mut table = Vec::with_capacity(performance.events.len() + 2 * usize::from(strings));
    let mut events = Vec::with_capacity(table.capacity());
    let end = looping.map_or(u64::MAX, |(end, _)| end);
    for &(frame, string, action) in &performance.events {
        if frame >= end {
            break;
        }
        events.push((frame, table.len() as u32));
        table.push((string, action));
    }
    let length = match looping {
        Some((end, _)) => {
            let at = end.saturating_sub(1);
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
