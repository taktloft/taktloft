// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use model::{GpSound, Humanize, Id, Instrument, Notation};

use super::*;

fn track(kind: InstrumentKind, program: u8, humanize: u16, counter: u32) -> Track {
    Track {
        id: Id { origin: 7, counter },
        name: String::new(),
        short_name: String::new(),
        color: [0; 3],
        instrument: Instrument {
            kind,
            gp_type: String::new(),
            midi_program: program,
            midi_bank: 0,
            drum_pieces: Vec::new(),
            pickup: None,
            gp_sound: GpSound::default(),
        },
        staves: Vec::new(),
        drum_lanes: None,
        notation: Notation::default(),
        humanize: Humanize::DEFAULT
            .with_adrian(humanize > 100)
            .with_percent(humanize),
    }
}

fn note(start: f64, key: u8) -> PlayedNote {
    PlayedNote {
        id: Id {
            origin: 1,
            counter: key.into(),
        },
        start,
        strum: None,
        length: 0.25,
        key,
        velocity: 0.7,
        string: None,
        articulation: None,
        drum_lane: None,
        curve: None,
    }
}

/// A line of eighth notes with a chord on every fourth.
fn phrase() -> Vec<PlayedNote> {
    let mut notes = Vec::new();
    for i in 0..64 {
        let start = f64::from(i) * 0.25;
        if i % 4 == 0 {
            notes.extend([
                note(start, 48),
                note(start, 52),
                note(start, 55),
                note(start, 60),
            ]);
        } else {
            notes.push(note(start, 64 + (i % 5) as u8));
        }
    }
    notes
}

fn piano(amount: u16) -> Option<Humanizer> {
    Humanizer::new(&track(InstrumentKind::Pitched, 0, amount, 1))
}

#[test]
fn nothing_varies_at_zero_or_for_sound_effects() {
    assert!(piano(0).is_none());
    assert!(piano(1).is_some());
    // "Applause": nobody plays it.
    assert!(Humanizer::new(&track(InstrumentKind::Pitched, 126, 100, 1)).is_none());
}

#[test]
fn every_variation_is_bounded() {
    for (kind, program) in [
        (InstrumentKind::Pitched, 0),
        (InstrumentKind::Pitched, 24),
        (InstrumentKind::Pitched, 48),
        (InstrumentKind::Pitched, 56),
        (InstrumentKind::Drums, 0),
    ] {
        let humanizer = Humanizer::new(&track(kind, program, 100, 3)).unwrap();
        for v in humanizer.variations(&phrase()) {
            // Offset, drift, scatter (at most ×1.4) and a strum of up to 60 ms, which starts
            // a little ahead.
            assert!((-0.08..0.12).contains(&v.shift), "{program}: {}", v.shift);
            assert!((0.05..1.2).contains(&v.velocity), "{}", v.velocity);
            assert!((0.8..1.2).contains(&v.length), "{}", v.length);
        }
    }
}

#[test]
fn a_track_plays_the_same_every_time_and_two_tracks_differ() {
    let notes = phrase();
    let a = piano(50).unwrap().variations(&notes);
    assert_eq!(a, piano(50).unwrap().variations(&notes));
    let other = Humanizer::new(&track(InstrumentKind::Pitched, 0, 50, 2)).unwrap();
    assert_ne!(a, other.variations(&notes));
}

#[test]
fn a_note_varies_the_same_wherever_playback_starts() {
    // The same notes seen from the middle of the part (a chord kept whole).
    let notes = phrase();
    let whole = piano(60).unwrap().variations(&notes);
    let from = notes.iter().position(|n| n.start >= 8.0).unwrap();
    let part = piano(60).unwrap().variations(&notes[from..]);
    assert_eq!(&whole[from..], &part[..]);
}

#[test]
fn everything_scales_with_the_amount() {
    let notes = phrase();
    let full = piano(100).unwrap().variations(&notes);
    let half = piano(50).unwrap().variations(&notes);
    for (f, h) in full.iter().zip(&half) {
        // The strum's gap is part of the shift and scales with the amount too.
        assert!((h.shift - f.shift / 2.0).abs() < 1e-9);
        assert!((f64::from(h.velocity) - 1.0 - (f64::from(f.velocity) - 1.0) / 2.0).abs() < 1e-5);
        assert!((h.length - 1.0 - (f.length - 1.0) / 2.0).abs() < 1e-9);
    }
}

#[test]
fn a_chord_is_rolled_low_to_high_or_back_and_never_for_a_single_note() {
    let humanizer = piano(100).unwrap();
    let notes = phrase();
    let variations = humanizer.variations(&notes);
    let (mut up, mut down) = (0, 0);
    for start in (0..64).step_by(4) {
        let chord: Vec<usize> = (0..notes.len())
            .filter(|&i| (notes[i].start - f64::from(start) * 0.25).abs() < 1e-9)
            .collect();
        assert_eq!(chord.len(), 4);
        let shifts: Vec<f64> = chord.iter().map(|&i| variations[i].shift).collect();
        // Rolled in order of pitch, one way or the other, a few milliseconds apart.
        let rising = shifts.windows(2).all(|w| w[0] < w[1]);
        let falling = shifts.windows(2).all(|w| w[0] > w[1]);
        assert!(rising || falling, "{shifts:?}");
        let spread = (shifts[3] - shifts[0]).abs();
        assert!((0.005..0.03).contains(&spread), "{spread}");
        if rising {
            up += 1;
        } else {
            down += 1;
        }
    }
    // Mostly low to high, now and then back.
    assert!(up > 0 && down > 0, "{up} up, {down} down");
    // The same note played alone has nothing to roll against: only the player's timing.
    let single = humanizer.variations(&[note(0.0, 60)]);
    let chord = humanizer.variations(&[note(0.0, 60), note(0.0, 64)]);
    assert_ne!(single[0].shift, chord[0].shift);
}

#[test]
fn only_plucked_and_keyed_instruments_roll_a_chord() {
    let chord = |string: [u8; 3]| -> Vec<PlayedNote> {
        string
            .iter()
            .zip([40, 45, 50])
            .map(|(s, key)| PlayedNote {
                string: Some(*s),
                ..note(1.0, key)
            })
            .collect()
    };
    let spread = |kind, program| {
        let humanizer = Humanizer::new(&track(kind, program, 100, 5)).unwrap();
        let v = humanizer.variations(&chord([0, 1, 2]));
        let shifts: Vec<f64> = v.iter().map(|v| v.shift).collect();
        // Remove what the three share (the chord's timing, which differs a little per note).
        shifts.iter().cloned().fold(f64::MIN, f64::max)
            - shifts.iter().cloned().fold(f64::MAX, f64::min)
    };
    // Guitar, harp and piano roll their chords.
    assert!(spread(InstrumentKind::Pitched, 25) > 0.012);
    assert!(spread(InstrumentKind::Pitched, 46) > 0.015);
    assert!(spread(InstrumentKind::Pitched, 0) > 0.004);
    // A violin and a trumpet do not: only the notes' own small differences.
    for program in [40, 56] {
        assert!(
            spread(InstrumentKind::Pitched, program) < 0.003,
            "{program}"
        );
    }
}

#[test]
fn the_pieces_of_a_kit_sit_apart_and_a_piece_sits_together() {
    let humanizer = Humanizer::new(&track(InstrumentKind::Drums, 0, 100, 9)).unwrap();
    // Kick on 35 and 36 is one piece: the same place; snare (38) and hi-hat (42) their own.
    let at = |key| humanizer.variations(&[note(2.0, key)])[0].shift;
    // Hits on the same beat: the same hand draw; only each piece's place differs.
    assert!((at(35) - at(36)).abs() < 0.0015);
    assert!((at(38) - at(42)).abs() > 1e-6);
    // No length variation on drums.
    assert_eq!(humanizer.variations(&[note(0.0, 38)])[0].length, 1.0);
}

#[test]
fn an_organ_ignores_strength_and_a_sound_effect_is_left_alone() {
    let organ = Profile::of(&track(InstrumentKind::Pitched, 16, 100, 1)).unwrap();
    assert!(organ.dynamics < 0.5);
    assert!(Profile::of(&track(InstrumentKind::Pitched, 120, 100, 1)).is_none());
}

/// #713: in Adrian mode, 300 % varies three times as much as 100 %.
#[test]
fn adrian_mode_varies_three_times_as_much() {
    let spread = |amount| {
        let notes = phrase();
        let humanizer = piano(amount).unwrap();
        let v = humanizer.variations(&notes);
        v.iter()
            .map(|v| f64::from(v.velocity - 1.0).abs())
            .sum::<f64>()
    };
    assert!((spread(300) / spread(100) - 3.0).abs() < 0.01);
}

/// A strum written in the score is spread already: the hand rolls it no further, and all its
/// notes get the hand's one lag, though they start at different times.
#[test]
fn a_marked_strum_is_not_rolled_again() {
    let offsets = [0.0, 0.05, 0.1];
    let strum = |marked: bool| -> Vec<PlayedNote> {
        let chord = offsets.iter().zip([48, 52, 55]).map(|(&offset, key)| {
            if marked {
                PlayedNote {
                    strum: Some(offset),
                    ..note(2.0 + offset, key)
                }
            } else {
                note(2.0, key)
            }
        });
        chord.collect()
    };
    // Not a piano's, whose hand scatters each note of a chord: a plucked guitar's.
    let guitar = Humanizer::new(&track(InstrumentKind::Fretted, 24, 100, 1)).unwrap();
    let shifts = |marked: bool| -> Vec<f64> {
        let varied = guitar.variations(&strum(marked));
        varied.iter().map(|v| v.shift).collect()
    };
    let rolled = shifts(false);
    assert!(rolled.iter().any(|s| (s - rolled[0]).abs() > 1e-6));
    let marked = shifts(true);
    let spread = marked
        .iter()
        .map(|s| (s - marked[0]).abs())
        .fold(0.0, f64::max);
    let unmarked = rolled
        .iter()
        .map(|s| (s - rolled[0]).abs())
        .fold(0.0, f64::max);
    assert!(spread < unmarked, "{marked:?} {rolled:?}");
}

#[test]
fn a_notes_draws_are_keyed_by_the_millisecond_of_its_beat_and_its_key() {
    assert_eq!(Humanizer::key_of(&note(1.5, 40)), 1500 * 256 + 40);
    let struck_early = PlayedNote {
        strum: Some(-0.25),
        ..note(1.25, 40)
    };
    assert_eq!(Humanizer::key_of(&struck_early), 1500 * 256 + 40);
}

#[test]
fn notes_a_microsecond_apart_are_one_chord() {
    let humanizer = Humanizer::new(&track(InstrumentKind::Fretted, 25, 100, 5)).unwrap();
    let string = |start, string| PlayedNote {
        string: Some(string),
        ..note(start, 40 + 5 * string)
    };
    let alone = humanizer.variations(&[string(0.0, 0)])[0].shift;
    let with = |start| humanizer.variations(&[string(0.0, 0), string(start, 1)])[0].shift;
    // In a chord the first string is struck a little ahead.
    assert_ne!(with(1e-6), alone);
    assert_eq!(with(2e-6), alone);
}
