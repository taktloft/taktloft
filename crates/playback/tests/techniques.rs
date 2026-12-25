// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The guitar techniques as the playback compiler performs them (plan §12.2): trills,
//! tremolo picking, harmonics, bends, the whammy bar, slides, vibrato, fades and hairpins.

use model::slide::{IN_FROM_BELOW, LEGATO, OUT_DOWN, SCRAPE_DOWN, SCRAPE_UP, SHIFT};
use model::{
    Bar, Beat, BeatMarks, Bend, Clef, Duration, Dynamic, Fade, Golpe, Hairpin, Harmonic, IdGen,
    Instrument, InstrumentKind, KeySignature, MasterBar, Note, NoteEffects, NotePitch, NoteValue,
    Rasgueado, Score, Staff, Stroke, StrokeDirection, StrokeKind, Track, TripletFeel, Vibrato,
    Voice,
};
use playback::{Part, Performance};
use timing::{Rational, TimeSignature};

/// A written note: string 0 (low E, key 40), fret, effects.
fn note(ids: &mut IdGen, string: u8, fret: u8, effects: NoteEffects) -> Note {
    Note {
        id: ids.next_id(),
        pitch: NotePitch::Fretted { string, fret },
        tied: false,
        effects,
    }
}

fn beat(ids: &mut IdGen, value: NoteValue, marks: BeatMarks, notes: Vec<Note>) -> Beat {
    Beat {
        id: ids.next_id(),
        duration: Duration {
            value,
            dots: 0,
            tuplet: None,
        },
        grace: None,
        dynamic: Dynamic::MF,
        stroke: None,
        marks,
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes,
    }
}

/// One 4/4 bar at 120 quarters per minute (a quarter is half a second) of `beats`, on a
/// standard-tuned six-string guitar.
fn compile(beats: Vec<Beat>) -> Part {
    compile_bars(vec![beats])
}

/// Like [`compile`], one 4/4 bar per entry of `bars`.
fn compile_bars(bars: Vec<Vec<Beat>>) -> Part {
    compile_on(InstrumentKind::Fretted, Vec::new(), bars)
}

/// Like [`compile_bars`], on an instrument of `kind` with these drum pieces.
fn compile_on(kind: InstrumentKind, pieces: Vec<model::DrumPiece>, bars: Vec<Vec<Beat>>) -> Part {
    let mut ids = IdGen::default();
    let score = Score {
        master_bars: (0..bars.len())
            .map(|_| MasterBar {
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
                triplet_feel: TripletFeel::None,
                double_bar: false,
                free_time: false,
                fermatas: Vec::new(),
                pickup: false,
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
                kind,
                gp_type: String::new(),
                midi_program: 29,
                midi_bank: 0,
                drum_pieces: pieces,
                pickup: None,
                gp_sound: model::GpSound::default(),
            },
            staves: vec![Staff {
                id: ids.next_id(),
                tuning: vec![40, 45, 50, 55, 59, 64],
                capo_fret: 0,
                bars: bars
                    .into_iter()
                    .map(|beats| Bar {
                        simile: None,
                        clef_octave: None,
                        clef: Clef::Treble,
                        voices: vec![Voice { slot: 0, beats }],
                    })
                    .collect(),
                regions: Vec::new(),
                chords: Vec::new(),
            }],
        }],
        ..Score::default()
    };
    Performance::compile(&score).parts.remove(0)
}

fn fx() -> NoteEffects {
    NoteEffects::default()
}

fn bend(points: [(f32, f32); 4]) -> Bend {
    Bend {
        origin: points[0],
        middle1: points[1],
        middle2: points[2],
        destination: points[3],
    }
}

/// A bend as the editor writes a full bend: up a whole tone, reached at 30 % and held.
fn full_bend() -> Bend {
    bend([(0.0, 0.0), (30.0, 100.0), (30.0, 100.0), (60.0, 100.0)])
}

#[test]
fn a_trill_alternates_in_sixteenths() {
    let mut ids = IdGen::default();
    let n = note(
        &mut ids,
        0,
        5,
        NoteEffects {
            trill: Some(7),
            ..fx()
        },
    );
    let b = beat(&mut ids, NoteValue::Quarter, BeatMarks::default(), vec![n]);
    let part = compile(vec![b]);
    assert_eq!(part.notes.len(), 4);
    let keys: Vec<u8> = part.notes.iter().map(|n| n.key).collect();
    assert_eq!(keys, [45, 47, 45, 47]);
    // A sixteenth at 120 quarters per minute is 0.125 s.
    for (i, n) in part.notes.iter().enumerate() {
        assert!((n.start - 0.125 * i as f64).abs() < 1e-9, "{n:?}");
        assert!((n.length - 0.125).abs() < 1e-9, "{n:?}");
    }
}

#[test]
fn a_short_trill_uses_thirty_seconds() {
    let mut ids = IdGen::default();
    let n = note(
        &mut ids,
        0,
        5,
        NoteEffects {
            trill: Some(7),
            ..fx()
        },
    );
    let b = beat(&mut ids, NoteValue::Eighth, BeatMarks::default(), vec![n]);
    let part = compile(vec![b]);
    // An eighth is 0.25 s: four thirty-seconds of 0.0625 s.
    assert_eq!(part.notes.len(), 4);
    assert!((part.notes[1].start - 0.0625).abs() < 1e-9);
}

#[test]
fn tremolo_picking_repeats_the_note() {
    for (slashes, count) in [(1u8, 2usize), (2, 4), (3, 8)] {
        let mut ids = IdGen::default();
        let n = note(&mut ids, 1, 3, fx());
        let marks = BeatMarks {
            tremolo_picking: slashes,
            ..BeatMarks::default()
        };
        let b = beat(&mut ids, NoteValue::Quarter, marks, vec![n]);
        let part = compile(vec![b]);
        assert_eq!(part.notes.len(), count, "{slashes} slashes");
        assert!(part.notes.iter().all(|n| n.key == 48));
        let step = 0.5 / count as f64;
        for (i, n) in part.notes.iter().enumerate() {
            assert!((n.start - step * i as f64).abs() < 1e-9);
        }
    }
}

#[test]
fn harmonics_sound_their_partial() {
    let harmonic = |kind: &str, fret: f32| NoteEffects {
        harmonic: Some(Harmonic {
            kind: kind.to_string(),
            fret,
        }),
        ..fx()
    };
    let mut ids = IdGen::default();
    // Natural harmonics on the low E string at the 12th, 7th, 5th and 4th fret; an
    // artificial one on fret 5 (a 12 above), a pinch one on fret 5 (a 19 above).
    let cases = [
        (12u8, harmonic("Natural", 12.0), 52u8),
        (7, harmonic("Natural", 7.0), 59),
        (5, harmonic("Natural", 5.0), 64),
        (4, harmonic("Natural", 4.0), 68),
        (5, harmonic("Artificial", 12.0), 57),
        (5, harmonic("Pinch", 12.0), 64),
    ];
    let beats = cases
        .iter()
        .map(|(fret, effects, _)| {
            let n = note(&mut ids, 0, *fret, effects.clone());
            beat(&mut ids, NoteValue::Eighth, BeatMarks::default(), vec![n])
        })
        .collect();
    let part = compile(beats);
    let keys: Vec<u8> = part.notes.iter().map(|n| n.key).collect();
    let want: Vec<u8> = cases.iter().map(|c| c.2).collect();
    assert_eq!(keys, want);
}

#[test]
fn a_full_bend_rises_a_whole_tone_by_its_curve() {
    let mut ids = IdGen::default();
    let n = note(
        &mut ids,
        2,
        7,
        NoteEffects {
            bend: Some(full_bend()),
            ..fx()
        },
    );
    let b = beat(&mut ids, NoteValue::Half, BeatMarks::default(), vec![n]);
    let part = compile(vec![b]);
    let note = part.notes[0];
    // The key is the written one; the curve does the bending.
    assert_eq!(note.key, 57);
    let curve = &part.curves[note.curve.unwrap() as usize];
    // A half note is one second long: the bend starts at the note, reaches 2 semitones
    // (value 100) at 30 % and holds.
    assert!(curve.pitch_at(0.0).abs() < 1e-6);
    assert!((curve.pitch_at(0.15) - 1.0).abs() < 1e-6);
    assert!((curve.pitch_at(0.3) - 2.0).abs() < 1e-6);
    assert!((curve.pitch_at(0.9) - 2.0).abs() < 1e-6);
}

#[test]
fn a_pre_bend_starts_bent_and_a_release_comes_down() {
    let mut ids = IdGen::default();
    let pre = bend([(0.0, 100.0), (50.0, 100.0), (50.0, 100.0), (100.0, 0.0)]);
    let n = note(
        &mut ids,
        2,
        7,
        NoteEffects {
            bend: Some(pre),
            ..fx()
        },
    );
    let b = beat(&mut ids, NoteValue::Half, BeatMarks::default(), vec![n]);
    let part = compile(vec![b]);
    let curve = &part.curves[part.notes[0].curve.unwrap() as usize];
    assert!((curve.pitch_at(0.0) - 2.0).abs() < 1e-6);
    assert!((curve.pitch_at(0.5) - 2.0).abs() < 1e-6);
    assert!((curve.pitch_at(0.75) - 1.0).abs() < 1e-6);
    assert!(curve.pitch_at(1.0).abs() < 1e-6);
}

#[test]
fn the_whammy_bar_bends_every_note_of_its_beat() {
    let mut ids = IdGen::default();
    let a = note(&mut ids, 1, 5, fx());
    let b = note(&mut ids, 2, 5, fx());
    let marks = BeatMarks {
        // A dive of a whole tone, down and held.
        whammy: Some(bend([
            (0.0, 0.0),
            (50.0, -100.0),
            (50.0, -100.0),
            (100.0, -100.0),
        ])),
        ..BeatMarks::default()
    };
    let chord = beat(&mut ids, NoteValue::Half, marks, vec![a, b]);
    let c = note(&mut ids, 1, 5, fx());
    let plain = beat(&mut ids, NoteValue::Half, BeatMarks::default(), vec![c]);
    let part = compile(vec![chord, plain]);
    assert_eq!(part.notes.len(), 3);
    let curved: Vec<_> = part.notes.iter().filter(|n| n.curve.is_some()).collect();
    assert_eq!(curved.len(), 2);
    for n in curved {
        let curve = &part.curves[n.curve.unwrap() as usize];
        assert!(curve.pitch_at(0.0).abs() < 1e-6);
        assert!((curve.pitch_at(0.5) + 2.0).abs() < 1e-6);
        assert!((curve.pitch_at(1.0) + 2.0).abs() < 1e-6);
    }
    // The beat after it plays straight.
    assert!(part.notes.last().unwrap().curve.is_none());
}

#[test]
fn a_legato_slide_does_not_strike_its_destination() {
    let mut ids = IdGen::default();
    let a = note(
        &mut ids,
        0,
        5,
        NoteEffects {
            slide_flags: LEGATO,
            ..fx()
        },
    );
    let b = note(&mut ids, 0, 9, fx());
    let beats = vec![
        beat(&mut ids, NoteValue::Quarter, BeatMarks::default(), vec![a]),
        beat(&mut ids, NoteValue::Quarter, BeatMarks::default(), vec![b]),
    ];
    let part = compile(beats);
    // One note that goes on through the second beat.
    assert_eq!(part.notes.len(), 1);
    let note = part.notes[0];
    assert_eq!(note.key, 45);
    assert!((note.length - 1.0).abs() < 1e-9);
    let curve = &part.curves[note.curve.unwrap() as usize];
    assert!(curve.pitch_at(0.1).abs() < 1e-6);
    // Four frets up by the end of the first beat, and held through the second.
    assert!((curve.pitch_at(0.5) - 4.0).abs() < 1e-6);
    assert!((curve.pitch_at(0.9) - 4.0).abs() < 1e-6);
}

#[test]
fn a_shift_slide_glides_and_strikes_the_destination() {
    let mut ids = IdGen::default();
    let a = note(
        &mut ids,
        0,
        5,
        NoteEffects {
            slide_flags: SHIFT,
            ..fx()
        },
    );
    let b = note(&mut ids, 0, 2, fx());
    let beats = vec![
        beat(&mut ids, NoteValue::Quarter, BeatMarks::default(), vec![a]),
        beat(&mut ids, NoteValue::Quarter, BeatMarks::default(), vec![b]),
    ];
    let part = compile(beats);
    assert_eq!(part.notes.len(), 2);
    let curve = &part.curves[part.notes[0].curve.unwrap() as usize];
    // Three frets down at the end of the first note.
    assert!((curve.pitch_at(0.5) + 3.0).abs() < 1e-6);
    assert!(part.notes[1].curve.is_none());
}

#[test]
fn slides_in_and_out() {
    let mut ids = IdGen::default();
    let a = note(
        &mut ids,
        0,
        5,
        NoteEffects {
            slide_flags: IN_FROM_BELOW,
            ..fx()
        },
    );
    let b = note(
        &mut ids,
        0,
        5,
        NoteEffects {
            slide_flags: OUT_DOWN,
            ..fx()
        },
    );
    let beats = vec![
        beat(&mut ids, NoteValue::Quarter, BeatMarks::default(), vec![a]),
        beat(&mut ids, NoteValue::Quarter, BeatMarks::default(), vec![b]),
    ];
    let part = compile(beats);
    let slide_in = &part.curves[part.notes[0].curve.unwrap() as usize];
    // Three semitones below at the start, at the key within a sixteenth (0.125 s).
    assert!((slide_in.pitch_at(0.0) + 3.0).abs() < 1e-6);
    assert!(slide_in.pitch_at(0.13).abs() < 1e-6);
    let slide_out = &part.curves[part.notes[1].curve.unwrap() as usize];
    assert!(slide_out.pitch_at(0.0).abs() < 1e-6);
    assert!(slide_out.pitch_at(0.5) < -4.9);
    // It fades while it goes.
    assert!(slide_out.volume_at(0.5) < 0.3);
    assert!((slide_out.volume_at(0.0) - 1.0).abs() < 1e-6);
}

#[test]
fn vibrato_and_fades_have_curves() {
    let mut ids = IdGen::default();
    let a = note(
        &mut ids,
        0,
        5,
        NoteEffects {
            vibrato: Some(Vibrato::Slight),
            ..fx()
        },
    );
    let b = note(&mut ids, 0, 5, fx());
    let swell = BeatMarks {
        fade: Some(Fade::In),
        ..BeatMarks::default()
    };
    let beats = vec![
        beat(&mut ids, NoteValue::Half, BeatMarks::default(), vec![a]),
        beat(&mut ids, NoteValue::Half, swell, vec![b]),
    ];
    let part = compile(beats);
    let vibrato = &part.curves[part.notes[0].curve.unwrap() as usize];
    let peak = (0..200)
        .map(|i| vibrato.pitch_at(0.4 + f64::from(i) * 0.002).abs())
        .fold(0.0, f64::max);
    assert!(peak > 0.2 && peak < 0.3, "{peak}");
    let fade = &part.curves[part.notes[1].curve.unwrap() as usize];
    assert!(fade.volume_at(0.0) < 0.01);
    assert!((fade.volume_at(0.5) - 0.5).abs() < 1e-6);
    assert!(fade.volume_at(1.0) > 0.99);
}

#[test]
fn plain_notes_have_no_curve() {
    let mut ids = IdGen::default();
    let a = note(&mut ids, 0, 5, fx());
    let part = compile(vec![beat(
        &mut ids,
        NoteValue::Quarter,
        BeatMarks::default(),
        vec![a],
    )]);
    assert!(part.notes[0].curve.is_none() && part.curves.is_empty());
}

#[test]
fn a_whammy_dive_over_tremolo_picking_goes_on_through_the_repeats() {
    let mut ids = IdGen::default();
    let a = note(&mut ids, 1, 5, fx());
    let marks = BeatMarks {
        tremolo_picking: 2,
        whammy: Some(bend([
            (0.0, 0.0),
            (100.0, -100.0),
            (100.0, -100.0),
            (100.0, -100.0),
        ])),
        ..BeatMarks::default()
    };
    let part = compile(vec![beat(&mut ids, NoteValue::Half, marks, vec![a])]);
    // A half note in sixteenths: eight notes of 0.125 s; each is lower than the one before.
    assert_eq!(part.notes.len(), 8);
    let at_start: Vec<f64> = part
        .notes
        .iter()
        .map(|n| part.curves[n.curve.unwrap() as usize].pitch_at(0.0))
        .collect();
    assert!(at_start.windows(2).all(|w| w[1] < w[0]), "{at_start:?}");
    assert!((at_start[4] + 1.0).abs() < 1e-6);
}

/// Quarter notes with these dynamics and hairpins.
fn quarters(ids: &mut IdGen, marks: &[(Dynamic, Option<Hairpin>)]) -> Vec<Beat> {
    marks
        .iter()
        .map(|&(dynamic, hairpin)| {
            let n = note(ids, 0, 5, fx());
            let marks = BeatMarks {
                hairpin,
                ..BeatMarks::default()
            };
            Beat {
                dynamic,
                ..beat(ids, NoteValue::Quarter, marks, vec![n])
            }
        })
        .collect()
}

fn velocities(part: &Part) -> Vec<f32> {
    part.notes
        .iter()
        .map(|n| (n.velocity * 1000.0).round() / 1000.0)
        .collect()
}

#[test]
fn a_crescendo_ramps_up_to_the_dynamic_after_it() {
    let mut ids = IdGen::default();
    let cresc = Some(Hairpin::Crescendo);
    let beats = quarters(
        &mut ids,
        &[
            (Dynamic::P, cresc),
            (Dynamic::P, cresc),
            (Dynamic::P, cresc),
            (Dynamic::F, None),
        ],
    );
    // p is 0.45, f 0.75: a third of the way at each beat.
    assert_eq!(velocities(&compile(beats)), [0.45, 0.55, 0.65, 0.75]);
}

#[test]
fn a_hairpin_goes_on_over_bar_lines_and_without_a_target_goes_one_step() {
    let mut ids = IdGen::default();
    let dim = Some(Hairpin::Decrescendo);
    let mf = Dynamic::MF;
    let first = quarters(&mut ids, &[(mf, None), (mf, None), (mf, dim), (mf, dim)]);
    let second = quarters(&mut ids, &[(mf, dim), (mf, dim), (mf, None), (mf, None)]);
    // mf (0.65) to mp (0.55) over four quarters; mf comes back after it.
    assert_eq!(
        velocities(&compile_bars(vec![first, second])),
        [0.65, 0.65, 0.65, 0.625, 0.6, 0.575, 0.65, 0.65]
    );
}

/// The swell of the `n`-th note played, rounded; empty without one.
fn swell(part: &Part, n: usize) -> Vec<(f64, f64)> {
    let round = |v: f64| (v * 1e4).round() / 1e4;
    part.notes[n].curve.map_or(Vec::new(), |c| {
        part.curves[c as usize]
            .swell
            .iter()
            .map(|&(t, v)| (round(t), round(v)))
            .collect()
    })
}

/// One note of these `marks` and this dynamic; `tied` to the note before.
fn held(ids: &mut IdGen, value: NoteValue, dynamic: Dynamic, marks: BeatMarks, tied: bool) -> Beat {
    let mut n = note(ids, 0, 5, fx());
    n.tied = tied;
    Beat {
        dynamic,
        ..beat(ids, value, marks, vec![n])
    }
}

fn hairpin(hairpin: Hairpin) -> BeatMarks {
    BeatMarks {
        hairpin: Some(hairpin),
        ..BeatMarks::default()
    }
}

#[test]
fn a_held_note_swells_to_where_the_next_one_is_struck() {
    let mut ids = IdGen::default();
    let cresc = Some(Hairpin::Crescendo);
    let p = Dynamic::P;
    let part = compile(quarters(
        &mut ids,
        &[(p, cresc), (p, cresc), (p, cresc), (Dynamic::F, None)],
    ));
    // Each quarter (half a second) from its own velocity to the next one's.
    assert_eq!(swell(&part, 0), [(0.0, 1.0), (0.5, 1.2222)]);
    assert_eq!(swell(&part, 1), [(0.0, 1.0), (0.5, 1.1818)]);
    assert_eq!(swell(&part, 2), [(0.0, 1.0), (0.5, 1.1538)]);
    for n in 0..3 {
        let curve = &part.curves[part.notes[n].curve.unwrap() as usize];
        let end = f64::from(part.notes[n].velocity) * curve.swell_at(0.5);
        assert!((end - f64::from(part.notes[n + 1].velocity)).abs() < 1e-6);
    }
    assert_eq!(part.notes[3].curve, None);

    // One long note, softer: mf (0.65) to pp (0.35).
    let dim = hairpin(Hairpin::Decrescendo);
    let long = held(&mut ids, NoteValue::Whole, Dynamic::MF, dim, false);
    let after = held(&mut ids, NoteValue::Whole, Dynamic::PP, no_marks(), false);
    let part = compile_bars(vec![vec![long], vec![after]]);
    assert_eq!(swell(&part, 0), [(0.0, 1.0), (2.0, 0.5385)]);
    assert_eq!(swell(&part, 1), []);
}

fn no_marks() -> BeatMarks {
    BeatMarks::default()
}

#[test]
fn a_tied_note_swells_on_from_where_the_note_before_left_it() {
    let mut ids = IdGen::default();
    let (p, half, quarter) = (Dynamic::P, NoteValue::Half, NoteValue::Quarter);
    let cresc = || hairpin(Hairpin::Crescendo);
    let dim = || hairpin(Hairpin::Decrescendo);
    // p, a crescendo over two tied beats, f: one note with one line up.
    let mut first = vec![
        held(&mut ids, half, p, no_marks(), false),
        held(&mut ids, quarter, p, cresc(), true),
        held(&mut ids, quarter, p, cresc(), true),
    ];
    let f = vec![held(
        &mut ids,
        NoteValue::Whole,
        Dynamic::F,
        no_marks(),
        false,
    )];
    let part = compile_bars(vec![first.clone(), f.clone()]);
    assert_eq!(part.notes.len(), 2);
    assert_eq!(swell(&part, 0), [(1.0, 1.0), (1.5, 1.3333), (2.0, 1.6667)]);
    // Up a step to mp (0.55), held there, then down a step from the written p.
    first = vec![
        held(&mut ids, quarter, p, cresc(), false),
        held(&mut ids, quarter, p, no_marks(), true),
        held(&mut ids, half, p, dim(), true),
    ];
    let part = compile_bars(vec![first, f]);
    assert_eq!(
        swell(&part, 0),
        [(0.0, 1.0), (0.5, 1.2222), (1.0, 1.2222), (2.0, 0.9506)]
    );
}

#[test]
fn what_cannot_swell_has_no_curve() {
    let mut ids = IdGen::default();
    let cresc = || hairpin(Hairpin::Crescendo);
    // fff has nothing above it.
    let top = held(&mut ids, NoteValue::Whole, Dynamic::FFF, cresc(), false);
    assert_eq!(compile(vec![top]).notes[0].curve, None);
    // A dead note is over at once.
    let mut dead = held(&mut ids, NoteValue::Whole, Dynamic::P, cresc(), false);
    dead.notes[0].effects.dead = true;
    let part = compile(vec![dead]);
    assert_eq!((part.notes.len(), part.notes[0].curve), (1, None));
    // Struck drums don't swell; their hits still ramp.
    let snare = model::DrumPiece {
        name: "Snare".into(),
        staff_line: 3,
        midi_note: 38,
    };
    let mut hits = quarters(
        &mut ids,
        &[
            (Dynamic::P, Some(Hairpin::Crescendo)),
            (Dynamic::P, Some(Hairpin::Crescendo)),
            (Dynamic::F, None),
        ],
    );
    for hit in &mut hits {
        hit.notes[0].pitch = NotePitch::Drum { piece: 0 };
    }
    let part = compile_on(InstrumentKind::Drums, vec![snare], vec![hits]);
    assert_eq!(velocities(&part), [0.45, 0.6, 0.75]);
    assert!(part.curves.is_empty());
}

#[test]
fn the_repeats_of_tremolo_picking_follow_the_swell_and_a_tie_goes_on_from_its_end() {
    let mut ids = IdGen::default();
    let picked = |marks: BeatMarks| BeatMarks {
        tremolo_picking: 1,
        ..marks
    };
    let (p, quarter) = (Dynamic::P, NoteValue::Quarter);
    let cresc = || hairpin(Hairpin::Crescendo);
    // Two eighths under the hairpin (p to mp, 0.45 to 0.55), then two tied ones after it.
    let part = compile(vec![
        held(&mut ids, quarter, p, picked(cresc()), false),
        held(&mut ids, quarter, p, no_marks(), true),
    ]);
    assert_eq!(velocities(&part), [0.45, 0.45, 0.55, 0.55]);
    // The second is struck where the swell is by then, which its curve starts at.
    assert_eq!(swell(&part, 0), [(0.0, 1.0), (0.5, 1.2222)]);
    assert_eq!(swell(&part, 1), [(0.0, 1.1111), (0.25, 1.2222)]);
    assert_eq!(swell(&part, 2), []);
    // The same when the note was held through the hairpin and is only picked again after it.
    let part = compile(vec![
        held(&mut ids, quarter, p, no_marks(), false),
        held(&mut ids, quarter, p, cresc(), true),
        held(&mut ids, quarter, p, picked(no_marks()), true),
    ]);
    assert_eq!(velocities(&part), [0.45, 0.55, 0.55]);
}

/// Let ring effects.
fn ringing() -> NoteEffects {
    NoteEffects {
        let_ring: true,
        ..NoteEffects::default()
    }
}

fn breaking() -> BeatMarks {
    BeatMarks {
        ring_break: true,
        ..BeatMarks::default()
    }
}

/// When the note on `string` ends, in seconds.
fn ends_at(part: &Part, key: u8) -> f64 {
    let n = part.notes.iter().find(|n| n.key == key).unwrap();
    n.start + n.length
}

/// A chord of three open strings with let ring, then a quarter on string 4 (key 59).
fn chord_then(marks: BeatMarks, next: Vec<Note>, ids: &mut IdGen) -> Part {
    let chord: Vec<Note> = (0..3).map(|s| note(ids, s, 0, ringing())).collect();
    let first = beat(ids, NoteValue::Quarter, BeatMarks::default(), chord);
    let second = beat(ids, NoteValue::Quarter, marks, next);
    compile(vec![first, second])
}

#[test]
fn a_ring_break_stops_every_note_still_ringing_where_it_starts() {
    let mut ids = IdGen::default();
    // Strings 0 to 2 are keys 40, 45, 50; the next chord only plays string 4 (key 59).
    let plain = {
        let n = note(&mut ids, 4, 0, ringing());
        chord_then(BeatMarks::default(), vec![n], &mut ids)
    };
    // Without a break the strings the new chord doesn't use ring on (the rule of old).
    for key in [40, 45, 50] {
        assert!(ends_at(&plain, key) > 1.0, "key {key} rings on");
    }
    let n = note(&mut ids, 4, 0, ringing());
    let split = chord_then(breaking(), vec![n], &mut ids);
    for key in [40, 45, 50] {
        assert!((ends_at(&split, key) - 0.5).abs() < 1e-9, "key {key} stops");
    }
    // The note on the break beat is not cut by its own break and rings on.
    assert!(ends_at(&split, 59) > 1.0);
}

#[test]
fn a_ring_break_works_on_a_rest_and_on_a_note_without_let_ring() {
    let mut ids = IdGen::default();
    let split = chord_then(breaking(), Vec::new(), &mut ids);
    assert!((ends_at(&split, 40) - 0.5).abs() < 1e-9);
    let n = note(&mut ids, 4, 0, NoteEffects::default());
    let split = chord_then(breaking(), vec![n], &mut ids);
    assert!((ends_at(&split, 45) - 0.5).abs() < 1e-9);
}

#[test]
fn a_ring_break_only_cuts_what_started_before_it() {
    let mut ids = IdGen::default();
    // The break is on the first beat: nothing rings from before, and the chord rings as ever.
    let chord: Vec<Note> = (0..3).map(|s| note(&mut ids, s, 0, ringing())).collect();
    let first = beat(&mut ids, NoteValue::Quarter, breaking(), chord);
    let rest = beat(
        &mut ids,
        NoteValue::Quarter,
        BeatMarks::default(),
        Vec::new(),
    );
    let part = compile(vec![first, rest]);
    assert!(ends_at(&part, 40) > 1.0);
}

/// A whole note on string 1, fret 3 (key 48), tied or not, with `slashes` of tremolo picking.
fn whole(ids: &mut IdGen, slashes: u8, tied: bool, effects: NoteEffects) -> Beat {
    let mut n = note(ids, 1, 3, effects);
    n.tied = tied;
    let marks = BeatMarks {
        tremolo_picking: slashes,
        ..BeatMarks::default()
    };
    beat(ids, NoteValue::Whole, marks, vec![n])
}

#[test]
fn a_tied_note_keeps_the_tremolo_picking_of_the_note_before() {
    let mut ids = IdGen::default();
    // Two whole notes in two bars, only the first with tremolo picking (2 slashes: sixteenths).
    let first = whole(&mut ids, 2, false, fx());
    let second = whole(&mut ids, 0, true, fx());
    let part = compile_bars(vec![vec![first], vec![second]]);
    assert_eq!(part.notes.len(), 32);
    assert!(part.notes.iter().all(|n| n.key == 48));
    for (i, n) in part.notes.iter().enumerate() {
        assert!((n.start - 0.125 * i as f64).abs() < 1e-9, "pick {i}");
    }
}

#[test]
fn a_tied_note_with_its_own_tremolo_picking_uses_it() {
    let mut ids = IdGen::default();
    let first = whole(&mut ids, 1, false, fx());
    let second = whole(&mut ids, 2, true, fx());
    let part = compile_bars(vec![vec![first], vec![second]]);
    // 8 eighths, then 16 sixteenths with no pause at the tie.
    assert_eq!(part.notes.len(), 8 + 16);
    assert!((part.notes[8].start - 2.0).abs() < 1e-9);
}

#[test]
fn a_tied_note_after_a_plain_note_is_still_one_note() {
    let mut ids = IdGen::default();
    let first = whole(&mut ids, 0, false, fx());
    let second = whole(&mut ids, 0, true, fx());
    let part = compile_bars(vec![vec![first], vec![second]]);
    assert_eq!(part.notes.len(), 1);
    assert!((part.notes[0].length - 4.0).abs() < 1e-9);
}

#[test]
fn a_tied_note_keeps_the_hit_dynamic_of_the_note_before_while_it_picks() {
    let mut ids = IdGen::default();
    let loud = NoteEffects {
        dynamic: Some(Dynamic::FF),
        ..fx()
    };
    let first = whole(&mut ids, 1, false, loud);
    let second = whole(&mut ids, 0, true, fx());
    let part = compile_bars(vec![vec![first], vec![second]]);
    assert_eq!(part.notes.len(), 16);
    let v = part.notes[0].velocity;
    assert!(part.notes.iter().all(|n| (n.velocity - v).abs() < 1e-6));
}

#[test]
fn a_tied_drum_hit_after_a_tremolo_mark_stays_one_hit() {
    let mut ids = IdGen::default();
    let hit = |ids: &mut IdGen, slashes: u8, tied: bool| {
        let n = Note {
            id: ids.next_id(),
            pitch: NotePitch::Drum { piece: 0 },
            tied,
            effects: fx(),
        };
        let marks = BeatMarks {
            tremolo_picking: slashes,
            ..BeatMarks::default()
        };
        beat(ids, NoteValue::Whole, marks, vec![n])
    };
    let (first, second) = (hit(&mut ids, 2, false), hit(&mut ids, 0, true));
    let snare = model::DrumPiece {
        name: "Snare".to_string(),
        staff_line: 3,
        midi_note: 38,
    };
    let part = compile_on(
        InstrumentKind::Drums,
        vec![snare],
        vec![vec![first], vec![second]],
    );
    assert_eq!(part.notes.len(), 1);
    assert!((part.notes[0].length - 4.0).abs() < 1e-9);
}

mod ties {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// A chain of tied whole notes with tremolo picking on the first only picks all the
        /// way through at one speed; without it the chain is one note.
        #[test]
        fn a_tie_chain_picks_through_or_is_one_note(slashes in 0u8..=3, tied in 1usize..=4) {
            let mut ids = IdGen::default();
            let mut bars = vec![vec![whole(&mut ids, slashes, false, fx())]];
            for _ in 0..tied {
                bars.push(vec![whole(&mut ids, 0, true, fx())]);
            }
            let part = compile_bars(bars);
            let length = 4.0 * (tied + 1) as f64 * 0.5;
            if slashes == 0 {
                prop_assert_eq!(part.notes.len(), 1);
                prop_assert!((part.notes[0].length - length).abs() < 1e-9);
            } else {
                let step = 0.5 / f64::from(1u32 << slashes);
                let picks = (length / step).round() as usize;
                prop_assert_eq!(part.notes.len(), picks);
                for (i, n) in part.notes.iter().enumerate() {
                    prop_assert!((n.start - step * i as f64).abs() < 1e-9);
                    prop_assert_eq!(n.key, 48);
                }
            }
        }
    }
}

#[test]
fn the_picks_of_a_tied_note_have_the_vibrato_of_the_note_before() {
    let mut ids = IdGen::default();
    let vibrato = NoteEffects {
        vibrato: Some(Vibrato::Slight),
        ..fx()
    };
    let first = whole(&mut ids, 1, false, vibrato);
    let second = whole(&mut ids, 0, true, fx());
    let part = compile_bars(vec![vec![first], vec![second]]);
    assert_eq!(part.notes.len(), 16);
    assert!(part.notes.iter().all(|n| n.curve.is_some()));
}

#[test]
fn a_slide_out_belongs_to_the_end_of_the_tied_note() {
    let mut ids = IdGen::default();
    let out = NoteEffects {
        slide_flags: OUT_DOWN,
        ..fx()
    };
    // Marked on the first note only, which goes on into the tied one: nothing slides there.
    let first = whole(&mut ids, 0, false, out.clone());
    let second = whole(&mut ids, 0, true, fx());
    let part = compile_bars(vec![vec![first], vec![second]]);
    assert_eq!((part.notes.len(), part.notes[0].curve), (1, None));
    // Marked on the last, it does.
    let first = whole(&mut ids, 0, false, fx());
    let second = whole(&mut ids, 0, true, out);
    let part = compile_bars(vec![vec![first], vec![second]]);
    assert!(part.notes[0].curve.is_some());
}

#[test]
fn a_marked_strum_moves_the_starts_and_keeps_the_ends() {
    let mut ids = IdGen::default();
    let mut chord = |early, effects: NoteEffects| {
        let notes = (0..3)
            .map(|s| note(&mut ids, s, 0, effects.clone()))
            .collect();
        let mut b = beat(&mut ids, NoteValue::Half, BeatMarks::default(), notes);
        b.stroke = Some(Stroke {
            direction: StrokeDirection::Down,
            kind: StrokeKind::Brush {
                length: Rational::new(1, 8),
                early,
            },
        });
        b
    };
    let part = compile(vec![chord(0, fx()), chord(1000, fx())]);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let starts = [0.0, 0.125, 0.25, 0.75, 0.875, 1.0];
    for (n, start) in part.notes.iter().zip(starts) {
        assert!(near(n.start, start), "{n:?}");
        let beat = if start < 0.7 { 0.0 } else { 1.0 };
        assert!(near(n.beat(), beat));
        assert!(near(n.start + n.length, beat + 1.0));
    }
    // Shorter than its strum, the last string still sounds a moment.
    let staccato = NoteEffects {
        accent_flags: 1,
        ..fx()
    };
    let mut short = chord(0, staccato);
    short.duration.value = NoteValue::Eighth;
    let part = compile(vec![short]);
    assert_eq!(part.notes.len(), 3);
    assert!(near(part.notes[2].start, 0.25));
    assert!(near(part.notes[2].length, 0.02));
}

/// The curve of the note `n` of `part`.
fn curve(part: &Part, n: usize) -> &playback::NoteCurve {
    &part.curves[part.notes[n].curve.unwrap() as usize]
}

/// The furthest a curve goes from the note in its second quarter of a second.
fn swing(part: &Part, n: usize) -> f64 {
    let at = |i| curve(part, n).pitch_at(0.4 + f64::from(i) * 0.002).abs();
    (0..100).map(at).fold(0.0, f64::max)
}

#[test]
fn a_wide_vibrato_swings_twice_as_far_by_hand_or_with_the_bar() {
    let mut ids = IdGen::default();
    let mut play = |hand: Option<Vibrato>, bar: Option<Vibrato>| {
        let marks = BeatMarks {
            bar_vibrato: bar,
            ..BeatMarks::default()
        };
        let by_hand = NoteEffects {
            vibrato: hand,
            ..fx()
        };
        let notes = vec![note(&mut ids, 0, 5, by_hand), note(&mut ids, 1, 7, fx())];
        compile(vec![beat(&mut ids, NoteValue::Whole, marks, notes)])
    };
    let slight = play(None, Some(Vibrato::Slight));
    let wide = play(None, Some(Vibrato::Wide));
    for n in 0..2 {
        assert!((swing(&slight, n) - 0.25).abs() < 0.01);
        assert!((swing(&wide, n) - 0.5).abs() < 0.02);
    }
    // By hand only its own note, and the wider of the two is heard.
    let hand = play(Some(Vibrato::Wide), None);
    assert!((swing(&hand, 0) - 0.5).abs() < 0.02);
    assert_eq!(hand.notes[1].curve, None);
    let both = play(Some(Vibrato::Wide), Some(Vibrato::Slight));
    assert!((swing(&both, 0) - 0.5).abs() < 0.02);
    assert!((swing(&both, 1) - 0.25).abs() < 0.01);
}

#[test]
fn a_rasgueado_strikes_the_chord_once_for_each_finger() {
    let mut ids = IdGen::default();
    let marks = BeatMarks {
        rasgueado: Some(Rasgueado::MiiAnapaest),
        ..BeatMarks::default()
    };
    let dead = NoteEffects { dead: true, ..fx() };
    let notes = vec![
        note(&mut ids, 0, 5, fx()),
        note(&mut ids, 1, 7, fx()),
        note(&mut ids, 5, 0, dead),
    ];
    let part = compile(vec![beat(&mut ids, NoteValue::Quarter, marks, notes)]);
    let strokes: Vec<_> = Rasgueado::MiiAnapaest.strokes().collect();
    let struck = |key: u8| {
        let notes = part.notes.iter().filter(move |n| n.key == key);
        notes.map(|n| (n.start, n.length)).collect::<Vec<_>>()
    };
    let (low, high, dead) = (struck(45), struck(52), struck(64));
    assert_eq!((low.len(), high.len(), dead.len()), (3, 3, 3));
    for (k, (direction, from, to)) in strokes.into_iter().enumerate() {
        // The quarter lasts half a second.
        let (from, to) = (from.to_f64() * 0.5, to.to_f64() * 0.5);
        let first = low[k].0.min(dead[k].0);
        assert!((first - from).abs() < 1e-6, "stroke {k} at {first}");
        assert_eq!(low[k].0 < dead[k].0, direction == StrokeDirection::Down);
        assert!((low[k].0 + low[k].1 - to).abs() < 1e-6);
        assert!((low[k].0 - dead[k].0).abs() <= 0.5 * (to - from) + 1e-9);
        // A dead note is short in every stroke.
        assert!(dead[k].1 < 0.07);
    }
    // Without the mark the chord is struck once.
    let plain = vec![note(&mut ids, 0, 5, fx())];
    let part = compile(vec![beat(
        &mut ids,
        NoteValue::Quarter,
        BeatMarks::default(),
        plain,
    )]);
    assert_eq!(part.notes.len(), 1);
}

#[test]
fn a_golpe_is_a_knock_beside_the_notes_also_on_a_rest() {
    let mut ids = IdGen::default();
    let golpe = |golpe| BeatMarks {
        golpe: Some(golpe),
        ..BeatMarks::default()
    };
    let notes = vec![note(&mut ids, 0, 5, fx())];
    let part = compile(vec![
        beat(&mut ids, NoteValue::Half, golpe(Golpe::Finger), notes),
        beat(&mut ids, NoteValue::Half, golpe(Golpe::Thumb), Vec::new()),
    ]);
    assert_eq!(part.notes.len(), 1);
    let knocks: Vec<_> = part.knocks.iter().map(|k| (k.start, k.key)).collect();
    assert_eq!(
        knocks,
        [(0.0, playback::GOLPE_FINGER), (1.0, playback::GOLPE_THUMB)]
    );
}

#[test]
fn a_pick_scrape_slides_the_note_away() {
    let mut ids = IdGen::default();
    for (flag, end) in [(SCRAPE_UP, 12.0), (SCRAPE_DOWN, -12.0)] {
        let scraped = NoteEffects {
            slide_flags: flag,
            ..fx()
        };
        let notes = vec![note(&mut ids, 0, 5, scraped)];
        let part = compile(vec![beat(
            &mut ids,
            NoteValue::Half,
            BeatMarks::default(),
            notes,
        )]);
        let curve = curve(&part, 0);
        assert!((curve.pitch_at(0.5) - end / 2.0).abs() < 1e-6);
        assert!((curve.pitch_at(1.0) - end).abs() < 1e-6);
        assert!((curve.volume_at(1.0) - 0.25).abs() < 1e-6);
    }
}

#[test]
fn notes_under_a_legato_slur_are_quieter_than_the_one_it_starts_at() {
    let mut ids = IdGen::default();
    let legato = BeatMarks {
        legato: true,
        ..BeatMarks::default()
    };
    let mut quarter = |marks: &BeatMarks, own: Option<Dynamic>| {
        let effects = NoteEffects {
            dynamic: own,
            ..fx()
        };
        let notes = vec![note(&mut ids, 0, 5, effects)];
        beat(&mut ids, NoteValue::Quarter, marks.clone(), notes)
    };
    let plain = BeatMarks::default();
    // The slur goes over the bar line and ends on the second note after it.
    let first = vec![
        quarter(&plain, None),
        quarter(&plain, None),
        quarter(&legato, None),
        quarter(&legato, None),
    ];
    let second = vec![
        quarter(&legato, None),
        quarter(&legato, Some(Dynamic::FF)),
        quarter(&plain, None),
        quarter(&plain, None),
    ];
    let part = compile_bars(vec![first, second]);
    let quiet: Vec<bool> = part.notes.iter().map(|n| n.velocity < 0.6).collect();
    // A hit with a dynamic of its own keeps it.
    assert_eq!(quiet, [false, false, false, true, true, false, true, false]);
}
