// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::f64::consts::PI;

use crate::score::{Options, Performance, harmonic_number};
use crate::string::StringVoice;
use crate::testkit::compile;
use crate::{Action, Attack, Event, Guitar, Kind, Mute, Pickup, Setup, Touch, etude};

pub(super) const FS: u32 = 48000;

fn pluck(pitch: f32) -> Action {
    Action::Pluck {
        pitch,
        velocity: 0.8,
        attack: Attack::Pick,
        mute: Mute::Open,
        harmonic: 1,
        upstroke: false,
        touch: Touch::default(),
    }
}

/// Renders `seconds` with `actions` at the given times (seconds) on their strings.
pub(super) fn render(setup: &Setup, actions: &[(f64, u8, Action)], seconds: f64) -> Vec<f32> {
    let mut guitar = Guitar::new(setup, FS);
    let total = (seconds * f64::from(FS)) as usize;
    let mut out = vec![0.0f32; total];
    let block = 128;
    let mut next = 0;
    for (b, chunk) in out.chunks_mut(block).enumerate() {
        let start = b * block;
        let mut events = Vec::new();
        while let Some(&(t, string, action)) = actions.get(next) {
            let frame = (t * f64::from(FS)) as usize;
            if frame >= start + chunk.len() {
                break;
            }
            events.push(Event {
                frame: (frame - start) as u32,
                string,
                action,
            });
            next += 1;
        }
        guitar.process(&events, chunk);
    }
    out
}

/// Strength of frequency `f` in `x` (Hann-windowed DFT bin at exactly `f`).
fn magnitude(x: &[f32], f: f64) -> f64 {
    let n = x.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &s) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * PI * i as f64 / n).cos();
        let phase = 2.0 * PI * f * i as f64 / f64::from(FS);
        re += f64::from(s) * w * phase.cos();
        im += f64::from(s) * w * phase.sin();
    }
    (re * re + im * im).sqrt()
}

/// The strongest frequency within ±60 cents of `expected`, in cents from it.
fn cents_off(x: &[f32], expected: f64) -> f64 {
    let at = |c: f64| magnitude(x, expected * (c / 1200.0).exp2());
    let coarse = (-15..=15)
        .map(|i| f64::from(i) * 4.0)
        .max_by(|a, b| at(*a).total_cmp(&at(*b)))
        .unwrap();
    (-16..=16)
        .map(|i| coarse + f64::from(i) * 0.25)
        .max_by(|a, b| at(*a).total_cmp(&at(*b)))
        .unwrap()
}

fn hz(pitch: f64) -> f64 {
    440.0 * ((pitch - 69.0) / 12.0).exp2()
}

pub(super) fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

/// Checks the pitch of string `string` at `fret`, 0.2–0.7 s after the pluck.
fn assert_in_tune(setup: &Setup, string: u8, fret: u8) {
    let pitch = f64::from(setup.tuning[usize::from(string)] + fret);
    let out = render(setup, &[(0.0, string, pluck(pitch as f32))], 0.7);
    let window = &out[(0.2 * f64::from(FS)) as usize..];
    let off = cents_off(window, hz(pitch));
    assert!(
        off.abs() <= 3.0,
        "{:?} string {string} fret {fret} (MIDI {pitch}): {off:+.2} cents",
        setup.kind
    );
}

#[test]
fn guitars_and_basses_play_in_tune() {
    let six = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    for (string, fret) in [(0, 0), (0, 5), (2, 7), (3, 12), (5, 0), (5, 12), (5, 22)] {
        assert_in_tune(&six, string, fret);
    }
    // 8-string: F#1 to E4.
    let eight = Setup::new(Kind::Guitar, vec![30, 35, 40, 45, 50, 55, 59, 64]);
    assert_in_tune(&eight, 0, 0);
    assert_in_tune(&eight, 1, 3);
    // 5-string bass: B0 to G2.
    let bass = Setup::new(Kind::Bass, vec![23, 28, 33, 38, 43]);
    for (string, fret) in [(0, 0), (1, 5), (4, 0), (4, 15)] {
        assert_in_tune(&bass, string, fret);
    }
}

#[test]
fn a_bend_reaches_its_pitch() {
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    let actions = [
        (0.0, 4, pluck(66.0)),
        (
            0.1,
            4,
            Action::Glide {
                to: 68.0,
                frames: 4800,
                stepped: false,
            },
        ),
    ];
    let out = render(&setup, &actions, 0.9);
    let off = cents_off(&out[(0.35 * f64::from(FS)) as usize..], hz(68.0));
    assert!(off.abs() <= 5.0, "{off:+.2} cents");
}

#[test]
fn a_stepped_slide_ends_on_the_target_fret() {
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    let actions = [
        (0.0, 3, pluck(57.0)),
        (
            0.05,
            3,
            Action::Glide {
                to: 62.0,
                frames: 4800,
                stepped: true,
            },
        ),
    ];
    let out = render(&setup, &actions, 0.8);
    let off = cents_off(&out[(0.3 * f64::from(FS)) as usize..], hz(62.0));
    assert!(off.abs() <= 5.0, "{off:+.2} cents");
}

#[test]
fn notes_ring_and_releases_damp() {
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    let s = |t: f64| (t * f64::from(FS)) as usize;
    let ringing = render(&setup, &[(0.0, 0, pluck(40.0))], 2.0);
    let early = rms(&ringing[s(0.1)..s(0.3)]);
    let late = rms(&ringing[s(1.6)..s(1.8)]);
    // An open low E rings for seconds: less than 20 dB down after 1.5 s.
    assert!(late > early * 0.1, "early {early:.4}, late {late:.4}");

    let released = render(
        &setup,
        &[(0.0, 0, pluck(40.0)), (0.3, 0, Action::Release)],
        1.0,
    );
    let after = rms(&released[s(0.8)..s(1.0)]);
    assert!(
        after < early * 1e-3,
        "early {early:.4}, after release {after:.6}"
    );
}

#[test]
fn a_palm_mute_keeps_its_body_and_loses_its_treble() {
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    let s = |t: f64| (t * f64::from(FS)) as usize;
    let note = |mute: Mute| {
        render(
            &setup,
            &[(
                0.0,
                0,
                Action::Pluck {
                    pitch: 40.0,
                    velocity: 0.8,
                    attack: Attack::Pick,
                    mute,
                    harmonic: 1,
                    upstroke: false,
                    touch: Touch::default(),
                },
            )],
            1.0,
        )
    };
    let open = note(Mute::Open);
    let palm = note(Mute::Palm);
    let attack = |x: &[f32]| rms(&x[..s(0.03)]);
    // The pick strikes as hard as ever: within 10 dB of an open note at first …
    assert!(
        attack(&palm) > attack(&open) * 0.316,
        "open {:.4}, palm {:.4}",
        attack(&open),
        attack(&palm)
    );
    // … the palm near the bridge barely damps the fundamental, which keeps ringing (the
    // "chug") …
    let later = s(0.3)..s(0.5);
    let f0 = hz(40.0);
    let body = |x: &[f32]| magnitude(&x[later.clone()], f0);
    assert!(
        body(&palm) > body(&open) * 0.3,
        "fundamental after 0.3 s: open {:.4}, palm {:.4}",
        body(&open),
        body(&palm)
    );
    // … and stops the partials with an antinode near it: the 12th is gone by then.
    let treble = |x: &[f32]| magnitude(&x[later.clone()], 12.0 * f0);
    assert!(
        treble(&palm) < treble(&open) * 0.03,
        "12th partial after 0.3 s: open {:.5}, palm {:.5}",
        treble(&open),
        treble(&palm)
    );
}

#[test]
fn a_new_pluck_stops_the_old_note_on_its_string() {
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    let out = render(&setup, &[(0.0, 2, pluck(50.0)), (0.3, 2, pluck(57.0))], 1.0);
    let window = &out[(0.5 * f64::from(FS)) as usize..];
    // The old pitch is well below the new one.
    let old = magnitude(window, hz(50.0));
    let new = magnitude(window, hz(57.0));
    assert!(old < new * 0.1, "old {old:.3}, new {new:.3}");
}

#[test]
fn harmonics_sound_an_overtone() {
    assert_eq!(harmonic_number(12.0), Some(2));
    assert_eq!(harmonic_number(7.0), Some(3));
    assert_eq!(harmonic_number(5.0), Some(4));
    assert_eq!(harmonic_number(4.0), Some(5));
    assert_eq!(harmonic_number(19.0), Some(3));
    assert_eq!(harmonic_number(1.0), None);
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    let out = render(
        &setup,
        &[(
            0.0,
            5,
            Action::Pluck {
                pitch: 64.0,
                velocity: 0.8,
                attack: Attack::Pick,
                mute: Mute::Open,
                harmonic: 3,
                upstroke: false,
                touch: Touch::default(),
            },
        )],
        0.7,
    );
    let expected = hz(64.0) * 3.0;
    let off = cents_off(&out[(0.2 * f64::from(FS)) as usize..], expected);
    assert!(off.abs() <= 3.0, "{off:+.2} cents");
}

#[test]
fn the_etude_compiles_and_renders() {
    let score = etude::score();
    for phrase in etude::phrases() {
        let perf = compile(
            &score,
            phrase.track,
            phrase.bars.clone(),
            FS,
            &Options::default(),
        )
        .unwrap();
        assert!(perf.notes > 0, "{}", phrase.name);
        assert!(perf.events.windows(2).all(|w| w[0].0 <= w[1].0));
        let mut guitar = Guitar::new(&perf.setup, FS);
        let mut out = vec![0.0f32; perf.frames as usize];
        let mut cursor = 0;
        let mut scratch = Vec::with_capacity(256);
        for (b, chunk) in out.chunks_mut(128).enumerate() {
            perf.render_block(
                &mut guitar,
                &mut cursor,
                (b * 128) as u64,
                chunk,
                &mut scratch,
            );
        }
        assert_eq!(cursor, perf.events.len(), "{}", phrase.name);
        let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(out.iter().all(|s| s.is_finite()), "{}", phrase.name);
        // A DI level: audible, never near clipping.
        assert!(peak > 0.01 && peak < 0.9, "{}: peak {peak}", phrase.name);
    }
}

#[test]
fn a_release_never_cuts_the_next_note_on_its_string() {
    // Starts are humanized and strummed, written ends are not: the next note on a string can
    // start a moment before the previous one ends. That note's release must not land after
    // the new pluck, or it damps the new note to a click.
    let score = etude::score();
    for phrase in etude::phrases() {
        for seed in 1..=20 {
            let options = Options {
                seed,
                ..Options::default()
            };
            let perf = compile(&score, phrase.track, phrase.bars.clone(), FS, &options).unwrap();
            let mut started = [None::<u64>; 16];
            for &(frame, string, action) in &perf.events {
                let last = &mut started[usize::from(string)];
                match action {
                    Action::Pluck { .. } | Action::Legato { .. } => *last = Some(frame),
                    Action::Release => {
                        // Every note lasts at least 30 ms; a release within 10 ms of a pluck
                        // belongs to the note before.
                        let since = last.map_or(u64::MAX, |start| frame - start);
                        assert!(
                            since >= u64::from(FS / 100),
                            "{} seed {seed}: a release {since} frames after a pluck",
                            phrase.name
                        );
                    }
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn the_compiler_performs_techniques() {
    let score = etude::score();
    let lead = etude::phrases()
        .into_iter()
        .find(|p| p.name == "lead")
        .unwrap();
    let options = Options {
        humanize: 0.0,
        ..Options::default()
    };
    let perf = compile(&score, lead.track, lead.bars, FS, &options).unwrap();
    let count = |f: &dyn Fn(&Action) -> bool| perf.events.iter().filter(|e| f(&e.2)).count();
    // Pull-off 8→5, hammer-on 7→9, legato slide 7→9.
    assert_eq!(
        count(&|a| matches!(
            a,
            Action::Legato {
                attack: Attack::Pull,
                ..
            }
        )),
        1
    );
    assert_eq!(
        count(&|a| matches!(
            a,
            Action::Legato {
                attack: Attack::Hammer,
                ..
            }
        )),
        1
    );
    assert_eq!(
        count(&|a| matches!(
            a,
            Action::Legato {
                attack: Attack::Slide,
                ..
            }
        )),
        1
    );
    // Bend up (one glide), bend and release (two), the legato slide (one).
    assert_eq!(count(&|a| matches!(a, Action::Glide { .. })), 4);
    assert_eq!(
        count(&|a| matches!(a, Action::Vibrato { depth, .. } if *depth > 0.0)),
        1
    );

    // Strums: the pick crosses the six strings in about 20 ms, low to high on a downstroke.
    let strum = etude::phrases()
        .into_iter()
        .find(|p| p.name == "strumming")
        .unwrap();
    let perf = compile(&score, strum.track, strum.bars, FS, &options).unwrap();
    let first: Vec<(u64, u8)> = perf
        .events
        .iter()
        .filter(|e| matches!(e.2, Action::Pluck { .. }))
        .take(6)
        .map(|e| (e.0, e.1))
        .collect();
    assert_eq!(
        first.iter().map(|e| e.1).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4, 5]
    );
    let spread = first[5].0 - first[0].0;
    assert!(
        spread > u64::from(FS) / 100 && spread < u64::from(FS) / 25,
        "{spread} frames"
    );
}

/// The ideal plucked string, plucked at `beta` of its length from the bridge, at `phase`
/// (0–1) of a period after release: d'Alembert's two half-size copies of the released
/// triangle travelling in opposite directions, reflected (inverted) at both ends.
fn ideal_string(beta: f64, phase: f64, points: usize) -> Vec<f64> {
    let triangle = |x: f64| {
        if x <= beta {
            x / beta
        } else {
            (1.0 - x) / (1.0 - beta)
        }
    };
    // The triangle continued as an odd function with a period of twice the string.
    let odd = |x: f64| {
        let x = x.rem_euclid(2.0);
        if x < 1.0 {
            triangle(x)
        } else {
            -triangle(2.0 - x)
        }
    };
    (0..points)
        .map(|p| {
            let x = p as f64 / (points - 1) as f64;
            0.5 * (odd(x - 2.0 * phase) + odd(x + 2.0 * phase))
        })
        .collect()
}

fn correlation(a: &[f32], b: &[f64]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| f64::from(*x) * y).sum();
    let na: f64 = a.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>().sqrt();
    let nb: f64 = b.iter().map(|y| y * y).sum::<f64>().sqrt();
    dot / (na * nb).max(1e-30)
}

/// The phase of the ideal string that looks most like `shape`, and how alike they are.
fn closest_phase(shape: &[f32], beta: f64) -> (f64, f64) {
    (0..400)
        .map(|k| {
            let phase = f64::from(k) / 400.0;
            (
                phase,
                correlation(shape, &ideal_string(beta, phase, shape.len())),
            )
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}

/// Checks the model's string against the ideal plucked string for 8 eighths of a period
/// after the first two periods; returns the lowest correlation.
fn string_motion(spec: crate::string::StringSpec, string: usize) -> f64 {
    let fs = f64::from(FS);
    let mut voice = StringVoice::new(spec, fs, 1);
    voice.pluck(
        spec.open_pitch,
        0.9,
        Attack::Pick,
        Mute::Open,
        1,
        false,
        Touch::default(),
    );
    let period = fs / hz(spec.open_pitch);
    let beta = spec.pluck_position / spec.scale;
    let mut out = vec![0.0f32; (2.0 * period).round() as usize];
    voice.render(&mut out);
    let mut shapes = Vec::new();
    for step in 0..8 {
        let shape = voice.shape(201);
        let peak = shape.iter().fold(0.0f32, |m, y| m.max(y.abs()));
        // A string fixed at both ends: no net slope in the loop.
        assert!(
            shape[0].abs() < 0.05 * peak && shape[200].abs() < 0.05 * peak,
            "string {string} step {step}: ends at {:.4} and {:.4} of {peak:.4}",
            shape[0],
            shape[200]
        );
        shapes.push(shape);
        let mut out = vec![0.0f32; (period / 8.0).round() as usize];
        voice.render(&mut out);
    }
    // Where the ideal string is in its cycle when we start looking: released from rest, it
    // looks the same at phase φ and 1 − φ, so the first shape leaves two possibilities. From
    // there the model must keep moving like it, an eighth of a period per step.
    let first = closest_phase(&shapes[0], beta).0;
    [first, 1.0 - first]
        .into_iter()
        .map(|start| {
            shapes
                .iter()
                .enumerate()
                .map(|(step, shape)| {
                    let phase = start + step as f64 / 8.0;
                    correlation(shape, &ideal_string(beta, phase, 201))
                })
                .fold(1.0f64, f64::min)
        })
        .fold(-1.0f64, f64::max)
}

#[test]
fn a_plucked_string_moves_as_two_travelling_kinks() {
    // The owner's question (2026-11-15): a plucked string doesn't swing as a sine but as a
    // triangle whose corners run up and down the string. Rebuild the model's string shape
    // from its loop and compare it, an eighth of a period at a time, with the ideal plucked
    // string (d'Alembert's solution).
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    for (string, spec) in setup.strings().into_iter().enumerate() {
        // Without stiffness and losses the model is the ideal string, up to the rounding of
        // the corner by the pick's width (measured 2026-11-15: correlation 0.980–0.999; the
        // higher strings lower, as an eighth of their period is rounded to whole samples).
        let ideal = crate::string::StringSpec {
            inharmonicity: 0.0,
            t60: 1000.0,
            t60_high: 1000.0,
            ..spec
        };
        let ideal_alike = string_motion(ideal, string);
        assert!(
            ideal_alike > 0.975,
            "ideal string {string}: correlation {ideal_alike:.4}"
        );
        // With them, the kinks round off and the high partials run ahead (stiffness), but
        // the shape stays that of the plucked string (0.981–0.998).
        let alike = string_motion(spec, string);
        assert!(alike > 0.975, "string {string}: correlation {alike:.4}");
    }
}

#[test]
fn a_strum_shares_one_stroke_and_crosses_the_strings_in_order() {
    let score = etude::score();
    let strum = etude::phrases()
        .into_iter()
        .find(|p| p.name == "strumming")
        .unwrap();
    for seed in 1..=10 {
        let options = Options {
            seed,
            ..Options::default()
        };
        let perf = compile(&score, strum.track, strum.bars.clone(), FS, &options).unwrap();
        let plucks: Vec<(u64, u8, Touch, bool)> = perf
            .events
            .iter()
            .filter_map(|e| match e.2 {
                Action::Pluck {
                    touch, upstroke, ..
                } => Some((e.0, e.1, touch, upstroke)),
                _ => None,
            })
            .collect();
        // Group the plucks into strums: a new strum starts after a gap of 30 ms.
        let mut strums: Vec<Vec<(u64, u8, Touch, bool)>> = Vec::new();
        for p in plucks {
            match strums.last_mut() {
                Some(last) if p.0 - last.last().unwrap().0 < u64::from(FS) * 3 / 100 => {
                    last.push(p)
                }
                _ => strums.push(vec![p]),
            }
        }
        let mut touches = Vec::new();
        for strum in strums.iter().filter(|s| s.len() >= 3) {
            // One movement of the hand: the same touch on every string …
            assert!(strum.iter().all(|p| p.2 == strum[0].2), "seed {seed}");
            touches.push(strum[0].2);
            // … crossing the strings in order: up from the lowest on a downstroke.
            let strings: Vec<u8> = strum.iter().map(|p| p.1).collect();
            let mut sorted = strings.clone();
            sorted.sort_unstable();
            if strum[0].3 {
                sorted.reverse();
            }
            assert_eq!(strings, sorted, "seed {seed}");
            // At an even pace: the time between two strings is the same for each step.
            let steps: Vec<f64> = strum
                .windows(2)
                .map(|w| (w[1].0 - w[0].0) as f64 / f64::from(w[0].1.abs_diff(w[1].1)))
                .collect();
            for s in &steps {
                assert!((s - steps[0]).abs() <= 1.5, "seed {seed}: steps {steps:?}");
            }
        }
        // But no two strums alike.
        assert!(touches.len() >= 4);
        for pair in touches.windows(2) {
            assert_ne!(pair[0], pair[1], "seed {seed}");
        }
    }
}

/// The plucks of a compiled phrase: (frame, string, attack, upstroke, touch).
fn plucks(phrase: &str, options: &Options) -> Vec<(u64, u8, Attack, bool, Touch)> {
    let score = etude::score();
    let p = etude::phrases()
        .into_iter()
        .find(|p| p.name == phrase)
        .unwrap();
    compile(&score, p.track, p.bars, FS, options)
        .unwrap()
        .events
        .iter()
        .filter_map(|e| match e.2 {
            Action::Pluck {
                attack,
                upstroke,
                touch,
                ..
            } => Some((e.0, e.1, attack, upstroke, touch)),
            _ => None,
        })
        .collect()
}

#[test]
fn chords_that_skip_strings_are_fingerpicked() {
    // The fingerstyle phrase's chords skip strings: fingers, not a pick, each string plucked
    // by its own finger: at nearly the same time, in no particular order, each a little
    // differently.
    let options = Options::default();
    let notes = plucks("fingerstyle", &options);
    assert!(notes.iter().all(|n| n.2 == Attack::Finger && !n.3));
    // The first pinch: strings 0, 3 and 5 within a few milliseconds.
    let pinch: Vec<_> = notes.iter().take(3).collect();
    let mut strings: Vec<u8> = pinch.iter().map(|n| n.1).collect();
    strings.sort_unstable();
    assert_eq!(strings, [0, 3, 5]);
    let spread =
        pinch.iter().map(|n| n.0).max().unwrap() - pinch.iter().map(|n| n.0).min().unwrap();
    assert!(spread < u64::from(FS) * 9 / 1000, "{spread} frames");
    assert_ne!(pinch[0].4, pinch[1].4);

    // The same chords with a pick (the strumming phrase) are strummed by one stroke.
    let strummed = plucks("strumming", &options);
    assert!(strummed.iter().all(|n| n.2 == Attack::Pick));
}

#[test]
fn marked_strokes_are_played_as_written() {
    let options = Options {
        humanize: 0.0,
        ..Options::default()
    };
    let notes = plucks("stroke-marks", &options);
    let beat = |i: usize| &notes[6 * i..6 * i + 6];
    // A brush down over a 32nd (75 ms at 100 BPM) from the lowest string, starting on the
    // beat; then one up from the highest.
    let down = beat(0);
    assert_eq!(
        down.iter().map(|n| n.1).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4, 5]
    );
    assert_eq!(down[0].0, 0);
    assert_eq!(down[5].0 - down[0].0, u64::from(FS) * 75 / 1000);
    let up = beat(1);
    assert_eq!(
        up.iter().map(|n| n.1).collect::<Vec<_>>(),
        [5, 4, 3, 2, 1, 0]
    );
    assert!(up.iter().all(|n| n.3));
    // Two upstrokes in a row where alternate picking would go down then up: the marks win.
    let ups: Vec<_> = notes[12..22].iter().collect();
    assert!(ups.iter().all(|n| n.3), "{ups:?}");
    // A rolled chord takes longer than a strum (40 ms per string).
    let rolled = &notes[22..];
    assert_eq!(rolled.len(), 6);
    assert!(rolled[5].0 - rolled[0].0 >= u64::from(FS) / 6);
}

/// Brightness of a signal: RMS of its slope (first difference) over its RMS, which weighs
/// each frequency by itself, i.e. a rough spectral centroid in Hz.
fn brightness(x: &[f32]) -> f64 {
    let slope: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
    rms(&slope) / rms(x) * f64::from(FS) / (2.0 * PI)
}

#[test]
fn single_coils_are_brighter_than_humbuckers_and_bridge_than_neck() {
    let open_d = |pickup: Pickup| {
        let mut setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
        setup.pickup = pickup;
        brightness(&render(&setup, &[(0.0, 2, pluck(50.0))], 0.5))
    };
    let all: Vec<(&str, f64)> = Pickup::ALL
        .iter()
        .map(|&(name, p)| (name, open_d(p)))
        .collect();
    let of = |wanted: &str| all.iter().find(|(name, _)| *name == wanted).unwrap().1;
    assert!(of("neck-humbucker") < of("bridge-humbucker"));
    assert!(of("neck-single") < of("middle-single"));
    assert!(of("middle-single") < of("bridge-single"));
    assert!(of("neck-humbucker") < of("neck-single"));
    // The Strat's in-between settings sound two coils in parallel: brighter than the neck
    // humbucker by far (the clean part of the blind tests, ADR 0005 "Brightness").
    assert!(of("bridge-middle") > 1.4 * of("neck-humbucker"));
}

/// One bar of 4/4 with `beats` on a standard-tuned guitar, compiled at 120 quarters per
/// minute.
pub(super) fn bar_of(beats: Vec<model::Beat>) -> Performance {
    bar_in_section(beats, None)
}

/// [`bar_of`] with the bar in a section that has `groove`.
fn bar_in_section(beats: Vec<model::Beat>, groove: Option<model::Groove>) -> Performance {
    let score = section_score(beats, groove);
    let options = Options {
        humanize: 0.0,
        ..Options::default()
    };
    compile(&score, 0, 0..1, FS, &options).unwrap()
}

/// One bar of 4/4 with `beats` on a standard-tuned guitar, in a section that has `groove`.
fn section_score(beats: Vec<model::Beat>, groove: Option<model::Groove>) -> model::Score {
    use model::{
        Bar, Clef, Instrument, InstrumentKind, KeySignature, MasterBar, Staff, Track, TripletFeel,
        Voice,
    };
    let mut ids = model::IdGen::default();
    model::Score {
        master_bars: vec![MasterBar {
            id: ids.next_id(),
            time_signature: timing::TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            key_signature: KeySignature::default(),
            repeat_start: false,
            repeat_end: None,
            alternate_endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel: TripletFeel::None,
            double_bar: false,
            free_time: false,
            fermatas: Vec::new(),
            pickup: false,
        }],
        sections: vec![model::Section {
            id: ids.next_id(),
            first_bar: 0,
            letter: String::new(),
            name: String::new(),
            groove,
        }],
        tracks: vec![Track {
            drum_lanes: None,
            notation: Default::default(),
            humanize: Default::default(),
            id: ids.next_id(),
            name: String::new(),
            short_name: String::new(),
            color: [0; 3],
            instrument: Instrument {
                kind: InstrumentKind::Fretted,
                gp_type: String::new(),
                midi_program: 29,
                midi_bank: 0,
                drum_pieces: Vec::new(),
                pickup: None,
                gp_sound: model::GpSound::default(),
            },
            staves: vec![Staff {
                id: ids.next_id(),
                tuning: vec![40, 45, 50, 55, 59, 64],
                capo_fret: 0,
                bars: vec![Bar {
                    simile: None,
                    clef_octave: None,
                    clef: Clef::Treble,
                    voices: vec![Voice { slot: 0, beats }],
                }],
                regions: Vec::new(),
                chords: Vec::new(),
            }],
        }],
        ..model::Score::default()
    }
}

pub(super) fn quarter(marks: model::BeatMarks, notes: Vec<model::Note>) -> model::Beat {
    model::Beat {
        id: model::Id {
            origin: 9,
            counter: 1,
        },
        duration: model::Duration {
            value: model::NoteValue::Quarter,
            dots: 0,
            tuplet: None,
        },
        grace: None,
        dynamic: model::Dynamic::MF,
        stroke: None,
        marks,
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes,
    }
}

pub(super) fn fretted(string: u8, fret: u8, effects: model::NoteEffects) -> model::Note {
    model::Note {
        id: model::Id {
            origin: 9,
            counter: 10 + u32::from(string) * 100 + u32::from(fret),
        },
        pitch: model::NotePitch::Fretted { string, fret },
        tied: false,
        effects,
    }
}

#[test]
fn a_trill_hammers_and_pulls_between_its_notes() {
    let trill = model::NoteEffects {
        trill: Some(7),
        ..Default::default()
    };
    let perf = bar_of(vec![quarter(
        model::BeatMarks::default(),
        vec![fretted(0, 5, trill)],
    )]);
    // Four sixteenths: one pluck, then hammer-on, pull-off, hammer-on at 45 and 47.
    let pitches: Vec<(bool, f32)> = perf
        .events
        .iter()
        .filter_map(|&(_, _, a)| match a {
            Action::Pluck { pitch, .. } => Some((false, pitch)),
            Action::Legato { pitch, .. } => Some((true, pitch)),
            _ => None,
        })
        .collect();
    assert_eq!(
        pitches,
        [(false, 45.0), (true, 47.0), (true, 45.0), (true, 47.0)]
    );
    // A sixteenth apart (0.125 s).
    let frames: Vec<u64> = perf
        .events
        .iter()
        .filter(|e| matches!(e.2, Action::Pluck { .. } | Action::Legato { .. }))
        .map(|e| e.0)
        .collect();
    assert_eq!(frames[1] - frames[0], (0.125 * f64::from(FS)) as u64);
}

#[test]
fn tremolo_picking_plucks_again_and_again() {
    let marks = model::BeatMarks {
        tremolo_picking: 2,
        ..Default::default()
    };
    let perf = bar_of(vec![quarter(
        marks,
        vec![fretted(1, 3, model::NoteEffects::default())],
    )]);
    let plucks = perf
        .events
        .iter()
        .filter(|e| matches!(e.2, Action::Pluck { .. }))
        .count();
    assert_eq!(plucks, 4);
}

#[test]
fn the_whammy_bar_bends_every_string_of_the_beat() {
    let marks = model::BeatMarks {
        whammy: Some(model::Bend {
            origin: (0.0, 0.0),
            middle1: (50.0, -100.0),
            middle2: (50.0, -100.0),
            destination: (100.0, -100.0),
        }),
        ..Default::default()
    };
    let none = model::NoteEffects::default();
    let perf = bar_of(vec![quarter(
        marks,
        vec![fretted(1, 5, none.clone()), fretted(2, 5, none)],
    )]);
    let mut dives: Vec<(u8, f32)> = perf
        .events
        .iter()
        .filter_map(|&(_, string, a)| match a {
            Action::Glide { to, .. } => Some((string, to)),
            _ => None,
        })
        .collect();
    dives.sort_by_key(|d| d.0);
    // A whole tone below 50 and 55.
    assert_eq!(dives, [(1, 48.0), (2, 53.0)]);
}

#[test]
fn harmonics_sound_the_same_partials_as_the_soundfont_keys() {
    // Natural 12 over the open string: the 2nd partial; pinch over fret 5: the 3rd.
    let natural = model::NoteEffects {
        harmonic: Some(model::Harmonic {
            kind: "Natural".into(),
            fret: 12.0,
        }),
        ..Default::default()
    };
    let pinch = model::NoteEffects {
        harmonic: Some(model::Harmonic {
            kind: "Pinch".into(),
            fret: 12.0,
        }),
        ..Default::default()
    };
    let perf = bar_of(vec![
        quarter(model::BeatMarks::default(), vec![fretted(0, 12, natural)]),
        quarter(model::BeatMarks::default(), vec![fretted(0, 5, pinch)]),
    ]);
    let partials: Vec<(f32, u8)> = perf
        .events
        .iter()
        .filter_map(|&(_, _, a)| match a {
            Action::Pluck {
                pitch, harmonic, ..
            } => Some((pitch, harmonic)),
            _ => None,
        })
        .collect();
    assert_eq!(partials, [(40.0, 2), (45.0, 3)]);
}

#[test]
fn a_section_groove_moves_and_accents_the_picked_notes() {
    let eighth = |counter: u32| {
        let mut beat = quarter(
            model::BeatMarks::default(),
            vec![fretted(0, 3, model::NoteEffects::default())],
        );
        beat.id.counter = counter;
        beat.duration.value = model::NoteValue::Eighth;
        beat
    };
    let beats = || (1..=4).map(eighth).collect::<Vec<_>>();
    let plucks = |perf: &Performance| -> Vec<(u64, f32)> {
        perf.events
            .iter()
            .filter_map(|&(frame, _, action)| match action {
                Action::Pluck { velocity, .. } => Some((frame, velocity)),
                _ => None,
            })
            .collect()
    };
    let straight = plucks(&bar_of(beats()));
    assert_eq!(straight.len(), 4);
    let groove = model::Groove {
        grid: model::SwingGrid::Eighth,
        swing: model::Groove::triplet(),
        template: Some(model::GrooveTemplate::Shuffle),
        amount: 100,
    };
    let swung = plucks(&bar_in_section(beats(), Some(groove)));
    // A quarter lasts 0.5 s at 120 per minute. The on-beat notes stay, the off-beat ones move
    // by a third of an eighth (swing 2/3) plus the template's 33 % of an eighth, and are
    // softer; the picking hand's own timing is off (humanize is off).
    let frames = |seconds: f64| (seconds * f64::from(FS)) as i64;
    assert_eq!(swung[0].0, straight[0].0);
    assert_eq!(swung[2].0, straight[2].0);
    for k in [1, 3] {
        let moved = swung[k].0 as i64 - straight[k].0 as i64;
        // A whole note lasts 2 s.
        let wanted = frames(2.0 * (1.0 / 24.0 + 0.33 / 8.0));
        assert!((moved - wanted).abs() < 200, "{moved} vs {wanted}");
        assert!(swung[k].1 < straight[k].1 * 0.9);
    }
    assert!((swung[0].1 - straight[0].1).abs() < 1e-6);
}

/// The frames of the releases on `string`.
fn releases(perf: &Performance, string: u8) -> Vec<u64> {
    perf.events
        .iter()
        .filter(|&&(_, s, a)| s == string && matches!(a, Action::Release))
        .map(|&(frame, ..)| frame)
        .collect()
}

/// A bar of four quarters: a let-ring note on string 0 on the first, the beat after it
/// (`second`) with its notes and marks, then two rests.
fn let_ring_bar(second: model::Beat) -> Performance {
    let ring = model::NoteEffects {
        let_ring: true,
        ..Default::default()
    };
    bar_of(vec![
        quarter(
            model::BeatMarks::default(),
            vec![fretted(0, 3, ring.clone())],
        ),
        second,
        quarter(model::BeatMarks::default(), Vec::new()),
        quarter(model::BeatMarks::default(), Vec::new()),
    ])
}

#[test]
fn a_ring_break_releases_the_let_ring_strings_where_it_starts() {
    // 120 quarters per minute: the second beat starts half a second in.
    let at = u64::from(FS) / 2;
    let breaking = model::BeatMarks {
        ring_break: true,
        ..Default::default()
    };
    let ring = model::NoteEffects {
        let_ring: true,
        ..Default::default()
    };

    // On a rest, and on a beat with other strings (and its own let-ring note).
    for notes in [Vec::new(), vec![fretted(1, 2, ring.clone())]] {
        let own = !notes.is_empty();
        let perf = let_ring_bar(quarter(breaking.clone(), notes));
        let found = releases(&perf, 0);
        assert!(
            matches!(found.as_slice(), [f] if f.abs_diff(at) <= 1),
            "the ringing string stops at the break: {found:?}"
        );
        // The break beat's own let-ring note goes on ringing.
        assert!(!own || releases(&perf, 1).is_empty());
    }

    // Without a break the let-ring string is never released.
    let perf = let_ring_bar(quarter(model::BeatMarks::default(), Vec::new()));
    assert!(releases(&perf, 0).is_empty());
}

#[test]
fn a_string_plucked_again_before_the_break_is_not_released_by_it() {
    let breaking = model::BeatMarks {
        ring_break: true,
        ..Default::default()
    };
    // The same string again on the break beat: the new pluck ends the old note, and the
    // break must not damp the new one.
    let perf = let_ring_bar(quarter(
        breaking,
        vec![fretted(0, 5, model::NoteEffects::default())],
    ));
    let at = u64::from(FS) / 2;
    let found = releases(&perf, 0);
    assert!(
        found.iter().all(|r| r.abs_diff(at) > 1),
        "no release at the break: {found:?}"
    );
}

#[test]
fn a_loose_player_keeps_ties_hammer_ons_and_slides() {
    // #713: at three times the full amount a stroke moves by up to about 60 ms. That must not
    // turn a tied, hammered or slid note into a picked one.
    let score = etude::score();
    for phrase in etude::phrases() {
        let picked_and_not = |humanize, seed| {
            let options = Options {
                humanize,
                seed,
                ..Options::default()
            };
            let perf = compile(&score, phrase.track, phrase.bars.clone(), FS, &options).unwrap();
            let count = |f: fn(&Action) -> bool| perf.events.iter().filter(|e| f(&e.2)).count();
            (
                count(|a| matches!(a, Action::Pluck { .. })),
                count(|a| matches!(a, Action::Legato { .. })),
            )
        };
        let written = picked_and_not(0.0, 1);
        for seed in 1..=200 {
            assert_eq!(
                picked_and_not(3.0, seed),
                written,
                "{} seed {seed}",
                phrase.name
            );
        }
    }
}

/// A strum takes the length written on it and lies before the beat as far as it says (#367).
#[test]
fn a_strum_is_as_long_and_as_early_as_written() {
    let mut score = etude::score();
    let strum = etude::phrases()
        .into_iter()
        .find(|p| p.name == "strumming")
        .unwrap();
    let options = Options {
        humanize: 0.0,
        ..Options::default()
    };
    let second = strum.bars.start + 1;
    assert!(strum.bars.end > second);
    let mut plucks = |length: timing::Rational, early: u16| -> Vec<u64> {
        let staff = &mut score.tracks[strum.track].staves[0];
        let beat = &mut staff.bars[second].voices[0].beats[0];
        beat.stroke = Some(model::Stroke {
            direction: model::StrokeDirection::Down,
            kind: model::StrokeKind::Brush { length, early },
        });
        let strings = beat.notes.len();
        assert!(strings > 2);
        let perf = compile(&score, strum.track, second..second + 1, FS, &options).unwrap();
        let all = perf.events.iter();
        let plucks = all.filter(|e| matches!(e.2, Action::Pluck { .. }));
        plucks.take(strings).map(|e| e.0).collect()
    };
    let spread = |p: &[u64]| p[p.len() - 1] - p[0];
    let short = plucks(timing::Rational::new(1, 64), 0);
    let long = plucks(timing::Rational::new(1, 16), 0);
    assert!(
        spread(&long).abs_diff(4 * spread(&short)) <= 4,
        "{short:?} {long:?}"
    );
    assert_eq!(long[0], short[0]);
}
