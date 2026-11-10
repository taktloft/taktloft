// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The processing graph: tracks (instrument → inserts) summed into the master chain.

use crate::MAX_BLOCK;
use crate::processor::{Event, EventKind, Processor};
use crate::sequence::Sequence;

/// Events one track can receive per block before further ones are dropped. A block is at
/// most [`MAX_BLOCK`] frames (21 ms at 48 kHz); 512 events in that time is far beyond any
/// real part.
const EVENT_CAPACITY: usize = 512;

/// Messages from the main thread to the audio thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Play,
    Pause,
    /// Stop processing and send the graph back to the main thread.
    Shutdown,
}

/// One track: an instrument played by a sequence, followed by insert effects.
pub struct Track {
    pub name: String,
    pub instrument: Box<dyn Processor>,
    pub inserts: Vec<Box<dyn Processor>>,
    pub sequence: Sequence,
    /// Linear gain applied before the track is summed into the master.
    pub gain: f32,
}

/// Everything the audio thread owns while playing.
pub struct Graph {
    tracks: Vec<Track>,
    master: Vec<Box<dyn Processor>>,
    playing: bool,
    /// Frames played since the start (not wrapped; each sequence wraps on its own).
    position: u64,
    /// The next block starts with an all-notes-off (after a pause).
    release_notes: bool,
    started: bool,
    events: Vec<Event>,
    track_left: Vec<f32>,
    track_right: Vec<f32>,
}

impl Graph {
    pub fn new(tracks: Vec<Track>, master: Vec<Box<dyn Processor>>) -> Graph {
        Graph {
            tracks,
            master,
            playing: false,
            position: 0,
            release_notes: false,
            started: false,
            events: Vec::with_capacity(EVENT_CAPACITY),
            track_left: vec![0.0; MAX_BLOCK],
            track_right: vec![0.0; MAX_BLOCK],
        }
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// Every processor, in processing order (for handing plugins back to their owners).
    pub fn into_processors(self) -> Vec<Box<dyn Processor>> {
        let mut all = Vec::new();
        for track in self.tracks {
            all.push(track.instrument);
            all.extend(track.inserts);
        }
        all.extend(self.master);
        all
    }

    /// Audio thread: tells every processor that processing starts.
    pub fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        for p in self.processors_mut() {
            p.start();
        }
    }

    /// Audio thread: tells every processor that processing has ended.
    pub fn stop(&mut self) {
        if !self.started {
            return;
        }
        self.started = false;
        for p in self.processors_mut() {
            p.stop();
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn set_playing(&mut self, playing: bool) {
        if self.playing && !playing {
            self.release_notes = true;
        }
        if !self.playing && playing {
            for track in &mut self.tracks {
                track.sequence.seek(self.position);
            }
        }
        self.playing = playing;
    }

    /// Renders `left.len()` frames into `left` and `right` (overwriting them), in blocks of
    /// at most [`MAX_BLOCK`]. Returns the number of events dropped for lack of space.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) -> u64 {
        debug_assert_eq!(left.len(), right.len());
        let mut dropped = 0;
        for (l, r) in left.chunks_mut(MAX_BLOCK).zip(right.chunks_mut(MAX_BLOCK)) {
            dropped += self.render_block(l, r);
        }
        dropped
    }

    fn render_block(&mut self, left: &mut [f32], right: &mut [f32]) -> u64 {
        let frames = left.len();
        left.fill(0.0);
        right.fill(0.0);
        let mut dropped = 0;
        for track in &mut self.tracks {
            let events = &mut self.events;
            events.clear();
            if self.release_notes {
                events.push(Event {
                    frame: 0,
                    kind: EventKind::AllNotesOff,
                });
            }
            if self.playing {
                dropped += track.sequence.collect(self.position, frames as u32, events) as u64;
            }
            let (tl, tr) = (
                &mut self.track_left[..frames],
                &mut self.track_right[..frames],
            );
            tl.fill(0.0);
            tr.fill(0.0);
            track.instrument.process(events, tl, tr);
            for insert in &mut track.inserts {
                insert.process(&[], tl, tr);
            }
            for (out, x) in left.iter_mut().zip(tl.iter()) {
                *out += x * track.gain;
            }
            for (out, x) in right.iter_mut().zip(tr.iter()) {
                *out += x * track.gain;
            }
        }
        for effect in &mut self.master {
            effect.process(&[], left, right);
        }
        self.release_notes = false;
        if self.playing {
            self.position += frames as u64;
        }
        dropped
    }

    fn processors_mut(&mut self) -> impl Iterator<Item = &mut Box<dyn Processor>> {
        self.tracks
            .iter_mut()
            .flat_map(|t| std::iter::once(&mut t.instrument).chain(t.inserts.iter_mut()))
            .chain(self.master.iter_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequence::Note;
    use std::any::Any;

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
            inserts: vec![Box::new(Half)],
            sequence: Sequence::new(&[note], 4.0, 1000.0),
            gain: 1.0,
        };
        Graph::new(vec![track], vec![Box::new(Half)])
    }

    #[test]
    fn renders_notes_through_inserts_and_master_across_blocks() {
        let mut g = graph();
        g.set_playing(true);
        g.start();
        // 2000 frames = 2 s at 1 kHz: the note sounds from 500 to 1500. Longer than
        // MAX_BLOCK, so it is split.
        let mut l = vec![0.0; 2000];
        let mut r = vec![0.0; 2000];
        assert_eq!(g.render(&mut l, &mut r), 0);
        assert_eq!(l[499], 0.0);
        assert_eq!(l[500], 0.25);
        assert_eq!(l[1499], 0.25);
        assert_eq!(l[1500], 0.0);
        assert_eq!(l, r);
    }

    #[test]
    fn pause_releases_notes_and_freezes_the_position() {
        let mut g = graph();
        g.set_playing(true);
        let mut l = vec![0.0; 600];
        let mut r = vec![0.0; 600];
        g.render(&mut l, &mut r);
        assert_eq!(l[599], 0.25);
        g.set_playing(false);
        g.render(&mut l, &mut r);
        assert!(l.iter().all(|&x| x == 0.0));
        // Resuming continues at frame 600, inside the note: the note-on is not repeated, so
        // the gate stays closed until the next pass. That is how a sequencer without
        // chasing behaves; note chasing is the playback compiler's job.
        g.set_playing(true);
        g.render(&mut l, &mut r);
        assert!(l.iter().all(|&x| x == 0.0));
    }
}
