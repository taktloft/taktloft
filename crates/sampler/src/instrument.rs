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
    channels: Vec<[Vec<f32>; 2]>,
    keys: [u8; 128],
    split: u128,
    offset: usize,
    image: [Option<bool>; 128],
    gains: [f32; 128],
    targets: [f32; 128],
    levels: Box<[[[f32; 2]; 2]; 128]>,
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
            channels: (0..128)
                .map(|_| [vec![0.; audio::MAX_BLOCK], vec![0.; audio::MAX_BLOCK]])
                .collect(),
            keys: std::array::from_fn(|i| i as u8),
            split: 0,
            offset: 0,
            image: [None; 128],
            gains: [1.; 128],
            targets: [1.; 128],
            levels: Box::new([[[0.; 2]; 2]; 128]),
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

    fn note_on(&mut self, lane: u8, velocity: u8) {
        let key = self.keys[usize::from(lane)];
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
            self.start_region(&kit, index, lane, velocity);
        }
        // One step per slot, however many of its regions matched.
        for &index in &kit.key_regions[range] {
            let region = &kit.regions[index as usize];
            if region.slot_leader && region.matches(velocity, rand) {
                self.seq[region.slot as usize] = self.seq[region.slot as usize].wrapping_add(1);
            }
        }
    }

    fn start_region(&mut self, kit: &Kit, index: u32, lane: u8, velocity: u8) {
        let key = self.keys[usize::from(lane)];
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
                        && (!per_key || v.key == lane)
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
        self.voices[slot].key = lane;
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
        if left.len() > audio::MAX_BLOCK {
            for (l, r) in left
                .chunks_mut(audio::MAX_BLOCK)
                .zip(right.chunks_mut(audio::MAX_BLOCK))
            {
                self.render(l, r);
            }
            return;
        }
        let kit = &*self.kit;
        let n = left.len();
        let mut active = 0u128;
        for v in self.voices.iter_mut().filter(|v| v.active) {
            let k = usize::from(v.key);
            let [left_buf, right_buf] = &mut self.channels[k];
            let (l, r) = (&mut left_buf[self.offset..], &mut right_buf[self.offset..]);
            if active & (1 << k) == 0 {
                l[..n].fill(0.);
                r[..n].fill(0.);
                active |= 1 << k;
            }
            v.render(
                &kit.regions[v.region as usize],
                &kit.samples[v.sample as usize],
                self.rate,
                &mut l[..n],
                &mut r[..n],
            );
        }
        // Only touch channels that have voices. A newly struck, idle drum starts
        // at its target, while a ringing voice follows live moves without a click.
        while active != 0 {
            let k = active.trailing_zeros() as usize;
            active &= active - 1;
            let [l, r] = &mut self.channels[k];
            let (l, r) = (&mut l[self.offset..], &mut r[self.offset..]);
            let [peak, power] = &mut self.levels[k];
            let gain = &mut self.gains[k];
            let target = self.targets[k];
            // GM bass drums default to a mono centre. Leave other kit ambience intact.
            let width = self.image[k];
            let mono = width.unwrap_or(matches!(self.keys[k], 35 | 36));
            for i in 0..n {
                *gain += (target - *gain).clamp(-1. / 512., 1. / 512.);
                let (a, b) = if mono {
                    let mid = (l[i] + r[i]) * 0.5;
                    (mid, mid)
                } else {
                    (l[i], r[i])
                };
                let x = a * *gain;
                let y = b * *gain;
                if self.split & (1u128 << k) != 0 {
                    l[i] = x;
                    r[i] = y;
                } else {
                    left[i] += x;
                    right[i] += y;
                }
                peak[0] = peak[0].max(x.abs());
                peak[1] = peak[1].max(y.abs());
                power[0] += x * x;
                power[1] += y * y;
            }
        }
    }
}

impl Processor for KitInstrument {
    fn split_drums(&mut self, mask: u128) {
        self.split = mask;
    }
    fn output(&self, pair: usize) -> Option<(&[f32], &[f32])> {
        let k = pair.checked_sub(128)?;
        let [l, r] = self.channels.get(k)?;
        (self.split & (1u128 << k) != 0).then_some((l, r))
    }
    fn drum_image(&mut self, image: &[Option<bool>; 128]) {
        self.image = *image;
    }
    fn drum_keys(&mut self, keys: Option<&[u8; 128]>) {
        self.keys = keys
            .copied()
            .unwrap_or_else(|| std::array::from_fn(|i| i as u8))
    }
    fn drum_gains(&mut self, gains: Option<&[f32; 128]>) -> bool {
        self.targets = gains.copied().unwrap_or([1.; 128]);
        let mut start = self.targets;
        for v in self.voices.iter().filter(|v| v.active) {
            let k = usize::from(v.key);
            start[k] = self.gains[k];
        }
        self.gains = start;
        true
    }
    fn drum_levels(&self) -> Option<&[[[f32; 2]; 2]; 128]> {
        Some(&self.levels)
    }
    fn name(&self) -> &str {
        "kit"
    }

    /// Renders between events, so each event takes effect at its frame.
    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        self.offset = 0;
        let mut mask = self.split;
        while mask != 0 {
            let k = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            for c in &mut self.channels[k] {
                c[..left.len().min(audio::MAX_BLOCK)].fill(0.);
            }
        }
        self.levels.fill([[0.; 2]; 2]);
        left.fill(0.0);
        right.fill(0.0);
        let mut pos = 0;
        for event in events {
            let frame = (event.frame as usize).min(left.len());
            if frame > pos {
                self.offset = if left.len() <= audio::MAX_BLOCK {
                    pos
                } else {
                    0
                };
                self.render(&mut left[pos..frame], &mut right[pos..frame]);
                pos = frame;
            }
            self.apply(event.kind);
        }
        if pos < left.len() {
            self.offset = if left.len() <= audio::MAX_BLOCK {
                pos
            } else {
                0
            };
            self.render(&mut left[pos..], &mut right[pos..]);
        }
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}
