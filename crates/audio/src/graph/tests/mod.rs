// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the processing graph, by topic.

use super::*;
use crate::sequence::{Note, Sequence};
use std::any::Any;

mod cues;
mod inserts;
mod mixer;
mod parallel;
mod pdc;
mod render;

/// Outputs a constant 1.0 while any note is held; counts the events it got.
struct Gate {
    held: u32,
    events: usize,
}

impl Processor for Gate {
    fn name(&self) -> &str {
        "gate"
    }
    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        let mut next = 0;
        for i in 0..left.len() {
            while next < events.len() && events[next].frame as usize == i {
                match events[next].kind {
                    EventKind::NoteOn { .. } => self.held += 1,
                    EventKind::NoteOff { .. } => self.held -= 1,
                    EventKind::AllNotesOff => self.held = 0,
                    EventKind::Action { .. }
                    | EventKind::PitchBend { .. }
                    | EventKind::Expression { .. }
                    | EventKind::Sustain { .. }
                    | EventKind::Preset { .. } => {}
                }
                next += 1;
                self.events += 1;
            }
            let v = if self.held > 0 { 1.0 } else { 0.0 };
            left[i] = v;
            right[i] = v;
        }
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

/// Halves the signal.
struct Half;

impl Processor for Half {
    fn name(&self) -> &str {
        "half"
    }
    fn process(&mut self, _: &[Event], left: &mut [f32], right: &mut [f32]) {
        left.iter_mut()
            .chain(right.iter_mut())
            .for_each(|x| *x *= 0.5);
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

fn graph() -> Graph {
    let note = Note {
        start: 0.5,
        length: 1.0,
        channel: 0,
        key: 60,
        velocity: 1.0,
    };
    let track = Track {
        name: "t".into(),
        instrument: Box::new(Gate { held: 0, events: 0 }),
        inserts: vec![Insert::new(1, Box::new(Half))],
        sequence: Sequence::new(&[note], 4.0, 1000.0),
        gain: 1.0,
    };
    Graph::new(vec![track], vec![Insert::new(2, Box::new(Half))])
}

/// Three Gate tracks that sound from frame 0 on (the last one plays the metronome's role).
fn mixed(mixer: Arc<Mixer>) -> Graph {
    let tracks = (0..3)
        .map(|k| Track {
            name: format!("t{k}"),
            instrument: Box::new(Gate { held: 0, events: 0 }),
            inserts: Vec::new(),
            sequence: Sequence::new(
                &[Note {
                    start: 0.0,
                    length: 100.0,
                    channel: 0,
                    key: 60,
                    velocity: 1.0,
                }],
                100.0,
                1000.0,
            ),
            gain: 1.0,
        })
        .collect();
    Graph::with_mixer(tracks, Vec::new(), 0, mixer)
}

/// Renders `frames` frames and returns the last frame's left and right.
fn last(g: &mut Graph, frames: usize) -> (f32, f32) {
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    g.render(&mut l, &mut r);
    (l[frames - 1], r[frames - 1])
}
