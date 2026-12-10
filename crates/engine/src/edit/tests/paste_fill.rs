// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of filling bars and fanning a clip out to several staves.

use super::*;

use super::copy_paste::copy;
use super::paste_special::{frets, fretted, hand, options, paste_with, special_engine};

#[test]
fn fill_n_bars_repeats_the_clip_and_is_one_undo_step() {
    let mut engine = special_engine();
    let wanted = selection(&engine, &[0], 0, 1, 1);
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    // Five bars from a two-bar clip: it comes round two and a half times.
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            fill_bars: 5,
            ..options()
        },
    );
    for (offset, source) in [(0, 0), (1, 1), (2, 0), (3, 1), (4, 0)] {
        assert_eq!(
            strip(beats(&engine, 0, 4 + offset, 0)),
            strip(beats(&engine, 0, source, 0)),
            "bar {}",
            4 + offset
        );
    }
    assert_eq!(
        strip(beats(&engine, 0, 9, 0)),
        strip(&before.tracks[0].staves[0].bars[9].voices[0].beats)
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
    // A repeat count is the same thing without the cut; insert makes the bars.
    paste_with(
        &mut engine,
        at,
        1,
        PasteOptions {
            repeat: 3,
            ..options()
        },
    );
    assert_eq!(score(&engine).master_bars.len(), 38);
    assert_eq!(
        strip(beats(&engine, 0, 4 + 4, 0)),
        strip(beats(&engine, 0, 0, 0))
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
    // Insert and fill 3 bars makes exactly three.
    paste_with(
        &mut engine,
        at,
        1,
        PasteOptions {
            fill_bars: 3,
            ..options()
        },
    );
    assert_eq!(score(&engine).master_bars.len(), 35);
}

#[test]
fn filling_with_part_of_a_bar_repeats_it_and_stops_at_the_last_bar_asked_for() {
    let mut engine = special_engine();
    // Two quarters (3, 5) repeated over two bars: four copies per bar.
    let mut wanted = selection(&engine, &[0], 0, 0, 1);
    wanted.whole_bars = false;
    wanted.start_beat = Some(beat_id(&engine, 0, 0, 0, 0));
    wanted.end_beat = Some(beat_id(&engine, 0, 0, 0, 1));
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            fill_bars: 2,
            ..options()
        },
    );
    for bar in [4, 5] {
        assert_eq!(
            frets(beats(&engine, 0, bar, 0)),
            [3u8, 5, 3, 5, 3, 5, 3, 5].map(|f| vec![(2, f)])[..]
                .iter()
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
        );
    }
    assert!(beats(&engine, 0, 6, 0).len() > 2);
}

#[test]
fn fan_out_pastes_the_clip_into_every_chosen_staff() {
    let engine = special_engine();
    // Guitar 1's bar 0 (strings 2) plus a note on string 5, to see what the bass gets.
    let mut song = score(&engine).clone();
    let mut n = 100;
    let mut with_high = song.tracks[0].staves[0].bars[0].voices[0].beats.clone();
    with_high[3] = hand(&mut n, NoteValue::Quarter, &[fretted(2, 8), fretted(5, 3)]);
    song.tracks[0].staves[0].bars[0].voices[0].beats = with_high;
    let mut engine = Engine::from_score(song).unwrap();
    let wanted = selection(&engine, &[0], 0, 0, 1);
    copy(&mut engine, &wanted);
    let before = engine.document().score().clone();
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    let chosen = vec![staff(&engine, 1), staff(&engine, 2)];
    let outcome = paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            staves: chosen,
            ..options()
        },
    );
    // Guitar 2 gets the bar as it is; the bass has no string 5: one note is left out. The
    // cursor's own staff (guitar 1) is not a target.
    assert_eq!(
        frets(beats(&engine, 1, 4, 0)),
        frets(beats(&engine, 0, 0, 0))
    );
    let bass = frets(beats(&engine, 2, 4, 0));
    assert_eq!(bass[3], vec![(2, 8)]);
    assert_eq!(bass[0], vec![(2, 3)]);
    assert_eq!(
        strip(beats(&engine, 0, 4, 0)),
        strip(&before.tracks[0].staves[0].bars[4].voices[0].beats)
    );
    assert_eq!(
        outcome.problems[0],
        (Problem::NotesDropped, "1".to_string())
    );
    let selection = outcome.selection.unwrap();
    assert_eq!(selection.staves, vec![staff(&engine, 1), staff(&engine, 2)]);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn fan_out_gives_the_nth_clip_staff_to_the_nth_target() {
    let mut engine = special_engine();
    let wanted = selection(&engine, &[0, 2], 0, 0, 1);
    copy(&mut engine, &wanted);
    let at = cursor(&engine, 0, 6, 0, Some(0), 0);
    let chosen = vec![staff(&engine, 2), staff(&engine, 0), staff(&engine, 1)];
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            staves: chosen,
            ..options()
        },
    );
    // The first clip staff (guitar 1) goes to the bass, the second (the bass) to guitar 1; a
    // third target gets nothing.
    assert_eq!(
        frets(beats(&engine, 2, 6, 0)),
        frets(beats(&engine, 0, 0, 0))
    );
    assert_eq!(
        strip(beats(&engine, 0, 6, 0)),
        strip(beats(&engine, 2, 0, 0))
    );
    assert_ne!(
        strip(beats(&engine, 1, 6, 0)),
        strip(beats(&engine, 0, 0, 0))
    );
}

// ---- Past the end of the song (#469) ---------------------------------------------------------

#[test]
fn whole_bars_past_the_end_append_bars_and_are_one_undo_step() {
    let mut engine = engine();
    let wanted = selection(&engine, &[0], 0, 2, 1);
    copy(&mut engine, &wanted);
    assert_eq!(engine.clipboard.as_ref().unwrap().master.len(), 3);
    let before = score(&engine).clone();
    let bars = before.master_bars.len();
    // Three bars on the second-to-last bar: one is missing.
    let at = cursor(&engine, 0, bars - 2, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 0;
    let outcome = run(&mut engine, &paste);
    assert_eq!(score(&engine).master_bars.len(), bars + 1);
    for track in &score(&engine).tracks {
        assert_eq!(track.staves[0].bars.len(), bars + 1);
    }
    for offset in 0..3 {
        assert_eq!(
            strip(beats(&engine, 0, bars - 2 + offset, 0)),
            strip(beats(&engine, 0, offset, 0)),
            "bar {}",
            bars - 2 + offset
        );
    }
    // The new bar takes the meter of the clip bar it receives, the key of the last bar.
    let new = &score(&engine).master_bars[bars];
    assert_eq!(new.time_signature, before.master_bars[2].time_signature);
    assert_eq!(
        new.key_signature,
        before.master_bars[bars - 1].key_signature
    );
    assert_eq!(outcome.selection.unwrap().end_bar, bar(&engine, bars));
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn beats_that_spill_over_the_last_bar_line_go_into_a_new_bar() {
    let mut engine = engine();
    // Four eighths of the bass, pasted on the last bar's second-to-last eighth.
    let mut wanted = selection(&engine, &[2], 0, 0, 1);
    wanted.whole_bars = false;
    wanted.start_beat = Some(beat_id(&engine, 2, 0, 0, 0));
    wanted.end_beat = Some(beat_id(&engine, 2, 0, 0, 3));
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let bars = before.master_bars.len();
    let last = beats(&engine, 2, bars - 1, 0).to_vec();
    let at = cursor(&engine, 2, bars - 1, 0, Some(last.len() - 2), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 0;
    run(&mut engine, &paste);
    assert_eq!(score(&engine).master_bars.len(), bars + 1);
    let source = beats(&engine, 2, 0, 0)[..4].to_vec();
    let end = beats(&engine, 2, bars - 1, 0);
    assert_eq!(
        strip(&end[..last.len() - 2]),
        strip(&last[..last.len() - 2])
    );
    assert_eq!(strip(&end[last.len() - 2..]), strip(&source[..2]));
    assert_eq!(strip(&beats(&engine, 2, bars, 0)[..2]), strip(&source[2..]));
    // The new bar has the last bar's meter.
    assert_eq!(
        score(&engine).master_bars[bars].time_signature,
        before.master_bars[bars - 1].time_signature
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
    // Merge appends the same way.
    paste.a = 2;
    run(&mut engine, &paste);
    assert_eq!(score(&engine).master_bars.len(), bars + 1);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    // A paste that fits changes no bar count.
    let fits = cursor(&engine, 2, bars - 1, 0, Some(0), 0);
    paste.cursor = fits;
    paste.a = 0;
    run(&mut engine, &paste);
    assert_eq!(score(&engine).master_bars.len(), bars);
}

#[test]
fn filling_past_the_end_appends_the_bars_asked_for() {
    let mut engine = special_engine();
    let mut wanted = selection(&engine, &[0], 0, 0, 1);
    wanted.whole_bars = false;
    wanted.start_beat = Some(beat_id(&engine, 0, 0, 0, 0));
    wanted.end_beat = Some(beat_id(&engine, 0, 0, 0, 1));
    copy(&mut engine, &wanted);
    let bars = score(&engine).master_bars.len();
    let at = cursor(&engine, 0, bars - 1, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            fill_bars: 3,
            ..options()
        },
    );
    assert_eq!(score(&engine).master_bars.len(), bars + 2);
    assert_eq!(
        frets(beats(&engine, 0, bars + 1, 0)),
        frets(beats(&engine, 0, bars - 1, 0))
    );
}
