// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of pasting drums: piece filters and remaps.

use super::*;

use super::copy_paste::copy;
use super::paste_special::{hand, options, paste_with, pieces_of, put};

/// The drum staff (track 3): bar 0 kick, snare, kick, snare quarters; bar 1 hi-hat eighths with
/// a kick on the first two eighths too.
fn drum_engine() -> Engine {
    let mut score = crate::demo::score();
    let mut n = 0;
    let drum = |piece: u16| NotePitch::Drum { piece };
    let groove: Vec<Beat> = [0u16, 1, 0, 1]
        .iter()
        .map(|&p| hand(&mut n, NoteValue::Quarter, &[drum(p)]))
        .collect();
    let hats: Vec<Beat> = (0..8)
        .map(|i| {
            let mut pieces = vec![drum(2)];
            if i < 2 {
                pieces.push(drum(0));
            }
            hand(&mut n, NoteValue::Eighth, &pieces)
        })
        .collect();
    put(&mut score, 3, 0, groove);
    put(&mut score, 3, 1, hats);
    put(&mut score, 3, 2, Vec::new());
    Engine::from_score(score).unwrap()
}

#[test]
fn a_piece_filter_copies_only_those_pieces_and_merging_keeps_both_grooves() {
    let mut engine = drum_engine();
    // The hi-hat eighths onto the groove, merged, only the hi-hat (the kick of bar 1 stays out).
    let wanted = selection(&engine, &[3], 1, 1, 1);
    let json = copy(&mut engine, &wanted);
    // The answer says what the clip holds, for the paste dialog.
    assert!(json.contains("\"kinds\":[1]"), "{json}");
    assert!(
        json.contains("\"pieces\":[{\"piece\":0,\"name\":\"Kick\"},{\"piece\":2,\"name\":\"Hi-hat (closed)\"}]"),
        "{json}"
    );
    let at = cursor(&engine, 3, 0, 0, Some(0), 0);
    let before = score(&engine).clone();
    paste_with(
        &mut engine,
        at,
        2,
        PasteOptions {
            pieces: vec![2],
            ..options()
        },
    );
    let merged = beats(&engine, 3, 0, 0);
    assert_eq!(merged.len(), 8);
    assert_eq!(
        pieces_of(merged),
        vec![
            vec![0, 2],
            vec![2],
            vec![1, 2],
            vec![2],
            vec![0, 2],
            vec![2],
            vec![1, 2],
            vec![2]
        ]
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn overwriting_with_a_piece_filter_clears_only_those_pieces() {
    let mut engine = drum_engine();
    // The clip: the groove of bar 0 (kick, snare, kick, snare). Onto bar 1 (hi-hat eighths with
    // two kicks) with the kick only: the kicks of bar 1 are replaced by the clip's, the snare
    // isn't pasted, the hi-hat stays.
    let wanted = selection(&engine, &[3], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 3, 1, 0, Some(0), 0);
    let before = score(&engine).clone();
    let outcome = paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            pieces: vec![0],
            ..options()
        },
    );
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    let after = beats(&engine, 3, 1, 0);
    assert_eq!(
        pieces_of(after),
        vec![
            vec![0, 2],
            vec![2],
            vec![2],
            vec![2],
            vec![0, 2],
            vec![2],
            vec![2],
            vec![2]
        ]
    );
    assert_eq!(after.len(), 8);
    let total: Rational = after.iter().map(Beat::bar_fill).sum();
    assert_eq!(total, Rational::ONE);
    // Without the filter, overwrite replaces everything.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
    paste_with(&mut engine, at, 0, options());
    assert_eq!(
        pieces_of(beats(&engine, 3, 1, 0)),
        vec![vec![0], vec![1], vec![0], vec![1]]
    );
}

#[test]
fn drum_pieces_are_remapped_on_paste() {
    let mut engine = drum_engine();
    // The hi-hat (2) becomes the crash (3); the kick stays. A beat that would get a piece
    // twice keeps one.
    let wanted = selection(&engine, &[3], 1, 1, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 3, 2, 0, None, 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            remap: vec![(2, 3), (0, 3)],
            ..options()
        },
    );
    assert_eq!(
        pieces_of(beats(&engine, 3, 2, 0)),
        vec![
            vec![3],
            vec![3],
            vec![3],
            vec![3],
            vec![3],
            vec![3],
            vec![3],
            vec![3]
        ]
    );
    // Remapping with a merge: the ride-like crash goes onto the groove next to the snare.
    let at = cursor(&engine, 3, 0, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        2,
        PasteOptions {
            remap: vec![(2, 3)],
            pieces: vec![2],
            ..options()
        },
    );
    assert_eq!(pieces_of(beats(&engine, 3, 0, 0))[2], vec![1, 3]);
}
