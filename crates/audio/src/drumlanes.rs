// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mixing inside a drum instrument: each drum (a *lane*, the key its notes arrive with)
//! has its own buffer, gain, image and level, and either goes into the instrument's own pair or
//! out on a pair of its own ([`crate::Processor::output`], pair 128 + lane), for a mixer strip.
//! The sampled kit and the SoundFont player both mix their drums with it, so the drum bus works
//! the same with either.

use crate::MAX_BLOCK;

/// The first [`crate::Processor::output`] pair of the drums: lane `k` is on pair `128 + k`.
pub const DRUM_PAIR: usize = 128;

/// Per lane: stereo peak and sum of squares of the block just rendered.
pub type DrumLevels = [[[f32; 2]; 2]; 128];

/// The lanes of one drum instrument. Everything is allocated by [`DrumLanes::new`]; the other
/// methods run on the audio thread.
pub struct DrumLanes {
    channels: Vec<[Vec<f32>; 2]>,
    keys: [u8; 128],
    split: u128,
    offset: usize,
    image: [Option<bool>; 128],
    gains: [f32; 128],
    targets: [f32; 128],
    levels: Box<DrumLevels>,
}

impl Default for DrumLanes {
    fn default() -> Self {
        Self::new()
    }
}

impl DrumLanes {
    pub fn new() -> DrumLanes {
        DrumLanes {
            channels: (0..128)
                .map(|_| [vec![0.; MAX_BLOCK], vec![0.; MAX_BLOCK]])
                .collect(),
            keys: std::array::from_fn(|i| i as u8),
            split: 0,
            offset: 0,
            image: [None; 128],
            gains: [1.; 128],
            targets: [1.; 128],
            levels: Box::new([[[0.; 2]; 2]; 128]),
        }
    }

    /// The key that sounds for `lane` (two lanes can play the same sound).
    pub fn key(&self, lane: u8) -> u8 {
        self.keys[usize::from(lane & 127)]
    }

    pub fn set_keys(&mut self, keys: Option<&[u8; 128]>) {
        self.keys = keys
            .copied()
            .unwrap_or_else(|| std::array::from_fn(|i| i as u8));
    }

    /// The lanes that go out on their own pairs, one bit each.
    pub fn set_split(&mut self, mask: u128) {
        self.split = mask;
    }

    /// `Some(true)`: the lane is summed to mono; `None`: as is, but bass drums are mono.
    pub fn set_image(&mut self, image: &[Option<bool>; 128]) {
        self.image = *image;
    }

    /// The gains to reach. Lanes in `ringing` get there without a click; a silent one starts
    /// at its gain.
    pub fn set_gains(&mut self, gains: Option<&[f32; 128]>, ringing: u128) {
        self.targets = gains.copied().unwrap_or([1.; 128]);
        for (k, (gain, target)) in self.gains.iter_mut().zip(&self.targets).enumerate() {
            if ringing & (1 << k) == 0 {
                *gain = *target;
            }
        }
    }

    pub fn target(&self, lane: usize) -> f32 {
        self.targets[lane & 127]
    }

    /// Starts a block of `frames`: silence on the split pairs, levels at zero.
    pub fn begin(&mut self, frames: usize) {
        let mut mask = self.split;
        while mask != 0 {
            let k = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            for c in &mut self.channels[k] {
                c[..frames.min(MAX_BLOCK)].fill(0.);
            }
        }
        self.levels.fill([[0.; 2]; 2]);
        self.offset = 0;
    }

    /// The part of the block that is rendered next starts at frame `pos` of `frames`. (A block
    /// longer than [`MAX_BLOCK`] is rendered in pieces, which all use the buffers' start.)
    pub fn seek(&mut self, pos: usize, frames: usize) {
        self.offset = if frames <= MAX_BLOCK { pos } else { 0 };
    }

    /// The buffers of `lane` for the next `frames` frames. The first use of a lane in a part
    /// (its bit isn't in `active` yet) clears them.
    pub fn buffers(
        &mut self,
        lane: usize,
        frames: usize,
        active: &mut u128,
    ) -> (&mut [f32], &mut [f32]) {
        let k = lane & 127;
        let [l, r] = &mut self.channels[k];
        let range = self.offset..self.offset + frames;
        let (l, r) = (&mut l[range.clone()], &mut r[range]);
        if *active & (1 << k) == 0 {
            *active |= 1 << k;
            l.fill(0.);
            r.fill(0.);
        }
        (l, r)
    }

    /// Mixes the `active` lanes of the part just rendered: gain, image and level, then into
    /// `left` and `right`, or left in the lane's own pair if it is split.
    pub fn mix(&mut self, mut active: u128, left: &mut [f32], right: &mut [f32]) {
        while active != 0 {
            let k = active.trailing_zeros() as usize;
            active &= active - 1;
            let [l, r] = &mut self.channels[k];
            let (l, r) = (&mut l[self.offset..], &mut r[self.offset..]);
            let [peak, power] = &mut self.levels[k];
            let gain = &mut self.gains[k];
            let target = self.targets[k];
            // GM bass drums default to a mono centre. Leave other kit ambience intact.
            let mono = self.image[k].unwrap_or(matches!(self.keys[k], 35 | 36));
            let split = self.split & (1u128 << k) != 0;
            for i in 0..left.len() {
                *gain += (target - *gain).clamp(-1. / 512., 1. / 512.);
                let (a, b) = if mono {
                    let mid = (l[i] + r[i]) * 0.5;
                    (mid, mid)
                } else {
                    (l[i], r[i])
                };
                let x = a * *gain;
                let y = b * *gain;
                if split {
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

    /// The pair of a split lane ([`DRUM_PAIR`]).
    pub fn output(&self, pair: usize) -> Option<(&[f32], &[f32])> {
        let k = pair.checked_sub(DRUM_PAIR)?;
        let [l, r] = self.channels.get(k)?;
        (self.split & (1u128 << k) != 0).then_some((l, r))
    }

    pub fn levels(&self) -> &DrumLevels {
        &self.levels
    }
}
