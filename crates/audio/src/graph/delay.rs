// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stereo compensation history. Keep history even at zero delay so a live
//! insert or a change to lookahead can tap the previous block immediately.
const HISTORY: usize = 65536;
const MASK: usize = HISTORY - 1;

pub(super) struct Delay {
    samples: Box<[[f32; 2]]>,
    write: usize,
    valid: usize,
}

impl Delay {
    pub fn new() -> Self {
        Self {
            samples: vec![[0.0; 2]; HISTORY].into_boxed_slice(),
            write: 0,
            valid: 0,
        }
    }

    pub fn clear(&mut self) {
        self.valid = 0;
    }

    pub fn align(&mut self, left: &mut [f32], right: &mut [f32], frames: u32) {
        // Bound both memory and work, even for an erroneous u32::MAX report.
        let delay = (frames as usize).min(HISTORY);
        for (l, r) in left.iter_mut().zip(right) {
            let input = [*l, *r];
            if delay != 0 {
                [*l, *r] = if self.valid >= delay {
                    self.samples[self.write.wrapping_sub(delay) & MASK]
                } else {
                    [0.0; 2]
                };
            }
            self.samples[self.write] = input;
            self.write = (self.write + 1) & MASK;
            self.valid = (self.valid + 1).min(HISTORY);
        }
    }
}
