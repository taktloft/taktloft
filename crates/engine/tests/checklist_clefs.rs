// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The song of `docs/testing/m06/03-clefs.md`: clef changes (#177) and octave signs (#178) for a
//! guitar and a cello, as a Taktloft, a Guitar Pro and a MusicXML file.
//!
//! After a change, write the files again and check the steps:
//!
//! ```text
//! TAKTLOFT_UPDATE_SONG=1 cargo test -p engine --test checklist_clefs
//! ```

use checklist::{other_files, taktloft_file};
use engine::Engine;
use model::{BarClef, OctaveSign, Score};

#[path = "fixtures/checklist.rs"]
mod checklist;
#[path = "fixtures/clefs.rs"]
mod clefs;

#[test]
fn the_taktloft_file_is_the_song() {
    taktloft_file("clefs.tlft", clefs::score());
}

/// The clef of each bar and the signs over its beats, and the notes that sound.
#[test]
fn the_other_files_have_the_same_clefs_and_signs() {
    type Bars = Vec<(BarClef, Vec<Option<OctaveSign>>, Vec<i32>)>;
    let of = |score: &Score, track: usize| -> Bars {
        let staff = &score.tracks[track].staves[0];
        let midi = |n: &model::Note| fingering::midi_of(&staff.tuning, staff.capo_fret, n.pitch);
        let bars = staff.bars.iter();
        bars.map(|bar| {
            let signs = bar.beats().map(|b| b.marks.octave).collect();
            let notes = bar.beats().flat_map(|b| &b.notes);
            (bar.bar_clef(), signs, notes.filter_map(midi).collect())
        })
        .collect()
    };
    let song = clefs::score();
    for file in other_files("clefs", &song) {
        let (opened, _) = Engine::from_bytes(&file).unwrap();
        for track in 0..2 {
            assert_eq!(of(opened.document().score(), track), of(&song, track));
        }
    }
}
