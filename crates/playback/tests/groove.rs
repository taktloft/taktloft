// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A section's swing and groove template in the compiled performance (plan §12.2): sections
//! switch grooves at their first bar, a groove replaces the triplet feel, and the clicks stay
//! straight.

use model::{
    Bar, Beat, BeatMarks, Clef, Duration, Dynamic, Grace, Groove, GrooveTemplate, IdGen,
    Instrument, InstrumentKind, KeySignature, MasterBar, Note, NoteEffects, NotePitch, NoteValue,
    Score, Section, Staff, Stroke, StrokeDirection, StrokeKind, SwingGrid, Track, TripletFeel,
    Voice,
};
use playback::{Part, Performance};
use timing::TimeSignature;

fn eighth(ids: &mut IdGen, fret: u8) -> Beat {
    Beat {
        id: ids.next_id(),
        duration: Duration {
            value: NoteValue::Eighth,
            dots: 0,
            tuplet: None,
        },
        grace: None,
        dynamic: Dynamic::MF,
        stroke: None,
        marks: BeatMarks::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes: vec![Note {
            id: ids.next_id(),
            pitch: NotePitch::Fretted { string: 0, fret },
            tied: false,
            effects: NoteEffects::default(),
        }],
    }
}

/// A song of `bars` 4/4 bars at 120 quarters per minute (a quarter is half a second), each
/// holding eight eighths on one guitar, with `sections` and the bars' triplet feels.
fn score(
    bars: &[TripletFeel],
    sections: &[(usize, Option<Groove>)],
    edit: impl Fn(&mut IdGen, usize, &mut Vec<Beat>),
) -> Score {
    let mut ids = IdGen::default();
    let master_bars = bars
        .iter()
        .map(|&triplet_feel| MasterBar {
            id: ids.next_id(),
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            key_signature: KeySignature::default(),
            repeat_start: false,
            repeat_end: None,
            alternate_endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel,
            double_bar: false,
            free_time: false,
            fermatas: Vec::new(),
            pickup: false,
        })
        .collect();
    let staff_bars = (0..bars.len())
        .map(|bar| {
            let mut beats: Vec<Beat> = (0..8).map(|k| eighth(&mut ids, k)).collect();
            edit(&mut ids, bar, &mut beats);
            Bar {
                simile: None,
                clef_octave: None,
                clef: Clef::Treble,
                voices: vec![Voice { slot: 0, beats }],
            }
        })
        .collect();
    Score {
        master_bars,
        sections: sections
            .iter()
            .map(|&(first_bar, groove)| Section {
                id: ids.next_id(),
                first_bar,
                letter: String::new(),
                name: "S".into(),
                groove,
            })
            .collect(),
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
                bars: staff_bars,
                regions: Vec::new(),
                chords: Vec::new(),
            }],
        }],
        ..Score::default()
    }
}

fn part(score: &Score) -> Part {
    Performance::compile(score).parts.remove(0)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn swing(grid: SwingGrid, swing: timing::Rational) -> Groove {
    Groove {
        grid,
        swing,
        template: None,
        amount: 100,
    }
}

#[test]
fn a_swung_section_plays_long_short_pairs() {
    let s = score(
        &[TripletFeel::None; 1],
        &[(0, Some(swing(SwingGrid::Eighth, Groove::triplet())))],
        |_, _, _| {},
    );
    let part = part(&s);
    // A quarter is 0.5 s: the off-beat eighth falls at 2/3 of it.
    assert!(near(part.notes[0].start, 0.0));
    assert!(near(part.notes[1].start, 0.5 * 2.0 / 3.0));
    assert!(near(part.notes[1].length, 0.5 / 3.0));
    assert!(near(part.notes[0].length, 0.5 * 2.0 / 3.0));
    assert!(near(part.notes[2].start, 0.5));
    // The same as Guitar Pro's triplet feel on the bar.
    let gp = part_of_feel(TripletFeel::Triplet8th);
    for (a, b) in part.notes.iter().zip(&gp.notes) {
        assert!(near(a.start, b.start) && near(a.length, b.length));
    }
}

fn part_of_feel(feel: TripletFeel) -> Part {
    part(&score(&[feel], &[], |_, _, _| {}))
}

#[test]
fn a_section_boundary_switches_the_groove_and_a_groove_replaces_the_triplet_feel() {
    // Bar 0 is in a section with 75 % swing, bar 1 starts a section without a groove (its
    // bar's triplet feel applies), bar 2 starts a straight groove over a triplet-feel bar.
    let s = score(
        &[
            TripletFeel::None,
            TripletFeel::Triplet8th,
            TripletFeel::Dotted8th,
        ],
        &[
            (0, Some(swing(SwingGrid::Eighth, Groove::dotted()))),
            (1, None),
            (2, Some(Groove::default())),
        ],
        |_, _, _| {},
    );
    let part = part(&s);
    let bar = |n: usize| &part.notes[n * 8..n * 8 + 8];
    // Bar 0 starts at 0 s, bar 1 at 2 s, bar 2 at 4 s.
    assert!(near(bar(0)[1].start, 0.5 * 0.75));
    assert!(near(bar(1)[1].start - 2.0, 0.5 * 2.0 / 3.0));
    assert!(near(bar(2)[1].start - 4.0, 0.25));
}

#[test]
fn the_template_shapes_timing_and_velocity_and_scales_with_its_amount() {
    let template = |amount| Groove {
        template: Some(GrooveTemplate::Shuffle),
        amount,
        ..Groove::default()
    };
    let plain = part(&score(&[TripletFeel::None], &[], |_, _, _| {}));
    let full = part(&score(
        &[TripletFeel::None],
        &[(0, Some(template(100)))],
        |_, _, _| {},
    ));
    let half = part(&score(
        &[TripletFeel::None],
        &[(0, Some(template(50)))],
        |_, _, _| {},
    ));
    // Shuffle: off-beat eighths a third of an eighth (+33 %) late and softer.
    assert!(near(
        full.notes[1].start - plain.notes[1].start,
        0.25 * 0.33
    ));
    assert!(near(
        half.notes[1].start - plain.notes[1].start,
        0.25 * 0.165
    ));
    assert!(near(full.notes[0].start, 0.0));
    assert!((full.notes[1].velocity / plain.notes[1].velocity - 0.76).abs() < 1e-5);
    assert!((half.notes[1].velocity / plain.notes[1].velocity - 0.88).abs() < 1e-5);
    assert!((full.notes[0].velocity - plain.notes[0].velocity).abs() < 1e-6);
    // Lengths follow the moved starts: a pair still fills the beat.
    assert!(near(full.notes[0].length + full.notes[1].length, 0.5));
}

#[test]
fn grace_notes_ties_and_trills_follow_the_groove() {
    let groove = swing(SwingGrid::Eighth, Groove::triplet());
    let s = score(
        &[TripletFeel::None],
        &[(0, Some(groove))],
        |ids, _, beats| {
            // A grace note before the off-beat eighth (beat 1).
            let mut grace = eighth(ids, 9);
            grace.grace = Some(Grace::BeforeBeat);
            grace.duration.value = NoteValue::ThirtySecond;
            beats.insert(1, grace);
            // Beats are now: 0, grace, 1, 2, 3 ... Tie the off-beat eighth (index 4) to the
            // on-beat eighth before it (index 3).
            beats[4].notes[0].pitch = beats[3].notes[0].pitch;
            beats[4].notes[0].tied = true;
            // A trill on the first eighth.
            beats[0].notes[0].effects.trill = Some(2);
        },
    );
    let beats = &s.tracks[0].staves[0].bars[0].voices[0].beats;
    let (grace_id, trill_id) = (beats[1].notes[0].id, beats[0].notes[0].id);
    let part = part(&s);
    let third = 0.5 * 2.0 / 3.0;
    // The grace note ends where the swung off-beat starts.
    let grace = part.notes.iter().find(|n| n.id == grace_id).unwrap();
    assert!(near(grace.start + grace.length, third));
    // The tied pair sounds as one note: from the on-beat eighth to the end of the off-beat
    // one, which is the next beat.
    let tied: Vec<_> = part.notes.iter().filter(|n| near(n.start, 0.5)).collect();
    assert_eq!(tied.len(), 1);
    assert!(near(tied[0].length, 0.5));
    // The trill alternates inside the first swung eighth and ends where it ends.
    let trill: Vec<_> = part.notes.iter().filter(|n| n.id == trill_id).collect();
    assert!(trill.len() >= 2);
    let last = trill.last().unwrap();
    assert!(near(last.start + last.length, third));
}

#[test]
fn the_metronome_stays_straight() {
    let straight = Performance::compile(&score(&[TripletFeel::None], &[], |_, _, _| {}));
    let grooved = Performance::compile(&score(
        &[TripletFeel::None],
        &[(
            0,
            Some(Groove {
                template: Some(GrooveTemplate::LaidBack),
                ..swing(SwingGrid::Eighth, Groove::dotted())
            }),
        )],
        |_, _, _| {},
    ));
    let (a, _) = straight.count_in(0, 1);
    let (b, _) = grooved.count_in(0, 1);
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert!(near(x.start, y.start));
    }
    assert_eq!(straight.bar_seconds, grooved.bar_seconds);
}

/// A natural strum is quicker the harder it is struck, also where a groove makes it louder.
#[test]
fn an_accented_strum_is_quicker() {
    let groove = Groove {
        template: Some(GrooveTemplate::Shuffle),
        ..swing(SwingGrid::Sixteenth, timing::Rational::new(1, 2))
    };
    let s = score(
        &[TripletFeel::None],
        &[(0, Some(groove))],
        |ids, _, beats| {
            for beat in beats {
                let mut top = beat.notes[0].clone();
                top.id = ids.next_id();
                top.pitch = NotePitch::Fretted { string: 5, fret: 0 };
                beat.notes.push(top);
                beat.stroke = Some(Stroke {
                    direction: StrokeDirection::Down,
                    kind: StrokeKind::Brush {
                        length: timing::Rational::ZERO,
                        early: 0,
                    },
                });
            }
        },
    );
    let part = part(&s);
    let last: Vec<_> = part.notes.iter().filter(|n| n.string == Some(5)).collect();
    assert!(
        last.iter()
            .any(|n| (n.velocity - last[0].velocity).abs() > 0.01)
    );
    for note in last {
        let gap = 0.0045 / (0.6 + 0.6 * f64::from(note.velocity));
        assert!(near(note.strum.unwrap(), 5.0 * gap), "{note:?}");
    }
}
