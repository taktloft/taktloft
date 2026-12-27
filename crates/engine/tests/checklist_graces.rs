// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The song of `docs/testing/m06/06-grace-notes.md` (#797), as a Taktloft, a Guitar Pro and a
//! MusicXML file.
//!
//! After a change, write the files again and check the steps:
//!
//! ```text
//! TAKTLOFT_UPDATE_SONG=1 cargo test -p engine --test checklist_graces
//! ```

use checklist::{other_files, taktloft_file};
use engine::Engine;
use model::{Duration, Grace, NotePitch, Score};

#[path = "fixtures/checklist.rs"]
mod checklist;
#[path = "fixtures/graces.rs"]
mod graces;

#[test]
fn the_taktloft_file_is_the_song() {
    taktloft_file("grace-notes.tlft", graces::score());
}

#[test]
fn the_other_files_have_the_same_grace_notes() {
    /// When it plays, its value, and each note's pitch, ghost, hammer-on and slide.
    type Played = (Option<Grace>, Duration, Vec<(NotePitch, bool, bool, u8)>);
    let of = |score: &Score, bar: usize| -> Vec<Played> {
        let beats = score.tracks[0].staves[0].bars[bar].beats();
        // A grace beat without a note is nothing in MusicXML.
        let beats = beats.filter(|b| b.grace.is_none() || !b.is_rest());
        let beats = beats.map(|b| {
            let notes = b.notes.iter().map(|n| {
                let e = &n.effects;
                (n.pitch, e.ghost, e.hammer_pull, e.slide_flags)
            });
            (b.grace, b.duration, notes.collect())
        });
        beats.collect()
    };
    let song = graces::score();
    for (file, name) in other_files("grace-notes", &song)
        .iter()
        .zip(["gp", "musicxml"])
    {
        let (opened, _) = Engine::from_bytes(file).unwrap();
        for bar in 0..song.master_bars.len() {
            let read = of(opened.document().score(), bar);
            assert_eq!(read, of(&song, bar), "{name}, bar {}", bar + 1);
        }
    }
}
