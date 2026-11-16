// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `tonecheck ampcheck`: what can be checked about the built-in amp without ears (ADR 0005,
//! "Built-in amp"): loudness, peak and DC on the étude, the spectrum's shape, aliasing at each
//! oversampling factor, CPU per block and the cost of silence after playing (denormals).

use std::path::Path;

use amp::{BuiltinAmp, Cabinet, Convolver, Preset};
use anyhow::Result;
use realfft::RealFftPlanner;

use crate::{BLOCK, RATE, Timing, abtest, etude_di, peak_db, report, run_chain, timed_blocks, wav};

/// `quick`: only loudness, spectrum and drive (for tuning the presets).
pub fn run(out: Option<&Path>, quick: bool) -> Result<()> {
    let di = etude_di()?;
    println!(
        "étude DI: {:.1} s, peak {:.1} dBFS, {:.1} LUFS",
        di.len() as f64 / f64::from(RATE),
        peak_db(&di),
        abtest::loudness(&di)
    );
    if let Some(dir) = out {
        std::fs::create_dir_all(dir)?;
    }

    println!("\nEach preset on the étude (default oversampling, with its cabinet):");
    println!(
        "{:<10} {:>7} {:>7} {:>9} {:>8} | share of energy (dB): {:>7} {:>7} {:>7} {:>7} {:>7}",
        "preset", "LUFS", "peak", "DC", "finite", "<250", "250–1k", "1k–5k", "5k–10k", ">10k"
    );
    for preset in Preset::ALL {
        let mut amp = BuiltinAmp::new(preset, RATE)?;
        let (y, _) = run_chain(&mut amp, &di);
        let dc = y.iter().map(|&s| f64::from(s)).sum::<f64>() / y.len() as f64;
        let finite = y.iter().all(|s| s.is_finite());
        let bands = [
            (20.0, 250.0),
            (250.0, 1000.0),
            (1000.0, 5000.0),
            (5000.0, 10_000.0),
            (10_000.0, 24_000.0),
        ]
        .map(|(lo, hi)| band_share_db(&y, lo, hi));
        println!(
            "{:<10} {:>7.1} {:>7.1} {:>9.1e} {:>8} | {:>29.1} {:>7.1} {:>7.1} {:>7.1} {:>7.1}",
            preset.name(),
            abtest::loudness(&y),
            peak_db(&y),
            dc,
            finite,
            bands[0],
            bands[1],
            bands[2],
            bands[3],
            bands[4],
        );
        if let Some(dir) = out {
            wav::write_stereo(&dir.join(format!("{}.wav", preset.name())), &y, RATE)?;
        }
    }

    println!(
        "\nHow hard each preset is driven: loudness change when the étude is played 20 dB \
         softer (20 dB = clean, less = compressed by distortion):"
    );
    let soft: Vec<f32> = di.iter().map(|s| s * 0.1).collect();
    for preset in Preset::ALL {
        let (loud, _) = run_chain(&mut BuiltinAmp::new(preset, RATE)?, &di);
        let (quiet, _) = run_chain(&mut BuiltinAmp::new(preset, RATE)?, &soft);
        println!(
            "  {:<9} {:.1} dB",
            preset.name(),
            abtest::loudness(&loud) - abtest::loudness(&quiet)
        );
    }

    if quick {
        return Ok(());
    }

    println!("\nCPU per {BLOCK}-frame block at {RATE} Hz on the étude (one thread):");
    for preset in Preset::ALL {
        for factor in [1, 2, 4, 8] {
            let mut amp = BuiltinAmp::with_options(preset, RATE, factor, false)?;
            let (_, timing) = run_chain(&mut amp, &di);
            report(&format!("{:<9} amp only, {factor}×", preset.name()), &timing);
        }
        let mut amp = BuiltinAmp::new(preset, RATE)?;
        let (_, timing) = run_chain(&mut amp, &di);
        report(
            &format!(
                "{:<9} amp + cabinet, {}× (as shipped)",
                preset.name(),
                amp.oversampling()
            ),
            &timing,
        );
    }
    for cab in [Cabinet::Combo1x12, Cabinet::Closed4x12, Cabinet::Bass4x10] {
        let ir = cab.impulse(RATE);
        let mut conv = Convolver::new(&ir, BLOCK)?;
        let mut io = di.clone();
        let timing = timed_blocks(io.len().div_ceil(BLOCK), |i| {
            let end = ((i + 1) * BLOCK).min(io.len());
            conv.process(&mut io[i * BLOCK..end]);
        });
        report(
            &format!("cabinet {cab:?} ({} samples)", ir.len()),
            &timing,
        );
    }

    println!(
        "\nAliasing: a sine at −12 dBFS through the amp without cabinet; energy between 20 Hz \
         and 20 kHz that is not a harmonic of the sine, relative to the harmonics (dB):"
    );
    let tones = [1661.2, 3141.7, 4987.3];
    print!("{:<10} {:>4}", "preset", "×");
    for f in tones {
        print!(" {:>9}", format!("{f:.0} Hz"));
    }
    print!("  | with cabinet:");
    for f in tones {
        print!(" {:>9}", format!("{f:.0} Hz"));
    }
    println!();
    for preset in [Preset::Clean, Preset::Crunch, Preset::HighGain] {
        for factor in [1, 2, 4, 8] {
            print!("{:<10} {:>4}", preset.name(), factor);
            for cabinet in [false, true] {
                if cabinet {
                    print!("  |              ");
                }
                for f in tones {
                    let mut amp = BuiltinAmp::with_options(preset, RATE, factor, cabinet)?;
                    print!(" {:>9.1}", aliasing_db(&mut amp, f));
                }
            }
            println!();
        }
    }

    println!("\nSilence after playing (denormals would make it slower than playing):");
    for preset in Preset::ALL {
        let mut amp = BuiltinAmp::new(preset, RATE)?;
        let seconds = 20;
        let mut io = di[..(di.len().min(RATE as usize * 4))].to_vec();
        let playing = io.len().div_ceil(BLOCK);
        io.resize(io.len() + seconds * RATE as usize, 0.0);
        let timing = timed_blocks(io.len().div_ceil(BLOCK), |i| {
            let end = ((i + 1) * BLOCK).min(io.len());
            amp.process(&mut io[i * BLOCK..end]);
        });
        let (play, rest) = timing.blocks.split_at(playing);
        let half = rest.len() / 2;
        let median = |d: &[std::time::Duration]| {
            let mut v = d.to_vec();
            v.sort();
            Timing::percent(v[v.len() / 2])
        };
        println!(
            "  {:<9} playing {:.2} %, silence (last 10 s) {:.2} % of a block; allocations {}",
            preset.name(),
            median(play),
            median(&rest[half..]),
            timing.allocations
        );
    }
    Ok(())
}

/// Non-harmonic energy relative to the harmonics of a sine at `hz` (dB), 20 Hz–20 kHz.
fn aliasing_db(amp: &mut BuiltinAmp, hz: f64) -> f64 {
    let n = 1 << 16;
    let settle = RATE as usize / 5;
    let mut x: Vec<f32> = (0..settle + n + amp.latency())
        .map(|i| {
            0.25 * (2.0 * std::f64::consts::PI * hz * i as f64 / f64::from(RATE)).sin() as f32
        })
        .collect();
    for chunk in x.chunks_mut(BLOCK) {
        amp.process(chunk);
    }
    let spectrum = power_spectrum(&x[x.len() - n..]);
    let bin_hz = f64::from(RATE) / n as f64;
    let (mut harmonic, mut other) = (0.0f64, 0.0f64);
    for (k, &p) in spectrum.iter().enumerate() {
        let f = k as f64 * bin_hz;
        if !(20.0..20_000.0).contains(&f) {
            continue;
        }
        let nearest = (f / hz).round() * hz;
        if nearest > 0.0 && (f - nearest).abs() <= 8.0 * bin_hz {
            harmonic += p;
        } else {
            other += p;
        }
    }
    10.0 * (other.max(1e-30) / harmonic.max(1e-30)).log10()
}

/// Power spectrum with a 4-term Blackman–Harris window (sidelobes below −92 dB).
fn power_spectrum(x: &[f32]) -> Vec<f64> {
    use std::f64::consts::PI;
    let n = x.len();
    let mut planner = RealFftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(n);
    let mut input: Vec<f64> = x
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let t = 2.0 * PI * i as f64 / n as f64;
            let w = 0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos()
                - 0.01168 * (3.0 * t).cos();
            f64::from(s) * w
        })
        .collect();
    let mut spectrum = fft.make_output_vec();
    fft.process(&mut input, &mut spectrum)
        .expect("buffer sizes match the plan");
    spectrum.iter().map(|c| c.norm_sqr()).collect()
}

/// Energy in `lo..hi` Hz relative to the whole spectrum (dB), averaged over 1 s windows.
fn band_share_db(x: &[f32], lo: f64, hi: f64) -> f64 {
    let n = RATE as usize;
    let (mut band, mut all) = (0.0f64, 0.0f64);
    for chunk in x.chunks_exact(n) {
        let spectrum = power_spectrum(chunk);
        for (k, p) in spectrum.iter().enumerate() {
            let f = k as f64 * f64::from(RATE) / n as f64;
            all += p;
            if (lo..hi).contains(&f) {
                band += p;
            }
        }
    }
    10.0 * (band.max(1e-30) / all.max(1e-30)).log10()
}
