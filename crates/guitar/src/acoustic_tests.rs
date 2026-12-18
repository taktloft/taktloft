// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The acoustic guitars (#344): which tracks get a body, and what the body does.

use crate::body::BodyFilter;
use crate::{Action, Attack, Body, Event, Guitar, Kind, Mute, Setup, Touch, etude, score};

const FS: u32 = 48000;
const STANDARD: [u8; 6] = [40, 45, 50, 55, 59, 64];

/// An open G chord strummed down, rendered for `seconds`.
fn strum(setup: &Setup, seconds: f64) -> Vec<f32> {
    let mut guitar = Guitar::new(setup, FS);
    let frets = [3u8, 2, 0, 0, 3, 3];
    let events: Vec<Event> = frets
        .iter()
        .enumerate()
        .map(|(string, &fret)| Event {
            frame: 400 * string as u32,
            string: string as u8,
            action: Action::Pluck {
                pitch: f32::from(STANDARD[string] + fret),
                velocity: 0.8,
                attack: Attack::Pick,
                mute: Mute::Open,
                harmonic: 1,
                upstroke: false,
                touch: Touch::default(),
            },
        })
        .collect();
    let mut out = vec![0.0f32; (seconds * f64::from(FS)) as usize];
    for (b, chunk) in out.chunks_mut(128).enumerate() {
        let start = (b * 128) as u32;
        let here: Vec<Event> = events
            .iter()
            .filter(|e| (start..start + 128).contains(&e.frame))
            .map(|e| Event {
                frame: e.frame - start,
                ..*e
            })
            .collect();
        guitar.process(&here, chunk);
    }
    out
}

fn rms_db(x: &[f32]) -> f64 {
    let sum: f64 = x.iter().map(|s| f64::from(*s).powi(2)).sum();
    10.0 * (sum / x.len() as f64).log10()
}

#[test]
fn the_bodies_are_about_as_loud_as_the_electric_di() {
    // Switching a track between the SoundFont, the electric DI and an acoustic body shouldn't
    // jump in level: the body's gain is set so a strum comes out within a few dB of the DI.
    let electric = Setup::new(Kind::Guitar, STANDARD.to_vec());
    let di = rms_db(&strum(&electric, 2.0));
    for body in [Body::Steel, Body::Nylon] {
        let acoustic = Setup {
            body: Some(body),
            ..electric.clone()
        };
        let out = strum(&acoustic, 2.0);
        assert!(out.iter().all(|s| s.is_finite()));
        let level = rms_db(&out);
        assert!(
            (level - di).abs() < 4.0,
            "{body:?}: {level:.1} dB against the DI's {di:.1} dB"
        );
    }
}

/// The body's gain at `f` Hz, in dB, from its response to a long sine.
fn gain_db(body: Body, f: f64) -> f64 {
    let mut filter = BodyFilter::new(body, f64::from(FS));
    let n = FS as usize;
    let mut sum = 0.0f64;
    for i in 0..n {
        let x = (2.0 * std::f64::consts::PI * f * i as f64 / f64::from(FS)).sin() as f32;
        let y = filter.process(x);
        if i >= n / 2 {
            sum += f64::from(y).powi(2);
        }
    }
    10.0 * (sum / (n / 2) as f64 / 0.5).log10()
}

#[test]
fn the_body_resonates_at_its_air_and_top_modes() {
    // The air mode near 100 Hz and the top's first mode near 200 Hz stand out above the
    // frequencies around them; below the air mode the box barely radiates (#344).
    for (body, air, top) in [(Body::Steel, 102.0, 190.0), (Body::Nylon, 98.0, 200.0)] {
        let between = gain_db(body, 145.0);
        assert!(gain_db(body, air) > between + 3.0, "{body:?} air mode");
        assert!(gain_db(body, top) > between + 3.0, "{body:?} top mode");
        assert!(
            gain_db(body, 40.0) < gain_db(body, air) - 15.0,
            "{body:?} below the air mode"
        );
    }
    // Both are bright (the owner asked for a crystal-clear treble, 2026-12-18), the
    // steel-string body a little more so (its strings, not its body, are what make the
    // classical guitar softer).
    let treble = |body, f| gain_db(body, f) - gain_db(body, 1000.0);
    for body in [Body::Steel, Body::Nylon] {
        assert!(treble(body, 3000.0) > 3.0, "{body:?} presence");
    }
    assert!(treble(Body::Steel, 5000.0) > treble(Body::Nylon, 5000.0));
    assert!(treble(Body::Steel, 12000.0) > treble(Body::Nylon, 12000.0));
}

#[test]
fn acoustic_tracks_get_their_body_from_the_sound_bank_or_the_program() {
    let mut track = etude::score().tracks[0].clone();
    let body = |track: &model::Track| score::setup(track).unwrap().body;
    // An electric guitar: no body.
    track.instrument.midi_program = 29;
    assert_eq!(body(&track), None);
    track.instrument.midi_program = 25;
    assert_eq!(body(&track), Some(Body::Steel));
    track.instrument.midi_program = 24;
    assert_eq!(body(&track), Some(Body::Nylon));
    // Guitar Pro's sound bank says what the track sounds like, whatever its program.
    track.instrument.midi_program = 27;
    track.instrument.gp_sound.soundbank = "D-Steel".into();
    assert_eq!(body(&track), Some(Body::Steel));
    track.instrument.gp_sound.soundbank = "Strat-Guitar".into();
    track.instrument.midi_program = 25;
    assert_eq!(body(&track), None);
    // Basses never get a guitar body.
    track.instrument.gp_sound.soundbank.clear();
    track.instrument.midi_program = 32;
    assert_eq!(body(&track), None);
}
