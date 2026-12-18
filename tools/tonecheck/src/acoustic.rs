// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `tonecheck acoustic`: renders a short demo on the acoustic guitars (#344), steel-string
//! and nylon, plus the same parts on the electric DI for comparison. The parts are written
//! here (chord strums, fingerpicking, a melody), not taken from a song.

use std::path::Path;

use anyhow::Result;
use guitar::{Action, Attack, Body, Event, Guitar, Kind, Mute, Setup, Touch};

use crate::{BLOCK, RATE, wav};

const STANDARD: [u8; 6] = [40, 45, 50, 55, 59, 64];

/// A note: when (seconds), which string (0 = low E), fret, how hard, how it starts.
#[derive(Clone, Copy)]
struct Note {
    at: f64,
    string: u8,
    fret: u8,
    velocity: f32,
    attack: Attack,
    upstroke: bool,
}

/// A small deterministic random source for the player's variations.
struct Lcg(u32);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(self.0 >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0
    }
}

/// A bar of the nylon melody: the thumb's string and fret, then three melody notes.
type MelodyBar = (u8, u8, [(u8, u8); 3]);

/// A chord shape: fret per string, `None` for a string that isn't played.
type Shape = [Option<u8>; 6];

const fn s(f: [i8; 6]) -> Shape {
    let mut out = [None; 6];
    let mut i = 0;
    while i < 6 {
        if f[i] >= 0 {
            out[i] = Some(f[i] as u8);
        }
        i += 1;
    }
    out
}

const G: Shape = s([3, 2, 0, 0, 3, 3]);
const CADD9: Shape = s([-1, 3, 2, 0, 3, 3]);
const D: Shape = s([-1, -1, 0, 2, 3, 2]);
const EM7: Shape = s([0, 2, 2, 0, 3, 3]);
const C: Shape = s([-1, 3, 2, 0, 1, 0]);
const AM: Shape = s([-1, 0, 2, 2, 1, 0]);
const F: Shape = s([1, 3, 3, 2, 1, 1]);
const G2: Shape = s([3, 2, 0, 0, 0, 3]);
const DM: Shape = s([-1, -1, 0, 2, 3, 1]);
const E: Shape = s([0, 2, 2, 1, 0, 0]);

/// Strums `shape` at `at`: a downstroke from the lowest played string up, an upstroke over
/// the top `top` strings, a few milliseconds per string.
fn strum(notes: &mut Vec<Note>, rng: &mut Lcg, shape: Shape, at: f64, up: bool, velocity: f32) {
    let played: Vec<(u8, u8)> = shape
        .iter()
        .enumerate()
        .filter_map(|(i, f)| f.map(|f| (i as u8, f)))
        .collect();
    let order: Vec<(u8, u8)> = if up {
        played.iter().rev().take(4).copied().collect()
    } else {
        played
    };
    let at = at + 0.004 * rng.next();
    let step = if up { 0.006 } else { 0.008 } * (1.0 + 0.15 * rng.next());
    let velocity = velocity * (1.0 + 0.05 * rng.next() as f32);
    let n = order.len() as f32;
    for (k, &(string, fret)) in order.iter().enumerate() {
        notes.push(Note {
            at: at + step * k as f64,
            string,
            fret,
            velocity: velocity * (1.0 - 0.12 * k as f32 / n),
            attack: Attack::Pick,
            upstroke: up,
        });
    }
}

fn pluck(
    notes: &mut Vec<Note>,
    rng: &mut Lcg,
    at: f64,
    string: u8,
    fret: u8,
    velocity: f32,
    attack: Attack,
) {
    notes.push(Note {
        at: at + 0.005 * rng.next(),
        string,
        fret,
        velocity: velocity * (1.0 + 0.06 * rng.next() as f32),
        attack,
        upstroke: false,
    });
}

/// The steel-string demo: strummed chords, a fingerpicked pattern, a picked melody.
fn steel_part() -> (Vec<Note>, f64) {
    let mut rng = Lcg(7);
    let mut notes = Vec::new();
    let beat = 60.0 / 92.0;
    let mut t = 0.3;
    // Strumming: down, down, up, up, down, up on the eighths 1, 2, 2&, 3&, 4, 4&.
    for &chord in [G, CADD9, D, EM7, G, CADD9, D, D].iter() {
        for (eighth, up, v) in [
            (0, false, 0.8),
            (2, false, 0.7),
            (3, true, 0.5),
            (5, true, 0.5),
            (6, false, 0.7),
            (7, true, 0.5),
        ] {
            strum(
                &mut notes,
                &mut rng,
                chord,
                t + eighth as f64 * beat / 2.0,
                up,
                v,
            );
        }
        t += 4.0 * beat;
    }
    strum(&mut notes, &mut rng, G, t, false, 0.85);
    t += 4.0 * beat;
    // Fingerpicking: alternating thumb on the bass, fingers on the top strings.
    let beat = 60.0 / 80.0;
    for (chord, bass) in [(C, [1u8, 2]), (AM, [1, 2]), (F, [0, 2]), (G2, [0, 2])] {
        for half in 0..2 {
            let start = t + half as f64 * 2.0 * beat;
            for (k, &b) in bass.iter().enumerate() {
                let fret = chord[usize::from(b)].unwrap_or(0);
                pluck(
                    &mut notes,
                    &mut rng,
                    start + k as f64 * beat,
                    b,
                    fret,
                    0.7,
                    Attack::Finger,
                );
            }
            for (eighth, string) in [(1, 4u8), (2, 3), (3, 5), (5, 4), (6, 3), (7, 4)] {
                let fret = chord[usize::from(string)].unwrap_or(0);
                pluck(
                    &mut notes,
                    &mut rng,
                    start + eighth as f64 * beat / 2.0,
                    string,
                    fret,
                    0.55,
                    Attack::Finger,
                );
            }
        }
        t += 4.0 * beat;
    }
    pluck(&mut notes, &mut rng, t, 1, 3, 0.7, Attack::Finger);
    for (k, string) in [2u8, 3, 4, 5].iter().enumerate() {
        let fret = C[usize::from(*string)].unwrap_or(0);
        pluck(
            &mut notes,
            &mut rng,
            t + 0.06 * (k + 1) as f64,
            *string,
            fret,
            0.6,
            Attack::Finger,
        );
    }
    t += 3.0 * beat;
    // A picked melody on the top strings.
    let beat = 60.0 / 100.0;
    let melody: [(f64, u8, u8); 14] = [
        (0.0, 4, 0),
        (0.5, 4, 1),
        (1.0, 4, 3),
        (2.0, 5, 0),
        (2.5, 4, 3),
        (3.0, 4, 1),
        (4.0, 3, 2),
        (4.5, 4, 0),
        (5.0, 4, 1),
        (6.0, 3, 0),
        (6.5, 3, 2),
        (7.0, 4, 0),
        (8.0, 4, 1),
        (9.0, 3, 2),
    ];
    for (b, string, fret) in melody {
        pluck(
            &mut notes,
            &mut rng,
            t + b * beat,
            string,
            fret,
            0.65,
            Attack::Pick,
        );
    }
    t += 12.0 * beat;
    (notes, t)
}

/// The nylon demo: a fingerpicked arpeggio in 3/4 (thumb and p-i-m-a-m-i), a melody with
/// the thumb under it.
fn nylon_part() -> (Vec<Note>, f64) {
    let mut rng = Lcg(11);
    let mut notes = Vec::new();
    let beat = 60.0 / 84.0;
    let mut t = 0.3;
    for (chord, bass) in [
        (AM, 1u8),
        (DM, 2),
        (E, 0),
        (AM, 1),
        (F, 0),
        (DM, 2),
        (E, 0),
        (AM, 1),
    ] {
        let bass_fret = chord[usize::from(bass)].unwrap_or(0);
        pluck(
            &mut notes,
            &mut rng,
            t,
            bass,
            bass_fret,
            0.7,
            Attack::Finger,
        );
        for (eighth, string) in [(1, 3u8), (2, 4), (3, 5), (4, 4), (5, 3)] {
            let fret = chord[usize::from(string)].unwrap_or(0);
            pluck(
                &mut notes,
                &mut rng,
                t + eighth as f64 * beat / 2.0,
                string,
                fret,
                0.5,
                Attack::Finger,
            );
        }
        t += 3.0 * beat;
    }
    // A melody on the top strings, the thumb on the bass on each bar's first beat.
    let beat = 60.0 / 72.0;
    let bars: [MelodyBar; 4] = [
        (1, 0, [(5, 0), (5, 1), (5, 0)]),
        (2, 0, [(4, 3), (5, 1), (4, 3)]),
        (0, 0, [(4, 0), (3, 1), (4, 0)]),
        (1, 0, [(4, 1), (3, 2), (4, 1)]),
    ];
    for (bass, bass_fret, melody) in bars {
        pluck(
            &mut notes,
            &mut rng,
            t,
            bass,
            bass_fret,
            0.6,
            Attack::Finger,
        );
        for (k, (string, fret)) in melody.iter().enumerate() {
            pluck(
                &mut notes,
                &mut rng,
                t + k as f64 * beat,
                *string,
                *fret,
                0.7,
                Attack::Finger,
            );
        }
        t += 3.0 * beat;
    }
    pluck(&mut notes, &mut rng, t, 1, 0, 0.7, Attack::Finger);
    for (k, string) in [2u8, 3, 4, 5].iter().enumerate() {
        let fret = AM[usize::from(*string)].unwrap_or(0);
        pluck(
            &mut notes,
            &mut rng,
            t + 0.07 * (k + 1) as f64,
            *string,
            fret,
            0.6,
            Attack::Finger,
        );
    }
    t += 4.0 * beat;
    (notes, t)
}

/// Renders `notes` on `setup`, `seconds` long.
fn render(setup: &Setup, notes: &[Note], seconds: f64) -> Vec<f32> {
    let mut rng = Lcg(3);
    let mut events: Vec<(u64, Event)> = notes
        .iter()
        .map(|n| {
            let touch = Touch {
                position: 1.0 + 0.06 * rng.next() as f32,
                depth: 0.5 + 0.1 * rng.next() as f32,
                ..Touch::default()
            };
            let frame = (n.at.max(0.0) * f64::from(RATE)) as u64;
            (
                frame,
                Event {
                    frame: 0,
                    string: n.string,
                    action: Action::Pluck {
                        pitch: f32::from(STANDARD[usize::from(n.string)] + n.fret),
                        velocity: n.velocity,
                        attack: n.attack,
                        mute: Mute::Open,
                        harmonic: 1,
                        upstroke: n.upstroke,
                        touch,
                    },
                },
            )
        })
        .collect();
    events.sort_by_key(|e| e.0);
    let frames = (seconds * f64::from(RATE)) as usize;
    let mut out = vec![0.0f32; frames];
    let mut guitar = Guitar::new(setup, RATE);
    let mut next = 0;
    let mut block = Vec::new();
    for start in (0..frames).step_by(BLOCK) {
        let end = (start + BLOCK).min(frames);
        block.clear();
        while next < events.len() && (events[next].0 as usize) < end {
            let mut event = events[next].1;
            event.frame = (events[next].0 as usize).saturating_sub(start) as u32;
            block.push(event);
            next += 1;
        }
        guitar.process(&block, &mut out[start..end]);
    }
    out
}

/// RMS in dBFS.
fn rms_db(x: &[f32]) -> f64 {
    let sum: f64 = x.iter().map(|s| f64::from(*s).powi(2)).sum();
    10.0 * (sum / x.len().max(1) as f64).max(1e-18).log10()
}

pub fn run(out: &Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    let electric = Setup::new(Kind::Guitar, STANDARD.to_vec());
    for (name, body, (notes, seconds)) in [
        ("steel", Body::Steel, steel_part()),
        ("nylon", Body::Nylon, nylon_part()),
    ] {
        let acoustic = Setup {
            body: Some(body),
            ..electric.clone()
        };
        let seconds = seconds + 1.5;
        let a = render(&acoustic, &notes, seconds);
        let e = render(&electric, &notes, seconds);
        let peak =
            |x: &[f32]| 20.0 * f64::from(x.iter().fold(0.0f32, |m, s| m.max(s.abs()))).log10();
        println!(
            "{name}: acoustic RMS {:.1} dBFS, peak {:.1}; electric DI RMS {:.1}, peak {:.1}",
            rms_db(&a),
            peak(&a),
            rms_db(&e),
            peak(&e)
        );
        wav::write_stereo(&out.join(format!("acoustic-{name}.wav")), &a, RATE)?;
        wav::write_stereo(&out.join(format!("electric-di-{name}-part.wav")), &e, RATE)?;
    }
    Ok(())
}
