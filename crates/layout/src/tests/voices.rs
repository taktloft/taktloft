// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is drawn knows its voice, so that the UI can grey the others (#792).

use super::*;

#[test]
fn notes_stems_beams_ties_slurs_and_rests_know_their_voice() {
    let mut score = guitar_score(2);
    let mut ids = IdGen::default();
    for _ in 0..10_000 {
        ids.next_id();
    }
    // Voice 3 in the first bar: eighths, a tie, a rest and a legato slur.
    let staff = &mut score.tracks[0].staves[0];
    let first = staff.bars[0].voices[0].beats.clone();
    let mut second: Vec<Beat> = first.iter().cycle().take(6).cloned().collect();
    for beat in &mut second {
        beat.id = ids.next_id();
        beat.duration.value = NoteValue::Eighth;
        for note in &mut beat.notes {
            note.id = ids.next_id();
        }
    }
    second[1].notes = second[0].notes.clone();
    second[1].notes[0].id = ids.next_id();
    second[1].notes[0].tied = true;
    second[2].notes.clear();
    second[3].marks.legato = true;
    let voices = &mut staff.bars[0].voices;
    voices.push(Voice {
        slot: 2,
        beats: second,
    });

    let one = all_columns(&guitar_score(2));
    let two = all_columns(&score);
    let column = two.column(0).unwrap();
    // Nothing of voice 3 is without its voice. (An accidental is written once for both.)
    let count = |column: &crate::Column, voice: u8| {
        let glyphs = column.display.glyphs.iter();
        let quads = column.display.quads.iter();
        (
            glyphs.filter(|g| g.voice == voice).count(),
            quads.filter(|q| q.voice == voice).count(),
        )
    };
    let alone = one.column(0).unwrap();
    assert!(count(column, 1).0 >= 8);
    assert_eq!(count(column, 2), (0, 0));
    let (glyphs, quads) = count(column, 3);
    assert!(glyphs >= 10 && quads >= 5, "{glyphs} {quads}");
    assert_eq!(count(alone, 0), count(column, 0));

    // The voice is in the bytes the UI gets.
    let mut bytes = Vec::new();
    column.display.encode_glyphs(&mut bytes);
    let sent = bytes.chunks(16).filter(|item| item[15] == 3).count();
    assert_eq!(sent, glyphs);
    bytes.clear();
    column.display.encode_quads(&mut bytes);
    let sent = bytes.chunks(24).filter(|item| item[22] == 3).count();
    assert_eq!(sent, quads);
}
