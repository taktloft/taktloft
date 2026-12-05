// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of pasting between instruments and tunings, and the speed of a large paste.

use super::*;

use super::copy_paste::copy;
use super::paste_special::{frets, fretted, hand, options, paste_with, put};

#[test]
fn keeping_the_pitch_finds_strings_on_the_other_tuning() {
    let mut score = crate::demo::score();
    let mut n = 0;
    // Guitar: A (string 1, fret 2) = 47, a low E (string 0, open) = 40, an octave-high note
    // (string 5, fret 24) = 88 that a bass can't play.
    put(
        &mut score,
        0,
        0,
        vec![
            hand(&mut n, NoteValue::Quarter, &[fretted(1, 2)]),
            hand(&mut n, NoteValue::Quarter, &[fretted(0, 0)]),
            hand(&mut n, NoteValue::Quarter, &[fretted(5, 24)]),
            hand(&mut n, NoteValue::Quarter, &[fretted(1, 2), fretted(2, 2)]),
        ],
    );
    let mut engine = Engine::from_score(score).unwrap();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 2, 4, 0, Some(0), 0);
    // Bass tuning 28, 33, 38, 43: 47 is fret 4 on the G string, 40 is fret 2 on the D string
    // (lowest fret), 88 is out of reach: moved down two octaves to 64 (fret 21 on the G string).
    let outcome = paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            keep_pitch: true,
            ..options()
        },
    );
    let bass = frets(beats(&engine, 2, 4, 0));
    assert_eq!(bass[0], vec![(3, 4)]);
    assert_eq!(bass[1], vec![(2, 2)]);
    assert_eq!(bass[2], vec![(3, 21)]);
    // 47 and 50: both can't be on the G string; the chord stays within reach of each other.
    assert_eq!(bass[3].len(), 2);
    assert_eq!(
        outcome.problems[0],
        (Problem::NotesShifted, "1".to_string())
    );
    // An octave down first: 47 - 12 = 35 is fret 2 on the A string.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            keep_pitch: true,
            octaves: -1,
            ..options()
        },
    );
    let bass = frets(beats(&engine, 2, 4, 0));
    assert_eq!(bass[0], vec![(1, 2)]);
    assert_eq!(bass[1], vec![(0, 0)]);
    // Without the option the fret shape stays: the same frets on the same strings.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    paste_with(&mut engine, at, 0, options());
    let bass = frets(beats(&engine, 2, 4, 0));
    assert_eq!(bass[0], vec![(1, 2)]);
    assert_eq!(bass[1], vec![(0, 0)]);
    assert_eq!(bass[2], vec![]);
}

#[test]
fn a_tuning_change_keeps_pitches_and_a_tied_note_stays_on_its_string() {
    let mut score = crate::demo::score();
    let mut n = 0;
    // Drop D on guitar 2: the low string is a whole tone lower.
    score.tracks[1].staves[0].tuning = vec![38, 45, 50, 55, 59, 64];
    let mut second = hand(&mut n, NoteValue::Quarter, &[fretted(0, 2)]);
    second.notes[0].tied = true;
    put(
        &mut score,
        0,
        0,
        vec![
            hand(&mut n, NoteValue::Quarter, &[fretted(0, 2)]),
            second,
            hand(&mut n, NoteValue::Half, &[fretted(0, 0)]),
        ],
    );
    let mut engine = Engine::from_score(score).unwrap();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 1, 4, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            keep_pitch: true,
            ..options()
        },
    );
    // 42 (F#) is fret 4 on the dropped string, but fret 2 on... no: the A string (45) can't
    // reach it; the low string it is, fret 4. The tied note stays there; E (40) is fret 2.
    let pasted = beats(&engine, 1, 4, 0);
    assert_eq!(
        frets(pasted),
        vec![vec![(0, 4)], vec![(0, 4)], vec![(0, 2)]]
    );
    assert!(pasted[1].notes[0].tied);
}

#[test]
fn fretted_and_pitched_staves_convert_and_drums_refuse() {
    let mut score = crate::demo::score();
    let mut n = 0;
    // Guitar 2 becomes a keyboard.
    score.tracks[1].instrument.kind = model::InstrumentKind::Pitched;
    score.tracks[1].staves[0].tuning = Vec::new();
    put(
        &mut score,
        0,
        0,
        vec![
            hand(&mut n, NoteValue::Half, &[fretted(1, 2), fretted(0, 0)]),
            hand(&mut n, NoteValue::Half, &[fretted(5, 1)]),
        ],
    );
    put(
        &mut score,
        1,
        1,
        vec![hand(
            &mut n,
            NoteValue::Whole,
            &[
                NotePitch::Pitched { midi: 47 },
                NotePitch::Pitched { midi: 64 },
            ],
        )],
    );
    let mut engine = Engine::from_score(score).unwrap();
    let before = score_of(&engine);
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 1, 4, 0, Some(0), 0);
    let order: Vec<Id> = engine
        .layout()
        .model_staves()
        .iter()
        .map(|s| s.id)
        .collect();
    assert_eq!(order[1], staff(&engine, 1));
    let chosen = vec![staff(&engine, 1)];
    let outcome = paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            staves: chosen,
            ..options()
        },
    );
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let pitched: Vec<Vec<u8>> = beats(&engine, 1, 4, 0)
        .iter()
        .map(|b| {
            let mut v: Vec<u8> = b
                .notes
                .iter()
                .map(|n| match n.pitch {
                    NotePitch::Pitched { midi } => midi,
                    _ => 0,
                })
                .collect();
            v.sort();
            v
        })
        .collect();
    assert_eq!(pitched, vec![vec![40, 47], vec![65]]);
    // And back: the keyboard's bar onto the guitar, re-fingered (47 = A string fret 2; 64 is
    // the open high E string, which sounds the lowest fret).
    let wanted = selection(&engine, &[1], 1, 1, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 5, 0, Some(0), 0);
    paste_with(&mut engine, at, 0, options());
    let frets_back = frets(beats(&engine, 0, 5, 0));
    assert_eq!(frets_back.len(), 1);
    assert!(frets_back[0].contains(&(5, 0)), "{frets_back:?}");
    // Drums and melodic staves don't mix, either way: nothing changes.
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let drums = cursor(&engine, 3, 0, 0, Some(0), 0);
    let before_drums = score_of(&engine);
    let outcome = run(&mut engine, &EditCommand::new(EditCode::Paste, drums));
    assert_eq!(outcome.problems[0].0, Problem::Incompatible);
    assert_eq!(score_of(&engine), before_drums);
    let wanted = selection(&engine, &[3], 0, 0, 1);
    copy(&mut engine, &wanted);
    let outcome = run(&mut engine, &EditCommand::new(EditCode::Paste, at));
    assert_eq!(outcome.problems[0].0, Problem::Incompatible);
    assert_ne!(before, score_of(&engine));
}

fn score_of(engine: &Engine) -> Score {
    engine.document().score().clone()
}

#[test]
fn pasting_32_bars_into_7_tracks_is_fast() {
    let mut score = crate::demo::score();
    // Three more guitars, with IDs of their own.
    let mut next = 8_000_000u32;
    for source in 0..3 {
        let mut track = score.tracks[source].clone();
        let mut fresh = || {
            next += 1;
            Id {
                origin: 0,
                counter: next,
            }
        };
        track.id = fresh();
        for staff in &mut track.staves {
            staff.id = fresh();
            for chord in &mut staff.chords {
                chord.id = fresh();
            }
            for bar in &mut staff.bars {
                for beat in bar.voices.iter_mut().flat_map(|v| &mut v.beats) {
                    beat.id = fresh();
                    beat.chord = None;
                    for note in &mut beat.notes {
                        note.id = fresh();
                    }
                }
            }
            staff.regions.clear();
        }
        score.tracks.push(track);
    }
    let mut engine = Engine::from_score(score).unwrap();
    assert_eq!(score_of(&engine).tracks.len(), 7);
    let all: Vec<usize> = (0..7).collect();
    let wanted = selection(&engine, &all, 0, 31, 15);
    copy(&mut engine, &wanted);
    // 32 bars of 7 tracks onto the last 32 of a song that is made longer first.
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 1;
    paste.paste = Some(options());
    let started = std::time::Instant::now();
    let outcome = run(&mut engine, &paste);
    let took = started.elapsed();
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    assert_eq!(score_of(&engine).master_bars.len(), 64);
    println!("pasting 32 bars x 7 tracks (insert, with layout): {took:?}");
    if !cfg!(debug_assertions) {
        assert!(took.as_millis() < 100, "{took:?}");
    }
}
