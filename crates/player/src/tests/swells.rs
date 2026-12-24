// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hairpins over held notes (#390): the notes swell or fade while they sound, on the SoundFont
//! and instrument plugins (expression) and on the guitar engine, and meet the next attack.

use super::*;
use model::{Beat, BeatMarks, Dynamic, Hairpin, NotePitch, NoteValue};

/// `beats` = (value, dynamic, hairpin, strings played at fret 5, tied) in 4/4 bars at 120
/// quarters per minute, on a guitar.
type Written<'a> = (NoteValue, Dynamic, Option<Hairpin>, &'a [u8], bool);

fn song(bars: &[&[Written]]) -> Score {
    let mut score = score("gp5/repeat-close.gp5");
    let mut ids = model::IdGen::new(4242);
    let mut master = score.master_bars[0].clone();
    master.time_signature = timing::TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    master.repeat_start = false;
    master.repeat_end = None;
    score.tracks.truncate(1);
    score.sections.clear();
    let track = &mut score.tracks[0];
    track.instrument.midi_program = 0;
    track.staves.truncate(1);
    let staff = &mut track.staves[0];
    staff.regions.clear();
    let bar = staff.bars[0].clone();
    score.master_bars = bars
        .iter()
        .map(|_| model::MasterBar {
            id: ids.next_id(),
            ..master.clone()
        })
        .collect();
    staff.bars = bars
        .iter()
        .map(|beats| model::Bar {
            voices: vec![model::Voice {
                slot: 0,
                beats: beats.iter().map(|b| written(&mut ids, b)).collect(),
            }],
            ..bar.clone()
        })
        .collect();
    score
}

fn written(ids: &mut model::IdGen, written: &Written) -> Beat {
    let &(value, dynamic, hairpin, strings, tied) = written;
    Beat {
        id: ids.next_id(),
        duration: model::Duration {
            value,
            dots: 0,
            tuplet: None,
        },
        grace: None,
        dynamic,
        stroke: None,
        marks: BeatMarks {
            hairpin,
            ..BeatMarks::default()
        },
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes: strings
            .iter()
            .map(|&string| model::Note {
                id: ids.next_id(),
                pitch: NotePitch::Fretted { string, fret: 5 },
                tied,
                effects: model::NoteEffects::default(),
            })
            .collect(),
    }
}

const WHOLE: NoteValue = NoteValue::Whole;
const CRESCENDO: Option<Hairpin> = Some(Hairpin::Crescendo);
const DECRESCENDO: Option<Hairpin> = Some(Hairpin::Decrescendo);

/// The note-ons (frame, channel, velocity) and expression events (frame, channel, value) of
/// the first track on the SoundFont, in milliseconds.
#[allow(clippy::type_complexity)]
fn events(score: &Score, from: usize) -> (Vec<(u32, u8, f32)>, Vec<(u32, u8, f32)>) {
    let plan = Plan::new(score, from, &soundfont()).unwrap();
    let mut sequence = plan.sequences(score, RATE, &[])[0].clone();
    let mut out = Vec::with_capacity(1 << 16);
    sequence.seek(0);
    sequence.collect(0, 1_000_000, &mut out);
    let mut notes = Vec::new();
    let mut levels = Vec::new();
    for e in &out {
        match e.kind {
            EventKind::NoteOn {
                channel, velocity, ..
            } => notes.push((e.frame, channel, velocity)),
            EventKind::Expression { channel, value } => levels.push((e.frame, channel, value)),
            _ => {}
        }
    }
    (notes, levels)
}

/// The gain of the note's velocity times the expression of its channel at `frame`.
fn loudness(note: (u32, u8, f32), levels: &[(u32, u8, f32)], frame: u32) -> f32 {
    let level = levels
        .iter()
        .rfind(|l| l.1 == note.1 && l.0 <= frame)
        .map_or(1.0, |l| l.2);
    gain(note.2) * level
}

/// The gain of a velocity on the bundled SoundFont.
fn gain(velocity: f32) -> f32 {
    velocity.powf(5.0 / 3.0)
}

fn near(a: f32, b: f32) -> bool {
    (a / b - 1.0).abs() < 0.02
}

#[test]
fn a_crescendo_over_a_held_note_rises_from_its_dynamic_to_the_next_attack() {
    let score = song(&[
        &[(WHOLE, Dynamic::P, CRESCENDO, &[0], false)],
        &[(WHOLE, Dynamic::F, None, &[0], false)],
    ]);
    let (notes, levels) = events(&score, 0);
    // Struck as hard as it gets (f, 0.75), held back to p (0.45) at first.
    assert_eq!(notes.len(), 2);
    assert!((notes[0].2 - 0.75).abs() < 1e-6 && notes[1].2 == 0.75);
    assert!(near(loudness(notes[0], &levels, 0), gain(0.45)));
    assert!(near(loudness(notes[0], &levels, 1000), gain(0.6)));
    assert!(near(loudness(notes[0], &levels, 1999), gain(0.75)));
    let first: Vec<f32> = levels.iter().filter(|l| l.0 < 2000).map(|l| l.2).collect();
    assert!(first.len() > 40 && first.windows(2).all(|w| w[0] < w[1]));
    // The next note, on the track's own channel, isn't held back.
    assert_eq!(notes[1].1, 0);
    assert!(levels.iter().all(|l| l.1 != 0));

    // Played from the second bar on, or from a tied note half way.
    let tied = song(&[
        &[(WHOLE, Dynamic::P, CRESCENDO, &[0], false)],
        &[(WHOLE, Dynamic::P, CRESCENDO, &[0], true)],
        &[(WHOLE, Dynamic::F, None, &[0], false)],
    ]);
    let (notes, levels) = events(&tied, 1);
    assert!(near(loudness(notes[0], &levels, 0), gain(0.6)));
    assert!(near(loudness(notes[0], &levels, 1999), gain(0.75)));
}

#[test]
fn a_decrescendo_falls_to_the_next_attack() {
    let score = song(&[
        &[(WHOLE, Dynamic::F, DECRESCENDO, &[0], false)],
        &[(WHOLE, Dynamic::P, None, &[0], false)],
    ]);
    let (notes, levels) = events(&score, 0);
    assert_eq!((notes[0].2, notes[1].2), (0.75, 0.45));
    assert!(near(loudness(notes[0], &levels, 0), gain(0.75)));
    assert!(near(loudness(notes[0], &levels, 1000), gain(0.6)));
    assert!(near(loudness(notes[0], &levels, 1999), gain(0.45)));
}

#[test]
fn a_chord_swells_on_one_channel() {
    // Six strings four times: a channel each would need more than there are.
    let quarter = (
        NoteValue::Quarter,
        Dynamic::P,
        CRESCENDO,
        &[0u8, 1, 2, 3, 4, 5][..],
        false,
    );
    let score = song(&[&[quarter; 4], &[(WHOLE, Dynamic::F, None, &[0], false)]]);
    let (notes, levels) = events(&score, 0);
    assert_eq!(notes.len(), 25);
    for (k, chord) in notes[..24].chunks(6).enumerate() {
        assert!(chord.iter().all(|n| n.1 == chord[0].1 && n.1 != 0));
        let start = 0.45 + 0.075 * k as f32;
        let at = 500 * k as u32;
        assert!(near(loudness(chord[0], &levels, at), gain(start)));
    }
    assert_eq!(notes[24].1, 0);

    // Two strings with the same key: a note-off would end both, so they part.
    let mut doubled = song(&[&[(WHOLE, Dynamic::P, CRESCENDO, &[0, 1], false)]]);
    let tuning = doubled.tracks[0].staves[0].tuning.clone();
    let up = tuning[1].abs_diff(tuning[0]);
    for note in &mut doubled.tracks[0].staves[0].bars[0].voices[0].beats[0].notes {
        if let NotePitch::Fretted { string, fret } = &mut note.pitch {
            let lower = tuning[usize::from(*string)] == tuning[0].min(tuning[1]);
            *fret = if lower { 5 + up } else { 5 };
        }
    }
    let (notes, _) = events(&doubled, 0);
    assert_eq!(notes.len(), 2);
    assert_ne!(notes[0].1, notes[1].1);
}

/// A player's notes of a chord don't start on one frame. The later ones start as quietly as the
/// first, and bent like it: they don't put the channel they share back to rest.
#[test]
fn a_chord_played_by_hand_starts_its_swell_quietly() {
    let chord = |hairpin| {
        song(&[
            &[(WHOLE, Dynamic::P, hairpin, &[1, 2, 3], false)],
            &[(WHOLE, Dynamic::FF, None, &[1], false)],
        ])
    };
    let sequence = |score: &Score| {
        let plan = Plan::new(score, 0, &soundfont()).unwrap();
        // At a real rate, where the scatter is more than one frame.
        let mut sequence = plan.sequences(score, 44_100.0, &[])[0].clone();
        let mut out = Vec::with_capacity(1 << 16);
        sequence.seek(0);
        sequence.collect(0, 1_000_000, &mut out);
        out
    };
    let mut score = chord(CRESCENDO);
    score.tracks[0].humanize = model::Humanize::default();
    let events = sequence(&score);
    let mut level = [1.0f32; 16];
    let mut starts = Vec::new();
    for e in &events {
        match e.kind {
            EventKind::Expression { channel, value } => level[usize::from(channel)] = value,
            EventKind::NoteOn {
                channel, velocity, ..
            } => starts.push((
                e.frame,
                channel,
                gain(velocity) * level[usize::from(channel)],
            )),
            _ => {}
        }
    }
    let chord = &starts[..3];
    assert!(chord.iter().any(|n| n.0 != chord[0].0), "{chord:?}");
    assert!(chord.iter().all(|n| n.1 == chord[0].1), "{chord:?}");
    // p, give or take how evenly a player strikes.
    for note in chord {
        assert!((note.2 / gain(0.45) - 1.0).abs() < 0.15, "{chord:?}");
    }
    // Nor does the channel jump up afterwards: it only gets louder in small steps.
    let levels: Vec<f32> = events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Expression { value, .. } => Some(value),
            _ => None,
        })
        .collect();
    let steps = levels.windows(2).map(|w| w[1] - w[0]);
    assert!(
        steps.into_iter().all(|s| (0.0..0.05).contains(&s)),
        "{levels:?}"
    );

    // Bent up before the pick strikes: no note starts unbent.
    let mut score = self::song(&[&[(WHOLE, Dynamic::P, None, &[1, 2, 3], false)]]);
    score.tracks[0].humanize = model::Humanize::default();
    let up = 2.0 * model::Bend::VALUE_PER_SEMITONE;
    for note in &mut score.tracks[0].staves[0].bars[0].voices[0].beats[0].notes {
        note.effects.bend = Some(model::Bend {
            origin: (0.0, up),
            middle1: (0.0, up),
            middle2: (0.0, up),
            destination: (100.0, up),
        });
    }
    let mut bend = [0.0f32; 16];
    let mut bends = Vec::new();
    for e in &sequence(&score) {
        match e.kind {
            EventKind::PitchBend { channel, semitones } => bend[usize::from(channel)] = semitones,
            EventKind::NoteOn { channel, .. } => bends.push(bend[usize::from(channel)]),
            _ => {}
        }
    }
    assert_eq!(bends, [2.0; 3]);
}

/// A SoundFont of one sustained sine, with the bundled font's velocity curve.
pub(super) fn sine_font() -> Arc<synth::SoundFont> {
    fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
        if body.len() % 2 == 1 {
            out.push(0);
        }
        out
    }
    fn list(kind: &[u8; 4], chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut body = kind.to_vec();
        body.extend(chunks.concat());
        chunk(b"LIST", &body)
    }
    fn name(text: &str) -> Vec<u8> {
        let mut out = text.as_bytes().to_vec();
        out.resize(20, 0);
        out
    }
    let shorts =
        |values: &[u16]| -> Vec<u8> { values.iter().flat_map(|v| v.to_le_bytes()).collect() };
    let longs =
        |values: &[u32]| -> Vec<u8> { values.iter().flat_map(|v| v.to_le_bytes()).collect() };
    // 44 periods of 100 frames and the silence the format wants after a sample.
    let samples: Vec<u8> = (0..4460)
        .map(|i| match i {
            0..4400 => ((std::f64::consts::TAU * f64::from(i) / 100.0).sin() * 8000.0) as i16,
            _ => 0,
        })
        .flat_map(i16::to_le_bytes)
        .collect();
    let preset =
        |text: &str, bag: u16| [name(text), shorts(&[0, 0, bag]), longs(&[0, 0, 0])].concat();
    let instrument = |text: &str, bag: u16| [name(text), shorts(&[bag])].concat();
    let sample = |text: &str, ends: [u32; 5], kind: u16| {
        [name(text), longs(&ends), vec![69, 0], shorts(&[0, kind])].concat()
    };
    let info = list(
        b"INFO",
        &[
            chunk(b"ifil", &shorts(&[2, 1])),
            chunk(b"isng", b"EMU8000\0"),
            chunk(b"INAM", b"Sine\0\0"),
        ],
    );
    let data = list(b"sdta", &[chunk(b"smpl", &samples)]);
    let articulation = list(
        b"pdta",
        &[
            chunk(b"phdr", &[preset("Sine", 0), preset("EOP", 1)].concat()),
            chunk(b"pbag", &shorts(&[0, 0, 1, 0])),
            chunk(b"pmod", &[0; 10]),
            // Generator 41: the instrument.
            chunk(b"pgen", &shorts(&[41, 0, 0, 0])),
            chunk(
                b"inst",
                &[instrument("Sine", 0), instrument("EOI", 1)].concat(),
            ),
            chunk(b"ibag", &shorts(&[0, 0, 2, 1])),
            // Velocity to attenuation: 800 cB instead of the standard's 960.
            chunk(b"imod", &shorts(&[0x0502, 48, 800, 0, 0, 0, 0, 0, 0, 0])),
            // Generators 54 and 53: looped, the sample.
            chunk(b"igen", &shorts(&[54, 1, 53, 0, 0, 0])),
            chunk(
                b"shdr",
                &[
                    sample("Sine", [0, 4400, 100, 4300, 44_100], 1),
                    sample("EOS", [0; 5], 0),
                ]
                .concat(),
            ),
        ],
    );
    let body = [b"sfbk".to_vec(), info, data, articulation].concat();
    synth::load_soundfont(&chunk(b"RIFF", &body)).unwrap().font
}

/// The level (dB) of the 100 ms around `at` seconds in the first track of `score`, rendered.
fn levels_of(score: &Score, settings: &Settings, times: &[f64]) -> Vec<f64> {
    let sounds = crate::offline::Sounds::new(&sine_font());
    let rate = 44_100;
    let audio =
        crate::offline::render(&sounds, score, 0, settings, rate, 4.5, 256, Some(0)).unwrap();
    times
        .iter()
        .map(|at| {
            let start = ((at - 0.05) * f64::from(rate)) as usize;
            let part = &audio.left[start..start + rate as usize / 10];
            let energy: f64 = part.iter().map(|s| f64::from(s * s)).sum();
            10.0 * (energy / part.len() as f64).log10()
        })
        .collect()
}

#[test]
fn the_rendered_level_rises_and_falls_with_the_hairpin() {
    let bars = |from: Dynamic, hairpin, to: Dynamic| {
        song(&[
            &[(WHOLE, from, hairpin, &[2], false)],
            &[(WHOLE, to, None, &[2], false)],
        ])
    };
    let times = [0.1, 0.5, 1.0, 1.5, 1.95, 2.5];
    let steps = |levels: &[f64]| -> Vec<f64> { levels.windows(2).map(|w| w[1] - w[0]).collect() };
    let plain = levels_of(&bars(Dynamic::P, None, Dynamic::F), &soundfont(), &times);
    let up = levels_of(
        &bars(Dynamic::P, CRESCENDO, Dynamic::F),
        &soundfont(),
        &times,
    );
    let down = levels_of(
        &bars(Dynamic::F, DECRESCENDO, Dynamic::P),
        &soundfont(),
        &times,
    );
    // Without a hairpin the held sine stays, then f comes 7.4 dB louder.
    assert!(
        steps(&plain)[..4].iter().all(|d| d.abs() < 0.3),
        "{plain:?}"
    );
    assert!((plain[5] - plain[0] - 7.39).abs() < 0.3, "{plain:?}");
    // With one, it gets there while it sounds, and the next attack is no step.
    assert!(steps(&up)[..4].iter().all(|&d| d > 1.0), "{up:?}");
    assert!((up[4] - up[5]).abs() < 0.5, "{up:?}");
    assert!(steps(&down)[..4].iter().all(|&d| d < -1.0), "{down:?}");
    assert!((down[4] - down[5]).abs() < 0.5, "{down:?}");
}

#[test]
fn a_held_string_of_the_guitar_engine_swells_too() {
    let bars = |hairpin| {
        let mut score = song(&[
            &[(WHOLE, Dynamic::P, hairpin, &[2], false)],
            &[(WHOLE, Dynamic::F, None, &[2], false)],
        ]);
        // A clean electric guitar: the guitar engine plays it.
        score.tracks[0].instrument.midi_program = 27;
        let plan = Plan::new(&score, 0, &di()).unwrap();
        assert!(matches!(plan.instruments[0], Sound::Guitar(..)));
        score
    };
    let dry = Settings {
        no_amp_tracks: vec![0],
        ..di()
    };
    let times = [0.2, 1.0, 1.9];
    let plain = levels_of(&bars(None), &dry, &times);
    let up = levels_of(&bars(CRESCENDO), &dry, &times);
    let more: Vec<f64> = up.iter().zip(&plain).map(|(a, b)| a - b).collect();
    // p to f is 0.45 to 0.75 in velocity, whose power 1.3 is the amplitude.
    let gain = |v: f64| 26.0 * (v / 0.45).log10();
    for (more, at) in more.iter().zip(times) {
        let expected = gain(0.45 + 0.15 * at);
        assert!((more - expected).abs() < 0.4, "{more} for {expected}");
    }
}

#[test]
fn a_string_picked_up_half_way_through_its_swell_goes_on_with_the_rest() {
    use ::guitar::{Action, Attack, Mute, Touch};
    let pluck = Action::Pluck {
        pitch: 40.0,
        velocity: 0.4,
        attack: Attack::Pick,
        mute: Mute::Open,
        harmonic: 1,
        upstroke: false,
        touch: Touch::default(),
    };
    let swell = |from: f32, to: f32, frames: u32| Action::Swell { from, to, frames };
    let plain = [(0, 0, pluck)];
    let swelling = [(0, 0, pluck), (0, 0, swell(0.4, 0.8, 1000))];
    let struck = |events: &guitar::StringEvents| match events[0].2 {
        Action::Pluck { velocity, .. } => velocity,
        other => panic!("{other:?}"),
    };
    let half = guitar::resume(&swelling, 500, 1000);
    let factor = struck(&half) / struck(&guitar::resume(&plain, 500, 1000));
    assert!((factor - 1.5).abs() < 1e-5, "{factor}");
    let Action::Swell { from, to, frames } = half[1].2 else {
        panic!("{half:?}");
    };
    assert!((from - 0.6).abs() < 1e-6 && (to, frames) == (0.8, 500));
    // After its end, all of it counts and nothing is left.
    let after = guitar::resume(&swelling, 1500, 1000);
    let factor = struck(&after) / struck(&guitar::resume(&plain, 1500, 1000));
    assert!((factor - 2.0).abs() < 1e-5 && after.len() == 1);
}
