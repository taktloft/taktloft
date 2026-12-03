// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The processing graph: tracks (instrument → inserts) summed into the master chain.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::MAX_BLOCK;
use crate::automation::{Automation, Levels};
use crate::mixer::{Mixer, Ramp};
use crate::pool::{self, Block, Job, Pool};
use crate::processor::{Event, EventKind, Processor};
use crate::sequence::Sequence;

/// Events one track can receive per block before further ones are dropped. A block is at
/// most [`MAX_BLOCK`] frames (21 ms at 48 kHz); 512 events in that time is far beyond any
/// real part.
const EVENT_CAPACITY: usize = 512;

/// The track number that addresses the master chain in [`InsertChange`]s.
pub const MASTER: usize = usize::MAX;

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
    Move { track: usize, id: u64, to: usize },
}

/// What the audio thread hands back to the main thread to free.
#[derive(Debug)]
pub enum Discard {
    Cue(Box<Cue>),
    Change(Box<InsertChange>),
}

/// Messages from the main thread to the audio thread.
#[derive(Debug)]
pub enum Command {
    Play,
    Pause,
    /// Give every track a new sequence and move to a position (applied between blocks, with
    /// all notes released). The old sequences travel back to the main thread in the same box,
    /// so the audio thread frees nothing.
    Cue(Box<Cue>),
    /// Change a chain of inserts (applied between blocks, without allocating).
    Inserts(Box<InsertChange>),
    /// Stop processing and send the graph back to the main thread.
    Shutdown,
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
    /// `position` is not used. Notes are released at the swap.
    pub at: Option<u64>,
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

/// A track and what rendering it needs, kept apart so tracks can render on different threads.
struct Slot {
    track: Track,
    events: Vec<Event>,
    left: Vec<f32>,
    right: Vec<f32>,
    /// Events dropped for lack of space in the last block.
    dropped: u64,
    /// The gain of each channel as the mixer's controls have moved it so far.
    ramp_left: Ramp,
    ramp_right: Ramp,
    /// The track as it went into the mix in the last block, when the graph keeps stems
    /// ([`Graph::keep_stems`]); empty otherwise.
    stem_left: Vec<f32>,
    stem_right: Vec<f32>,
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
            if !insert.bypass.load(Relaxed) {
                insert.processor.process(&[], left, right);
            }
        }
    }
}

/// Everything the audio thread owns while playing.
pub struct Graph {
    slots: Vec<Slot>,
    master: Vec<Insert>,
    /// Volume, pan, mute and solo of every track and the master volume, set from the main
    /// thread.
    mixer: Arc<Mixer>,
    master_ramp: Ramp,
    /// Worker threads that render tracks in parallel (plan §12.1).
    pool: Pool<Slot>,
    playing: bool,
    /// Frames played since the start (not wrapped; each sequence wraps on its own).
    position: u64,
    /// The next block starts with an all-notes-off (after a pause).
    release_notes: bool,
    started: bool,
    /// A cue waiting for its frame ([`Cue::at`]), and one applied during the last render,
    /// for the owner to take ([`Graph::take_applied`]).
    pending: Option<Box<Cue>>,
    applied: Option<Box<Cue>>,
    /// Volume and pan curves of the music that plays, and what they gave for the block.
    automation: Automation,
    levels: Levels,
    /// A cue was applied: the next block starts from the automated gains without a ramp.
    snap_gains: bool,
    /// Whether each track's part of the mix is kept ([`Graph::keep_stems`]).
    stems: bool,
    /// Frames of the last block rendered.
    last_frames: usize,
}

impl Graph {
    /// A graph whose tracks render in parallel on as many threads as make sense for this
    /// machine (one fewer than its cores, at most 8 including the audio thread).
    pub fn new(tracks: Vec<Track>, master: Vec<Insert>) -> Graph {
        let workers = pool::default_workers(tracks.len());
        Graph::with_workers(tracks, master, workers)
    }

    /// Like [`Graph::new`], controlled by `mixer` (see [`Graph::with_mixer`]).
    pub fn new_mixed(tracks: Vec<Track>, master: Vec<Insert>, mixer: Arc<Mixer>) -> Graph {
        let workers = pool::default_workers(tracks.len());
        Graph::with_mixer(tracks, master, workers, mixer)
    }

    /// A graph with `workers` helper threads; 0 renders every track on the audio thread.
    pub fn with_workers(tracks: Vec<Track>, master: Vec<Insert>, workers: usize) -> Graph {
        let mixer = Arc::new(Mixer::new(tracks.len()));
        Graph::with_mixer(tracks, master, workers, mixer)
    }

    /// A graph controlled by `mixer` (one channel per track, in track order; tracks beyond
    /// its channels play at unity). Keep a clone of the `Arc` to change the controls while
    /// the graph plays; their current values are where the graph starts, without a ramp.
    pub fn with_mixer(
        tracks: Vec<Track>,
        master: Vec<Insert>,
        workers: usize,
        mixer: Arc<Mixer>,
    ) -> Graph {
        let any_solo = mixer.any_solo();
        let slots_len = tracks.len();
        let slots = tracks
            .into_iter()
            .enumerate()
            .map(|(i, mut track)| {
                reserve_chain(&mut track.inserts);
                let (left, right) = mixer.targets(i, any_solo);
                Slot {
                    ramp_left: Ramp::at(left * track.gain),
                    ramp_right: Ramp::at(right * track.gain),
                    track,
                    events: Vec::with_capacity(EVENT_CAPACITY),
                    left: vec![0.0; MAX_BLOCK],
                    right: vec![0.0; MAX_BLOCK],
                    dropped: 0,
                    stem_left: Vec::new(),
                    stem_right: Vec::new(),
                }
            })
            .collect();
        let mut master = master;
        reserve_chain(&mut master);
        Graph {
            slots,
            master,
            master_ramp: Ramp::at(mixer.master()),
            mixer,
            pool: Pool::new(workers),
            playing: false,
            position: 0,
            release_notes: false,
            started: false,
            pending: None,
            applied: None,
            automation: Automation::default(),
            levels: Levels::new(slots_len),
            snap_gains: false,
            stems: false,
            last_frames: 0,
        }
    }

    /// Keeps each track's part of the mix of every block, for [`Graph::stem`] (an export of
    /// one file per track): the track after its inserts, volume, pan and automation, and the
    /// master volume; not the master's inserts, which only the whole mix goes through. The
    /// mix stays bit for bit what it is without. Main thread, before the graph plays.
    pub fn keep_stems(&mut self) {
        self.stems = true;
        for slot in &mut self.slots {
            slot.stem_left = vec![0.0; MAX_BLOCK];
            slot.stem_right = vec![0.0; MAX_BLOCK];
        }
    }

    /// Track `track`'s part of the last block rendered (see [`Graph::keep_stems`]); `None` if
    /// stems aren't kept or there is no such track. After a [`Graph::render`] of more than
    /// [`MAX_BLOCK`] frames (or one a cue split), only the last block's part is here.
    pub fn stem(&self, track: usize) -> Option<(&[f32], &[f32])> {
        let slot = self.slots.get(track).filter(|_| self.stems)?;
        let n = self.last_frames;
        Some((&slot.stem_left[..n], &slot.stem_right[..n]))
    }

    /// How many helper threads render tracks besides the audio thread.
    pub fn workers(&self) -> usize {
        self.pool.workers()
    }

    /// How many of the helper threads got real-time priority (the rest run at normal
    /// priority). On Linux they get it only when the graph plays on a device
    /// ([`crate::Engine::start`]), through SCHED_FIFO or rtkit.
    pub fn realtime_workers(&self) -> usize {
        self.pool.realtime_workers()
    }

    /// Linux: gives the helper threads real-time priority (see `realtime.rs`).
    pub(crate) fn promote_workers(&mut self) {
        self.pool.promote();
    }

    /// The controls of this graph's mixer.
    pub fn mixer(&self) -> &Arc<Mixer> {
        &self.mixer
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
            all.extend(slot.track.inserts.into_iter().map(|i| i.processor));
        }
        all.extend(master.into_iter().map(|i| i.processor));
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
        self.swap_instruments(&mut cue.instruments);
        std::mem::swap(&mut self.automation, &mut cue.automation);
        self.snap_gains = true;
        self.position = cue.position;
        for slot in &mut self.slots {
            slot.track.sequence.seek(self.position);
        }
        self.release_notes = true;
    }

    /// Audio thread: a cue to apply when the position reaches `cue.at` (see [`Cue::at`]).
    /// Returns a box for the main thread to free: the cue it replaces, or this one if it
    /// was applied at once (with the old sequences swapped into it).
    /// A cue that replaces one still waiting takes over its new instruments, so they aren't
    /// lost (its sequences were made for them).
    pub fn schedule(&mut self, mut cue: Box<Cue>) -> Option<Box<Cue>> {
        if let Some(waiting) = &mut self.pending
            && cue.instruments.is_empty()
        {
            std::mem::swap(&mut cue.instruments, &mut waiting.instruments);
        }
        match cue.at {
            Some(at) if at > self.position => self.pending.replace(cue),
            _ => {
                self.apply_scheduled(&mut cue);
                Some(cue)
            }
        }
    }

    /// The cue applied during the last render, if any, to free on the main thread.
    pub fn take_applied(&mut self) -> Option<Box<Cue>> {
        self.applied.take()
    }

    fn apply_scheduled(&mut self, cue: &mut Cue) {
        for (slot, sequence) in self.slots.iter_mut().zip(cue.sequences.iter_mut()) {
            std::mem::swap(&mut slot.track.sequence, sequence);
        }
        self.swap_instruments(&mut cue.instruments);
        std::mem::swap(&mut self.automation, &mut cue.automation);
        self.snap_gains = true;
        for slot in &mut self.slots {
            slot.track.sequence.seek(self.position);
        }
        self.release_notes = true;
    }

    /// Audio thread: puts each new instrument on its track and the track's old one in its
    /// place in the list (to be freed on the main thread), with the track's gain.
    fn swap_instruments(&mut self, instruments: &mut [NewInstrument]) {
        for new in instruments {
            let Some(slot) = self.slots.get_mut(new.track) else {
                continue;
            };
            if self.started {
                new.instrument.start();
            }
            std::mem::swap(&mut slot.track.instrument, &mut new.instrument);
            std::mem::swap(&mut slot.track.gain, &mut new.gain);
            if self.started {
                new.instrument.stop();
            }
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
        let mut done = 0;
        while done < left.len() {
            let mut n = (left.len() - done).min(MAX_BLOCK);
            // A scheduled cue takes effect exactly at its frame: end the block there.
            let due = self.pending.as_ref().and_then(|c| c.at);
            if let Some(at) = due
                && self.playing
                && at > self.position
            {
                n = n.min((at - self.position) as usize);
            }
            dropped += self.render_block(&mut left[done..done + n], &mut right[done..done + n]);
            done += n;
            if let Some(at) = due
                && self.position >= at
                && let Some(mut cue) = self.pending.take()
            {
                self.apply_scheduled(&mut cue);
                if let Some(earlier) = self.applied.replace(cue) {
                    // Two applied in one render: the owner can't take both; keep the
                    // allocation alive rather than free it here.
                    std::mem::forget(earlier);
                }
            }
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
        let any_solo = self.mixer.any_solo();
        // Automation: after a cue the gains start at the value where the music starts; the
        // block's target is the value at its end (see `automation.rs`).
        if self.snap_gains {
            self.snap_gains = false;
            self.levels.reset();
            self.automation.evaluate(self.position, &mut self.levels);
            for (i, slot) in self.slots.iter_mut().enumerate() {
                let (l, r) = Self::automated_targets(&self.mixer, &self.levels, i, any_solo);
                slot.ramp_left = Ramp::at(l * slot.track.gain);
                slot.ramp_right = Ramp::at(r * slot.track.gain);
            }
            self.master_ramp = Ramp::at(self.mixer.master() * self.levels.master);
        }
        self.levels.reset();
        let end = self.position + if self.playing { frames as u64 } else { 0 };
        self.automation.evaluate(end, &mut self.levels);
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let (target_left, target_right) =
                Self::automated_targets(&self.mixer, &self.levels, i, any_solo);
            let gain = slot.track.gain;
            let (peak_left, peak_right) = if self.stems {
                // The track's part on its own first, then into the mix: the same sums.
                let (stem_left, stem_right) = (
                    &mut slot.stem_left[..frames],
                    &mut slot.stem_right[..frames],
                );
                stem_left.fill(0.0);
                stem_right.fill(0.0);
                let peaks = (
                    slot.ramp_left
                        .add_peak(stem_left, &slot.left[..frames], target_left * gain),
                    slot.ramp_right.add_peak(
                        stem_right,
                        &slot.right[..frames],
                        target_right * gain,
                    ),
                );
                left.iter_mut()
                    .zip(stem_left.iter())
                    .for_each(|(o, x)| *o += x);
                right
                    .iter_mut()
                    .zip(stem_right.iter())
                    .for_each(|(o, x)| *o += x);
                peaks
            } else {
                (
                    slot.ramp_left
                        .add_peak(left, &slot.left[..frames], target_left * gain),
                    slot.ramp_right
                        .add_peak(right, &slot.right[..frames], target_right * gain),
                )
            };
            if i < self.mixer.len() {
                self.mixer.note_peak(i, peak_left.max(peak_right));
            }
            dropped += slot.dropped;
        }
        for effect in &mut self.master {
            if !effect.bypass.load(Relaxed) {
                effect.processor.process(&[], left, right);
            }
        }
        let master = self.mixer.master() * self.levels.master;
        if self.stems {
            // Each part gets the master volume as the mix does, ramp and all.
            for slot in &mut self.slots {
                let mut ramp = self.master_ramp;
                ramp.scale_stereo(
                    &mut slot.stem_left[..frames],
                    &mut slot.stem_right[..frames],
                    master,
                );
            }
        }
        self.last_frames = frames;
        self.master_ramp.scale_stereo(left, right, master);
        let peak = |buffer: &[f32]| buffer.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        self.mixer.note_master_peak(peak(left), peak(right));
        self.release_notes = false;
        if self.playing {
            self.position += frames as u64;
        }
        dropped
    }

    /// A track's target gains: the mixer's, with the automation of the block on top (tracks
    /// beyond the mixer's channels play at unity).
    fn automated_targets(
        mixer: &Mixer,
        levels: &Levels,
        track: usize,
        any_solo: bool,
    ) -> (f32, f32) {
        if track < mixer.len() {
            mixer.targets_automated(track, any_solo, levels.gain[track], levels.pan[track])
        } else {
            (1.0, 1.0)
        }
    }

    fn processors_mut(&mut self) -> impl Iterator<Item = &mut Box<dyn Processor>> {
        self.slots
            .iter_mut()
            .flat_map(|s| {
                std::iter::once(&mut s.track.instrument)
                    .chain(s.track.inserts.iter_mut().map(|i| &mut i.processor))
            })
            .chain(self.master.iter_mut().map(|i| &mut i.processor))
    }

    /// Takes every insert out of the graph, with the number of the track it was on
    /// ([`MASTER`] for the master chain), so they can go into another graph. Main thread,
    /// with the graph back from the engine.
    pub fn take_inserts(&mut self) -> Vec<(usize, Insert)> {
        let mut all = Vec::new();
        for (i, slot) in self.slots.iter_mut().enumerate() {
            all.extend(slot.track.inserts.drain(..).map(|insert| (i, insert)));
        }
        all.extend(self.master.drain(..).map(|insert| (MASTER, insert)));
        all
    }

    /// Takes every track's instrument out of the graph, with the number of its track, and puts
    /// a [`Silence`] in its place. Main thread, with the graph back from the engine, so that
    /// instrument plugins can be parked and outlive the graph like inserts.
    pub fn take_instruments(&mut self) -> Vec<(usize, Box<dyn Processor>)> {
        self.slots
            .iter_mut()
            .enumerate()
            .map(|(i, slot)| {
                let instrument = std::mem::replace(&mut slot.track.instrument, Box::new(Silence));
                (i, instrument)
            })
            .collect()
    }

    /// Audio thread: applies a change of inserts, between blocks. Allocates and frees
    /// nothing: chains have room for [`MAX_INSERTS`] from the start.
    pub fn change_inserts(&mut self, change: &mut InsertChange) {
        let started = self.started;
        let chain: Option<&mut Vec<Insert>> = match change {
            InsertChange::Add { track, .. }
            | InsertChange::Remove { track, .. }
            | InsertChange::Move { track, .. } => {
                if *track == MASTER {
                    Some(&mut self.master)
                } else {
                    self.slots.get_mut(*track).map(|s| &mut s.track.inserts)
                }
            }
        };
        let Some(chain) = chain else {
            return;
        };
        match change {
            InsertChange::Add { index, insert, .. } => {
                if chain.len() < chain.capacity()
                    && let Some(mut new) = insert.take()
                {
                    if started {
                        new.processor.start();
                    }
                    let at = (*index).min(chain.len());
                    // Within capacity: shifts, doesn't allocate.
                    chain.insert(at, new);
                }
            }
            InsertChange::Remove { id, removed, .. } => {
                if let Some(at) = chain.iter().position(|i| i.id == *id) {
                    let mut old = chain.remove(at);
                    if started {
                        old.processor.stop();
                    }
                    *removed = Some(old);
                }
            }
            InsertChange::Move { id, to, .. } => {
                if let Some(at) = chain.iter().position(|i| i.id == *id) {
                    let to = (*to).min(chain.len() - 1);
                    if at < to {
                        chain[at..=to].rotate_left(1);
                    } else {
                        chain[to..=at].rotate_right(1);
                    }
                }
            }
        }
    }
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

/// Room for [`MAX_INSERTS`] in a chain, whatever it holds now.
fn reserve_chain(chain: &mut Vec<Insert>) {
    chain.reserve_exact(MAX_INSERTS.saturating_sub(chain.len()));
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
                        EventKind::Action { .. }
                        | EventKind::PitchBend { .. }
                        | EventKind::Expression { .. } => {}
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
                        EventKind::Action { .. }
                        | EventKind::PitchBend { .. }
                        | EventKind::Expression { .. } => {}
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
                inserts: vec![Insert::new(1, Box::new(Half))],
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
        Graph::with_workers(tracks, vec![Insert::new(2, Box::new(Half))], workers)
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
    fn stems_add_up_to_the_mix_and_leave_it_as_it_is() {
        let render = |stems: bool| {
            let mut g = many_tracks(2);
            g.mixer().set_master(0.8);
            g.mixer().set_pan(3, -0.5);
            if stems {
                g.keep_stems();
            }
            g.set_playing(true);
            g.start();
            let (mut l, mut r) = (vec![0.0; 3000], vec![0.0; 3000]);
            let mut parts = vec![(Vec::new(), Vec::new()); 12];
            for (lc, rc) in l.chunks_mut(128).zip(r.chunks_mut(128)) {
                g.render(lc, rc);
                for (track, (pl, pr)) in parts.iter_mut().enumerate() {
                    if let Some((sl, sr)) = g.stem(track) {
                        assert_eq!(sl.len(), lc.len());
                        pl.extend_from_slice(sl);
                        pr.extend_from_slice(sr);
                    }
                }
            }
            g.stop();
            (l, r, parts)
        };
        let (l, r, none) = render(false);
        assert!(none.iter().all(|(pl, _)| pl.is_empty()));
        let (ls, rs, parts) = render(true);
        assert_eq!((&ls, &rs), (&l, &r), "the mix doesn't change");
        // The master chain halves the mix; the parts don't go through it.
        for i in 0..l.len() {
            let sum_l: f32 = parts.iter().map(|(pl, _)| pl[i]).sum();
            let sum_r: f32 = parts.iter().map(|(_, pr)| pr[i]).sum();
            assert!((sum_l * 0.5 - l[i]).abs() < 1e-5, "frame {i}");
            assert!((sum_r * 0.5 - r[i]).abs() < 1e-5, "frame {i}");
        }
        assert!(parts[3].0.iter().any(|&x| x != 0.0));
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

    #[test]
    fn mixer_controls_reach_the_output_smoothly() {
        let mixer = Arc::new(Mixer::new(3));
        mixer.set_solo_exempt(2, true);
        let mut g = mixed(mixer.clone());
        g.set_playing(true);
        // Three tracks at unity.
        assert_eq!(last(&mut g, 64), (3.0, 3.0));
        // Mute track 0: the sum falls over the next samples, then settles at 2.
        mixer.set_mute(0, true);
        let (mut l, mut r) = (vec![0.0; 1024], vec![0.0; 1024]);
        g.render(&mut l, &mut r);
        let mut previous = 3.0;
        for &x in &l {
            assert!((previous - x).abs() <= Ramp::STEP * 1.001, "click");
            previous = x;
        }
        assert_eq!(l[1023], 2.0);
        // Solo track 1: only it and the metronome (track 2) are heard.
        mixer.set_solo(1, true);
        assert_eq!(last(&mut g, 1024), (2.0, 2.0));
        // Track 0 is muted and soloed at once: solo wins.
        mixer.set_solo(0, true);
        assert_eq!(last(&mut g, 1024), (3.0, 3.0));
        mixer.set_solo(0, false);
        mixer.set_solo(1, false);
        mixer.set_mute(0, false);
        // Pan track 1 hard left, halve track 2, master at half.
        mixer.set_pan(1, -1.0);
        mixer.set_volume(2, 0.5);
        mixer.set_master(0.5);
        let (l, r) = last(&mut g, 2048);
        let hard = std::f32::consts::SQRT_2;
        assert!((l - 0.5 * (1.0 + hard + 0.5)).abs() < 1e-5, "{l}");
        assert!((r - 0.5 * (1.0 + 0.0 + 0.5)).abs() < 1e-5, "{r}");
    }

    #[test]
    fn the_mixer_reports_peaks_per_track_and_for_the_master() {
        let mixer = Arc::new(Mixer::new(3));
        mixer.set_volume(1, 0.5);
        mixer.set_pan(2, 1.0);
        mixer.set_mute(0, true);
        let mut g = mixed(mixer.clone());
        g.set_playing(true);
        // Past the ramp from the mute, so the levels are steady.
        last(&mut g, 2048);
        let mut tracks = Vec::new();
        mixer.take_peaks(&mut tracks);
        last(&mut g, 256);
        let master = mixer.take_peaks(&mut tracks);
        // Track 0 is muted: no peak. Track 1 is a unit signal at half volume, centred.
        assert_eq!(tracks[0], 0.0);
        assert!((tracks[1] - 0.5).abs() < 1e-5, "{tracks:?}");
        // Track 2 hard right is +3 dB on the right.
        assert!(
            (tracks[2] - std::f32::consts::SQRT_2).abs() < 1e-5,
            "{tracks:?}"
        );
        // The master output: right has track 1 and track 2, left only track 1.
        assert!((master[0] - 0.5).abs() < 1e-5, "{master:?}");
        assert!(
            (master[1] - (0.5 + std::f32::consts::SQRT_2)).abs() < 1e-5,
            "{master:?}"
        );
        // Read once: nothing new until the next block.
        assert_eq!(mixer.take_peaks(&mut tracks), [0.0, 0.0]);
    }

    #[test]
    fn a_graph_starts_at_the_mixers_values_without_a_ramp() {
        let mixer = Arc::new(Mixer::new(3));
        mixer.set_mute(1, true);
        mixer.set_master(0.5);
        let mut g = mixed(mixer);
        g.set_playing(true);
        let (mut l, mut r) = (vec![0.0; 8], vec![0.0; 8]);
        g.render(&mut l, &mut r);
        assert_eq!(l, vec![0.5 * 2.0; 8]);
    }

    fn volume_lane(track: usize, db: f32) -> crate::Lane {
        crate::Lane {
            track,
            param: crate::Param::Volume,
            knots: vec![crate::Knot {
                seconds: 0.0,
                value: db,
            }],
        }
    }

    #[test]
    fn a_cues_automation_applies_from_its_first_frame_without_a_ramp() {
        let mut g = mixed(Arc::new(Mixer::new(3)));
        let half = -6.0206; // 20 log10(0.5)
        let pan = crate::Lane {
            track: 1,
            param: crate::Param::Pan,
            knots: vec![crate::Knot {
                seconds: 0.0,
                value: -1.0,
            }],
        };
        let mut cue = Cue {
            sequences: Vec::new(),
            automation: crate::Automation::once(
                vec![volume_lane(0, half), pan, volume_lane(MASTER, half)],
                1000.0,
            ),
            position: 0,
            at: None,
            instruments: Vec::new(),
        };
        g.cue(&mut cue);
        g.set_playing(true);
        let (mut l, mut r) = (vec![0.0; 8], vec![0.0; 8]);
        g.render(&mut l, &mut r);
        // Track 0 at half, track 1 hard left (+3 dB there, silent right), track 2 untouched,
        // everything at half through the master.
        let want_l = (0.5 + std::f32::consts::SQRT_2 + 1.0) * 0.5;
        let want_r = (0.5 + 0.0 + 1.0) * 0.5;
        assert!((l[0] - want_l).abs() < 1e-3, "{} {want_l}", l[0]);
        assert!((r[0] - want_r).abs() < 1e-3, "{} {want_r}", r[0]);
        // The cue's old (empty) automation came back in it, for the main thread to free.
        assert!(cue.automation.is_empty());
    }

    #[test]
    fn a_scheduled_cue_swaps_automation_at_its_frame() {
        /// Outputs 1.0 whatever happens (a cue releases notes, which would silence a gate).
        struct One;
        impl Processor for One {
            fn name(&self) -> &str {
                "one"
            }
            fn process(&mut self, _: &[Event], left: &mut [f32], right: &mut [f32]) {
                left.fill(1.0);
                right.fill(1.0);
            }
            fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
                self
            }
        }
        let tracks = (0..3)
            .map(|k| Track {
                name: format!("t{k}"),
                instrument: Box::new(One),
                inserts: Vec::new(),
                sequence: Sequence::default(),
                gain: 1.0,
            })
            .collect();
        let mut g = Graph::with_mixer(tracks, Vec::new(), 0, Arc::new(Mixer::new(3)));
        g.set_playing(true);
        let cue = Box::new(Cue {
            sequences: Vec::new(),
            automation: crate::Automation::once(vec![volume_lane(0, -60.0)], 1000.0),
            position: 0,
            at: Some(500),
            instruments: Vec::new(),
        });
        assert!(g.schedule(cue).is_none());
        let (mut l, mut r) = (vec![0.0; 1000], vec![0.0; 1000]);
        g.render(&mut l, &mut r);
        // Three tracks at unity, then track 0 silent from frame 500: exactly there.
        assert_eq!(l[499], 3.0);
        assert_eq!(l[500], 2.0);
        assert_eq!(l[999], 2.0);
        assert!(g.take_applied().is_some());
    }

    #[test]
    fn a_scheduled_cue_swaps_instruments_at_its_frame_and_a_later_cue_keeps_them() {
        /// Outputs a constant level.
        struct Level(f32);
        impl Processor for Level {
            fn name(&self) -> &str {
                "level"
            }
            fn process(&mut self, _: &[Event], left: &mut [f32], right: &mut [f32]) {
                left.fill(self.0);
                right.fill(self.0);
            }
            fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
                self
            }
        }
        let tracks = (0..2)
            .map(|k| Track {
                name: format!("t{k}"),
                instrument: Box::new(Level(1.0)),
                inserts: Vec::new(),
                sequence: Sequence::default(),
                gain: 1.0,
            })
            .collect();
        let mut g = Graph::with_mixer(tracks, Vec::new(), 0, Arc::new(Mixer::new(2)));
        g.set_playing(true);
        let swap = Box::new(Cue {
            at: Some(500),
            instruments: vec![NewInstrument {
                track: 1,
                instrument: Box::new(Level(0.25)),
                gain: 2.0,
            }],
            ..Cue::default()
        });
        assert!(g.schedule(swap).is_none());
        // An edit cues the music again before the swap is due: the swap goes with it.
        let edit = Box::new(Cue {
            at: Some(600),
            ..Cue::default()
        });
        let replaced = g.schedule(edit).expect("the waiting cue comes back");
        assert!(replaced.instruments.is_empty());
        let (mut l, mut r) = (vec![0.0; 1000], vec![0.0; 1000]);
        g.render(&mut l, &mut r);
        // Two tracks at unity, then track 1 plays the new instrument at its new gain.
        assert_eq!(l[599], 2.0);
        assert_eq!(l[600], 1.5);
        assert_eq!(r[999], 1.5);
        // The old instrument came back in the cue, for the main thread to free.
        let applied = g.take_applied().expect("applied");
        assert_eq!(applied.instruments.len(), 1);
        assert_eq!(applied.instruments[0].gain, 1.0);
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
            automation: Default::default(),
            position: 50,
            at: None,
            instruments: Vec::new(),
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

    fn change(graph: &mut Graph, mut change: InsertChange) -> InsertChange {
        graph.change_inserts(&mut change);
        change
    }

    fn add(track: usize, index: usize, id: u64) -> InsertChange {
        InsertChange::Add {
            track,
            index,
            insert: Some(Insert::new(id, Box::new(Half))),
        }
    }

    fn ids(g: &Graph, track: usize) -> Vec<u64> {
        g.slots[track].track.inserts.iter().map(|i| i.id).collect()
    }

    #[test]
    fn inserts_come_and_go_while_the_graph_runs() {
        let mut g = mixed(Arc::new(Mixer::new(3)));
        g.set_playing(true);
        g.start();
        let (mut l, mut r) = (vec![0.0; 64], vec![0.0; 64]);
        g.render(&mut l, &mut r);
        assert_eq!(l[63], 3.0);

        change(&mut g, add(0, 0, 10));
        change(&mut g, add(0, 5, 11));
        change(&mut g, add(MASTER, 0, 12));
        // A track that doesn't exist: the insert stays in the box.
        let refused = change(&mut g, add(9, 0, 13));
        assert!(matches!(
            refused,
            InsertChange::Add {
                insert: Some(_),
                ..
            }
        ));
        assert_eq!(ids(&g, 0), [10, 11]);
        g.render(&mut l, &mut r);
        // Track 0 halved twice, the others at 1, then the master halved.
        assert_eq!(l[63], (0.25 + 2.0) * 0.5);

        change(
            &mut g,
            InsertChange::Move {
                track: 0,
                id: 11,
                to: 0,
            },
        );
        assert_eq!(ids(&g, 0), [11, 10]);
        change(
            &mut g,
            InsertChange::Move {
                track: 0,
                id: 11,
                to: 7,
            },
        );
        assert_eq!(ids(&g, 0), [10, 11]);

        // Bypass is a flag; the insert stays in place.
        g.slots[0].track.inserts[0].bypass.store(true, Relaxed);
        g.render(&mut l, &mut r);
        assert_eq!(l[63], (0.5 + 2.0) * 0.5);

        let gone = change(
            &mut g,
            InsertChange::Remove {
                track: 0,
                id: 10,
                removed: None,
            },
        );
        let InsertChange::Remove {
            removed: Some(insert),
            ..
        } = gone
        else {
            panic!("the insert comes back");
        };
        assert_eq!(insert.id, 10);
        assert_eq!(ids(&g, 0), [11]);
        // Unknown ids change nothing.
        change(
            &mut g,
            InsertChange::Remove {
                track: 0,
                id: 99,
                removed: None,
            },
        );
        assert_eq!(ids(&g, 0), [11]);
    }

    #[test]
    fn a_full_chain_refuses_more_inserts_without_growing() {
        let mut g = mixed(Arc::new(Mixer::new(3)));
        for id in 0..MAX_INSERTS as u64 {
            change(&mut g, add(1, 0, id));
        }
        let capacity = g.slots[1].track.inserts.capacity();
        let refused = change(&mut g, add(1, 0, 100));
        assert!(matches!(
            refused,
            InsertChange::Add {
                insert: Some(_),
                ..
            }
        ));
        assert_eq!(g.slots[1].track.inserts.len(), MAX_INSERTS);
        assert_eq!(g.slots[1].track.inserts.capacity(), capacity);
    }

    #[test]
    fn instruments_can_be_taken_out_and_leave_silence() {
        let mut g = graph();
        let taken = g.take_instruments();
        assert_eq!(taken.len(), 1);
        assert_eq!(taken[0].0, 0);
        assert_eq!(taken[0].1.name(), "gate");
        assert!(g.tracks().all(|t| t.instrument.name() == "silence"));
        // The silent graph still renders.
        g.set_playing(true);
        let (mut l, mut r) = (vec![1.0; 64], vec![1.0; 64]);
        g.render(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|&x| x == 0.0));
    }

    #[test]
    fn inserts_can_be_taken_out_for_another_graph() {
        let mut g = mixed(Arc::new(Mixer::new(3)));
        for (track, id) in [(0, 1), (2, 2), (MASTER, 3)] {
            change(&mut g, add(track, 0, id));
        }
        let taken: Vec<(usize, u64)> = g
            .take_inserts()
            .into_iter()
            .map(|(t, i)| (t, i.id))
            .collect();
        assert_eq!(taken, [(0, 1), (2, 2), (MASTER, 3)]);
        assert!(g.tracks().all(|t| t.inserts.is_empty()));
    }
}
