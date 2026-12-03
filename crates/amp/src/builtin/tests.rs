// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[global_allocator]
static ALLOCATOR: audio::CountingAllocator = audio::CountingAllocator;

/// A guitar-like DI: decaying plucks of a chord's three notes as sawtooths (polyBLEP, so
/// nearly alias-free), peaking around −10 dBFS like a hard strum of the guitar engine.
fn strums(seconds: f64, fs: u32) -> Vec<f32> {
    let fs = f64::from(fs);
    let notes = [82.4, 123.5, 164.8];
    let mut phases = [0.0f64; 3];
    let blep = |t: f64, dt: f64| {
        if t < dt {
            let t = t / dt;
            2.0 * t - t * t - 1.0
        } else if t > 1.0 - dt {
            let t = (t - 1.0) / dt;
            t * t + 2.0 * t + 1.0
        } else {
            0.0
        }
    };
    (0..(seconds * fs) as usize)
        .map(|i| {
            let since = (i as f64 / fs) % 0.5;
            let env = (-since * 4.0).exp();
            let mut s = 0.0;
            for (phase, f) in phases.iter_mut().zip(notes) {
                let dt = f / fs;
                s += 2.0 * *phase - 1.0 - blep(*phase, dt);
                *phase = (*phase + dt).fract();
            }
            (0.11 * env * s) as f32
        })
        .collect()
}

/// Phrases of the guitar engine's étude, rendered as DI at 48 kHz.
fn etude(names: &[&str]) -> Vec<f32> {
    use guitar::score::{Options, compile};
    let score = guitar::etude::score();
    let mut all = Vec::new();
    for phrase in guitar::etude::phrases() {
        if !names.contains(&phrase.name) {
            continue;
        }
        let perf = compile(
            &score,
            phrase.track,
            phrase.bars,
            48_000,
            &Options::default(),
        )
        .expect("the étude compiles");
        let mut guitar = guitar::Guitar::new(&perf.setup, 48_000);
        let mut out = vec![0.0f32; perf.frames as usize];
        let (mut cursor, mut scratch) = (0, Vec::new());
        for (i, block) in out.chunks_mut(128).enumerate() {
            perf.render_block(
                &mut guitar,
                &mut cursor,
                (i * 128) as u64,
                block,
                &mut scratch,
            );
        }
        all.extend(out);
    }
    all
}

fn run(amp: &mut BuiltinAmp, input: &[f32], block: usize) -> Vec<f32> {
    let mut io = input.to_vec();
    for chunk in io.chunks_mut(block) {
        amp.process(chunk);
    }
    io
}

fn rms_db(x: &[f32]) -> f64 {
    let sum: f64 = x.iter().map(|s| f64::from(*s).powi(2)).sum();
    10.0 * (sum / x.len().max(1) as f64).max(1e-30).log10()
}

/// Energy (dB) in `lo..hi` Hz relative to the whole spectrum.
fn band_share_db(x: &[f32], fs: u32, lo: f64, hi: f64) -> f64 {
    use realfft::RealFftPlanner;
    let n = x.len().next_power_of_two() / 2;
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let mut buf: Vec<f32> = x[..n].to_vec();
    let mut spec = fft.make_output_vec();
    fft.process(&mut buf, &mut spec).unwrap();
    let (mut band, mut all) = (0.0f64, 0.0f64);
    for (k, c) in spec.iter().enumerate() {
        let f = k as f64 * f64::from(fs) / n as f64;
        let e = f64::from(c.norm_sqr());
        all += e;
        if (lo..hi).contains(&f) {
            band += e;
        }
    }
    10.0 * (band / all).log10()
}

#[test]
fn the_amp_can_move_to_the_audio_thread() {
    fn is_send<T: Send + 'static>() {}
    is_send::<BuiltinAmp>();
}

#[test]
fn processing_does_not_allocate() {
    let input = strums(0.5, 48_000);
    for preset in Preset::ALL {
        let mut amp = BuiltinAmp::new(preset, 48_000).unwrap();
        let mut io = input.clone();
        let before = audio::audio_thread_allocations();
        audio::set_audio_thread(true);
        for chunk in io.chunks_mut(128) {
            amp.process(chunk);
        }
        amp.reset();
        audio::set_audio_thread(false);
        assert_eq!(audio::audio_thread_allocations(), before, "{preset:?}");
    }
}

#[test]
fn silence_in_is_silence_out() {
    for preset in Preset::ALL {
        for rate in [44_100, 48_000, 96_000] {
            let mut amp = BuiltinAmp::new(preset, rate).unwrap();
            let out = run(&mut amp, &vec![0.0; rate as usize], 128);
            let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak < 1e-5, "{preset:?} at {rate}: {peak}");
        }
    }
}

#[test]
fn sound_dies_away_without_denormals() {
    // After playing, long silence: the output reaches exact zero and never passes through
    // subnormal values (which are slow on x86).
    for preset in Preset::ALL {
        let mut amp = BuiltinAmp::new(preset, 48_000).unwrap();
        run(&mut amp, &strums(0.5, 48_000), 128);
        let out = run(&mut amp, &vec![0.0; 3 * 48_000], 128);
        assert!(out.iter().all(|s| !s.is_subnormal()), "{preset:?}");
        let tail = &out[out.len() - 4800..];
        assert!(tail.iter().all(|s| s.abs() < 1e-6), "{preset:?}");
    }
}

#[test]
fn block_size_does_not_change_the_output() {
    let input = strums(0.3, 48_000);
    for preset in Preset::ALL {
        let a = run(&mut BuiltinAmp::new(preset, 48_000).unwrap(), &input, 128);
        let b = run(&mut BuiltinAmp::new(preset, 48_000).unwrap(), &input, 37);
        assert_eq!(a, b, "{preset:?}");
    }
}

#[test]
fn reset_returns_to_the_start() {
    let input = strums(0.3, 48_000);
    let mut amp = BuiltinAmp::new(Preset::HighGain, 48_000).unwrap();
    let first = run(&mut amp, &input, 128);
    amp.reset();
    let second = run(&mut amp, &input, 128);
    let diff = first
        .iter()
        .zip(&second)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(diff < 1e-4, "{diff}");
}

#[test]
fn every_rate_sounds_alike() {
    // The same strums at 44.1, 48, 88.2 and 96 kHz: finite, about as loud, and with about
    // the same share of upper mids.
    for preset in Preset::ALL {
        let mut levels = Vec::new();
        for rate in [44_100, 48_000, 88_200, 96_000] {
            let mut amp = BuiltinAmp::new(preset, rate).unwrap();
            let out = run(&mut amp, &strums(1.0, rate), 128);
            assert!(out.iter().all(|s| s.is_finite()), "{preset:?} at {rate}");
            levels.push((
                rate,
                rms_db(&out),
                band_share_db(&out, rate, 1000.0, 5000.0),
            ));
        }
        let (_, l0, b0) = levels[1];
        for &(rate, l, b) in &levels {
            assert!(
                (l - l0).abs() < 1.5,
                "{preset:?} at {rate}: {l:.1} vs {l0:.1} dB"
            );
            assert!(
                (b - b0).abs() < 2.0,
                "{preset:?} at {rate}: {b:.1} vs {b0:.1} dB"
            );
        }
    }
}

#[test]
fn unsupported_rates_are_refused() {
    assert!(BuiltinAmp::new(Preset::Clean, 0).is_err());
    assert!(BuiltinAmp::new(Preset::Clean, 1_000_000).is_err());
}

#[test]
fn presets_play_about_equally_loud() {
    let input = strums(2.0, 48_000);
    let levels: Vec<(Preset, f64)> = Preset::ALL
        .iter()
        .map(|&p| {
            let out = run(&mut BuiltinAmp::new(p, 48_000).unwrap(), &input, 128);
            (p, rms_db(&out))
        })
        .collect();
    for &(p, l) in &levels {
        assert!((-26.0..-12.0).contains(&l), "{p:?}: {l:.1} dB RMS");
    }
}

#[test]
fn high_gain_is_brighter_and_more_compressed_than_clean() {
    // The guitar engine's strumming and riff phrases, as a player would hear them.
    let input = etude(&["strumming", "palm-muted-riff"]);
    // Brightness: the upper mids (1–5 kHz) against the bass (below 250 Hz), in dB.
    let measure = |p: Preset| {
        let out = run(&mut BuiltinAmp::new(p, 48_000).unwrap(), &input, 128);
        let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let crest = 20.0 * f64::from(peak).log10() - rms_db(&out);
        let tilt =
            band_share_db(&out, 48_000, 1000.0, 5000.0) - band_share_db(&out, 48_000, 20.0, 250.0);
        (tilt, crest)
    };
    let (clean_tilt, clean_crest) = measure(Preset::Clean);
    let (crunch_tilt, _) = measure(Preset::Crunch);
    let (high_tilt, high_crest) = measure(Preset::HighGain);
    assert!(
        high_tilt > clean_tilt + 4.0,
        "{high_tilt:.1} vs {clean_tilt:.1}"
    );
    assert!(
        crunch_tilt > clean_tilt + 4.0,
        "{crunch_tilt:.1} vs {clean_tilt:.1}"
    );
    assert!(
        high_crest < clean_crest - 3.0,
        "{high_crest:.1} vs {clean_crest:.1}"
    );
}

#[test]
fn the_cabinet_rolls_off_the_treble() {
    // White-ish noise through each cabinet: well below the mids above 8 kHz.
    for cab in [Cabinet::Combo1x12, Cabinet::Closed4x12, Cabinet::Bass4x10] {
        let ir = cab.impulse(48_000);
        let mut conv = Convolver::new(&ir, 128).unwrap();
        let mut seed = 1u32;
        let mut noise: Vec<f32> = (0..65_536)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
            })
            .collect();
        conv.process(&mut noise);
        let mids = band_share_db(&noise, 48_000, 500.0, 3000.0);
        let highs = band_share_db(&noise, 48_000, 8000.0, 20_000.0);
        assert!(highs < mids - 15.0, "{cab:?}: {highs:.1} vs {mids:.1}");
    }
}

#[test]
fn presets_have_names() {
    for p in Preset::ALL {
        assert_eq!(Preset::from_name(p.name()), Some(p));
    }
    assert_eq!(Preset::from_name("loud"), None);
}

/// The preset's own knob settings change nothing: the amp sounds as it did without knobs.
#[test]
fn the_presets_controls_sound_like_the_preset() {
    let input = strums(1.0, 48_000);
    for preset in Preset::ALL {
        let mut plain = BuiltinAmp::new(preset, 48_000).unwrap();
        let mut knobs = BuiltinAmp::with_controls(preset, 48_000, preset.controls()).unwrap();
        assert_eq!(
            run(&mut plain, &input, 128),
            run(&mut knobs, &input, 128),
            "{preset:?}"
        );
    }
}

/// Gain drives the amp harder, Volume sets its level, the tone pots shape its tone; turning
/// them while it plays doesn't allocate.
#[test]
fn the_knobs_change_the_sound_without_allocating() {
    let input = strums(1.0, 48_000);
    let base = Preset::Crunch.controls();
    let level = |c: Controls| {
        let mut amp = BuiltinAmp::with_controls(Preset::Crunch, 48_000, c).unwrap();
        rms_db(&run(&mut amp, &input, 128)[24_000..])
    };
    let reference = level(base);
    let quiet = level(Controls {
        volume_db: -12.0,
        ..base
    });
    assert!(
        (reference - quiet - 12.0).abs() < 0.1,
        "{reference} {quiet}"
    );
    let louder = level(Controls { gain: 10.0, ..base });
    assert!(louder > reference, "{louder} {reference}");
    let mut amp = BuiltinAmp::with_controls(Preset::Crunch, 48_000, base).unwrap();
    let dull = Controls {
        treble: 0.0,
        ..base
    };
    let mut dull_amp = BuiltinAmp::with_controls(Preset::Crunch, 48_000, dull).unwrap();
    let bright = band_share_db(&run(&mut amp, &input, 128), 48_000, 2000.0, 6000.0);
    let dark = band_share_db(&run(&mut dull_amp, &input, 128), 48_000, 2000.0, 6000.0);
    assert!(bright > dark + 1.0, "{bright} {dark}");

    let mut amp = BuiltinAmp::new(Preset::HighGain, 48_000).unwrap();
    let mut io = input[..4096].to_vec();
    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    amp.set_controls(Controls {
        gain: 2.0,
        volume_db: -6.0,
        bass: 9.0,
        middle: 1.0,
        treble: 3.0,
    });
    for block in io.chunks_mut(128) {
        amp.process(block);
    }
    let after = audio::audio_thread_allocations();
    audio::set_audio_thread(false);
    assert_eq!(after, before);
    assert!(io.iter().all(|x| x.is_finite()));
}
