// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built-in amp (plan §12.6, M1 step 8): our own DSP amp and cabinet in four presets,
//! so distorted parts don't play clean while no amp capture may ship.
//!
//! Signal flow of [`BuiltinAmp`], mono, in volts inside the amp:
//!
//! ```text
//! DI ─ ×DI volts ─ upsample ─ [screamer] ─ 12AX7 stages (+ coupling highpass, Miller lowpass)
//!      ─ tone stack (after stage 1, Fender; after the last, Marshall) ─ power amp (presence,
//!      depth, push-pull saturation) ─ downsample ─ DC blocker ─ output gain ─ cabinet
//! ```
//!
//! Everything between upsampling and downsampling runs oversampled (by default 8× for the
//! distorted presets and 4× for the clean ones at 44.1/48 kHz, half that at 88.2/96 kHz), so
//! the distortion's harmonics don't alias audibly. Construction
//! allocates (tables, filters, the cabinet's spectra); [`BuiltinAmp::process`] doesn't, takes
//! no locks and has no data-dependent cost, so it can run inside an `audio::Processor`.
//! Provenance and measurements: ADR 0005, "Built-in amp".

mod cabinet;
mod oversample;
mod select;
mod tonestack;
mod tube;

pub use cabinet::Cabinet;
pub use select::preset_for;

use oversample::{MAX_FACTOR, Oversampler};
use tonestack::{Components, Knobs, ToneStack};
use tube::{GridResistor, Triode, one_pole_coefficient};

use crate::{Convolver, DI_DBU_AT_0_DBFS, DcBlocker, Error, db_to_gain};

/// The cabinet convolution's partition (and latency) in samples.
pub const CABINET_PARTITION: usize = 128;

/// Loudness (LUFS, BS.1770) the presets are calibrated to, on the guitar engine's étude.
pub const PRESET_LOUDNESS: f64 = -23.0;

/// A built-in amp sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Preset {
    /// American clean combo at the edge of breakup (Fender-style tone stack, 1×12).
    Clean,
    /// British vintage stack pushed by an overdrive pedal (Guitar Pro's "Overdrive Guitar").
    Crunch,
    /// British high-gain stack with a screamer in front (Guitar Pro's "Distortion Guitar").
    HighGain,
    /// Classic bass stack, nearly clean (4×10).
    Bass,
}

impl Preset {
    pub const ALL: [Preset; 4] = [
        Preset::Clean,
        Preset::Crunch,
        Preset::HighGain,
        Preset::Bass,
    ];

    /// A stable name for files and settings: `clean`, `crunch`, `high-gain`, `bass`.
    pub fn name(self) -> &'static str {
        match self {
            Preset::Clean => "clean",
            Preset::Crunch => "crunch",
            Preset::HighGain => "high-gain",
            Preset::Bass => "bass",
        }
    }

    pub fn from_name(name: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.name() == name)
    }

    /// The oversampling factor used at `sample_rate` unless told otherwise: enough to keep
    /// aliasing about 55 dB or more below the harmonics of a loud high note (`tonecheck
    /// ampcheck`, ADR 0005), so 8× for the distorted presets and 4× for the clean ones at
    /// 44.1/48 kHz, half that at 88.2/96 kHz and above.
    pub fn oversampling(self, sample_rate: u32) -> usize {
        let distorted = matches!(self, Preset::Crunch | Preset::HighGain);
        match (distorted, sample_rate >= 88_200) {
            (true, false) => 8,
            (true, true) | (false, false) => 4,
            (false, true) => 2,
        }
    }

    fn voicing(self) -> &'static Voicing {
        match self {
            Preset::Clean => &CLEAN,
            Preset::Crunch => &CRUNCH,
            Preset::HighGain => &HIGH_GAIN,
            Preset::Bass => &BASS,
        }
    }

    /// The cabinet this preset plays through.
    pub fn cabinet(self) -> Cabinet {
        self.voicing().cabinet
    }

    /// The preset's own settings of the amp's knobs: what [`Controls`] start from.
    pub fn controls(self) -> Controls {
        let v = self.voicing();
        let dial = |x: f64| (x * 10.0) as f32;
        Controls {
            gain: v.gain_dial,
            volume_db: 0.0,
            bass: dial(v.tone.1.bass),
            middle: dial(v.tone.1.middle),
            treble: dial(v.tone.1.treble),
        }
    }
}

/// How much the Gain knob changes the drive, in dB per step of the dial (0–10).
pub const GAIN_DB_PER_STEP: f32 = 2.4;

/// The lowest and highest Volume (dB).
pub const VOLUME_RANGE: (f32, f32) = (-24.0, 12.0);

/// The amp's knobs as a player sees them. Dials go from 0 to 10, as on an amp.
///
/// - `gain` drives the preamp: each step of the dial is [`GAIN_DB_PER_STEP`] more or less
///   signal into the first stage than the preset's own setting ([`Preset::controls`]).
/// - `volume_db` is the output level, 0 dB being the preset's calibrated level.
/// - `bass`, `middle` and `treble` are the tone stack's own pots (5 = noon).
///
/// At the preset's settings the amp sounds exactly as the preset did before it had knobs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub gain: f32,
    pub volume_db: f32,
    pub bass: f32,
    pub middle: f32,
    pub treble: f32,
}

impl Controls {
    /// The same settings, each within its range (anything not a number becomes the middle).
    pub fn clamped(self) -> Controls {
        let dial = |x: f32| {
            if x.is_finite() {
                x.clamp(0.0, 10.0)
            } else {
                5.0
            }
        };
        Controls {
            gain: dial(self.gain),
            volume_db: if self.volume_db.is_finite() {
                self.volume_db.clamp(VOLUME_RANGE.0, VOLUME_RANGE.1)
            } else {
                0.0
            },
            bass: dial(self.bass),
            middle: dial(self.middle),
            treble: dial(self.treble),
        }
    }

    fn knobs(&self) -> Knobs {
        Knobs {
            bass: f64::from(self.bass) / 10.0,
            middle: f64::from(self.middle) / 10.0,
            treble: f64::from(self.treble) / 10.0,
        }
    }
}

/// A preset's circuit values.
struct Voicing {
    /// Where the Gain dial stands for this preset (0–10).
    gain_dial: f32,
    screamer: Option<ScreamerSettings>,
    stages: &'static [StageSettings],
    tone: (Components, Knobs),
    /// How many preamp stages come before the tone stack.
    tone_after: usize,
    power: PowerSettings,
    /// Output gain (dB): every preset plays the étude at about −23 LUFS (`tonecheck ampcheck`).
    output_db: f32,
    cabinet: Cabinet,
}

struct StageSettings {
    /// Gain (a volume pot or divider) in front of the stage.
    gain: f32,
    ri: GridResistor,
    /// Cathode resistor (Ω) and the corner of its bypass capacitor (Hz).
    rk: f64,
    bypass_hz: f64,
    /// Coupling capacitor (highpass) and Miller capacitance (lowpass) after the stage (Hz).
    highpass_hz: f64,
    lowpass_hz: f64,
}

/// A Tube Screamer-like pedal: the part above 720 Hz is amplified and clipped by diodes and
/// added to the dry signal, then a lowpass (tone) and a level.
struct ScreamerSettings {
    /// Drive pot, 0–1.
    drive: f64,
    tone_hz: f64,
    level: f32,
}

struct PowerSettings {
    /// Volts at the power stage's input that reach its saturation knee.
    knee_volts: f32,
    /// Asymmetry of the push-pull pair (even harmonics), 0 = symmetric.
    bias: f32,
    /// Presence: a treble shelf (dB) above `presence_hz`, as the negative feedback's
    /// presence control gives.
    presence_db: f32,
    presence_hz: f64,
    /// Depth: a bass shelf (dB) below `depth_hz` (the speaker's resonance through the
    /// feedback loop).
    depth_db: f32,
    depth_hz: f64,
}

const fn stage(
    gain: f32,
    ri: GridResistor,
    rk: f64,
    bypass_hz: f64,
    highpass_hz: f64,
    lowpass_hz: f64,
) -> StageSettings {
    StageSettings {
        gain,
        ri,
        rk,
        bypass_hz,
        highpass_hz,
        lowpass_hz,
    }
}

use GridResistor::{R68k, R250k};

static CLEAN: Voicing = Voicing {
    gain_dial: 4.0,
    screamer: None,
    stages: &[
        // Fender-style: fully bypassed cathodes, the tone stack after the first stage.
        stage(1.0, R68k, 1500.0, 4.0, 20.0, 9000.0),
        stage(0.3, R250k, 1500.0, 4.0, 20.0, 9000.0),
    ],
    tone: (
        tonestack::TWIN,
        Knobs {
            bass: 0.45,
            middle: 0.5,
            treble: 0.5,
        },
    ),
    tone_after: 1,
    power: PowerSettings {
        knee_volts: 50.0,
        bias: 0.1,
        presence_db: 0.0,
        presence_hz: 3000.0,
        depth_db: 0.0,
        depth_hz: 100.0,
    },
    output_db: -6.4,
    cabinet: Cabinet::Combo1x12,
};

static CRUNCH: Voicing = Voicing {
    gain_dial: 6.0,
    screamer: Some(ScreamerSettings {
        drive: 0.0,
        tone_hz: 3000.0,
        level: 1.0,
    }),
    stages: &[
        // Marshall-style: partly bypassed cathodes, the tone stack after the last stage.
        stage(1.0, R68k, 2700.0, 86.0, 30.0, 7000.0),
        stage(0.15, R250k, 1500.0, 132.0, 30.0, 7000.0),
    ],
    tone: (
        tonestack::JTM45,
        Knobs {
            bass: 0.5,
            middle: 0.6,
            treble: 0.6,
        },
    ),
    tone_after: 2,
    power: PowerSettings {
        knee_volts: 60.0,
        bias: 0.15,
        presence_db: 3.0,
        presence_hz: 3000.0,
        depth_db: 2.0,
        depth_hz: 100.0,
    },
    output_db: -10.7,
    cabinet: Cabinet::Closed4x12,
};

static HIGH_GAIN: Voicing = Voicing {
    gain_dial: 7.0,
    screamer: Some(ScreamerSettings {
        drive: 0.0,
        tone_hz: 3500.0,
        level: 1.4,
    }),
    stages: &[
        // A third stage and small coupling capacitors (tight bass) in front of a JCM-800
        // tone stack.
        stage(1.0, R68k, 2700.0, 86.0, 200.0, 6500.0),
        stage(0.5, R250k, 1500.0, 132.0, 80.0, 6500.0),
        stage(0.3, R250k, 820.0, 194.0, 40.0, 5500.0),
    ],
    tone: (
        tonestack::JCM800,
        Knobs {
            bass: 0.5,
            middle: 0.6,
            treble: 0.7,
        },
    ),
    tone_after: 3,
    power: PowerSettings {
        knee_volts: 70.0,
        bias: 0.15,
        presence_db: 4.0,
        presence_hz: 3500.0,
        depth_db: 0.0,
        depth_hz: 90.0,
    },
    output_db: -15.0,
    cabinet: Cabinet::Closed4x12,
};

static BASS: Voicing = Voicing {
    gain_dial: 4.0,
    screamer: None,
    stages: &[
        stage(0.8, R68k, 1500.0, 3.0, 10.0, 8000.0),
        stage(0.1, R250k, 1500.0, 3.0, 10.0, 8000.0),
    ],
    tone: (
        tonestack::BASSMAN,
        Knobs {
            bass: 0.6,
            middle: 0.5,
            treble: 0.5,
        },
    ),
    tone_after: 1,
    power: PowerSettings {
        knee_volts: 70.0,
        bias: 0.05,
        presence_db: 0.0,
        presence_hz: 3000.0,
        depth_db: 2.0,
        depth_hz: 80.0,
    },
    output_db: -3.6,
    cabinet: Cabinet::Bass4x10,
};

/// Replaces values too small to matter with zero, so decaying filter states never reach
/// the slow denormal range.
#[inline]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-20 { 0.0 } else { x }
}

/// One-pole lowpass `y += a·(x − y)`.
#[derive(Clone, Copy, Debug)]
struct Lowpass {
    a: f32,
    y: f32,
}

impl Lowpass {
    fn new(hz: f64, fs: f64) -> Lowpass {
        Lowpass {
            a: one_pole_coefficient(hz.min(0.45 * fs), fs),
            y: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        self.y = flush(self.y + self.a * (x - self.y));
        self.y
    }
}

/// One-pole highpass: the input minus its lowpass.
#[derive(Clone, Copy, Debug)]
struct Highpass(Lowpass);

impl Highpass {
    fn new(hz: f64, fs: f64) -> Highpass {
        Highpass(Lowpass::new(hz, fs))
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        x - self.0.process(x)
    }
}

struct Stage {
    gain: f32,
    tube: Triode,
    highpass: Highpass,
    lowpass: Lowpass,
}

struct Screamer {
    highpass: Highpass,
    gain: f32,
    feedback: Lowpass,
    tone: Lowpass,
    level: f32,
}

impl Screamer {
    fn new(s: &ScreamerSettings, fs: f64) -> Screamer {
        // Feedback: 51 kΩ plus the 500 kΩ drive pot, with 51 pF across; to ground 4.7 kΩ and
        // 47 nF (the 720 Hz corner).
        let rf = 51e3 + s.drive.clamp(0.0, 1.0) * 500e3;
        Screamer {
            highpass: Highpass::new(720.0, fs),
            gain: (rf / 4.7e3) as f32,
            feedback: Lowpass::new(1.0 / (2.0 * std::f64::consts::PI * rf * 51e-12), fs),
            tone: Lowpass::new(s.tone_hz, fs),
            level: s.level,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let v = self.feedback.process(self.highpass.process(x) * self.gain);
        // Two silicon diodes, anti-parallel: soft clipping at about ±0.6 V.
        let u = v / 0.6;
        let clipped = 0.6 * u / (1.0 + u * u).sqrt();
        self.tone.process(x + clipped) * self.level
    }
}

struct Power {
    drive: f32,
    bias: f32,
    rest: f32,
    presence: f32,
    presence_lowpass: Lowpass,
    depth: f32,
    depth_lowpass: Lowpass,
}

impl Power {
    fn new(p: &PowerSettings, fs: f64) -> Power {
        Power {
            drive: 1.0 / p.knee_volts,
            bias: p.bias,
            rest: saturate(p.bias),
            presence: db_to_gain(p.presence_db) - 1.0,
            presence_lowpass: Lowpass::new(p.presence_hz, fs),
            depth: db_to_gain(p.depth_db) - 1.0,
            depth_lowpass: Lowpass::new(p.depth_hz, fs),
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let treble = x - self.presence_lowpass.process(x);
        let bass = self.depth_lowpass.process(x);
        let shaped = x + self.presence * treble + self.depth * bass;
        saturate(shaped * self.drive + self.bias) - self.rest
    }
}

/// Push-pull saturation: smooth, symmetric around 0, approaching ±1.
#[inline]
fn saturate(x: f32) -> f32 {
    x / (1.0 + x * x).sqrt()
}

/// The built-in amp and its cabinet, mono, ready for the audio thread.
pub struct BuiltinAmp {
    preset: Preset,
    sample_rate: u32,
    oversampler: Oversampler,
    input_gain: f32,
    screamer: Option<Screamer>,
    stages: Vec<Stage>,
    tone: ToneStack,
    tone_after: usize,
    power: Power,
    dc: DcBlocker,
    output_gain: f32,
    cabinet: Option<Convolver>,
    /// The knobs: what they are set to, and where the smoothed values are now.
    controls: Controls,
    components: Components,
    /// Oversampled rate, for the tone stack.
    fs: f64,
    /// Input and output trims from Gain and Volume (linear): now and where they glide to.
    drive: (f32, f32),
    volume: (f32, f32),
    /// The tone pots now (they glide to `controls`' in small steps).
    knobs: Knobs,
    /// Per-sample step of the trims' glide.
    smoothing: f32,
}

/// How long Gain and Volume take to settle on a new setting, in seconds.
const CONTROL_GLIDE: f32 = 0.01;
/// Samples between two updates of the tone stack while a pot moves.
const TONE_STEP: usize = 32;
/// How far a pot moves (0–1) per update while it glides: a full turn in about 0.1 s at 48 kHz.
const KNOB_STEP: f64 = 0.0067;

impl BuiltinAmp {
    /// The preset's amp and cabinet at `sample_rate`, with the default oversampling.
    /// Allocates; build it off the audio thread.
    pub fn new(preset: Preset, sample_rate: u32) -> Result<BuiltinAmp, Error> {
        BuiltinAmp::with_options(preset, sample_rate, preset.oversampling(sample_rate), true)
    }

    /// As [`BuiltinAmp::new`], with the knobs set to `controls` from the start.
    pub fn with_controls(
        preset: Preset,
        sample_rate: u32,
        controls: Controls,
    ) -> Result<BuiltinAmp, Error> {
        let mut amp = BuiltinAmp::new(preset, sample_rate)?;
        amp.set_controls(controls);
        amp.drive.0 = amp.drive.1;
        amp.volume.0 = amp.volume.1;
        amp.knobs = amp.controls.knobs();
        amp.tone.set(&amp.components, amp.knobs, amp.fs);
        Ok(amp)
    }

    /// Turns the knobs. Real-time safe: the change glides in over a few milliseconds.
    pub fn set_controls(&mut self, controls: Controls) {
        let c = controls.clamped();
        let default = self.preset.controls();
        self.controls = c;
        self.drive.1 = db_to_gain((c.gain - default.gain) * GAIN_DB_PER_STEP);
        self.volume.1 = db_to_gain(c.volume_db);
    }

    /// What the knobs are set to.
    pub fn controls(&self) -> Controls {
        self.controls
    }

    /// As [`BuiltinAmp::new`], with the oversampling factor (1, 2, 4 or 8) and whether the
    /// cabinet is included.
    pub fn with_options(
        preset: Preset,
        sample_rate: u32,
        oversampling: usize,
        cabinet: bool,
    ) -> Result<BuiltinAmp, Error> {
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(Error::UnsupportedRate(sample_rate));
        }
        let v = preset.voicing();
        let factor = match oversampling {
            0 | 1 => 1,
            2 => 2,
            3 | 4 => 4,
            _ => MAX_FACTOR,
        };
        let base = f64::from(sample_rate);
        let fs = base * factor as f64;
        let stages = v
            .stages
            .iter()
            .map(|s| Stage {
                gain: s.gain,
                tube: Triode::new(s.ri, s.rk, s.bypass_hz, fs),
                highpass: Highpass::new(s.highpass_hz, fs),
                lowpass: Lowpass::new(s.lowpass_hz, fs),
            })
            .collect();
        let cabinet = if cabinet {
            Some(Convolver::new(
                &v.cabinet.impulse(sample_rate),
                CABINET_PARTITION,
            )?)
        } else {
            None
        };
        // The DI signal's 0 dBFS is DI_DBU_AT_0_DBFS: a sine's peak in volts.
        let di_volts = 0.775 * 10f32.powf(DI_DBU_AT_0_DBFS / 20.0) * std::f32::consts::SQRT_2;
        Ok(BuiltinAmp {
            preset,
            sample_rate,
            oversampler: Oversampler::new(factor, base),
            input_gain: di_volts,
            screamer: v.screamer.as_ref().map(|s| Screamer::new(s, fs)),
            stages,
            tone: ToneStack::new(&v.tone.0, v.tone.1, fs),
            tone_after: v.tone_after.min(v.stages.len()),
            power: Power::new(&v.power, fs),
            dc: DcBlocker::new(base, 5.0),
            output_gain: db_to_gain(v.output_db),
            cabinet,
            controls: preset.controls(),
            components: v.tone.0,
            fs,
            drive: (1.0, 1.0),
            volume: (1.0, 1.0),
            knobs: v.tone.1,
            smoothing: 1.0 - (-1.0 / (CONTROL_GLIDE * sample_rate as f32)).exp(),
        })
    }

    pub fn preset(&self) -> Preset {
        self.preset
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn oversampling(&self) -> usize {
        self.oversampler.factor()
    }

    /// Latency in samples: the oversampling filters plus the cabinet's partition. Report it
    /// for delay compensation.
    pub fn latency(&self) -> usize {
        self.oversampler.latency() + self.cabinet.as_ref().map_or(0, Convolver::latency)
    }

    /// One oversampled sample through the amp (volts in, power stage out).
    #[inline]
    fn amp(&mut self, x: f32) -> f32 {
        let mut v = x;
        if let Some(s) = &mut self.screamer {
            v = s.process(v);
        }
        for (i, stage) in self.stages.iter_mut().enumerate() {
            if i == self.tone_after {
                v = self.tone.process(v);
            }
            v = stage.tube.process(v * stage.gain);
            v = stage.lowpass.process(stage.highpass.process(v));
        }
        if self.tone_after == self.stages.len() {
            v = self.tone.process(v);
        }
        self.power.process(v)
    }

    /// Processes mono `io` in place: the guitar's DI signal in, the amp and cabinet out. Any
    /// length; real-time safe.
    pub fn process(&mut self, io: &mut [f32]) {
        let factor = self.oversampler.factor();
        let mut buffer = [0.0f32; MAX_FACTOR];
        for chunk in io.chunks_mut(TONE_STEP) {
            self.glide_tone();
            let gliding = self.drive.0 != self.drive.1 || self.volume.0 != self.volume.1;
            for s in chunk.iter_mut() {
                if gliding {
                    self.drive.0 += (self.drive.1 - self.drive.0) * self.smoothing;
                    self.volume.0 += (self.volume.1 - self.volume.0) * self.smoothing;
                }
                self.oversampler
                    .up(*s * self.input_gain * self.drive.0, &mut buffer);
                for o in &mut buffer[..factor] {
                    *o = self.amp(*o);
                }
                let y = self.oversampler.down(&buffer[..factor]);
                *s = flush(self.dc.process(y)) * self.output_gain * self.volume.0;
            }
            if gliding {
                let settle = |(now, target): &mut (f32, f32)| {
                    if (*now - *target).abs() <= 1e-4 * target.abs().max(1e-6) {
                        *now = *target;
                    }
                };
                settle(&mut self.drive);
                settle(&mut self.volume);
            }
        }
        if let Some(cab) = &mut self.cabinet {
            cab.process(io);
        }
    }

    /// Moves the tone pots one step towards their settings, if they aren't there.
    fn glide_tone(&mut self) {
        let target = self.controls.knobs();
        if target == self.knobs {
            return;
        }
        let step = |now: f64, to: f64| {
            if (to - now).abs() <= KNOB_STEP {
                to
            } else {
                now + KNOB_STEP.copysign(to - now)
            }
        };
        self.knobs = Knobs {
            bass: step(self.knobs.bass, target.bass),
            middle: step(self.knobs.middle, target.middle),
            treble: step(self.knobs.treble, target.treble),
        };
        self.tone.set(&self.components, self.knobs, self.fs);
    }

    /// Processes a stereo block the way an `audio::Processor` gets it: the mono input is
    /// `left` (a guitar track renders mono), the output goes to both channels.
    pub fn process_stereo(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.process(left);
        let n = left.len().min(right.len());
        right[..n].copy_from_slice(&left[..n]);
    }

    /// Forgets all sound (state back to rest), e.g. when the transport jumps.
    pub fn reset(&mut self) {
        self.oversampler.reset();
        if let Some(s) = &mut self.screamer {
            s.highpass.0.y = 0.0;
            s.feedback.y = 0.0;
            s.tone.y = 0.0;
        }
        for stage in &mut self.stages {
            stage.tube.reset();
            stage.highpass.0.y = 0.0;
            stage.lowpass.y = 0.0;
        }
        self.tone.reset();
        self.power.presence_lowpass.y = 0.0;
        self.power.depth_lowpass.y = 0.0;
        self.dc = DcBlocker::new(f64::from(self.sample_rate), 5.0);
        if let Some(cab) = &mut self.cabinet {
            cab.reset();
        }
    }
}

#[cfg(test)]
mod etude;
#[cfg(test)]
mod tests;
