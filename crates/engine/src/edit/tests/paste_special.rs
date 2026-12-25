// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of paste special: rhythm, pitches, effects and dynamics only.

use super::*;

use super::copy_paste::copy;

pub(super) fn fretted(string: u8, fret: u8) -> NotePitch {
    NotePitch::Fretted { string, fret }
}

/// A beat with hand-made IDs (the document gives fresh ones when it stores them).
pub(super) fn hand(counter: &mut u32, value: NoteValue, pitches: &[NotePitch]) -> Beat {
    let mut next = || {
        *counter += 1;
        Id {
            origin: 0,
            counter: 4_000_000 + *counter,
        }
    };
    Beat {
        id: next(),
        duration: Duration {
            value,
            dots: 0,
            tuplet: None,
        },
        grace: None,
        dynamic: model::Dynamic::MF,
        stroke: None,
        marks: Default::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes: pitches
            .iter()
            .map(|&pitch| model::Note {
                id: next(),
                pitch,
                tied: false,
                effects: Default::default(),
            })
            .collect(),
    }
}

pub(super) fn put(score: &mut Score, track: usize, bar: usize, beats: Vec<Beat>) {
    score.tracks[track].staves[0].bars[bar].voices = vec![Voice { slot: 0, beats }];
}

pub(super) fn options() -> PasteOptions {
    PasteOptions::default()
}

pub(super) fn paste_with(
    engine: &mut Engine,
    at: CursorRef,
    mode: u8,
    options: PasteOptions,
) -> Outcome {
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = mode;
    paste.paste = Some(options);
    run(engine, &paste)
}

/// The fretted notes of every beat of a voice, (string, fret), lowest string first.
pub(super) fn frets(beats: &[Beat]) -> Vec<Vec<(u8, u8)>> {
    beats
        .iter()
        .map(|b| {
            let mut notes: Vec<(u8, u8)> = b
                .notes
                .iter()
                .filter_map(|n| match n.pitch {
                    NotePitch::Fretted { string, fret } => Some((string, fret)),
                    _ => None,
                })
                .collect();
            notes.sort();
            notes
        })
        .collect()
}

pub(super) fn pieces_of(beats: &[Beat]) -> Vec<Vec<u16>> {
    beats
        .iter()
        .map(|b| {
            let mut p: Vec<u16> = b
                .notes
                .iter()
                .filter_map(|n| match n.pitch {
                    NotePitch::Drum { piece } => Some(piece),
                    _ => None,
                })
                .collect();
            p.sort();
            p
        })
        .collect()
}

fn lengths(beats: &[Beat]) -> Vec<Rational> {
    beats.iter().map(Beat::bar_fill).collect()
}

/// Guitar 1: bar 0 four quarters on string 2 (frets 3, 5, 7, 8), the second with a palm mute
/// and the third forte; bar 1 eight eighths (frets 0 to 7 on string 0), the first with
/// vibrato, a down-stroke and piano.
pub(super) fn special_engine() -> Engine {
    let mut score = crate::demo::score();
    let mut n = 0;
    let quarters: Vec<Beat> = [3u8, 5, 7, 8]
        .iter()
        .map(|&f| hand(&mut n, NoteValue::Quarter, &[fretted(2, f)]))
        .collect();
    let mut quarters = quarters;
    quarters[1].notes[0].effects.palm_mute = true;
    quarters[2].dynamic = model::Dynamic::F;
    let mut eighths: Vec<Beat> = (0..8u8)
        .map(|f| hand(&mut n, NoteValue::Eighth, &[fretted(0, f)]))
        .collect();
    eighths[0].notes[0].effects.vibrato = Some(model::Vibrato::Wide);
    eighths[0].stroke = Some(model::Stroke {
        direction: model::StrokeDirection::Down,
        kind: model::StrokeKind::Pick,
    });
    eighths[0].dynamic = model::Dynamic::P;
    put(&mut score, 0, 0, quarters);
    put(&mut score, 0, 1, eighths);
    Engine::from_score(score).unwrap()
}

#[test]
fn paste_options_travel_in_the_command_and_garbage_in_them_is_refused() {
    let at = CursorRef {
        staff: sample_id(10),
        bar: sample_id(11),
        voice: 1,
        beat: None,
        string: 3,
    };
    let mut command = EditCommand::new(EditCode::Paste, at);
    command.a = 2;
    command.paste = Some(PasteOptions {
        what: PasteWhat::Effects,
        repeat: 4,
        fill_bars: 12,
        keep_pitch: true,
        octaves: -1,
        pieces: vec![0, 1, 9],
        remap: vec![(2, 3), (5, 6)],
        staves: vec![sample_id(1), sample_id(2)],
    });
    for text in [None, Some("clip".to_string())] {
        for selection in [None, Some(sample_selection())] {
            command.text = text.clone();
            command.selection = selection;
            let bytes = encode_edit(&command);
            assert_eq!(decode_edit(&bytes).as_ref(), Some(&command));
        }
    }
    // Without options the command is what it always was (the flag is off).
    command.paste = None;
    command.text = None;
    command.selection = None;
    let bytes = encode_edit(&command);
    assert_eq!(bytes.len(), HEADER_BYTES);
    assert_eq!(bytes[2] & FLAG_OPTIONS, 0);
    assert_eq!(decode_edit(&bytes), Some(command.clone()));
    // An unknown "what", and options that are cut short.
    command.paste = Some(options());
    let mut bytes = encode_edit(&command);
    bytes[HEADER_BYTES] = 9;
    assert!(decode_edit(&bytes).is_none());
    let bytes = encode_edit(&command);
    assert!(decode_edit(&bytes[..bytes.len() - 4]).is_none());
}

#[test]
fn rhythm_only_puts_the_targets_notes_on_the_clips_durations() {
    let mut engine = special_engine();
    let wanted = selection(&engine, &[0], 1, 1, 1);
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let outcome = paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Rhythm,
            ..options()
        },
    );
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let after = beats(&engine, 0, 0, 0);
    // Eight eighths; the four notes come round twice, with their own effects and dynamics.
    assert_eq!(after.len(), 8);
    assert!(after.iter().all(|b| b.duration.value == NoteValue::Eighth));
    assert_eq!(
        frets(after),
        [3u8, 5, 7, 8, 3, 5, 7, 8].map(|f| vec![(2, f)]).to_vec()
    );
    assert!(after[1].notes[0].effects.palm_mute && after[5].notes[0].effects.palm_mute);
    assert_eq!(after[2].dynamic, model::Dynamic::F);
    // The clip's own notes, effects and dynamics are not pasted.
    assert!(after[0].notes[0].effects.vibrato.is_none() && after[0].stroke.is_none());
    assert_eq!(after[0].dynamic, model::Dynamic::MF);
    // Another bar is untouched, and the whole thing is one undo step.
    assert_eq!(
        beats(&engine, 0, 1, 0),
        &before.tracks[0].staves[0].bars[1].voices[0].beats
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn rhythm_only_without_notes_in_the_target_writes_rests_and_rests_stay_rests() {
    let mut score = crate::demo::score();
    let mut n = 0;
    let mut clip = vec![
        hand(&mut n, NoteValue::Quarter, &[fretted(0, 1)]),
        hand(&mut n, NoteValue::Quarter, &[]),
        hand(&mut n, NoteValue::Half, &[fretted(0, 2)]),
    ];
    clip[0].notes[0].tied = false;
    put(&mut score, 0, 0, clip);
    put(
        &mut score,
        0,
        1,
        vec![hand(&mut n, NoteValue::Whole, &[fretted(3, 9)])],
    );
    put(&mut score, 0, 2, Vec::new());
    let mut engine = Engine::from_score(score).unwrap();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let rhythm = PasteOptions {
        what: PasteWhat::Rhythm,
        ..options()
    };
    // The whole note's note goes onto the first and the third beat (it comes round); the rest
    // stays a rest.
    let at = cursor(&engine, 0, 1, 0, Some(0), 0);
    paste_with(&mut engine, at, 0, rhythm.clone());
    let after = beats(&engine, 0, 1, 0);
    assert_eq!(
        frets(after),
        vec![vec![(3, 9)], vec![], vec![(3, 9)]],
        "{after:?}"
    );
    assert_eq!(lengths(after), lengths(beats(&engine, 0, 0, 0)));
    // Into an empty bar: nothing to take notes from, so nothing is written.
    let at = cursor(&engine, 0, 2, 0, None, 0);
    paste_with(&mut engine, at, 0, rhythm);
    assert!(beats(&engine, 0, 2, 0).iter().all(|b| b.notes.is_empty()));
}

#[test]
fn pitches_only_puts_the_clips_notes_on_the_targets_rhythm() {
    let mut engine = special_engine();
    let wanted = selection(&engine, &[0], 1, 1, 1);
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Pitches,
            ..options()
        },
    );
    let after = beats(&engine, 0, 0, 0);
    assert_eq!(frets(after), [0u8, 1, 2, 3].map(|f| vec![(0, f)]).to_vec());
    // Durations, effects and dynamics are the target's; the clip's vibrato isn't pasted.
    assert!(after.iter().all(|b| b.duration.value == NoteValue::Quarter));
    assert!(after[1].notes[0].effects.palm_mute);
    assert!(after[0].notes[0].effects.vibrato.is_none());
    assert_eq!(after[2].dynamic, model::Dynamic::F);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
    // Reversed: four notes onto eight beats go round twice.
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 1, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Pitches,
            ..options()
        },
    );
    assert_eq!(
        frets(beats(&engine, 0, 1, 0)),
        [3u8, 5, 7, 8, 3, 5, 7, 8].map(|f| vec![(2, f)]).to_vec()
    );
    // Vibrato stays on the first target beat; the stroke too.
    assert!(
        beats(&engine, 0, 1, 0)[0].notes[0]
            .effects
            .vibrato
            .is_some()
    );
    assert!(beats(&engine, 0, 1, 0)[0].stroke.is_some());
}

#[test]
fn effects_only_and_dynamics_only_land_on_notes_at_the_same_onsets() {
    let mut engine = special_engine();
    // The clip: bar 1 (eighths). Bar 0 is quarters: the onsets 0, 1/4, 1/2, 3/4 of bar 0 are
    // the clip's eighths 0, 2, 4, 6.
    let wanted = selection(&engine, &[0], 1, 1, 1);
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Effects,
            ..options()
        },
    );
    let after = beats(&engine, 0, 0, 0);
    // The first quarter gets the vibrato and the stroke of the first eighth; the palm mute
    // of the second quarter goes (the clip's eighth there has none). Frets, durations and
    // dynamics stay.
    assert!(after[0].notes[0].effects.vibrato.is_some() && after[0].stroke.is_some());
    assert!(!after[1].notes[0].effects.palm_mute);
    assert_eq!(
        frets(after),
        frets(&before.tracks[0].staves[0].bars[0].voices[0].beats)
    );
    assert_eq!(after[0].dynamic, model::Dynamic::MF);
    assert_eq!(after[2].dynamic, model::Dynamic::F);
    assert_eq!(
        lengths(after),
        lengths(&before.tracks[0].staves[0].bars[0].voices[0].beats)
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);

    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Dynamics,
            ..options()
        },
    );
    let after = beats(&engine, 0, 0, 0);
    // Piano on the first quarter; the other onsets of the clip are mezzo-forte.
    assert_eq!(after[0].dynamic, model::Dynamic::P);
    assert_eq!(after[2].dynamic, model::Dynamic::MF);
    // No effects came along.
    assert!(after[0].notes[0].effects.vibrato.is_none() && after[0].stroke.is_none());
    assert!(after[1].notes[0].effects.palm_mute);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn special_pastes_ignore_the_mode_and_leave_the_bars_alone() {
    let mut engine = special_engine();
    let wanted = selection(&engine, &[0], 1, 1, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        1, // insert
        PasteOptions {
            what: PasteWhat::Pitches,
            ..options()
        },
    );
    assert_eq!(score(&engine).master_bars.len(), 32);
}
