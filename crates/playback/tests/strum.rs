// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! When the notes of a marked strum or arpeggio are struck (#367), seen from the beat.

use model::{
    Beat, BeatMarks, Duration, Dynamic, Grace, IdGen, Note, NoteEffects, NotePitch, NoteValue,
    Stroke, StrokeDirection, StrokeKind,
};
use playback::strum::{offsets, rasgueado};
use timing::Rational;

use StrokeDirection::{Down, Up};

fn fretted(string: u8) -> NotePitch {
    NotePitch::Fretted { string, fret: 0 }
}

fn beat(pitches: &[NotePitch], direction: StrokeDirection, kind: StrokeKind) -> Beat {
    let mut ids = IdGen::default();
    let notes = pitches.iter().map(|&pitch| Note {
        id: ids.next_id(),
        pitch,
        tied: false,
        effects: NoteEffects::default(),
    });
    Beat {
        notes: notes.collect(),
        id: IdGen::new(2).next_id(),
        duration: Duration {
            value: NoteValue::Quarter,
            dots: 0,
            tuplet: None,
        },
        grace: None,
        dynamic: Dynamic::MF,
        stroke: Some(Stroke { direction, kind }),
        marks: BeatMarks::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
    }
}

fn brush(numerator: i64, denominator: i64, early: u16) -> StrokeKind {
    StrokeKind::Brush {
        length: Rational::new(numerator, denominator),
        early,
    }
}

/// The offsets in milliseconds, at 120 quarters per minute, for a beat 10 s into the song.
fn ms(beat: &Beat) -> Option<Vec<i64>> {
    let offsets = offsets(beat, 1.0, 10.0, |length| length.to_f64() * 2.0)?;
    Some(
        offsets
            .iter()
            .map(|s| (s * 1000.0).round() as i64)
            .collect(),
    )
}

const CHORD: [NotePitch; 4] = [
    NotePitch::Fretted { string: 1, fret: 0 },
    NotePitch::Fretted { string: 2, fret: 0 },
    NotePitch::Fretted { string: 3, fret: 0 },
    NotePitch::Fretted { string: 5, fret: 0 },
];

#[test]
fn a_strum_crosses_the_strings_in_its_length() {
    // An eighth is 250 ms; the string left out takes its time too.
    let eighth = brush(1, 8, 0);
    assert_eq!(ms(&beat(&CHORD, Down, eighth)), Some(vec![0, 63, 125, 250]));
    assert_eq!(ms(&beat(&CHORD, Up, eighth)), Some(vec![250, 188, 125, 0]));
}

#[test]
fn an_early_strum_ends_on_the_beat() {
    let at = |early| ms(&beat(&CHORD, Down, brush(1, 8, early))).unwrap();
    assert_eq!(at(1000), [-250, -188, -125, 0]);
    assert_eq!(at(400), [-100, -38, 25, 150]);
    // Nothing sounds before the performance begins.
    let first = beat(&CHORD, Down, brush(1, 8, 1000));
    let first = offsets(&first, 1.0, 0.1, |l| l.to_f64() * 2.0).unwrap();
    assert!((first[0] + 0.1).abs() < 1e-9 && (first[3] - 0.15).abs() < 1e-9);
}

#[test]
fn a_natural_strum_is_quicker_when_harder_and_an_arpeggio_slower() {
    let natural = beat(&CHORD, Down, brush(0, 1, 0));
    let last = |velocity| offsets(&natural, velocity, 9.0, |_| 1.0).unwrap()[3];
    assert!((last(1.0) - 4.0 * 0.0045 / 1.2).abs() < 1e-6);
    assert!((last(0.5) - 4.0 * 0.0045 / 0.9).abs() < 1e-6);
    let arpeggio = beat(&CHORD, Down, StrokeKind::Arpeggio);
    assert_eq!(ms(&arpeggio), Some(vec![0, 40, 80, 160]));
    // Neither takes longer than half its beat.
    let quick = |b: &Beat| offsets(b, 1.0, 9.0, |_| 0.02).unwrap()[3];
    assert!((quick(&natural) - 0.01).abs() < 1e-9);
    assert!((quick(&arpeggio) - 0.01).abs() < 1e-9);
}

#[test]
fn keys_are_played_one_after_the_other_evenly() {
    let keys = [72, 60, 64].map(|midi| NotePitch::Pitched { midi });
    let eighth = brush(1, 8, 0);
    assert_eq!(ms(&beat(&keys, Down, eighth)), Some(vec![250, 0, 125]));
    assert_eq!(ms(&beat(&keys, Up, eighth)), Some(vec![0, 250, 125]));
    let arpeggio = beat(&keys, Down, StrokeKind::Arpeggio);
    assert_eq!(ms(&arpeggio), Some(vec![80, 0, 40]));
}

#[test]
fn what_is_not_strummed_has_no_offsets() {
    let eighth = brush(1, 8, 0);
    assert_eq!(ms(&beat(&CHORD, Down, StrokeKind::Pick)), None);
    assert_eq!(ms(&beat(&[fretted(1)], Down, eighth)), None);
    assert_eq!(ms(&beat(&[], Down, eighth)), None);
    let mut grace = beat(&CHORD, Down, eighth);
    grace.grace = Some(Grace::BeforeBeat);
    assert_eq!(ms(&grace), None);
    let mut plain = beat(&CHORD, Down, eighth);
    plain.stroke = None;
    assert_eq!(ms(&plain), None);
    // A tied note isn't struck; the others are, in the same time.
    let mut tied = beat(&CHORD, Down, eighth);
    tied.notes[0].tied = true;
    assert_eq!(ms(&tied), Some(vec![0, 0, 83, 250]));
}

/// In a quick rasgueado the strums are squeezed: all strings are struck in the first half of a stroke.
#[test]
fn a_quick_rasgueado_leaves_room_for_each_stroke() {
    let strings: Vec<NotePitch> = (0..6).map(fretted).collect();
    let mut chord = beat(&strings, Down, StrokeKind::Pick);
    chord.marks.rasgueado = Some(model::Rasgueado::AmiTriplet);
    // How far apart the outer strings are, in tenths of a millisecond, for a quarter of `ms`.
    let spreads = |ms: f64| -> Vec<i64> {
        let strokes = rasgueado(&chord, 1.0, |length| length.to_f64() * 4.0 * ms / 1000.0);
        let offsets = strokes.into_iter().map(|s| s.offsets.unwrap());
        offsets
            .map(|o| ((o[5] - o[0]) * 1e4).round().abs() as i64)
            .collect()
    };
    // Strokes of 20 ms: half of it is less than the 18.75 ms a strum takes by itself.
    assert_eq!(spreads(60.0), [100, 100, 100]);
    assert_eq!(spreads(600.0), [188, 188, 188]);
}
