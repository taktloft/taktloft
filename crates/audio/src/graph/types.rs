// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What goes into a graph and what changes it: inserts, commands, cues and tracks.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::automation::Automation;
use crate::processor::{Event, Processor};
use crate::sequence::Sequence;

/// Inserts a track (or the master chain) has room for; the graph reserves this much when it
/// is built, so adding one on the audio thread never allocates.
pub const MAX_INSERTS: usize = 8;

/// An effect in a track's chain (or the master chain): a processor, and what the host
/// knows about it.
pub struct Insert {
    /// Identifies the insert in [`InsertChange`]s; chosen by whoever creates it.
    pub id: u64,
    pub processor: Box<dyn Processor>,
    /// While set, the audio passes the insert untouched. Shared, so the main thread can flip
    /// it at any time, also while the insert is not in a graph.
    pub bypass: Arc<AtomicBool>,
    /// What the plugin reports as its latency, in frames.
    pub latency: u32,
}

impl Insert {
    pub fn new(id: u64, processor: Box<dyn Processor>) -> Insert {
        Insert {
            id,
            processor,
            bypass: Arc::new(AtomicBool::new(false)),
            latency: 0,
        }
    }
}

impl std::fmt::Debug for Insert {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Insert")
            .field("id", &self.id)
            .field("name", &self.processor.name())
            .finish()
    }
}

/// A change to a chain of inserts, applied between blocks. Boxed, with the room for the
/// removed insert already in it, so the audio thread neither allocates nor frees: it
/// returns the box in the trash ([`Discard`]).
#[derive(Debug)]
pub enum InsertChange {
    Routing(Option<Box<super::RoutePlan>>),
    /// Puts the insert at `index` of the chain (the end if beyond it) of track `track`
    /// ([`MASTER`] for the master chain). The insert stays in the box (and the box comes
    /// back) if the chain is full or the track doesn't exist.
    Add {
        track: usize,
        index: usize,
        insert: Option<Insert>,
    },
    /// Takes insert `id` out; it comes back in `removed`.
    Remove {
        track: usize,
        id: u64,
        removed: Option<Insert>,
    },
    /// Moves insert `id` to position `to`.
    Move {
        track: usize,
        id: u64,
        to: usize,
    },
}

/// What the audio thread hands back to the main thread to free.
#[derive(Debug)]
pub enum Discard {
    Cue(Box<Cue>),
    Change(Box<InsertChange>),
}

/// Messages from the main thread to the audio thread.
pub enum Command {
    Play,
    Pause,
    /// Give every track a new sequence and move to a position (applied between blocks, with
    /// all notes released). The old sequences travel back to the main thread in the same box,
    /// so the audio thread frees nothing.
    Cue(Box<Cue>),
    /// Change a chain of inserts (applied between blocks, without allocating).
    Inserts(Box<InsertChange>),
    /// The graph to play: the engine sends it when the stream has started.
    Graph(Box<super::Graph>),
    /// Stop processing and send the graph back to the main thread.
    Shutdown,
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Command::Play => "Play",
            Command::Pause => "Pause",
            Command::Cue(_) => "Cue",
            Command::Inserts(_) => "Inserts",
            Command::Graph(_) => "Graph",
            Command::Shutdown => "Shutdown",
        })
    }
}

/// New sequences, one per track in track order, and where to start in them (frames).
#[derive(Debug, Default)]
pub struct Cue {
    pub sequences: Vec<Sequence>,
    /// The volume and pan curves that go with the sequences (on the same clock); swapped in
    /// with them, and the old ones travel back in the cue to be freed on the main thread.
    pub automation: Automation,
    pub position: u64,
    /// Swap the sequences in while the music plays, without moving the position: when the
    /// graph's position reaches `at` frames (at once if it is past), at that exact frame.
    /// The sequences are in the position's own frames (frame `at` is where they start), so
    /// `position` is not used. Notes are released at the swap, unless `keep_notes`.
    pub at: Option<u64>,
    /// With `at`: what sounds rings on, as where a sequence goes back to its loop's start. For
    /// sequences that go on from the end of the old ones' loop, where these have ended their
    /// notes themselves.
    pub keep_notes: bool,
    /// New instruments for some tracks, swapped in with the sequences (the sound of a track
    /// changes while the music plays). The old ones travel back in the cue, to be freed on
    /// the main thread.
    pub instruments: Vec<NewInstrument>,
}

/// An instrument that takes over a track at a cue ([`Cue::instruments`]).
pub struct NewInstrument {
    pub track: usize,
    pub instrument: Box<dyn Processor>,
    /// The track's new gain ([`Track::gain`]).
    pub gain: f32,
}

impl std::fmt::Debug for NewInstrument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewInstrument")
            .field("track", &self.track)
            .field("instrument", &self.instrument.name())
            .field("gain", &self.gain)
            .finish()
    }
}

/// One track: an instrument played by a sequence, followed by insert effects.
pub struct Track {
    pub name: String,
    pub instrument: Box<dyn Processor>,
    pub inserts: Vec<Insert>,
    pub sequence: Sequence,
    /// Fixed linear gain applied before the track is summed into the master (the level the
    /// instrument is balanced at); the mixer's volume, pan, mute and solo come on top.
    pub gain: f32,
}

/// An instrument that plays nothing: a track whose instrument is missing (an instrument plugin
/// that couldn't be loaded) or has been taken out ([`Graph::take_instruments`]).
pub struct Silence;

impl Processor for Silence {
    fn name(&self) -> &str {
        "silence"
    }
    fn process(&mut self, _: &[Event], left: &mut [f32], right: &mut [f32]) {
        left.fill(0.0);
        right.fill(0.0);
    }
    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any + Send> {
        self
    }
}
