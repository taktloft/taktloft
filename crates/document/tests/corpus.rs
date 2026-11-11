// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Turns every `.gp` file in `bench/corpus/` (git-ignored, private songs) into a document.
//!
//! Without a corpus (e.g. in CI) the test passes without checking anything. With one, every
//! imported score must survive the trip through the store unchanged: as the read model, read
//! back from the store, and saved and opened again. A few edits and their undo must leave it
//! as it was.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use document::{BeatRef, Document, NoteRef, Op, VoiceRef};
use model::{NotePitch, Score};

fn corpus_files() -> Vec<PathBuf> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/corpus");
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|ext| ext == "gp"))
        .collect();
    files.sort();
    files
}

/// The first note of every track, with where it is.
fn first_notes(score: &Score) -> Vec<(NoteRef, NotePitch)> {
    let mut notes = Vec::new();
    for track in &score.tracks {
        let staff = &track.staves[0];
        let found = score
            .master_bars
            .iter()
            .zip(&staff.bars)
            .find_map(|(master, bar)| {
                let voice = bar.voices.first()?;
                let beat = voice.beats.iter().find(|beat| !beat.notes.is_empty())?;
                let reference = NoteRef {
                    beat: BeatRef {
                        voice: VoiceRef {
                            staff: staff.id,
                            bar: master.id,
                            voice: voice.slot,
                        },
                        beat: beat.id,
                    },
                    note: beat.notes[0].id,
                };
                Some((reference, beat.notes[0].pitch))
            });
        notes.extend(found);
    }
    notes
}

#[test]
fn every_corpus_file_becomes_a_document() {
    for path in corpus_files() {
        // The file name stays out of the messages: it can be private.
        let file = std::fs::read(&path).unwrap();
        let score = io_gp::import(&file).unwrap().score;
        let mut document = Document::from_score(score.clone()).unwrap();
        assert_same_score(document.score(), &score, "as imported");
        assert_same_score(
            &document.read_from_store().unwrap(),
            &score,
            "read back from the store",
        );
        let opened = Document::open(&document.snapshot().unwrap()).unwrap();
        assert_same_score(opened.score(), &score, "saved and opened");

        // Change the first note of every track, then take it all back.
        let notes = first_notes(&score);
        for (note, pitch) in &notes {
            let changed = match *pitch {
                NotePitch::Fretted { string, fret } => NotePitch::Fretted {
                    string,
                    fret: fret + 1,
                },
                NotePitch::Pitched { midi } => NotePitch::Pitched { midi: midi + 1 },
                NotePitch::Drum { piece } => NotePitch::Drum { piece: piece + 1 },
            };
            document
                .apply(Op::SetPitch {
                    note: *note,
                    pitch: changed,
                })
                .unwrap();
        }
        if !notes.is_empty() {
            assert!(first_difference(document.score(), &score).is_some());
        }
        assert_same_score(
            document.score(),
            &document.read_from_store().unwrap(),
            "after editing",
        );
        for _ in &notes {
            assert!(document.undo().unwrap());
        }
        assert_same_score(document.score(), &score, "after undo");
    }
}
