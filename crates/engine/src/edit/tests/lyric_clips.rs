// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of lyrics on beats.

use super::*;

use super::copy_paste::copy;

fn lyric_command(
    cursor: CursorRef,
    code: EditCode,
    line: u8,
    text: Option<&str>,
    b: u8,
) -> EditCommand {
    EditCommand {
        a: line,
        b,
        text: text.map(str::to_string),
        ..EditCommand::new(code, cursor)
    }
}

/// The lyrics of the first voice of a track, one entry per beat of the first `bars` bars:
/// `None` for a beat that can't carry any (rest, grace, tied note).
fn track_lyrics(engine: &Engine, track: usize, bars: usize) -> Vec<Option<Vec<String>>> {
    (0..bars)
        .flat_map(|b| beats(engine, track, b, 0))
        .map(|beat| beat.is_sung().then(|| beat.lyrics.clone()))
        .collect()
}

#[test]
fn a_syllable_goes_on_the_beat_and_the_cursor_moves_to_the_next_sung_beat() {
    let mut e = engine();
    let first = cursor(&e, 0, 0, 0, Some(0), 255);
    let out = run(
        &mut e,
        &lyric_command(first, EditCode::SetLyric, 0, Some("Hel-"), 1),
    );
    assert_eq!(beats(&e, 0, 0, 0)[0].lyrics, ["Hel-"]);
    let next = out.cursor.unwrap();
    assert_ne!(next.beat, first.beat, "moved on");
    // Typing there (line 2) and going back with no text only moves.
    let out2 = run(
        &mut e,
        &lyric_command(next, EditCode::SetLyric, 1, Some("lo"), 2),
    );
    assert_eq!(out2.cursor.unwrap().beat, first.beat);
    let moved = run(&mut e, &lyric_command(next, EditCode::SetLyric, 0, None, 2));
    assert_eq!(moved.cursor.unwrap().beat, first.beat);
    let at_next = score(&e).tracks[0].staves[0].bars[0].voices[0]
        .beats
        .iter()
        .find(|b| Some(b.id) == next.beat)
        .unwrap();
    assert_eq!(at_next.lyrics, ["", "lo"]);

    // Empty text clears the syllable; each command is one undo step.
    run(
        &mut e,
        &lyric_command(first, EditCode::SetLyric, 0, Some(""), 0),
    );
    assert!(beats(&e, 0, 0, 0)[0].lyrics.is_empty());
    run(&mut e, &EditCommand::new(EditCode::Undo, first));
    assert_eq!(beats(&e, 0, 0, 0)[0].lyrics, ["Hel-"]);
}

#[test]
fn pasted_lyrics_skip_rests_and_ties_and_are_one_undo_step() {
    let mut e = engine();
    let before = score(&e).clone();
    let first = cursor(&e, 0, 0, 0, Some(0), 255);
    let out = run(
        &mut e,
        &lyric_command(
            first,
            EditCode::PasteLyrics,
            2,
            Some("[Verse]\nOne two-three four_ five"),
            0,
        ),
    );
    assert!(out.problems.is_empty());
    let lyrics = track_lyrics(&e, 0, score(&e).master_bars.len());
    let sung: Vec<_> = lyrics.iter().flatten().collect();
    let words = ["One", "two-", "three", "four", "five"];
    for (got, word) in sung.iter().zip(words) {
        assert_eq!(**got, ["", "", word]);
    }
    assert!(sung[words.len()..].iter().all(|l| l.get(2).is_none()));
    // Rests got nothing.
    for beat in (0..score(&e).master_bars.len()).flat_map(|b| beats(&e, 0, b, 0)) {
        if !beat.is_sung() {
            assert!(beat.lyrics.is_empty());
        }
    }
    // The cursor ends on the last syllable's beat.
    let last = out.cursor.unwrap();
    let on_last = (0..score(&e).master_bars.len())
        .flat_map(|b| beats(&e, 0, b, 0))
        .find(|b| Some(b.id) == last.beat)
        .unwrap();
    assert_eq!(on_last.lyrics[2], "five");

    run(&mut e, &EditCommand::new(EditCode::Undo, first));
    assert_eq!(score(&e), &before);

    // A text without syllables is refused; too long a text reports what was left over.
    let none = run(
        &mut e,
        &lyric_command(first, EditCode::PasteLyrics, 0, Some("[only a comment]"), 0),
    );
    assert_eq!(none.problems[0].0, Problem::NoLyrics);
    let long = "la ".repeat(5000);
    let cut = run(
        &mut e,
        &lyric_command(first, EditCode::PasteLyrics, 0, Some(&long), 0),
    );
    assert_eq!(cut.problems[0].0, Problem::LyricsCut);
}

#[test]
fn lyrics_past_the_end_of_the_song_add_no_bars_and_say_how_many_were_left_out() {
    // Bars appended at the end (#469) hold only rests, and a syllable needs a struck note, so
    // pasting lyrics doesn't grow the song: what doesn't fit is reported (#477).
    let mut e = engine();
    let before = score(&e).clone();
    let bars = before.master_bars.len();
    let sung_in_song = (0..bars)
        .flat_map(|b| beats(&e, 0, b, 0))
        .filter(|b| b.is_sung())
        .count();
    assert!(sung_in_song > 0);
    let extra = 3;
    let text = "la ".repeat(sung_in_song + extra);
    let first = cursor(&e, 0, 0, 0, Some(0), 255);
    let out = run(
        &mut e,
        &lyric_command(first, EditCode::PasteLyrics, 0, Some(&text), 0),
    );

    assert_eq!(score(&e).master_bars.len(), bars, "no bars were added");
    assert_eq!(
        out.problems,
        [(Problem::LyricsCut, extra.to_string())],
        "says how many syllables were left out"
    );
    // Every sung beat of the song got its syllable.
    let lyrics = track_lyrics(&e, 0, bars);
    assert!(lyrics.iter().flatten().all(|l| l == &["la"]));
    // The cursor ends on the last sung beat.
    let last = out.cursor.unwrap();
    let on_last = (0..bars)
        .flat_map(|b| beats(&e, 0, b, 0))
        .rfind(|b| b.is_sung())
        .unwrap();
    assert_eq!(Some(on_last.id), last.beat);

    // One undo step brings the song back.
    run(&mut e, &EditCommand::new(EditCode::Undo, first));
    assert_eq!(score(&e), &before);
}

#[test]
fn copied_lyrics_travel_with_the_beats_and_a_merge_keeps_both_sets() {
    let mut e = engine();
    let from = cursor(&e, 0, 0, 0, Some(0), 255);
    run(
        &mut e,
        &lyric_command(from, EditCode::SetLyric, 0, Some("la-"), 0),
    );
    let wanted = selection(&e, &[0], 0, 0, 1);
    copy(&mut e, &wanted);
    // The clip text carries them, too.
    let text = e.clipboard_text().unwrap();
    let clip = Clip::from_text(&text).unwrap();
    assert!(clip.staves[0].voices[0][0].1.lyrics == ["la-"]);

    // A plain paste overwrites the beats with their lyrics.
    let at = cursor(&e, 1, 4, 0, Some(0), 0);
    run(&mut e, &EditCommand::new(EditCode::Paste, at));
    assert_eq!(beats(&e, 1, 4, 0)[0].lyrics, ["la-"]);
    run(&mut e, &EditCommand::new(EditCode::Undo, at));
    assert!(beats(&e, 1, 4, 0)[0].lyrics.is_empty());

    // A merge onto a beat that has a syllable on another line keeps both.
    let there = cursor(&e, 1, 4, 0, Some(0), 255);
    run(
        &mut e,
        &lyric_command(there, EditCode::SetLyric, 1, Some("x"), 0),
    );
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.a = 2;
    run(&mut e, &paste);
    assert_eq!(beats(&e, 1, 4, 0)[0].lyrics, ["la-", "x"]);
    // And onto a beat with a syllable on the same line, the target's stays.
    run(&mut e, &EditCommand::new(EditCode::Undo, at));
    run(
        &mut e,
        &lyric_command(there, EditCode::SetLyric, 0, Some("mine"), 0),
    );
    run(&mut e, &paste);
    assert_eq!(beats(&e, 1, 4, 0)[0].lyrics, ["mine", "x"]);
}
