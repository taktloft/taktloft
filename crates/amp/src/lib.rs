// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built-in amp chain: a NAM amp model and a cabinet impulse response (plan §12.3 tier 2,
//! §12.6), and the DSP amp M1 ships while no amp capture may ([`BuiltinAmp`], [`Preset`],
//! [`preset_for`]).
//!
//! **Status: spike S4** (ADR 0005). [`Chain`] takes the guitar engine's mono DI signal:
//! input gain → NAM model → DC blocker → output gain → cabinet ([`Convolver`]). The model runs
//! on one of two [`Engine`]s that compute the same output: NAM's own C++ core (vendored in
//! `vendor/`, built by `build.rs` with the default `nam-core` feature), 3–5× faster, or
//! `nam-rs` (pure Rust), for builds without a C++ compiler such as WebAssembly. Nothing on the
//! processing path allocates in our code; see ADR 0005 for the C++ side.
//!
//! Levels follow the NAM plugin's conventions: a model may record the analog level its
//! capture had at 0 dBFS (`input_level_dbu`); our DI signal treats 0 dBFS as
//! [`DI_DBU_AT_0_DBFS`], so the input gain lines the two up. The output is normalized with
//! the model's recorded loudness, as the plugin's "normalize" switch does.

mod builtin;
#[cfg(feature = "nam-core")]
mod nam_core;

pub use builtin::{
    BuiltinAmp, CABINET_PARTITION, Cabinet, Controls, GAIN_DB_PER_STEP, PRESET_LOUDNESS, Preset,
    VOLUME_RANGE, preset_for,
};

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

/// The analog level our DI signal stands for at 0 dBFS. With it, a hard strum of the guitar
/// engine (about −10 dBFS peak) is about 1.4 V peak, in the range a humbucker gives.
pub const DI_DBU_AT_0_DBFS: f32 = 12.0;

/// Loudness the output is normalized to (dBFS RMS, as NAM measures it).
pub const TARGET_LOUDNESS: f32 = -18.0;

/// The largest block the C++ core is prepared for; longer calls are split.
pub const MAX_BLOCK: usize = 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("NAM model: {0}")]
    Nam(#[from] nam_rs::Error),
    #[error("NAM core: {0}")]
    NamCore(String),
    #[error("this build has no NAM core (the `nam-core` feature is off)")]
    NoNamCore,
    #[error("the model expects {expected} Hz, the engine runs at {actual} Hz")]
    SampleRate { expected: f64, actual: u32 },
    #[error("empty impulse response")]
    EmptyImpulse,
    #[error("the built-in amp doesn't run at {0} Hz")]
    UnsupportedRate(u32),
}

/// Which implementation runs a NAM model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    /// NAM's own C++ core, with the fast tanh the NAM plugin uses.
    NamCore,
    /// `nam-rs`, pure Rust, exact tanh.
    NamRs,
}

impl Engine {
    /// NAM core where this build has it, otherwise `nam-rs`.
    pub fn best() -> Engine {
        if cfg!(feature = "nam-core") {
            Engine::NamCore
        } else {
            Engine::NamRs
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Engine::NamCore => "NAM core",
            Engine::NamRs => "nam-rs",
        }
    }
}

enum Model {
    #[cfg(feature = "nam-core")]
    Core(nam_core::CoreModel),
    Rust(Box<nam_rs::Model>),
}

/// A loaded NAM model with the gains that place it in our signal chain.
pub struct NamAmp {
    model: Model,
    input_gain: f32,
    output_gain: f32,
    dc: DcBlocker,
    pub engine: Engine,
    /// What the model file says about itself, for reports.
    pub description: String,
    pub includes_cab: Option<bool>,
}

impl NamAmp {
    /// Loads a model from the text of a `.nam` file. `trim_db` is added to the input gain
    /// (more drive or less). Allocates; call it off the audio thread.
    pub fn from_json(
        json: &str,
        sample_rate: u32,
        trim_db: f32,
        engine: Engine,
    ) -> Result<NamAmp, Error> {
        // nam-rs reads the metadata for both engines.
        let file = nam_rs::NamModel::from_json_str(json)?;
        let expected = file.expected_sample_rate();
        if (expected - f64::from(sample_rate)).abs() > 0.5 {
            return Err(Error::SampleRate {
                expected,
                actual: sample_rate,
            });
        }
        let model = match engine {
            #[cfg(feature = "nam-core")]
            Engine::NamCore => Model::Core(
                nam_core::CoreModel::load(json, f64::from(sample_rate), MAX_BLOCK)
                    .map_err(Error::NamCore)?,
            ),
            #[cfg(not(feature = "nam-core"))]
            Engine::NamCore => return Err(Error::NoNamCore),
            Engine::NamRs => {
                let mut model = nam_rs::Model::from_nam(&file)?;
                // Settle a WaveNet against silence so its first real block is clean.
                let mut warmup = vec![0.0f32; model.receptive_field()];
                model.process_buffer(&mut warmup);
                Model::Rust(Box::new(model))
            }
        };
        let meta = file.metadata_typed();
        let input_db = meta
            .input_level_dbu
            .map_or(0.0, |model_dbu| DI_DBU_AT_0_DBFS - model_dbu);
        let output_db = meta.loudness.map_or(0.0, |l| TARGET_LOUDNESS - l);
        let description = [
            meta.name.clone(),
            meta.gear_make.clone(),
            meta.gear_model.clone(),
            meta.tone_type.clone(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
        Ok(NamAmp {
            model,
            input_gain: db_to_gain(input_db + trim_db),
            output_gain: db_to_gain(output_db),
            dc: DcBlocker::new(f64::from(sample_rate), 5.0),
            engine,
            description,
            includes_cab: meta.includes_cab(),
        })
    }

    pub fn input_gain_db(&self) -> f32 {
        20.0 * self.input_gain.log10()
    }

    /// Processes `io` in place (mono).
    pub fn process(&mut self, io: &mut [f32]) {
        for s in io.iter_mut() {
            *s *= self.input_gain;
        }
        match &mut self.model {
            #[cfg(feature = "nam-core")]
            Model::Core(model) => model.process(io),
            Model::Rust(model) => model.process_buffer(io),
        }
        for s in io.iter_mut() {
            *s = self.dc.process(*s) * self.output_gain;
        }
    }
}

/// Uniformly partitioned convolution (overlap-save in the frequency domain): an impulse
/// response of any length at a cost of a few multiply-adds per sample per partition, with
/// `partition` samples of latency.
pub struct Convolver {
    partition: usize,
    fft: Arc<dyn RealToComplex<f32>>,
    ifft: Arc<dyn ComplexToReal<f32>>,
    /// Spectra of the impulse response's partitions.
    filters: Vec<Vec<Complex<f32>>>,
    /// Spectra of the last input blocks (a ring, `head` is the newest).
    history: Vec<Vec<Complex<f32>>>,
    head: usize,
    /// The previous and the current input block, as the FFT's input.
    window: Vec<f32>,
    fft_input: Vec<f32>,
    sum: Vec<Complex<f32>>,
    fft_output: Vec<f32>,
    scratch: Vec<Complex<f32>>,
    /// Input collected for the next block, and the output of the last one.
    input: Vec<f32>,
    output: Vec<f32>,
    fill: usize,
}

impl Convolver {
    pub fn new(impulse: &[f32], partition: usize) -> Result<Convolver, Error> {
        if impulse.is_empty() {
            return Err(Error::EmptyImpulse);
        }
        let n = 2 * partition;
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(n);
        let ifft = planner.plan_fft_inverse(n);
        let bins = n / 2 + 1;
        let scratch_len = fft.get_scratch_len().max(ifft.get_scratch_len());
        let mut scratch = vec![Complex::default(); scratch_len];
        let filters: Vec<Vec<Complex<f32>>> = impulse
            .chunks(partition)
            .map(|chunk| {
                let mut time = vec![0.0f32; n];
                time[..chunk.len()].copy_from_slice(chunk);
                let mut spectrum = vec![Complex::default(); bins];
                fft.process_with_scratch(&mut time, &mut spectrum, &mut scratch)
                    .expect("buffer sizes match the plan");
                spectrum
            })
            .collect();
        let history = vec![vec![Complex::default(); bins]; filters.len()];
        Ok(Convolver {
            partition,
            fft,
            ifft,
            filters,
            history,
            head: 0,
            window: vec![0.0; n],
            fft_input: vec![0.0; n],
            sum: vec![Complex::default(); bins],
            fft_output: vec![0.0; n],
            scratch,
            input: vec![0.0; partition],
            output: vec![0.0; partition],
            fill: 0,
        })
    }

    /// Latency in samples.
    pub fn latency(&self) -> usize {
        self.partition
    }

    pub fn partitions(&self) -> usize {
        self.filters.len()
    }

    /// Forgets the input so far (silence from now on).
    pub fn reset(&mut self) {
        for h in &mut self.history {
            h.fill(Complex::default());
        }
        self.window.fill(0.0);
        self.input.fill(0.0);
        self.output.fill(0.0);
        self.fill = 0;
    }

    /// Processes `io` in place.
    pub fn process(&mut self, io: &mut [f32]) {
        for s in io.iter_mut() {
            self.input[self.fill] = *s;
            *s = self.output[self.fill];
            self.fill += 1;
            if self.fill == self.partition {
                self.fill = 0;
                self.block();
            }
        }
    }

    fn block(&mut self) {
        let p = self.partition;
        self.window.copy_within(p.., 0);
        self.window[p..].copy_from_slice(&self.input);
        self.fft_input.copy_from_slice(&self.window);
        self.head = (self.head + 1) % self.history.len();
        let _ = self.fft.process_with_scratch(
            &mut self.fft_input,
            &mut self.history[self.head],
            &mut self.scratch,
        );
        self.sum.fill(Complex::default());
        let count = self.filters.len();
        for (k, filter) in self.filters.iter().enumerate() {
            let x = &self.history[(self.head + count - k) % count];
            for ((acc, a), b) in self.sum.iter_mut().zip(x).zip(filter) {
                *acc += a * b;
            }
        }
        let _ =
            self.ifft
                .process_with_scratch(&mut self.sum, &mut self.fft_output, &mut self.scratch);
        let scale = 1.0 / (2 * p) as f32;
        for (out, y) in self.output.iter_mut().zip(&self.fft_output[p..]) {
            *out = y * scale;
        }
    }
}

/// A stand-in cabinet: the impulse response of a filter chain shaped like a closed-back
/// 4×12 with typical speakers (low cut near 75 Hz, a bump at the cabinet resonance, a dip in
/// the low mids, presence around 2 kHz, steep roll-off above 5 kHz). It is not a captured
/// cabinet; real IRs (our own captures, plan §12.6) replace it.
pub fn stand_in_cabinet(sample_rate: u32) -> Vec<f32> {
    let fs = f64::from(sample_rate);
    let mut chain = [
        Biquad::highpass(fs, 75.0, 0.8),
        Biquad::highpass(fs, 75.0, 0.6),
        Biquad::peak(fs, 110.0, 1.4, 4.0),
        Biquad::peak(fs, 400.0, 1.0, -4.0),
        Biquad::peak(fs, 2200.0, 1.3, 5.0),
        Biquad::lowpass(fs, 5000.0, 0.9),
        Biquad::lowpass(fs, 5500.0, 0.6),
        Biquad::lowpass(fs, 7000.0, 0.7),
    ];
    let len = (0.04 * fs) as usize;
    let mut ir: Vec<f32> = (0..len)
        .map(|i| {
            let mut x = if i == 0 { 1.0 } else { 0.0 };
            for f in &mut chain {
                x = f.process(x);
            }
            x as f32
        })
        .collect();
    // Fade out the last quarter so the cut-off is inaudible.
    let fade = len / 4;
    for (i, s) in ir[len - fade..].iter_mut().enumerate() {
        *s *= 0.5 + 0.5 * (std::f32::consts::PI * i as f32 / fade as f32).cos();
    }
    normalize_impulse(&mut ir);
    ir
}

/// Scales an impulse response so its loudest frequency passes at 0 dB.
pub fn normalize_impulse(ir: &mut [f32]) {
    let n = ir.len().next_power_of_two() * 2;
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let mut time = vec![0.0f32; n];
    time[..ir.len()].copy_from_slice(ir);
    let mut spectrum = fft.make_output_vec();
    if fft.process(&mut time, &mut spectrum).is_ok() {
        let peak = spectrum.iter().map(|c| c.norm()).fold(0.0f32, f32::max);
        if peak > 0.0 {
            for s in ir.iter_mut() {
                *s /= peak;
            }
        }
    }
}

/// An amp model followed by a cabinet, both optional.
pub struct Chain {
    pub amp: Option<NamAmp>,
    pub cabinet: Option<Convolver>,
}

impl Chain {
    /// Processes mono `io` in place.
    pub fn process(&mut self, io: &mut [f32]) {
        if let Some(amp) = &mut self.amp {
            amp.process(io);
        }
        if let Some(cab) = &mut self.cabinet {
            cab.process(io);
        }
    }

    pub fn latency(&self) -> usize {
        self.cabinet.as_ref().map_or(0, Convolver::latency)
    }
}

pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    r: f32,
    x1: f32,
    y1: f32,
}

impl DcBlocker {
    fn new(fs: f64, f: f64) -> DcBlocker {
        DcBlocker {
            r: (1.0 - 2.0 * std::f64::consts::PI * f / fs) as f32,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        // A decaying state never reaches the slow denormal range.
        self.y1 = if y.abs() < 1e-20 { 0.0 } else { y };
        y
    }
}

/// RBJ biquad in f64, only for building the stand-in cabinet.
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    fn new(b: [f64; 3], a0: f64, a: [f64; 2]) -> Biquad {
        Biquad {
            b: b.map(|x| x / a0),
            a: a.map(|x| x / a0),
            z: [0.0; 2],
        }
    }

    fn parts(fs: f64, f: f64, q: f64) -> (f64, f64) {
        let w = 2.0 * std::f64::consts::PI * f / fs;
        (w.cos(), w.sin() / (2.0 * q))
    }

    fn lowpass(fs: f64, f: f64, q: f64) -> Biquad {
        let (c, alpha) = Biquad::parts(fs, f, q);
        Biquad::new(
            [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0],
            1.0 + alpha,
            [-2.0 * c, 1.0 - alpha],
        )
    }

    fn highpass(fs: f64, f: f64, q: f64) -> Biquad {
        let (c, alpha) = Biquad::parts(fs, f, q);
        Biquad::new(
            [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0],
            1.0 + alpha,
            [-2.0 * c, 1.0 - alpha],
        )
    }

    fn peak(fs: f64, f: f64, q: f64, gain_db: f64) -> Biquad {
        let (c, alpha) = Biquad::parts(fs, f, q);
        let a = 10f64.powf(gain_db / 40.0);
        Biquad::new(
            [1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a],
            1.0 + alpha / a,
            [-2.0 * c, 1.0 - alpha / a],
        )
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Direct convolution, for comparison.
    fn convolve(x: &[f32], h: &[f32]) -> Vec<f32> {
        (0..x.len())
            .map(|n| {
                (0..h.len())
                    .filter(|&k| k <= n)
                    .map(|k| x[n - k] * h[k])
                    .sum()
            })
            .collect()
    }

    #[test]
    fn convolver_matches_direct_convolution() {
        let h: Vec<f32> = (0..300)
            .map(|i| ((i * 7919) % 101) as f32 / 101.0 - 0.5)
            .collect();
        let x: Vec<f32> = (0..1000)
            .map(|i| ((i * 104_729) % 89) as f32 / 89.0 - 0.5)
            .collect();
        let expected = convolve(&x, &h);
        let mut conv = Convolver::new(&h, 64).unwrap();
        let mut y = x.clone();
        // Odd block sizes, to check the buffering.
        for chunk in y.chunks_mut(37) {
            conv.process(chunk);
        }
        let latency = conv.latency();
        for n in 0..x.len() - latency {
            assert!(
                (y[n + latency] - expected[n]).abs() < 1e-4,
                "sample {n}: {} vs {}",
                y[n + latency],
                expected[n]
            );
        }
    }

    /// NAM core's two smallest example models (MIT, from NeuralAmpModelerCore v0.6.0
    /// `example_models/`; see vendor/README.md).
    const MODELS: [&str; 2] = [
        include_str!("../tests/models/wavenet.nam"),
        include_str!("../tests/models/lstm.nam"),
    ];

    /// A guitar-like test signal: decaying plucks of a sawtooth around −12 dBFS.
    fn plucks(seconds: f32) -> Vec<f32> {
        let mut phase = 0.0f32;
        (0..(seconds * 48000.0) as usize)
            .map(|i| {
                let f = [110.0, 164.8, 220.0, 329.6][(i / 12000) % 4];
                let t = (i % 12000) as f32 / 48000.0;
                phase = (phase + f / 48000.0).fract();
                0.25 * (2.0 * phase - 1.0) * (-t * 6.0).exp()
            })
            .collect()
    }

    fn run(engine: Engine, json: &str, input: &[f32]) -> Vec<f32> {
        let mut amp = NamAmp::from_json(json, 48000, 0.0, engine).unwrap();
        assert_eq!(amp.engine, engine);
        let mut io = input.to_vec();
        // Uneven block sizes, one larger than MAX_BLOCK.
        let mut rest = &mut io[..];
        for size in [100, 1500, 37, 128].iter().cycle() {
            if rest.is_empty() {
                break;
            }
            let n = (*size).min(rest.len());
            let (block, tail) = rest.split_at_mut(n);
            amp.process(block);
            rest = tail;
        }
        io
    }

    #[test]
    fn nam_rs_plays_the_test_models() {
        let input = plucks(1.0);
        for json in MODELS {
            let out = run(Engine::NamRs, json, &input);
            assert!(out.iter().all(|s| s.is_finite()));
            assert!(out.iter().any(|s| s.abs() > 1e-3));
        }
    }

    #[cfg(feature = "nam-core")]
    #[test]
    fn both_engines_compute_the_same_output() {
        let input = plucks(1.0);
        for json in MODELS {
            let rust = run(Engine::NamRs, json, &input);
            let core = run(Engine::NamCore, json, &input);
            // After the first 0.1 s; the engines differ only by NAM core's fast tanh.
            let (mut err, mut sig) = (0.0f64, 0.0f64);
            for (a, b) in rust[4800..].iter().zip(&core[4800..]) {
                err += f64::from(a - b).powi(2);
                sig += f64::from(*a).powi(2);
            }
            assert!(sig > 0.0);
            assert!(err / sig < 1e-3, "error-to-signal ratio {}", err / sig);
        }
    }

    #[cfg(feature = "nam-core")]
    #[test]
    fn nam_core_reports_a_bad_model() {
        let error = NamAmp::from_json(
            r#"{"version": "0.5.4", "architecture": "Nonsense", "config": {}, "weights": [], "sample_rate": 48000}"#,
            48000,
            0.0,
            Engine::NamCore,
        );
        assert!(error.is_err());
    }

    #[test]
    fn stand_in_cabinet_is_normalized() {
        let ir = stand_in_cabinet(48000);
        assert_eq!(ir.len(), 1920);
        assert!(ir.iter().all(|s| s.is_finite()));
        let energy: f32 = ir.iter().map(|s| s * s).sum();
        assert!(energy > 1e-4 && energy < 1.0, "{energy}");
    }
}
