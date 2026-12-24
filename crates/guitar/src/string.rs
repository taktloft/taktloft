// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! One string: a single-delay-loop waveguide (extended Karplus–Strong).
//!
//! A plucked string doesn't swing as one sine-shaped arc: released from the pick, it moves
//! as two corners ("kinks") that run in opposite directions, reflect at bridge and fret and
//! meet again, so its shape is always made of straight lines (a triangle or trapezoid,
//! Helmholtz motion). That is d'Alembert's solution of the wave equation: two waves travelling
//! in opposite directions. A waveguide computes exactly this: its loop is one round trip of
//! the travelling wave (here its slope, i.e. velocity), so the kinks are steps in the loop
//! that circulate once per period. [`StringVoice::shape`] rebuilds the string's shape from
//! the loop; the tests compare it with the ideal plucked string.
//!
//! The loop is a delay line of one period, read with Lagrange interpolation so its length can
//! change smoothly (bends, slides, vibrato), followed by a loss filter (frequency-dependent
//! decay) and a dispersion allpass cascade (inharmonicity of a stiff string, [`dispersion`]). A pluck adds a short
//! excitation into the loop: a pulse whose width is the pick's distance from the bridge
//! (this gives the comb-shaped spectrum of a plucked string), rounded by the width of the
//! pick's contact, which varies a little from stroke to stroke, plus a little noise. The
//! output is taken like a magnetic pickup sees it: the loop signal minus a copy delayed by
//! the pickup's distance from the bridge; on an acoustic guitar it is the loop signal itself,
//! the string's slope at the bridge, i.e. the force that drives the body.
//!
//! Two of the player's hands act on the loop: a palm near the bridge (palm mute) is a
//! lowpass shelf that stops the upper partials and leaves the body; a finger touching a node
//! for a moment (harmonic) is a comb that keeps only the partials with a node there.

use std::f64::consts::PI;

use crate::dispersion::{self, Dispersion, MAX_SECTIONS, Section};
use crate::dsp::{
    DelayLine, Loss, LossFilter, Rng, lagrange_gain, loss_coefficients, pitch_to_hz, shelf_loss,
};
use crate::{Attack, Mute, Touch};

/// Samples between control updates (pitch, loss filter).
pub const CONTROL: usize = 16;

/// Frets with a precomputed dispersion filter; higher pitches use the last one.
const FRETS: usize = 49;

/// Physical description of one string.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StringSpec {
    /// MIDI pitch of the open string (capo included).
    pub open_pitch: f64,
    /// Scale length in metres.
    pub scale: f64,
    /// Inharmonicity coefficient of the open string; it grows with 1/length².
    pub inharmonicity: f64,
    /// Decay to −60 dB of the fundamental at the open string's pitch, in seconds; higher
    /// notes decay faster (∝ f^−0.6).
    pub t60: f64,
    /// Decay at [`StringSpec::f_high`], in seconds (wound strings lose their highs sooner).
    pub t60_high: f64,
    /// The frequency `t60_high` is given at (Hz).
    pub f_high: f64,
    /// Where the loss filter's shelf turns (Hz): from about there up the partials all decay
    /// in about `t60_high` ([`crate::dsp::shelf_loss`]), as on a real guitar. 0: a one-pole
    /// lowpass, whose decay keeps shortening above `f_high` (the bass).
    pub loss_corner: f64,
    /// Where the string is plucked, in metres from the bridge.
    pub pluck_position: f64,
    /// The two coils of the pickup (equal for a single coil), in metres from the bridge.
    pub pickup_positions: [f64; 2],
    /// An acoustic guitar's string has no pickup: the output is the force it pulls the
    /// bridge with (its slope there), which drives the body (#344, [`crate::body`]).
    pub bridge_output: bool,
    /// Fingers play with the nails as well as the flesh (classical guitar): a narrower,
    /// brighter contact with a little click.
    pub nails: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Damping {
    Ringing,
    Palm,
    Released,
    Dead,
}

pub struct StringVoice {
    spec: StringSpec,
    fs: f64,
    line: DelayLine,
    loss: LossFilter,
    dispersion: Dispersion,
    /// Dispersion filter per fret: how many sections, and the sections.
    dispersion_table: Vec<(usize, [Section; MAX_SECTIONS])>,
    excitation: Vec<f32>,
    excitation_len: usize,
    excitation_pos: usize,
    rng: Rng,

    /// Fretted pitch (no bend, vibrato or harmonic).
    fret_pitch: f64,
    /// Semitones added for a harmonic (12·log2 n).
    harmonic_offset: f64,
    /// Pitch the glide or step is heading to (fretted, with bend).
    target: f64,
    /// Current smoothed pitch (fretted, with bend; no vibrato or harmonic).
    pitch: f64,
    glide: Option<Glide>,
    vibrato_depth: f64,
    vibrato_rate: f64,
    vibrato_phase: f64,
    vibrato_fade: f64,

    swell: Option<Swell>,
    /// What the vibration is multiplied with each time round the loop, for a swell.
    swell_gain: f32,

    damping: Damping,
    /// Pitch and damping the loss filter was computed for.
    loss_for: Option<(f64, Damping)>,
    loss_coefficients: Loss,
    /// Which fret's dispersion filter is in use.
    dispersion_fret: usize,

    /// Current and per-sample change of the loop delay.
    delay: f32,
    delay_step: f32,
    /// Pickup comb delays.
    pickup: [f32; 2],
    /// Samples of the old vibration still to be damped by the pick touching the string.
    contact_left: usize,
    contact_pos: usize,
    contact_ramp: usize,
    contact_floor: f32,
    /// How firmly the palm presses for the current palm mute (0–1).
    palm_pressure: f64,
    /// The palm resting near the bridge (palm mute): a lowpass shelf in the loop.
    palm_pole: f32,
    palm_mix: f32,
    palm_state: f32,
    /// Natural or artificial harmonic: which one (1 = none) and how long the finger still
    /// touches the node, in samples.
    touch_n: u8,
    touch_left: usize,

    active: bool,
    quiet_blocks: u32,
    control_pos: usize,
}

#[derive(Clone, Copy, Debug)]
struct Glide {
    from: f64,
    to: f64,
    frames: u32,
    done: u32,
    stepped: bool,
}

/// A held note getting louder or softer under a hairpin ([`crate::Action::Swell`]).
#[derive(Clone, Copy, Debug)]
struct Swell {
    /// Velocities.
    from: f64,
    to: f64,
    frames: u32,
    done: u32,
}

impl Swell {
    fn velocity(&self) -> f64 {
        self.from + (self.to - self.from) * f64::from(self.done) / f64::from(self.frames)
    }
}

/// How loud a velocity is: a pluck's amplitude is the velocity to this power (+5.8 dB from *p*
/// to *f*). A swell follows the same rule, so it ends where the next pluck starts.
const VELOCITY_POWER: f64 = 1.3;

/// The least and most a swell may multiply the vibration with in one period.
const SWELL_PER_ROUND: (f64, f64) = (0.7, 1.3);

/// Pitch smoothing time constant (fret steps of a slide, hammer-ons).
const SMOOTH_SECONDS: f64 = 0.0015;

/// Where the palm rests for a palm mute, metres from the bridge.
const PALM_POSITION: f64 = 0.03;
/// Share of the treble the palm takes per period (a shelf: the treble keeps 1 − this).
const PALM_MIX: f64 = 0.42;

/// How long the finger touches the node for a harmonic, and how much of the string it
/// reaches per period.
const TOUCH_SECONDS: f64 = 0.04;
const TOUCH_MIX: f32 = 0.7;

impl StringVoice {
    pub fn new(spec: StringSpec, fs: f64, seed: u32) -> StringVoice {
        // Longest period: the open string dropped by an octave (whammy, detuning), at least
        // 20 Hz.
        let lowest = pitch_to_hz(spec.open_pitch - 12.0).max(20.0);
        let line = DelayLine::new((fs / lowest).ceil() as usize + 8);
        let dispersion_table = (0..FRETS)
            .map(|fret| {
                let pitch = spec.open_pitch + fret as f64;
                let f0 = pitch_to_hz(pitch);
                let b = spec.inharmonicity * (2.0 * fret as f64 / 12.0).exp2();
                let mut sections = [(0.0, 0.0); MAX_SECTIONS];
                // The delay line keeps at least a third of the period.
                let n = dispersion::design(f0, b, fs, 0.65 * fs / f0, &mut sections);
                (n, sections)
            })
            .collect();
        let excitation = vec![0.0; (fs * 0.08) as usize];
        StringVoice {
            spec,
            fs,
            line,
            loss: LossFilter::default(),
            dispersion: Dispersion::default(),
            dispersion_table,
            excitation,
            excitation_len: 0,
            excitation_pos: 0,
            rng: Rng::new(seed),
            fret_pitch: spec.open_pitch,
            harmonic_offset: 0.0,
            target: spec.open_pitch,
            pitch: spec.open_pitch,
            glide: None,
            vibrato_depth: 0.0,
            vibrato_rate: 0.0,
            vibrato_phase: 0.0,
            vibrato_fade: 0.0,
            swell: None,
            swell_gain: 1.0,
            damping: Damping::Ringing,
            loss_for: None,
            loss_coefficients: Loss::default(),
            dispersion_fret: 0,
            delay: 2.0,
            delay_step: 0.0,
            pickup: [1.0; 2],
            contact_left: 0,
            contact_pos: 0,
            contact_ramp: 1,
            contact_floor: 0.0,
            palm_pressure: 0.5,
            palm_pole: 0.0,
            palm_mix: 0.0,
            palm_state: 0.0,
            touch_n: 1,
            touch_left: 0,
            active: false,
            quiet_blocks: 0,
            control_pos: 0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Sounding pitch now (with bend, vibrato and harmonic), for tests.
    pub fn sounding_pitch(&self) -> f64 {
        self.pitch + self.harmonic_offset + self.vibrato_offset()
    }

    /// A new note: the pick (or finger) stops what the string was doing and excites it.
    #[allow(clippy::too_many_arguments)]
    pub fn pluck(
        &mut self,
        pitch: f64,
        velocity: f32,
        attack: Attack,
        mute: Mute,
        harmonic: u8,
        upstroke: bool,
        touch: Touch,
    ) {
        let was_active = self.active;
        self.fret_pitch = pitch;
        self.harmonic_offset = 12.0 * f64::from(harmonic.max(1)).log2();
        // A harmonic: the string is plucked as usual while a finger touches it at a node for
        // a moment (`render`).
        self.touch_n = harmonic.max(1);
        self.touch_left = if harmonic > 1 {
            (TOUCH_SECONDS * self.fs) as usize
        } else {
            0
        };
        self.target = pitch;
        self.pitch = pitch;
        self.glide = None;
        self.vibrato_depth = 0.0;
        self.vibrato_fade = 0.0;
        self.stop_swell();
        self.damping = match mute {
            Mute::Open => Damping::Ringing,
            Mute::Palm => Damping::Palm,
            Mute::Dead => Damping::Dead,
        };
        self.palm_pressure = f64::from(touch.palm_pressure.clamp(0.0, 1.0));
        (self.palm_pole, self.palm_mix) = if mute == Mute::Palm {
            self.palm_filter(touch)
        } else {
            (0.0, 0.0)
        };
        self.palm_state = 0.0;
        // The loss filter depends on the palm's pressure, which may differ from the last note.
        self.loss_for = None;
        self.retune_now();
        if was_active {
            // The pick touches the string before releasing it: the old vibration mostly
            // stops. Damp what is read during the next period, which is all of it, but none
            // of the new excitation (it comes round only after a period).
            self.contact_left = (self.delay as usize).saturating_sub(4);
            self.contact_pos = 0;
            self.contact_ramp = ((0.001 * self.fs) as usize).clamp(1, self.contact_left.max(1));
            // A pick that digs in deeper rests on the string longer and stops more of it.
            let depth = touch.depth.clamp(0.0, 1.0);
            self.contact_floor = match attack {
                Attack::Pick | Attack::Finger => 0.12 * (1.5 - depth),
                _ => 0.3,
            };
        } else {
            self.line.clear();
            self.loss.reset();
            self.dispersion.reset();
        }
        self.excite(velocity, attack, mute, upstroke, touch);
        self.active = true;
        self.quiet_blocks = 0;
    }

    /// A new pitch without picking: hammer-on, pull-off, the end of a legato slide.
    pub fn legato(&mut self, pitch: f64, velocity: f32, attack: Attack) {
        if !self.active {
            let touch = Touch::default();
            self.pluck(
                pitch,
                velocity * 0.5,
                Attack::Tap,
                Mute::Open,
                1,
                false,
                touch,
            );
            return;
        }
        self.fret_pitch = pitch;
        self.target = pitch;
        self.glide = None;
        self.vibrato_depth = 0.0;
        self.stop_swell();
        self.damping = Damping::Ringing;
        self.palm_mix = 0.0;
        self.touch_left = 0;
        let level = match attack {
            Attack::Hammer => 0.3,
            Attack::Pull => 0.35,
            Attack::Tap => 0.5,
            _ => 0.0,
        };
        if level > 0.0 {
            // The finger hitting (or leaving) the string adds a small pluck at the new
            // length; computed when the pitch has arrived.
            self.retune_target_period();
            self.excite(
                velocity * level,
                attack,
                Mute::Open,
                false,
                Touch::default(),
            );
        }
    }

    /// Moves the pitch (fretted + bend) to `to` over `frames`; `stepped` moves fret by fret.
    pub fn glide(&mut self, to: f64, frames: u32, stepped: bool) {
        self.glide = Some(Glide {
            from: self.target,
            to,
            frames: frames.max(1),
            done: 0,
            stepped,
        });
    }

    pub fn vibrato(&mut self, depth: f64, rate: f64) {
        if depth > 0.0 && self.vibrato_depth == 0.0 {
            self.vibrato_phase = 0.0;
            self.vibrato_fade = 0.0;
        }
        self.vibrato_depth = depth;
        self.vibrato_rate = rate;
    }

    /// The fretting hand lets go: the note dies within a fraction of a second.
    pub fn release(&mut self) {
        if self.damping != Damping::Dead {
            self.damping = Damping::Released;
        }
        self.vibrato_depth = 0.0;
        self.stop_swell();
    }

    /// A hairpin over the sounding note: the vibration itself grows or dies away, as if
    /// energy were put into it or taken, so nothing jumps when the next note is struck.
    pub fn swell(&mut self, from: f32, to: f32, frames: u32) {
        let velocity = |v: f32| f64::from(v.clamp(0.01, 1.0));
        self.swell = Some(Swell {
            from: velocity(from),
            to: velocity(to),
            frames: frames.max(1),
            done: 0,
        });
    }

    fn stop_swell(&mut self) {
        self.swell = None;
        self.swell_gain = 1.0;
    }

    /// Adds this string's output to `out`.
    pub fn render(&mut self, out: &mut [f32]) {
        if !self.active {
            return;
        }
        let mut peak = 0.0f32;
        for sample in out.iter_mut() {
            if self.control_pos == 0 {
                self.control();
            }
            self.control_pos = (self.control_pos + 1) % CONTROL;

            let mut read = self.line.read_lagrange(self.delay);
            if self.touch_left > 0 {
                // A finger lightly touching the string at 1/n of its length: only partials
                // with a node there pass. The average of the loop at n equal shifts of a
                // period keeps exactly the multiples of n·f0 (a "ripple filter" in the loop;
                // Pakarinen's damper at the node, knowledge/string-synthesis-research.md).
                let n = usize::from(self.touch_n);
                let step = self.delay / n as f32;
                let mut sum = read;
                for k in 1..n {
                    sum += self.line.read_linear(self.delay - step * k as f32);
                }
                read += TOUCH_MIX * (sum / n as f32 - read);
                self.touch_left -= 1;
            }
            self.delay += self.delay_step;
            let mut y = self.dispersion.process(self.loss.process(read));
            if self.palm_mix > 0.0 {
                self.palm_state = y + self.palm_pole * (self.palm_state - y);
                y += self.palm_mix * (self.palm_state - y);
            }
            if self.contact_left > 0 {
                let ramp = 1.0 - (self.contact_pos as f32 / self.contact_ramp as f32).min(1.0);
                y *= self.contact_floor + (1.0 - self.contact_floor) * ramp;
                self.contact_pos += 1;
                self.contact_left -= 1;
            }
            y *= self.swell_gain;
            if self.excitation_pos < self.excitation_len {
                y += self.excitation[self.excitation_pos];
                self.excitation_pos += 1;
            }
            self.line.push(y);
            let pickup = 0.5
                * (self.line.read_linear(self.pickup[0]) + self.line.read_linear(self.pickup[1]));
            let v = if self.spec.bridge_output {
                y
            } else {
                y - pickup
            };
            peak = peak.max(v.abs());
            *sample += v;
        }
        // Stop processing a string that has died away.
        if peak < 1e-5 && self.excitation_pos >= self.excitation_len {
            self.quiet_blocks += 1;
            if self.quiet_blocks as usize * out.len() > (0.05 * self.fs) as usize {
                self.active = false;
            }
        } else {
            self.quiet_blocks = 0;
        }
    }

    /// The string's displacement at `points` evenly spaced places from the bridge (first) to
    /// the fret (last), up to a scale. For checks and plots; it allocates.
    ///
    /// The loop holds the last round trip of the travelling slope wave, `u[m]` being the
    /// sample `m` steps ago. With the wave reflected (inverted) at both ends, the displacement
    /// at the place a wave needs `k` samples to reach from the bridge is
    /// `y = −Σ u[j]` for `k ≤ j < N − k`, N being one period: zero at both ends when the
    /// loop carries no net slope, which a fixed string can't. The sign is chosen so that the
    /// string first moves the way the pick pulled it (positive for a downstroke).
    pub fn shape(&self, points: usize) -> Vec<f32> {
        let period = self.fs / pitch_to_hz(self.sounding_pitch());
        let n = (period.round() as usize).clamp(2, self.line.capacity() - 4);
        let mut prefix = Vec::with_capacity(n + 1);
        let mut sum = 0.0f64;
        prefix.push(0.0);
        for m in 0..n {
            sum += f64::from(self.line.read_linear(m as f32 + 1.0));
            prefix.push(sum);
        }
        let at = |k: f64| {
            let k = k.clamp(0.0, n as f64);
            let i = (k.floor() as usize).min(n - 1);
            let t = k - i as f64;
            prefix[i] + t * (prefix[i + 1] - prefix[i])
        };
        (0..points)
            .map(|p| {
                let k = p as f64 / (points.max(2) - 1) as f64 * n as f64 / 2.0;
                (at(k) - at(n as f64 - k)) as f32
            })
            .collect()
    }

    fn vibrato_offset(&self) -> f64 {
        // Finger vibrato only bends up from the note.
        self.vibrato_depth * self.vibrato_fade * (0.5 - 0.5 * self.vibrato_phase.cos())
    }

    /// Advances glide and vibrato by one control period and sets the loop delay so the loop
    /// reaches its new length at the end of the period.
    fn control(&mut self) {
        let dt = CONTROL as f64 / self.fs;
        if let Some(g) = &mut self.glide {
            g.done = (g.done + CONTROL as u32).min(g.frames);
            let t = f64::from(g.done) / f64::from(g.frames);
            let linear = g.from + (g.to - g.from) * t;
            self.target = if g.stepped && g.done < g.frames {
                // Fret by fret: the pitch moves in semitones, as a finger crosses frets.
                g.from + (linear - g.from).trunc()
            } else {
                linear
            };
            if g.done >= g.frames {
                self.target = g.to;
                self.glide = None;
            }
        }
        let smooth = 1.0 - (-dt / SMOOTH_SECONDS).exp();
        self.pitch += (self.target - self.pitch) * smooth;
        if self.vibrato_depth > 0.0 {
            self.vibrato_phase += 2.0 * PI * self.vibrato_rate * dt;
            self.vibrato_fade = (self.vibrato_fade + dt / 0.15).min(1.0);
        }
        let pitch = self.pitch + self.vibrato_offset();
        if let Some(swell) = &mut self.swell {
            let before = swell.velocity();
            swell.done = (swell.done + CONTROL as u32).min(swell.frames);
            let change = (swell.velocity() / before).powf(VELOCITY_POWER);
            // The vibration goes round the loop once per period and gets its share of the change
            // each time. A swell shorter than a few periods doesn't get all the way.
            let rounds = dt * pitch_to_hz(pitch);
            let (least, most) = SWELL_PER_ROUND;
            self.swell_gain = change.powf(1.0 / rounds).clamp(least, most) as f32;
            if before == swell.velocity() {
                self.stop_swell();
            }
        }
        let new_delay = self.loop_delay(pitch);
        self.delay_step = (new_delay - self.delay) / CONTROL as f32;
    }

    /// Jumps the loop straight to the current target (no smoothing), for a new pluck.
    fn retune_now(&mut self) {
        self.pitch = self.target;
        self.delay = self.loop_delay(self.pitch);
        self.delay_step = 0.0;
        self.control_pos = 1;
    }

    /// Recomputes the pickup comb for the target pitch (the loop follows smoothly).
    fn retune_target_period(&mut self) {
        let f0 = pitch_to_hz(self.target);
        self.set_pickup(self.fs / f0);
    }

    /// Loop delay for a sounding `pitch`: one period minus the delay of the filters at its
    /// frequency. Updates the loss filter and pickup when needed.
    fn loop_delay(&mut self, pitch: f64) -> f32 {
        let f0 = pitch_to_hz(pitch).min(0.2 * self.fs);
        let stale = self
            .loss_for
            .is_none_or(|(p, d)| (pitch - p).abs() > 0.25 || d != self.damping);
        if stale {
            let fret = (self.fret_pitch - self.spec.open_pitch)
                .round()
                .clamp(0.0, (FRETS - 1) as f64);
            self.dispersion_fret = fret as usize;
            let (n, sections) = &self.dispersion_table[self.dispersion_fret];
            self.dispersion.set(&sections[..*n]);
            let loss = |interpolation: f64, voice: &StringVoice| {
                loss_for(
                    &voice.spec,
                    f0,
                    voice.damping,
                    voice.palm_pressure,
                    interpolation,
                    voice.fs,
                )
            };
            self.loss_coefficients = loss(1.0, self);
            // The top treble would otherwise die by the interpolator's loss (`lagrange_gain`),
            // not by the string's: make up for it where the decay is given. The bass's treble
            // decay was tuned by ear with that loss in (ADR 0005), so it keeps it.
            if (self.spec.bridge_output || self.spec.loss_corner > 0.0)
                && self.damping == Damping::Ringing
            {
                let fraction = f64::from(self.delay_for(f0)).fract();
                let w_high = 2.0 * PI * self.spec.f_high.min(0.45 * self.fs) / self.fs;
                self.loss_coefficients = loss(lagrange_gain(fraction, w_high), self);
            }
            self.loss.set(self.loss_coefficients);
            self.loss_for = Some((pitch, self.damping));
        }
        self.set_pickup(self.fs / f0);
        self.delay_for(f0)
    }

    /// The delay line's length for a loop at `f0`: one period minus the filters' delay.
    fn delay_for(&self, f0: f64) -> f32 {
        let period = self.fs / f0;
        let w = 2.0 * PI * f0 / self.fs;
        let (n, sections) = &self.dispersion_table[self.dispersion_fret];
        let mut filters =
            self.loss_coefficients.phase_delay(w) + dispersion::phase_delay(&sections[..*n], w);
        if self.palm_mix > 0.0 {
            filters += palm_phase_delay(f64::from(self.palm_pole), f64::from(self.palm_mix), w);
        }
        ((period - filters) as f32).clamp(3.0, self.line.capacity() as f32 - 4.0)
    }

    /// The palm rests on the string a few centimetres from the bridge. A damper there barely
    /// touches the low partials, which hardly move so close to the end, and stops the ones
    /// with an antinode near it: modal damping grows with sin²(nπx/L), steeply up to about
    /// c/(8x) and level above (knowledge/string-synthesis-research.md). In the loop: a
    /// lowpass shelf at that corner whose treble loses a fixed share per period.
    ///
    /// Where the palm rests and how firmly vary from stroke to stroke (`touch`): nearer the
    /// neck the shelf starts lower (more of the body is muted), a firmer palm takes more.
    fn palm_filter(&self, touch: Touch) -> (f32, f32) {
        let wave_speed = 2.0 * self.spec.scale * pitch_to_hz(self.spec.open_pitch);
        let position = PALM_POSITION * f64::from(touch.palm_position.clamp(0.5, 2.0));
        let corner = wave_speed / (8.0 * position);
        let pole = (-2.0 * PI * corner / self.fs).exp();
        let mix = PALM_MIX * (0.6 + 0.8 * self.palm_pressure);
        (pole as f32, mix.min(0.8) as f32)
    }

    /// The pickup sees the string at its distance from the bridge: a comb with a delay of
    /// that distance's share of the period (the wave travels there and back).
    fn set_pickup(&mut self, period: f64) {
        let length = self.vibrating_length();
        for (delay, position) in self.pickup.iter_mut().zip(self.spec.pickup_positions) {
            let share = (position / length).clamp(0.01, 0.5);
            *delay = (share * period + 1.0) as f32;
        }
    }

    /// Length of string between fret and bridge.
    fn vibrating_length(&self) -> f64 {
        self.spec.scale * (-(self.fret_pitch - self.spec.open_pitch).max(0.0) / 12.0).exp2()
    }

    /// Writes the excitation for a pluck into the buffer, to be added to the loop.
    ///
    /// The pick pulls the string aside at its position and lets go: a triangle with its apex
    /// at the pick. In the loop (the slope wave of one round trip) that triangle is a step
    /// up for the stretch between bridge and pick (its share of the period) and down for the
    /// rest, with no net slope, so the string's ends stay put. A pick or finger touches a
    /// stretch of the string, not a point, which rounds the triangle's corner: a lowpass.
    fn excite(&mut self, velocity: f32, attack: Attack, mute: Mute, upstroke: bool, touch: Touch) {
        let velocity = f64::from(velocity.clamp(0.0, 1.0));
        let fretted_period = self.fs / pitch_to_hz(self.fret_pitch);
        let length = self.vibrating_length();
        // A palm mute doesn't move the pick: the palm damps the string near the bridge (the
        // palm damping), the pick strikes where it always does. Where exactly, and how, varies
        // from stroke to stroke (`touch`, chosen by the player, i.e. the score compiler).
        let position = self.spec.pluck_position * f64::from(touch.position.clamp(0.3, 3.0));
        // A pick turned away from square slides off the string more gradually (a wider
        // contact, a darker and slightly softer attack) and scrapes along it; one that digs in
        // deeper is pushed further before it lets go (louder) and lets go more abruptly
        // (brighter). Both are relative to an average stroke, which keeps the calibration of
        // ADR 0005.
        let turn = f64::from(touch.angle.clamp(0.0, 45.0)).to_radians().sin();
        let average_turn = 10f64.to_radians().sin();
        let depth = f64::from(touch.depth.clamp(0.0, 1.0));
        let width_factor = (1.2 - 0.4 * depth) * (1.0 + 0.8 * turn) / (1.0 + 0.8 * average_turn);
        let level_factor = (0.75 + 0.5 * depth) * (1.0 - 0.25 * turn) / (1.0 - 0.25 * average_turn);
        let scrape_factor = (1.0 + 3.0 * turn) / (1.0 + 3.0 * average_turn);
        // The contact as a lowpass relative to the note's own fundamental, at
        // f0 / (π · contact width as a share of the length). Harder strokes are narrower.
        let f0 = self.fs / fretted_period;
        let contact = |share: f64| (f0 / (PI * share)).clamp(300.0, 8000.0);
        let (cutoff, noise, level) = match attack {
            Attack::Pick => (
                contact((0.06 - 0.035 * velocity) * width_factor),
                0.06 * scrape_factor,
                level_factor,
            ),
            // A nail is narrow and hard, and clicks a little as the string leaves it; the
            // flesh before it rounds the stroke less than a bare fingertip does.
            Attack::Finger if self.spec.nails => (
                contact((0.045 - 0.015 * velocity) * width_factor),
                0.03,
                1.3 * level_factor,
            ),
            // A fingertip is wide and soft: the string rolls off it slowly.
            Attack::Finger => (
                contact((0.08 - 0.02 * velocity) * width_factor),
                0.01,
                1.4 * level_factor,
            ),
            Attack::Tap => (1500.0 + 2000.0 * velocity, 0.02, 0.7),
            Attack::Hammer | Attack::Pull => (1500.0 + 2500.0 * velocity, 0.0, 1.0),
            Attack::Slide => (2000.0, 0.0, 0.0),
        };
        let (cutoff, noise) = match mute {
            Mute::Palm => (cutoff * 0.6, noise),
            Mute::Dead => (cutoff * 0.8, 0.5),
            Mute::Open => (cutoff, noise),
        };
        // A harmonic gets the same pluck: the finger at the node does the rest (`touch_n`).
        let width = ((position / length).clamp(0.02, 0.5) * fretted_period).max(1.0);
        // Level: a hard six-string strum peaks around −10 dBFS, a single note around −18 dBFS,
        // as a humbucker into an interface whose 0 dBFS is +12 dBu (amp::DI_DBU_AT_0_DBFS).
        // An upstroke catches the string a little more lightly than a downstroke, and pulls
        // it the other way.
        let stroke = if upstroke { 0.9 } else { 1.0 };
        let amplitude = (0.095 * velocity.powf(VELOCITY_POWER) * level * stroke) as f32;
        let sign = if upstroke { -1.0 } else { 1.0 };
        let pole = (-2.0 * PI * cutoff.min(0.45 * self.fs) / self.fs).exp() as f32;
        // One period: the whole round trip of the released shape.
        let len = (fretted_period.round() as usize).clamp(1, self.excitation.len());
        let noise_decay = (-1.0 / (0.0015 * self.fs)) as f32;
        let mut smoothed = 0.0f32;
        let mut previous_noise = 0.0f32;
        let mut sum = 0.0f32;
        for (i, slot) in self.excitation[..len].iter_mut().enumerate() {
            let pulse = if (i as f64) < width { amplitude } else { 0.0 };
            smoothed = pulse + pole * (smoothed - pulse);
            let white = self.rng.bipolar();
            // Pick scrape: high-passed noise that dies in a millisecond or two.
            let scrape = (white - previous_noise) * 0.5 * (noise_decay * i as f32).exp();
            previous_noise = white;
            *slot = sign * (smoothed + amplitude * noise as f32 * scrape);
            sum += *slot;
        }
        // No net slope: what the stretch from the bridge to the pick rises, the rest falls.
        let mean = sum / len as f32;
        for slot in &mut self.excitation[..len] {
            *slot -= mean;
        }
        self.excitation_len = len;
        self.excitation_pos = 0;
    }
}

/// Phase delay in samples at `w` (rad/sample) of the palm shelf
/// `(1 − mix) + mix · (1 − pole) / (1 − pole·z⁻¹)`.
fn palm_phase_delay(pole: f64, mix: f64, w: f64) -> f64 {
    let (dr, di) = (1.0 - pole * w.cos(), pole * w.sin());
    let den = dr * dr + di * di;
    let (lr, li) = ((1.0 - pole) * dr / den, -(1.0 - pole) * di / den);
    let (hr, hi) = (1.0 - mix + mix * lr, mix * li);
    -hi.atan2(hr) / w
}

/// Loss filter for a loop at `f0` with the given damping (the shelf of
/// [`StringSpec::loss_corner`] while it rings);
/// `palm_pressure` (0–1) sets how quickly a palm-muted string dies: 4 s for the fundamental
/// at an average pressure.
fn loss_for(
    spec: &StringSpec,
    f0: f64,
    damping: Damping,
    palm_pressure: f64,
    interpolation: f64,
    fs: f64,
) -> Loss {
    let open = pitch_to_hz(spec.open_pitch);
    let (t60, t60_high, f_high) = match damping {
        Damping::Ringing => (
            (spec.t60 * (open / f0).powf(0.6)).max(0.3),
            spec.t60_high,
            spec.f_high,
        ),
        Damping::Palm => {
            let firm = 1.5 - palm_pressure.clamp(0.0, 1.0);
            (4.0 * firm, 0.4 * firm, 4000.0)
        }
        Damping::Released => (0.08, 0.02, 4000.0),
        Damping::Dead => (0.025, 0.008, 4000.0),
    };
    if damping == Damping::Ringing && spec.loss_corner > 0.0 {
        return shelf_loss(
            f0,
            t60,
            spec.loss_corner,
            t60_high,
            f_high,
            interpolation,
            fs,
        );
    }
    Loss::lowpass(loss_coefficients(
        f0,
        t60,
        f_high,
        t60_high,
        interpolation,
        fs,
    ))
}
