// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! One voice: a sample played at a pitch with an envelope, mixed into a stereo block.
//!
//! Nothing here allocates. The envelope is a chain of stages; in each the gain follows
//! `level = level * mul + add` per frame, so a stage is a few numbers and the mixing loop is
//! the same for all of them.

use crate::Region;
use crate::decode::{PAD_FRONT, Sample};

/// Fade of a voice that is switched off fast (6 ms) and of one that is stolen by a
/// polyphony limit.
pub(crate) const FAST_FADE: f32 = 0.006;
/// Fade of every voice on `AllNotesOff` (30 ms).
pub(crate) const KILL_FADE: f32 = 0.030;
/// 1.0 in the fixed-point positions.
const ONE: u64 = 1 << 32;
/// -90 dB: a releasing voice below this is over.
const FLOOR: f32 = 3.162_277_7e-5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Attack,
    Hold,
    Decay,
    Sustain,
    /// Exponential release (-90 dB over `ampeg_release`).
    Release,
    /// Linear fade to silence.
    Fade,
}

/// How a voice is ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Release {
    /// The region's `ampeg_release`.
    Normal,
    Fast,
    Kill,
}

#[derive(Clone, Copy)]
pub(crate) struct Voice {
    pub active: bool,
    pub releasing: bool,
    pub one_shot: bool,
    pub region: u32,
    pub sample: u32,
    pub key: u8,
    pub group: u32,
    pub off_by: u32,
    pub off_fast: bool,
    /// Counts up with every note started, to find the oldest voice.
    pub age: u64,
    /// Position, end and step in frames, as fixed point with 32 fractional bits.
    pos: u64,
    end: u64,
    step: u64,
    copy: bool,
    gain_l: f32,
    gain_r: f32,
    stage: Stage,
    level: f32,
    mul: f32,
    add: f32,
    left: u32,
}

impl Voice {
    pub const IDLE: Voice = Voice {
        active: false,
        releasing: false,
        one_shot: false,
        region: 0,
        sample: 0,
        key: 0,
        group: 0,
        off_by: 0,
        off_fast: true,
        age: 0,
        pos: 0,
        end: 0,
        step: ONE,
        copy: false,
        gain_l: 0.0,
        gain_r: 0.0,
        stage: Stage::Sustain,
        level: 1.0,
        mul: 1.0,
        add: 0.0,
        left: u32::MAX,
    };

    /// Starts the voice. `velocity` is 1–127.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        region_index: u32,
        region: &Region,
        sample_index: u32,
        sample: &Sample,
        key: u8,
        velocity: u8,
        rate: f32,
        age: u64,
    ) {
        let v = f32::from(velocity) / 127.0;
        let t = region.veltrack;
        let velocity_gain = 1.0 - t + t * v * v;
        let gain = region.gain * velocity_gain / 32768.0;
        let cents = (f64::from(key) - f64::from(region.keycenter)) * f64::from(region.keytrack)
            + f64::from(region.cents);
        let step = (f64::from(sample.rate) / f64::from(rate) * (cents / 1200.0).exp2() * ONE as f64)
            .round()
            .max(1.0) as u64;
        let offset = (region.offset as usize).min(sample.frames);
        let end = if region.end == u32::MAX {
            sample.frames
        } else {
            (region.end as usize + 1).min(sample.frames)
        };

        *self = Voice {
            active: offset < end,
            releasing: false,
            one_shot: region.one_shot,
            region: region_index,
            sample: sample_index,
            key,
            group: region.group,
            off_by: region.off_by,
            off_fast: region.fast_off,
            age,
            pos: (offset as u64) << 32,
            end: (end as u64) << 32,
            step,
            copy: step == ONE,
            gain_l: gain * region.pan_l,
            gain_r: gain * region.pan_r,
            stage: Stage::Sustain,
            level: 0.0,
            mul: 1.0,
            add: 0.0,
            left: u32::MAX,
        };
        self.enter_attack(region, rate);
    }

    fn frames(seconds: f32, rate: f32) -> u32 {
        (seconds * rate).round().clamp(0.0, 1.0e9) as u32
    }

    fn enter_attack(&mut self, region: &Region, rate: f32) {
        let frames = Self::frames(region.attack, rate);
        if frames == 0 {
            self.level = 1.0;
            self.enter_hold(region, rate);
        } else {
            self.stage = Stage::Attack;
            self.level = 0.0;
            self.mul = 1.0;
            self.add = 1.0 / frames as f32;
            self.left = frames;
        }
    }

    fn enter_hold(&mut self, region: &Region, rate: f32) {
        let frames = Self::frames(region.hold, rate);
        if frames == 0 {
            self.enter_decay(region, rate);
        } else {
            self.stage = Stage::Hold;
            self.level = 1.0;
            self.mul = 1.0;
            self.add = 0.0;
            self.left = frames;
        }
    }

    fn enter_decay(&mut self, region: &Region, rate: f32) {
        let target = region.sustain;
        if region.decay <= 0.0 || target >= self.level {
            self.enter_sustain(region);
            return;
        }
        let factor = exp_factor(region.decay, rate);
        let goal = target.max(FLOOR);
        self.stage = Stage::Decay;
        self.mul = factor;
        self.add = 0.0;
        self.left = frames_to_reach(self.level, goal, factor);
    }

    fn enter_sustain(&mut self, region: &Region) {
        self.stage = Stage::Sustain;
        self.level = region.sustain;
        self.mul = 1.0;
        self.add = 0.0;
        self.left = u32::MAX;
        if self.level < FLOOR {
            self.active = false;
        }
    }

    /// Ends the voice by `how`; it does nothing if the voice is already fading at least as fast.
    pub fn release(&mut self, how: Release, region: &Region, rate: f32) {
        if !self.active {
            return;
        }
        let fade = |seconds: f32| Self::frames(seconds, rate).max(1);
        match how {
            Release::Normal if self.stage == Stage::Release || self.stage == Stage::Fade => return,
            Release::Fast if self.stage == Stage::Fade => return,
            Release::Kill if self.stage == Stage::Fade => return,
            _ => {}
        }
        self.releasing = true;
        let normal = how == Release::Normal && region.release > 0.0;
        if normal {
            let factor = exp_factor(region.release, rate);
            self.stage = Stage::Release;
            self.mul = factor;
            self.add = 0.0;
            self.left = frames_to_reach(self.level, FLOOR, factor);
        } else {
            let frames = fade(if how == Release::Kill {
                KILL_FADE
            } else {
                FAST_FADE
            });
            self.stage = Stage::Fade;
            self.mul = 1.0;
            self.add = -self.level / frames as f32;
            self.left = frames;
        }
    }

    /// Mixes the voice into `out_l` and `out_r` (adds to what is there).
    pub fn render(
        &mut self,
        region: &Region,
        sample: &Sample,
        rate: f32,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let total = out_l.len();
        let mut done = 0;
        while done < total && self.active {
            let until_end = if self.pos >= self.end {
                0
            } else {
                (self.end - self.pos).div_ceil(self.step)
            };
            if until_end < 1 {
                self.active = false;
                break;
            }
            let len = (total - done)
                .min(self.left as usize)
                .min(until_end as usize);
            let (l, r) = (&mut out_l[done..done + len], &mut out_r[done..done + len]);
            if sample.channels == 2 {
                mix::<2>(self, &sample.data, l, r);
            } else {
                mix::<1>(self, &sample.data, l, r);
            }
            done += len;
            if self.left != u32::MAX {
                self.left -= len as u32;
                if self.left == 0 {
                    self.next_stage(region, rate);
                }
            }
        }
        if self.active && self.pos >= self.end {
            self.active = false;
        }
    }

    fn next_stage(&mut self, region: &Region, rate: f32) {
        match self.stage {
            Stage::Attack => {
                self.level = 1.0;
                self.enter_hold(region, rate);
            }
            Stage::Hold => self.enter_decay(region, rate),
            Stage::Decay => self.enter_sustain(region),
            Stage::Sustain => {}
            Stage::Release | Stage::Fade => self.active = false,
        }
    }
}

/// The per-frame factor that takes a gain down by 90 dB in `seconds`.
fn exp_factor(seconds: f32, rate: f32) -> f32 {
    10f32.powf(-4.5 / (seconds * rate).max(1.0))
}

/// Frames until a gain falling by `factor` per frame has gone from `from` to `to`.
fn frames_to_reach(from: f32, to: f32, factor: f32) -> u32 {
    if from <= to {
        return 1;
    }
    ((to / from).ln() / factor.ln()).ceil().clamp(1.0, 1.0e9) as u32
}

/// Four-point cubic Hermite (Catmull-Rom) between `y0` and `y1`, `f` in 0..1.
#[inline(always)]
fn hermite(ym: f32, y0: f32, y1: f32, y2: f32, f: f32) -> f32 {
    let c1 = 0.5 * (y1 - ym);
    let c2 = ym - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - ym) + 1.5 * (y0 - y1);
    ((c3 * f + c2) * f + c1) * f + y0
}

/// The mixing loop for `len` frames (as many as the stage and the sample allow).
fn mix<const CH: usize>(v: &mut Voice, data: &[i16], out_l: &mut [f32], out_r: &mut [f32]) {
    let (gl, gr) = (v.gain_l, v.gain_r);
    let (mul, add) = (v.mul, v.add);
    let mut level = v.level;
    let mut pos = v.pos;
    if v.copy {
        let mut i = (pos >> 32) as usize;
        for (l, r) in out_l.iter_mut().zip(out_r.iter_mut()) {
            let at = (i + PAD_FRONT) * CH;
            let (a, b) = (f32::from(data[at]), f32::from(data[at + CH - 1]));
            *l += a * level * gl;
            *r += b * level * gr;
            level = level * mul + add;
            i += 1;
        }
        pos = (i as u64) << 32;
    } else {
        let step = v.step;
        for (l, r) in out_l.iter_mut().zip(out_r.iter_mut()) {
            let i = (pos >> 32) as usize;
            let f = (pos as u32) as f32 * (1.0 / 4_294_967_296.0);
            let at = (i + PAD_FRONT) * CH;
            let s = &data[at - CH..at + 3 * CH];
            let a = hermite(
                f32::from(s[0]),
                f32::from(s[CH]),
                f32::from(s[2 * CH]),
                f32::from(s[3 * CH]),
                f,
            );
            let b = if CH == 2 {
                hermite(
                    f32::from(s[1]),
                    f32::from(s[CH + 1]),
                    f32::from(s[2 * CH + 1]),
                    f32::from(s[3 * CH + 1]),
                    f,
                )
            } else {
                a
            };
            *l += a * level * gl;
            *r += b * level * gr;
            level = level * mul + add;
            pos += step;
        }
    }
    v.pos = pos;
    v.level = level;
}
