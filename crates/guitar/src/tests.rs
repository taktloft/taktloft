// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::f64::consts::PI;

use crate::score::{Options, compile, harmonic_number};
use crate::{Action, Attack, Event, Guitar, Kind, Mute, Setup, etude};

const FS: u32 = 48000;

fn pluck(pitch: f32) -> Action {
    Action::Pluck {
        pitch,
        velocity: 0.8,
        attack: Attack::Pick,
        mute: Mute::Open,
        harmonic: 1,
        upstroke: false,
    }
}

/// Renders `seconds` with `actions` at the given times (seconds) on their strings.
fn render(setup: &Setup, actions: &[(f64, u8, Action)], seconds: f64) -> Vec<f32> {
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

fn rms(x: &[f32]) -> f64 {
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
        humanize: false,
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

    // Strums: the strummed chords' notes start about a millisecond apart, down then up.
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
    assert!(first[5].0 - first[0].0 > 200 && first[5].0 - first[0].0 < 400);
}
