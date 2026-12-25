// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built-in guitar and bass DI engine: a physical model of plucked strings and a magnetic
//! pickup (plan §12.3, tier 2), or, for acoustic guitars, the strings' pull on the bridge
//! through a model of the body (#344, [`body`]).
//!
//! **Status: spike S4** (ADR 0005). The question is whether a physical model sounds good
//! enough to be the default guitar sound; it is answered by a blind listening test, not by
//! this code. What the code shows is that the model plays everything a tab asks for (bends,
//! slides, vibrato, hammer-ons, palm mutes, dead notes, harmonics, 4–8 strings) at a cost
//! that fits many tracks, without allocating on the audio thread.
//!
//! The output is a mono DI signal, like a guitar plugged straight into an audio interface.
//! The amp and cabinet come after it (`crates/amp`).
//!
//! - [`string`]: one string, a waveguide with loss, dispersion and pickup comb;
//! - [`Guitar`]: the strings of one instrument, the pickup's tone or the body, and event
//!   dispatch;
//! - [`body`]: an acoustic guitar's body (steel-string or classical);
//! - [`noises`]: knocks on the top and pick scrapes;
//! - [`score`]: a score track turned into [`Event`]s, on a timeline the player hands over
//!   ([`score::compile_slots`]; the engine doesn't depend on the playback compiler, #465).

pub mod body;
pub mod dispersion;
pub mod dsp;
pub mod etude;
pub mod hand;
pub mod noises;
pub mod score;
pub mod string;
mod track;

pub use body::Body;
use body::BodyFilter;
use dsp::{Biquad, DcBlocker};
use noises::{Knock, Scrape};
use string::{StringSpec, StringVoice};

/// What kind of instrument the strings belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Guitar,
    Bass,
}

/// Which pickup the DI comes from (the score's type: a track can name its pickup).
pub use model::Pickup;

/// The instrument to model.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub kind: Kind,
    /// MIDI pitch of each open string, lowest string first (as in the score), capo included.
    pub tuning: Vec<u8>,
    /// The magnetic pickup of an electric instrument; ignored when it has a [`Body`].
    pub pickup: Pickup,
    /// An acoustic guitar: its body and strings (bronze or nylon), and no pickup. `None`
    /// for electric guitars and basses.
    pub body: Option<Body>,
    /// Which instrument of its kind this is. No two guitars are alike: each string is tuned a
    /// few cents off, decays and sounds a little differently, and has its own pick noise.
    /// Without that, two tracks playing the same part are near-copies of each other and
    /// comb-filter when mixed ([`Variation`]). 0 is the reference instrument, exactly as
    /// specified (the calibration and the tests); the player gives each track its own seed
    /// from the track's identity, so a track always sounds the same.
    pub seed: u32,
}

impl Setup {
    /// A guitar or bass with a sensible default pickup.
    pub fn new(kind: Kind, tuning: Vec<u8>) -> Setup {
        let pickup = match kind {
            Kind::Guitar => Pickup::BridgeHumbucker,
            Kind::Bass => Pickup::NeckSingleCoil,
        };
        Setup {
            kind,
            tuning,
            pickup,
            body: None,
            seed: 0,
        }
    }

    /// How this instrument's string `string` differs from the reference one.
    pub fn variation(&self, string: usize) -> Variation {
        if self.seed == 0 {
            return Variation::NONE;
        }
        let draw = |what: u32| hand::hash(self.seed, what, string as i64);
        Variation {
            cents: VARIATION.cents * draw(1),
            t60: 1.0 + VARIATION.t60 * draw(2),
            t60_high: 1.0 + VARIATION.t60_high * draw(3),
            inharmonicity: 1.0 + VARIATION.inharmonicity * draw(4),
            pluck_position: 1.0 + VARIATION.pluck_position * draw(5),
            noise_seed: ((draw(6) + 1.0) * f64::from(u32::MAX / 2)) as u32 | 1,
        }
    }

    /// The physical description of each string. The numbers are typical values for an
    /// electric guitar (25.5" scale, 10–46 strings) and a bass (34", roundwound 45–105).
    /// Decay times follow measurements of solid-body guitar strings (Paté et al. 2014) and
    /// were checked against a sampled guitar's DI; the rest is reasoning, tuned by ear in
    /// the blind listening tests (ADR 0005, knowledge/guitar-physical-model.md).
    pub fn strings(&self) -> Vec<StringSpec> {
        let longest_scale = match (self.kind, self.tuning.len()) {
            (Kind::Bass, _) => 0.864,
            (Kind::Guitar, n) if n < 8 && self.body == Some(Body::Steel) => 0.645,
            (Kind::Guitar, n) if n < 8 && self.body == Some(Body::Nylon) => 0.650,
            (Kind::Guitar, n) if n >= 8 => 0.686,
            (Kind::Guitar, _) => 0.648,
        };
        let pickup_positions = match (self.kind, self.pickup) {
            (Kind::Bass, Pickup::BridgeHumbucker | Pickup::BridgeSingleCoil) => [0.04, 0.04],
            (Kind::Bass, _) => [0.125, 0.125],
            (_, Pickup::BridgeHumbucker) => [0.032, 0.050],
            (_, Pickup::NeckHumbucker) => [0.145, 0.163],
            // Two pickups in parallel: the DI is the mean of both readouts.
            (_, Pickup::BridgeSingleCoil) => [0.04, 0.04],
            (_, Pickup::BridgeMiddle) => [0.04, 0.10],
            (_, Pickup::MiddleSingleCoil) => [0.10, 0.10],
            (_, Pickup::NeckMiddle) => [0.10, 0.16],
            (_, Pickup::NeckSingleCoil) => [0.16, 0.16],
        };
        self.tuning
            .iter()
            .enumerate()
            .map(|(string, &open)| {
                let open = f64::from(open);
                let v = self.variation(string);
                let spec = match (self.kind, self.body) {
                    (Kind::Guitar, Some(body)) => acoustic_string(body, open, longest_scale),
                    (Kind::Guitar, None) => {
                        // Below G3 the strings are wound: darker and stiffer.
                        let wound = open < 54.0;
                        StringSpec {
                            open_pitch: open,
                            scale: longest_scale,
                            inharmonicity: if wound {
                                1.0e-4
                            } else {
                                plain_stiffness(open, ELECTRIC_PLAIN)
                            },
                            t60: 12.0 * (dsp::pitch_to_hz(40.0) / dsp::pitch_to_hz(open)).powf(0.4),
                            t60_high: if wound {
                                ELECTRIC_HIGH.0
                            } else {
                                ELECTRIC_HIGH.1
                            },
                            f_high: 8000.0,
                            loss_corner: ELECTRIC_HIGH.2,
                            pluck_position: 0.11,
                            pickup_positions,
                            bridge_output: false,
                            nails: false,
                        }
                    }
                    (Kind::Bass, _) => StringSpec {
                        open_pitch: open,
                        scale: longest_scale,
                        inharmonicity: 1.7e-4,
                        t60: 14.0 * (dsp::pitch_to_hz(28.0) / dsp::pitch_to_hz(open)).powf(0.6),
                        t60_high: 0.15,
                        f_high: 4000.0,
                        loss_corner: 0.0,
                        pluck_position: 0.12,
                        pickup_positions,
                        bridge_output: false,
                        nails: false,
                    },
                };
                StringSpec {
                    t60: spec.t60 * v.t60,
                    t60_high: spec.t60_high * v.t60_high,
                    inharmonicity: spec.inharmonicity * v.inharmonicity,
                    pluck_position: spec.pluck_position * v.pluck_position,
                    ..spec
                }
            })
            .collect()
    }
}

/// Inharmonicity B of the plain strings, high E, B and G (open pitch 64, 59, 55): from
/// `B = π³·E·d⁴ / (64·T·L²)` with the gauges and tensions of common sets; a thicker plain
/// string is much stiffer (d⁴), and stiffness is what smears the pick's click over the period
/// instead of letting it come round as a burst (knowledge/guitar-physical-model.md, "Snarl").
/// Electric 10–46 (steel, 25.5"); steel-string 12–53 (its G is wound: [`acoustic_string`]);
/// nylon, normal tension (E ≈ 4 GPa).
const ELECTRIC_PLAIN: [f64; 3] = [1.3e-5, 4.0e-5, 1.1e-4];
const STEEL_PLAIN: [f64; 3] = [2.0e-5, 6.0e-5, 6.0e-5];
const NYLON_PLAIN: [f64; 3] = [2.0e-5, 4.0e-5, 8.0e-5];

/// The B of a plain string with this open pitch from a set's high E, B and G.
fn plain_stiffness(open: f64, set: [f64; 3]) -> f64 {
    if open >= 63.0 {
        set[0]
    } else if open >= 58.0 {
        set[1]
    } else {
        set[2]
    }
}

/// An electric guitar string's treble decay (seconds, wound and plain) and the loss shelf's
/// corner (Hz): the decay times of a sampled clean electric guitar level off at about 1–2 s
/// above 2–4 kHz (knowledge/guitar-physical-model.md, "Snarl").
const ELECTRIC_HIGH: (f64, f64, f64) = (1.0, 1.4, 1500.0);

/// One string of an acoustic guitar (#344). The values are reasoning and judgement, to be
/// tuned by ear (knowledge/guitar-physical-model.md, "Acoustic guitars"): the body takes
/// energy from the strings, so they ring shorter than on a solid body.
///
/// - Bronze (steel-string): a light set (12–53) is heavier and tighter than an electric's,
///   so a little stiffer; bronze windings are bright when new and lose that treble quickly.
/// - Nylon: a soft, lossy material: the treble dies fast and the notes are shorter. The
///   plain trebles are thick (0.7–1 mm) and so about as stiff as steel trebles; the basses
///   are fine copper wound on a soft multifilament core and barely stiff at all. Played with
///   fingers and nails, a little further from the bridge.
fn acoustic_string(body: Body, open: f64, scale: f64) -> StringSpec {
    let wound = open < 54.0;
    let falloff = (dsp::pitch_to_hz(40.0) / dsp::pitch_to_hz(open)).powf(0.4);
    let (inharmonicity, t60, t60_high, loss_corner, pluck_position, nails) = match body {
        Body::Steel => (
            if open < 54.0 {
                1.2e-4
            } else if open < 59.0 {
                3.0e-5
            } else {
                plain_stiffness(open, STEEL_PLAIN)
            },
            10.0 * falloff,
            if wound { 0.6 } else { 1.0 },
            2500.0,
            0.12,
            false,
        ),
        Body::Nylon => (
            if wound {
                2.0e-5
            } else {
                plain_stiffness(open, NYLON_PLAIN)
            },
            7.0 * falloff,
            0.65,
            1500.0,
            0.14,
            true,
        ),
    };
    StringSpec {
        open_pitch: open,
        scale,
        inharmonicity,
        t60,
        t60_high,
        f_high: 8000.0,
        loss_corner,
        pluck_position,
        pickup_positions: [0.0, 0.0],
        bridge_output: true,
        nails,
    }
}

/// How one string of an instrument differs from the reference instrument: factors on its
/// [`StringSpec`], its tuning, and the seed of its noise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Variation {
    /// Tuning offset in cents (a tuner's accuracy plus the string's intonation).
    pub cents: f64,
    pub t60: f64,
    pub t60_high: f64,
    pub inharmonicity: f64,
    /// The player's habit: where they usually pick, as a factor.
    pub pluck_position: f64,
    pub noise_seed: u32,
}

impl Variation {
    const NONE: Variation = Variation {
        cents: 0.0,
        t60: 1.0,
        t60_high: 1.0,
        inharmonicity: 1.0,
        pluck_position: 1.0,
        noise_seed: 0,
    };
}

/// The largest variation of each kind ([`Variation`]; cents, the rest as shares).
const VARIATION: Variation = Variation {
    cents: 3.0,
    t60: 0.12,
    t60_high: 0.15,
    inharmonicity: 0.15,
    pluck_position: 0.08,
    noise_seed: 0,
};

/// How a note starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attack {
    Pick,
    Finger,
    Tap,
    Hammer,
    Pull,
    /// Legato slide: no new attack.
    Slide,
}

/// How the string is muted while it sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mute {
    Open,
    Palm,
    /// Dead note: the fretting hand mutes the string, only the attack sounds.
    Dead,
}

/// How the hand meets the string for one pluck: where and how the pick (or finger) strikes,
/// and where the palm rests for a palm mute. No two strokes of a player are the same; the
/// score compiler varies these from stroke to stroke (one draw per strum, shared by all its
/// strings). [`Touch::default`] is an average stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Distance of the pick from the bridge, as a factor of the instrument's usual one.
    pub position: f32,
    /// How far the pick is turned away from hitting the string square on, in degrees
    /// (0–45). A turned pick slides off the string more gradually (a softer, darker attack)
    /// and scrapes along it (more pick noise on wound strings).
    pub angle: f32,
    /// How deep the pick reaches past the string, 0 (just catches it) to 1 (dug in). Deeper
    /// strokes are louder and brighter, and damp more of the old vibration first.
    pub depth: f32,
    /// Distance of the palm from the bridge for a palm mute, as a factor of the usual one.
    pub palm_position: f32,
    /// How firmly the palm rests on the strings, 0 (barely touching) to 1 (pressed).
    pub palm_pressure: f32,
}

impl Default for Touch {
    fn default() -> Touch {
        Touch {
            position: 1.0,
            angle: 10.0,
            depth: 0.5,
            palm_position: 1.0,
            palm_pressure: 0.5,
        }
    }
}

/// What happens on one string. Pitches are MIDI note numbers with fractions (fretted pitch;
/// a harmonic's overtone is added by the string).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Pluck {
        pitch: f32,
        /// 0.0–1.0
        velocity: f32,
        attack: Attack,
        mute: Mute,
        /// 1 for a normal note; n for the n-th harmonic.
        harmonic: u8,
        upstroke: bool,
        touch: Touch,
    },
    /// New pitch without picking (hammer-on, pull-off, legato slide arrival).
    Legato {
        pitch: f32,
        velocity: f32,
        attack: Attack,
    },
    /// Move the pitch to `to` over `frames` (bend, slide); `stepped` moves fret by fret.
    Glide { to: f32, frames: u32, stepped: bool },
    /// Finger vibrato: depth in semitones (0 stops it), rate in Hz.
    Vibrato { depth: f32, rate: f32 },
    /// A hairpin over a held note: over `frames`, the string gets as loud as if it had been
    /// struck at velocity `to` rather than `from`, relative to how loud it is.
    Swell { from: f32, to: f32, frames: u32 },
    /// A golpe (#185): the hand knocks on the guitar's top, with the thumb or a finger. The
    /// strings go on; it doesn't matter which one the action names.
    Knock { velocity: f32, thumb: bool },
    /// The pick's edge scrapes along the string for `frames`, up or down in pitch. The string's
    /// note ends.
    Scrape {
        velocity: f32,
        frames: u32,
        up: bool,
    },
    /// The note ends; the string is damped, and a scrape on it stops.
    Release,
}

/// An action on a string, `frame` frames into the current block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub frame: u32,
    pub string: u8,
    pub action: Action,
}

/// Where the strings' signal goes.
enum Output {
    /// Pickup inductance against the capacitance of the coil and a short cable into a DI or
    /// interface: a resonant lowpass.
    Pickup(Biquad),
    /// An acoustic guitar's body.
    Body(Box<BodyFilter>),
}

/// The strings of one instrument plus its pickup or body: events in, mono DI out.
pub struct Guitar {
    strings: Vec<StringVoice>,
    /// Each string's tuning offset, in semitones.
    detune: Vec<f32>,
    /// What the strings' sum goes through: the pickup's tone or the acoustic body.
    output: Output,
    dc: DcBlocker,
    /// The strings' open pitches.
    open: Vec<u8>,
    knock: Knock,
    scrape: Scrape,
}

impl Guitar {
    pub fn new(setup: &Setup, sample_rate: u32) -> Guitar {
        let fs = f64::from(sample_rate);
        let strings = setup
            .strings()
            .into_iter()
            .enumerate()
            .map(|(i, spec)| {
                let seed = match setup.variation(i).noise_seed {
                    0 => 0x9E37_79B9 ^ ((i as u32 + 1) * 7919),
                    seed => seed,
                };
                StringVoice::new(spec, fs, seed)
            })
            .collect();
        let detune = (0..setup.tuning.len())
            .map(|i| (setup.variation(i).cents / 100.0) as f32)
            .collect();
        // A humbucker has more inductance than a single coil, so it resonates lower; two
        // single coils in parallel halve the inductance and resonate √2 higher, with a little
        // less Q (ADR 0005, "Brightness"; knowledge/guitar-physical-model.md).
        let (resonance, q) = match (setup.kind, setup.pickup) {
            (Kind::Bass, _) => (1200.0, 0.8),
            (_, Pickup::BridgeHumbucker | Pickup::NeckHumbucker) => (4500.0, 1.0),
            (_, Pickup::BridgeMiddle | Pickup::NeckMiddle) => (8500.0, 1.5),
            _ => (6000.0, 2.0),
        };
        let output = match (setup.kind, setup.body) {
            (Kind::Guitar, Some(body)) => Output::Body(Box::new(BodyFilter::new(body, fs))),
            _ => Output::Pickup(Biquad::lowpass(fs, resonance, q)),
        };
        Guitar {
            strings,
            detune,
            output,
            dc: DcBlocker::new(fs, 10.0),
            open: setup.tuning.clone(),
            knock: Knock::new(fs, setup.seed ^ 0x601_9E0),
            scrape: Scrape::new(fs, setup.seed ^ 0x5C4A_9E00),
        }
    }

    pub fn string_count(&self) -> usize {
        self.strings.len()
    }

    /// Strings currently sounding (and costing CPU).
    pub fn active_strings(&self) -> usize {
        self.strings.iter().filter(|s| s.is_active()).count()
    }

    /// Renders `out.len()` frames (overwriting `out`). `events` are sorted by frame, every
    /// frame less than `out.len()`; events for strings that don't exist are ignored.
    pub fn process(&mut self, events: &[Event], out: &mut [f32]) {
        out.fill(0.0);
        let mut pos = 0;
        for event in events {
            let frame = (event.frame as usize).min(out.len());
            if frame > pos {
                self.render_strings(&mut out[pos..frame]);
                pos = frame;
            }
            self.apply(event);
        }
        if pos < out.len() {
            self.render_strings(&mut out[pos..]);
        }
        match &mut self.output {
            Output::Pickup(tone) => {
                for sample in out.iter_mut() {
                    *sample = self.dc.process(tone.process(*sample));
                }
            }
            Output::Body(body) => {
                for sample in out.iter_mut() {
                    *sample = self.dc.process(body.process(*sample));
                }
            }
        }
    }

    fn render_strings(&mut self, out: &mut [f32]) {
        for string in &mut self.strings {
            string.render(out);
        }
        self.knock.render(out);
        self.scrape.render(out);
    }

    pub fn apply(&mut self, event: &Event) {
        let Some(string) = self.strings.get_mut(usize::from(event.string)) else {
            return;
        };
        let detune = self.detune[usize::from(event.string)];
        match event.action {
            Action::Pluck {
                pitch,
                velocity,
                attack,
                mute,
                harmonic,
                upstroke,
                touch,
            } => string.pluck(
                f64::from(pitch + detune),
                velocity,
                attack,
                mute,
                harmonic,
                upstroke,
                touch,
            ),
            Action::Legato {
                pitch,
                velocity,
                attack,
            } => string.legato(f64::from(pitch + detune), velocity, attack),
            Action::Glide {
                to,
                frames,
                stepped,
            } => string.glide(f64::from(to + detune), frames, stepped),
            Action::Vibrato { depth, rate } => string.vibrato(f64::from(depth), f64::from(rate)),
            Action::Swell { from, to, frames } => string.swell(from, to, frames),
            Action::Knock { velocity, thumb } => self.knock.strike(velocity, thumb),
            Action::Scrape {
                velocity,
                frames,
                up,
            } => {
                string.release();
                let open = f64::from(self.open[usize::from(event.string)]);
                self.scrape.start(event.string, open, velocity, frames, up);
            }
            Action::Release => {
                string.release();
                self.scrape.stop(event.string);
            }
        }
    }
}

#[cfg(test)]
mod acoustic_tests;
#[cfg(test)]
mod doubling;
#[cfg(test)]
mod playing_tests;
#[cfg(test)]
mod swell_tests;
#[cfg(test)]
mod testkit;
#[cfg(test)]
mod tests;
