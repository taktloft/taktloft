// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The processing graph: tracks (instrument → inserts) summed into the master chain.

use crate::MAX_BLOCK;
use crate::pool::{self, Block, Job, Pool};
use crate::processor::{Event, EventKind, Processor};
use crate::sequence::Sequence;

/// Events one track can receive per block before further ones are dropped. A block is at
/// most [`MAX_BLOCK`] frames (21 ms at 48 kHz); 512 events in that time is far beyond any
/// real part.
const EVENT_CAPACITY: usize = 512;

/// Messages from the main thread to the audio thread.
#[derive(Debug)]
pub enum Command {
    Play,
    Pause,
    /// Give every track a new sequence and move to a position (applied between blocks, with
    /// all notes released). The old sequences travel back to the main thread in the same box,
    /// so the audio thread frees nothing.
    Cue(Box<Cue>),
    /// Stop processing and send the graph back to the main thread.
    Shutdown,
}

/// New sequences, one per track in track order, and where to start in them (frames).
#[derive(Debug, Default)]
pub struct Cue {
    pub sequences: Vec<Sequence>,
    pub position: u64,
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

/// A track and what rendering it needs, kept apart so tracks can render on different threads.
struct Slot {
    track: Track,
    events: Vec<Event>,
    left: Vec<f32>,
    right: Vec<f32>,
    /// Events dropped for lack of space in the last block.
    dropped: u64,
}

impl Job for Slot {
    fn run(&mut self, block: &Block) {
        let frames = block.frames;
        self.events.clear();
        if block.release_notes {
            self.events.push(Event {
                frame: 0,
                kind: EventKind::AllNotesOff,
            });
        }
        self.dropped = if block.playing {
            self.track
                .sequence
                .collect(block.position, frames as u32, &mut self.events) as u64
        } else {
            0
        };
        let (left, right) = (&mut self.left[..frames], &mut self.right[..frames]);
        left.fill(0.0);
        right.fill(0.0);
        let actions = self.track.sequence.actions();
        self.track
            .instrument
            .process_actions(&self.events, actions, left, right);
        for insert in &mut self.track.inserts {
            insert.process(&[], left, right);
        }
    }
}

/// Everything the audio thread owns while playing.
pub struct Graph {
    slots: Vec<Slot>,
    master: Vec<Box<dyn Processor>>,
    /// Worker threads that render tracks in parallel (plan §12.1).
    pool: Pool<Slot>,
    playing: bool,
    /// Frames played since the start (not wrapped; each sequence wraps on its own).
    position: u64,
    /// The next block starts with an all-notes-off (after a pause).
    release_notes: bool,
    started: bool,
}

impl Graph {
    /// A graph whose tracks render in parallel on as many threads as make sense for this
    /// machine (one fewer than its cores, at most 8 including the audio thread).
    pub fn new(tracks: Vec<Track>, master: Vec<Box<dyn Processor>>) -> Graph {
        let workers = pool::default_workers(tracks.len());
        Graph::with_workers(tracks, master, workers)
    }

    /// A graph with `workers` helper threads; 0 renders every track on the audio thread.
    pub fn with_workers(
        tracks: Vec<Track>,
        master: Vec<Box<dyn Processor>>,
        workers: usize,
    ) -> Graph {
        let slots = tracks
            .into_iter()
            .map(|track| Slot {
                track,
                events: Vec::with_capacity(EVENT_CAPACITY),
                left: vec![0.0; MAX_BLOCK],
                right: vec![0.0; MAX_BLOCK],
                dropped: 0,
            })
            .collect();
        Graph {
            slots,
            master,
            pool: Pool::new(workers),
            playing: false,
            position: 0,
            release_notes: false,
            started: false,
        }
    }

    /// How many helper threads render tracks besides the audio thread.
    pub fn workers(&self) -> usize {
        self.pool.workers()
    }

    /// How many of the helper threads got real-time priority (the rest run at normal
    /// priority; on Linux that needs RLIMIT_RTPRIO, e.g. through the `audio` group).
    pub fn realtime_workers(&self) -> usize {
        self.pool.realtime_workers()
    }

    pub fn tracks(&self) -> impl ExactSizeIterator<Item = &Track> {
        self.slots.iter().map(|s| &s.track)
    }

    /// Every processor, in processing order (for handing plugins back to their owners). The
    /// worker threads have stopped when this returns.
    pub fn into_processors(self) -> Vec<Box<dyn Processor>> {
        let Graph {
            slots,
            master,
            pool,
            ..
        } = self;
        drop(pool);
        let mut all = Vec::new();
        for slot in slots {
            all.push(slot.track.instrument);
            all.extend(slot.track.inserts);
        }
        all.extend(master);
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

    /// Frames played since the last cue.
    pub fn position(&self) -> u64 {
        self.position
    }

    /// Audio thread: swaps the cue's sequences with the tracks' (extra sequences or tracks
    /// stay as they are), seeks them to the cue's position and releases every note. Swapping
    /// keeps the allocation in the cue, for the main thread to free.
    pub fn cue(&mut self, cue: &mut Cue) {
        for (slot, sequence) in self.slots.iter_mut().zip(cue.sequences.iter_mut()) {
            std::mem::swap(&mut slot.track.sequence, sequence);
        }
        self.position = cue.position;
        for slot in &mut self.slots {
            slot.track.sequence.seek(self.position);
        }
        self.release_notes = true;
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn set_playing(&mut self, playing: bool) {
        if self.playing && !playing {
            self.release_notes = true;
        }
        if !self.playing && playing {
            for slot in &mut self.slots {
                slot.track.sequence.seek(self.position);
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
        let block = Block {
            frames,
            position: self.position,
            playing: self.playing,
            release_notes: self.release_notes,
        };
        self.pool.run(&mut self.slots, block);
        // Sum in track order, whichever thread rendered which track.
        left.fill(0.0);
        right.fill(0.0);
        let mut dropped = 0;
        for slot in &self.slots {
            let gain = slot.track.gain;
            for (out, x) in left.iter_mut().zip(&slot.left[..frames]) {
                *out += x * gain;
            }
            for (out, x) in right.iter_mut().zip(&slot.right[..frames]) {
                *out += x * gain;
            }
            dropped += slot.dropped;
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
        self.slots
            .iter_mut()
            .flat_map(|s| {
                std::iter::once(&mut s.track.instrument).chain(s.track.inserts.iter_mut())
            })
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
                        EventKind::Action { .. } => {}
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

    /// A sine per track whose pitch depends on the track, gated by its notes.
    struct Tone {
        step: f32,
        phase: f32,
        held: u32,
    }

    impl Processor for Tone {
        fn name(&self) -> &str {
            "tone"
        }
        fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
            let mut next = 0;
            for i in 0..left.len() {
                while next < events.len() && events[next].frame as usize == i {
                    match events[next].kind {
                        EventKind::NoteOn { .. } => self.held += 1,
                        EventKind::NoteOff { .. } => self.held = self.held.saturating_sub(1),
                        EventKind::AllNotesOff => self.held = 0,
                        EventKind::Action { .. } => {}
                    }
                    next += 1;
                }
                self.phase += self.step;
                let v = if self.held > 0 { self.phase.sin() } else { 0.0 };
                left[i] = v;
                right[i] = -v;
            }
        }
        fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
            self
        }
    }

    fn many_tracks(workers: usize) -> Graph {
        let tracks = (0..12)
            .map(|k| Track {
                name: format!("t{k}"),
                instrument: Box::new(Tone {
                    step: 0.01 * (k + 1) as f32,
                    phase: 0.0,
                    held: 0,
                }),
                inserts: vec![Box::new(Half)],
                sequence: Sequence::new(
                    &[Note {
                        start: 0.1 * k as f64,
                        length: 0.5,
                        channel: 0,
                        key: 60,
                        velocity: 1.0,
                    }],
                    2.0,
                    1000.0,
                ),
                gain: 0.5,
            })
            .collect();
        Graph::with_workers(tracks, vec![Box::new(Half)], workers)
    }

    #[test]
    fn parallel_rendering_equals_serial_rendering() {
        let render = |workers| {
            let mut g = many_tracks(workers);
            assert_eq!(g.workers(), workers);
            g.set_playing(true);
            g.start();
            let (mut l, mut r) = (vec![0.0; 3000], vec![0.0; 3000]);
            // Small blocks, like a device at 64 frames.
            for (lc, rc) in l.chunks_mut(64).zip(r.chunks_mut(64)) {
                g.render(lc, rc);
            }
            g.stop();
            assert_eq!(g.into_processors().len(), 12 * 2 + 1);
            (l, r)
        };
        let serial = render(0);
        assert!(serial.0.iter().any(|&x| x != 0.0));
        assert_eq!(render(3), serial);
        assert_eq!(render(7), serial);
    }

    #[test]
    fn cue_swaps_sequences_and_moves() {
        let mut g = graph();
        let note = Note {
            start: 0.1,
            length: 0.1,
            channel: 0,
            key: 60,
            velocity: 1.0,
        };
        let mut cue = Cue {
            sequences: vec![Sequence::once(&[note], 1000.0)],
            position: 50,
        };
        g.cue(&mut cue);
        assert_eq!(g.position(), 50);
        // The old sequence came back in the cue.
        assert_eq!(cue.sequences[0].length(), 4000);
        g.set_playing(true);
        let mut l = vec![0.0; 200];
        let mut r = vec![0.0; 200];
        g.render(&mut l, &mut r);
        // The note sounds from frame 100 to 200 of the sequence: 50 to 150 of this block.
        assert_eq!(l[49], 0.0);
        assert_eq!(l[50], 0.25);
        assert_eq!(l[149], 0.25);
        assert_eq!(l[150], 0.0);
        assert_eq!(g.position(), 250);
    }
}
