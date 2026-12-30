// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The instrument: a kit played by note events.

use std::any::Any;
use std::sync::Arc;

use audio::{Event, EventKind, Processor};

use crate::voice::{Release, Voice};
use crate::{Kit, MAX_VOICES};

/// Seed of the random numbers for `lorand`/`hirand`: fixed, so renders are reproducible.
const SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// Plays a [`Kit`]: 128 voices, notes by key and velocity. One instance per track; they share
/// the kit's samples.
pub struct KitInstrument {
    kit: Arc<Kit>,
    voices: Box<[Voice]>,
    /// Round-robin counter per slot (see [`Kit`]).
    seq: Box<[u32]>,
    rng: u64,
    rate: f32,
    clock: u64,
}

impl KitInstrument {
    pub fn new(kit: &Arc<Kit>, sample_rate: u32) -> KitInstrument {
        KitInstrument {
            kit: Arc::clone(kit),
            voices: vec![Voice::IDLE; MAX_VOICES].into_boxed_slice(),
            seq: vec![0; kit.slots].into_boxed_slice(),
            rng: SEED,
            rate: sample_rate as f32,
            clock: 0,
        }
    }

    /// Voices that are sounding (including those fading out).
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    fn next_random(&mut self) -> f32 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        let bits = x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40;
        bits as f32 / (1u64 << 24) as f32
    }

    fn apply(&mut self, kind: EventKind) {
        match kind {
            EventKind::NoteOn { key, velocity, .. } => {
                let velocity = (velocity * 127.0).round().clamp(1.0, 127.0) as u8;
                self.note_on(key & 0x7F, velocity);
            }
            EventKind::NoteOff { key, .. } => self.note_off(key),
            EventKind::AllNotesOff => {
                let kit = Arc::clone(&self.kit);
                for v in self.voices.iter_mut().filter(|v| v.active) {
                    v.release(Release::Kill, &kit.regions[v.region as usize], self.rate);
                }
            }
            EventKind::Action { .. }
            | EventKind::PitchBend { .. }
            | EventKind::Expression { .. }
            // The kit's sounds end by themselves; pianos come with the sampler (#210).
            | EventKind::Sustain { .. }
            | EventKind::Preset { .. } => {}
        }
    }

    fn note_off(&mut self, key: u8) {
        let kit = Arc::clone(&self.kit);
        for v in self.voices.iter_mut() {
            if v.active && v.key == key && !v.one_shot && !v.releasing {
                v.release(Release::Normal, &kit.regions[v.region as usize], self.rate);
            }
        }
    }

    fn note_on(&mut self, key: u8, velocity: u8) {
        let kit = Arc::clone(&self.kit);
        let range = kit.by_key[usize::from(key)].clone();
        if range.is_empty() {
            return;
        }
        let rand = self.next_random();
        self.clock += 1;

        for &index in &kit.key_regions[range.clone()] {
            let region = &kit.regions[index as usize];
            if !region.matches(velocity, rand)
                || (self.seq[region.slot as usize] % region.seq_length) + 1 != region.seq_position
            {
                continue;
            }
            self.start_region(&kit, index, key, velocity);
        }
        // One step per slot, however many of its regions matched.
        for &index in &kit.key_regions[range] {
            let region = &kit.regions[index as usize];
            if region.slot_leader && region.matches(velocity, rand) {
                self.seq[region.slot as usize] = self.seq[region.slot as usize].wrapping_add(1);
            }
        }
    }

    fn start_region(&mut self, kit: &Kit, index: u32, key: u8, velocity: u8) {
        let region = &kit.regions[index as usize];
        let rate = self.rate;

        // Choke: what this region's group switches off.
        if region.group != 0 {
            for v in self
                .voices
                .iter_mut()
                .filter(|v| v.active && v.off_by == region.group)
            {
                let how = if v.off_fast {
                    Release::Fast
                } else {
                    Release::Normal
                };
                v.release(how, &kit.regions[v.region as usize], rate);
            }
        }
        // Polyphony limits: the oldest voice that isn't fading goes first.
        for (limit, per_key) in [(region.polyphony, false), (region.note_polyphony, true)] {
            if limit == 0 {
                continue;
            }
            loop {
                let matching = |v: &&mut Voice| {
                    v.active
                        && !v.releasing
                        && v.group == region.group
                        && (!per_key || v.key == key)
                };
                let count = self.voices.iter_mut().filter(matching).count();
                if count < limit as usize {
                    break;
                }
                let oldest = self
                    .voices
                    .iter_mut()
                    .filter(matching)
                    .min_by_key(|v| v.age);
                match oldest {
                    Some(v) => v.release(Release::Fast, &kit.regions[v.region as usize], rate),
                    None => break,
                }
            }
        }

        let Some(sample_index) = region.sample else {
            return;
        };
        let slot = self.free_voice();
        self.voices[slot].start(
            index,
            region,
            sample_index,
            &kit.samples[sample_index as usize],
            key,
            velocity,
            rate,
            self.clock,
        );
    }

    /// An idle voice, or else the oldest fading one, or else the oldest.
    fn free_voice(&self) -> usize {
        if let Some(i) = self.voices.iter().position(|v| !v.active) {
            return i;
        }
        let oldest = |releasing: bool| {
            self.voices
                .iter()
                .enumerate()
                .filter(|(_, v)| v.releasing == releasing)
                .min_by_key(|(_, v)| v.age)
                .map(|(i, _)| i)
        };
        oldest(true).or_else(|| oldest(false)).unwrap_or(0)
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let kit = &*self.kit;
        for v in self.voices.iter_mut().filter(|v| v.active) {
            v.render(
                &kit.regions[v.region as usize],
                &kit.samples[v.sample as usize],
                self.rate,
                left,
                right,
            );
        }
    }
}

impl Processor for KitInstrument {
    fn name(&self) -> &str {
        "kit"
    }

    /// Renders between events, so each event takes effect at its frame.
    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        left.fill(0.0);
        right.fill(0.0);
        let mut pos = 0;
        for event in events {
            let frame = (event.frame as usize).min(left.len());
            if frame > pos {
                self.render(&mut left[pos..frame], &mut right[pos..frame]);
                pos = frame;
            }
            self.apply(event.kind);
        }
        if pos < left.len() {
            self.render(&mut left[pos..], &mut right[pos..]);
        }
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}
