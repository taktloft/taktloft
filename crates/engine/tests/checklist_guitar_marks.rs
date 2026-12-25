// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The song of `docs/testing/m06/03b-effects.md`: slash notation (#176) and guitar techniques
//! (#185), as a Taktloft, a Guitar Pro and a MusicXML file.
//!
//! After a change, write the files again and check the steps:
//!
//! ```text
//! TAKTLOFT_UPDATE_SONG=1 cargo test -p engine --test checklist_guitar_marks
//! ```

use checklist::{other_files, taktloft_file};
use engine::Engine;
use model::{BeatMarks, InstrumentKind, Notation, Score, Vibrato};

#[path = "fixtures/checklist.rs"]
mod checklist;
#[path = "fixtures/guitar_marks.rs"]
mod guitar_marks;

#[test]
fn the_taktloft_file_is_the_song() {
    taktloft_file("guitar-marks.tlft", guitar_marks::score());
}

#[test]
fn the_other_files_have_the_same_marks() {
    type Notes = Vec<(Option<Vibrato>, u8)>;
    let of = |score: &Score, track: usize| -> (Notation, Vec<(BeatMarks, Notes)>) {
        let track = &score.tracks[track];
        let beats = track.staves[0].bars.iter().flat_map(|bar| bar.beats());
        let marks = beats.map(|beat| {
            let notes = beat.notes.iter();
            let mut marks = beat.marks.clone();
            // The curve of a dip is another one with the same shape.
            marks.whammy = None;
            // A rest has nothing for its head.
            marks.slashed &= !beat.is_rest();
            let notes = notes.map(|n| (n.effects.vibrato, n.effects.slide_flags));
            (marks, notes.collect())
        });
        let fretted = track.instrument.kind == InstrumentKind::Fretted;
        (track.notation.shown(fretted), marks.collect())
    };
    let song = guitar_marks::score();
    assert_eq!(song.master_bars.len(), guitar_marks::BARS);
    for file in other_files("guitar-marks", &song) {
        let (opened, _) = Engine::from_bytes(&file).unwrap();
        for track in 0..3 {
            assert_eq!(of(opened.document().score(), track), of(&song, track));
        }
    }
}
