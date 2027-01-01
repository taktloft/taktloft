// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The processing graph: tracks (instrument → inserts) summed into the master chain.

mod delay;
mod routing;
pub use routing::{AudioSend, BUS_BASE, BUS_COUNT, PluginLane, RoutePlan, Routing, is_bus};
#[cfg(test)]
mod tests;
mod types;

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use crate::MAX_BLOCK;
use crate::automation::{Automation, Levels};
use crate::mixer::{MASTER, Mixer, Ramp};
use crate::pool::{self, Block, Job, Pool};
use crate::processor::{Event, EventKind, Processor};

pub use types::{
    Command, Cue, Discard, Insert, InsertChange, MAX_INSERTS, NewInstrument, Silence, Track,
};

/// Events one track can receive per block before further ones are dropped. A block is at
/// most [`MAX_BLOCK`] frames (21 ms at 48 kHz); 512 events in that time is far beyond any
/// real part.
const EVENT_CAPACITY: usize = 512;

struct Slot {
    drum_mask: u128,
    drum_gains: Option<[f32; 128]>,
    /// How loud each split drum's strip was in the last block ([`Processor::drum_room`]).
    drum_room: [f32; 128],
    defer: bool,
    input_gain: f32,
    input_ramp: Ramp,
    track: Track,
    delay: delay::Delay,
    latency: u32,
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
        self.track
            .instrument
            .drum_keys(self.track.sequence.drum_keys.as_deref());
        let native = self.track.instrument.drum_gains(self.drum_gains.as_ref());
        self.dropped = if block.playing {
            self.track.sequence.collect_mixed(
                block.position,
                frames as u32,
                &mut self.events,
                native,
                self.drum_gains.as_ref(),
            ) as u64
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
        if !self.defer {
            self.input_ramp.scale_stereo(left, right, self.input_gain);
        }
        self.latency = self.track.instrument.latency_frames().unwrap_or(0);
        if self.defer {
            return;
        }
        for insert in &mut self.track.inserts {
            if !insert.bypass.load(Relaxed) {
                insert.processor.process(&[], left, right);
                self.latency = self
                    .latency
                    .saturating_add(insert.processor.latency_frames().unwrap_or(insert.latency));
            } else {
                insert.processor.idle();
            }
        }
    }
}

/// [`Cue::at`] of a cue that was called off.
const NEVER: Option<u64> = Some(u64::MAX);

/// Everything the audio thread owns while playing.
pub struct Graph {
    buses: Vec<Vec<Insert>>,
    routes: Option<Box<RoutePlan>>,
    slots: Vec<Slot>,
    master: Vec<Insert>,
    /// Volume, pan, mute and solo of every track and the master volume, set from the main
    /// thread.
    mixer: Arc<Mixer>,
    master_input: Ramp,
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
    /// How late the last block was: at the sum of the tracks, and after the master's chain.
    delays: [u32; 2],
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
                    drum_mask: 0,
                    drum_gains: None,
                    drum_room: [1.; 128],
                    defer: false,
                    input_gain: 1.,
                    input_ramp: Ramp::at(1.),
                    ramp_left: Ramp::at(left * track.gain),
                    ramp_right: Ramp::at(right * track.gain),
                    track,
                    delay: delay::Delay::new(),
                    latency: 0,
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
            buses: (0..BUS_COUNT)
                .map(|_| Vec::with_capacity(MAX_INSERTS))
                .collect(),
            routes: None,
            slots,
            master,
            master_input: Ramp::at(1.),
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
            delays: [0; 2],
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

    pub fn set_offline(&mut self, offline: bool) {
        for p in self.processors_mut() {
            p.set_offline(offline);
        }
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
        // A cue that waits for a frame of the old music never comes; the instruments that
        // came with it are already counted on.
        if let Some(mut waiting) = self.pending.take() {
            if waiting.at != NEVER {
                self.swap_instruments(&mut waiting.instruments);
                waiting.at = NEVER;
            }
            // Not freed on this thread: it stays until another cue takes its place.
            self.pending = Some(waiting);
        }
        self.swap_instruments(&mut cue.instruments);
        std::mem::swap(&mut self.automation, &mut cue.automation);
        self.snap_gains = true;
        if let Some(p) = &mut self.routes {
            p.clear();
        }
        self.position = cue.position;
        for slot in &mut self.slots {
            slot.delay.clear();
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
            && waiting.at != NEVER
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
        for slot in &mut self.slots {
            slot.track.sequence.seek(self.position);
        }
        if !cue.keep_notes {
            self.snap_gains = true;
            self.release_notes = true;
        }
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
            new.instrument.split_drums(slot.drum_mask);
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
        if let Some(time) = self.automation.transport(self.position, self.playing) {
            for p in self.processors_mut() {
                p.set_transport(time);
            }
            if let Some(plan) = &self.routes
                && self.playing
            {
                let t = self.automation.score_position(time);
                for lane in &plan.parameters {
                    let Some(v) = lane.value(t) else { continue };
                    if is_bus(lane.track) {
                        if let Some(id) = lane.insert
                            && let Some(e) = self.buses[lane.track - BUS_BASE]
                                .iter_mut()
                                .find(|e| e.id == id && !e.bypass.load(Relaxed))
                        {
                            e.processor.automate(lane.param, v);
                        }
                        continue;
                    }
                    let Some(s) = self.slots.get_mut(lane.track) else {
                        continue;
                    };
                    if let Some(id) = lane.insert {
                        if let Some(e) = s
                            .track
                            .inserts
                            .iter_mut()
                            .find(|e| e.id == id && !e.bypass.load(Relaxed))
                        {
                            e.processor.automate(lane.param, v);
                        }
                    } else {
                        s.track.instrument.automate(lane.param, v)
                    }
                }
            }
        }
        let end = self.position + if self.playing { frames as u64 } else { 0 };
        self.levels.reset();
        self.automation.evaluate(end, &mut self.levels);
        for (i, s) in self.slots.iter_mut().enumerate() {
            if s.track.instrument.drum_levels().is_some() {
                s.track.instrument.drum_image(&self.mixer.drum_image(i));
                s.track.instrument.drum_room(&s.drum_room);
            }
            s.drum_gains = self.mixer.drum_gains(i, self.levels.drums[i].as_ref());
            // Split strips apply their automation after inserts, at the strip fader.
            if let Some(gains) = &mut s.drum_gains
                && s.track.instrument.drum_levels().is_some()
            {
                let mut mask = s.drum_mask;
                while mask != 0 {
                    gains[mask.trailing_zeros() as usize] = 1.;
                    mask &= mask - 1;
                }
            }
        }
        self.pool.run(&mut self.slots, block);
        for (i, s) in self.slots.iter().enumerate() {
            if let Some(values) = s.track.instrument.drum_levels() {
                self.mixer.note_drums(i, values, frames);
            }
        }
        if self.routes.is_none() {
            // Use the latency of exactly the processors that ran on each worker.
            // Master inserts are downstream of this sum and delay every path equally.
            let longest = self
                .slots
                .iter()
                .map(|s| s.latency)
                .max()
                .unwrap_or_default();
            for slot in &mut self.slots {
                slot.delay.align(
                    &mut slot.left[..frames],
                    &mut slot.right[..frames],
                    longest - slot.latency,
                );
            }
            self.delays = [longest; 2];
        }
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
            self.levels.reset();
            self.automation.evaluate(end, &mut self.levels);
        }
        if let Some(mut plan) = self.routes.take() {
            plan.mix(self, left, right, any_solo);
            self.routes = Some(plan);
            dropped = self.slots.iter().map(|s| s.dropped).sum();
        } else {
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
                        slot.ramp_left.add_peak(
                            stem_left,
                            &slot.left[..frames],
                            target_left * gain,
                        ),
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
                    self.mixer.track_levels(i, [peak_left, peak_right], frames);
                }
                dropped += slot.dropped;
            }
            self.master_input.scale_stereo(left, right, 1.);
            for effect in &mut self.master {
                if !effect.bypass.load(Relaxed) {
                    effect.processor.process(&[], left, right);
                    let latency = effect.processor.latency_frames();
                    self.delays[1] =
                        self.delays[1].saturating_add(latency.unwrap_or(effect.latency));
                } else {
                    effect.processor.idle();
                }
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
        self.mixer.master_levels(left, right);
        self.release_notes = false;
        if self.playing {
            self.position += frames as u64;
        }
        dropped
    }

    /// Frames the music in the last block came later than the position says: the channels wait
    /// for the slowest one, and the master's effects take their own time.
    pub fn delay(&self) -> u32 {
        self.delays[1]
    }

    /// [`Graph::delay`] of the tracks' own parts ([`Graph::stem`]), which don't pass the
    /// master's effects.
    pub fn stem_delay(&self) -> u32 {
        self.delays[0]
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
            .chain(self.buses.iter_mut().flatten().map(|i| &mut i.processor))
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
        for (i, bus) in self.buses.iter_mut().enumerate() {
            all.extend(bus.drain(..).map(|fx| (BUS_BASE + i, fx)));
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
            InsertChange::Routing(plan) => {
                *plan = self.set_routes(plan.take());
                return;
            }
            InsertChange::Add { track, .. }
            | InsertChange::Remove { track, .. }
            | InsertChange::Move { track, .. } => {
                if *track == MASTER {
                    Some(&mut self.master)
                } else if is_bus(*track) {
                    self.buses.get_mut(*track - BUS_BASE)
                } else {
                    self.slots.get_mut(*track).map(|s| &mut s.track.inserts)
                }
            }
        };
        let Some(chain) = chain else {
            return;
        };
        match change {
            InsertChange::Routing(_) => unreachable!(),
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
/// Room for [`MAX_INSERTS`] in a chain, whatever it holds now.
fn reserve_chain(chain: &mut Vec<Insert>) {
    chain.reserve_exact(MAX_INSERTS.saturating_sub(chain.len()));
}
