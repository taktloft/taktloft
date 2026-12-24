// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Opening other programs' files: every format goes through [`Engine::from_bytes`], which tells
//! what the import left out or guessed (#152, #158, #163, #165).

use engine::{Engine, IMPORT_EXTENSIONS, Opened};
use model::{ImportIssue, MAX_STRUM_EARLY, StrokeKind};

/// Opens an example file of the test checklist; its track names and what the import reports.
fn open(name: &str) -> (Vec<String>, Vec<ImportIssue>) {
    let path = format!(
        "{}/../../docs/testing/m05/files/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let (engine, opened) = Engine::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    let Opened::Imported(report) = opened else {
        panic!("{name} opened as a Taktloft file");
    };
    let tracks = &engine.document().score().tracks;
    let names = tracks.iter().map(|track| track.name.clone()).collect();
    (names, report.iter().map(|(issue, _)| issue).collect())
}

#[test]
fn every_format_opens_and_says_what_is_missing() {
    let band = ["Guitar", "Bass", "Drums"].map(String::from).to_vec();
    for (name, issues) in [
        ("import-tuxguitar.tg", vec![]),
        ("import-tuxguitar-1.2.tg", vec![]),
        ("import-guitar-pro-4.gp4", vec![]),
        ("import-guitar-pro-3.gp3", vec![ImportIssue::BeatVibrato]),
    ] {
        assert_eq!(open(name), (band.clone(), issues), "{name}");
    }
    // Played by hand: the note values are a guess.
    assert_eq!(open("import-midi.mid"), (band, vec![ImportIssue::Rhythm]));
    // Written by MuseScore.
    let duo = ["Voice", "Piano"].map(String::from).to_vec();
    assert_eq!(open("import-musicxml.mxl"), (duo, vec![]));
    let two = ["Guitar", "Drums"].map(String::from).to_vec();
    assert_eq!(open("import-musescore-3.mscz"), (two, vec![]));
    // Written by Taktloft, for the owner to open in Guitar Pro.
    let demo = ["Guitar 1", "Guitar 2", "Bass", "Drums"]
        .map(String::from)
        .to_vec();
    assert_eq!(open("export-guitar-pro-demo.gp"), (demo, vec![]));
    let two = ["Guitar", "Drums"].map(String::from).to_vec();
    assert_eq!(open("export-guitar-pro-techniques.gp"), (two, vec![]));
    let drums = ["Drums", "Congas"].map(String::from).to_vec();
    assert_eq!(open("import-guitar-pro-6-drums.gpx"), (drums, vec![]));
}

/// Played by hand and a little off, the MIDI file still gets the note values that were meant.
#[test]
fn played_midi_gets_plain_note_values() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/testing/m05/files/import-midi.mid"
    );
    let (engine, _) = Engine::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    let lengths = |track: usize, bar: usize| -> Vec<(String, usize)> {
        let staff = &engine.document().score().tracks[track].staves[0];
        let beats = staff.bars[bar].voices[0].beats.iter();
        beats
            .map(|b| (b.bar_fill().to_string(), b.notes.len()))
            .collect()
    };
    for bar in 0..8 {
        assert_eq!(
            lengths(1, bar),
            vec![("1/4".to_string(), 1); 4],
            "bass {bar}"
        );
    }
    for bar in 0..4 {
        assert_eq!(
            lengths(0, bar),
            vec![("1/8".to_string(), 1); 8],
            "guitar {bar}"
        );
    }
}

/// The checklist's song of texts, feels and strums has what its steps look at.
#[test]
fn the_notation_song_opens() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/testing/m05/files/notation.tlft"
    );
    let (engine, opened) = Engine::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    assert!(matches!(opened, Opened::Native));
    let score = engine.document().score();
    assert!(score.master_bars[2].free_time);
    let bars = &score.tracks[0].staves[0].bars;
    assert_eq!(bars[0].voices[0].beats[0].text, "with distortion");
    let stroke = bars[11].voices[0].beats[1].stroke.unwrap();
    assert!(matches!(
        stroke.kind,
        StrokeKind::Brush {
            early: MAX_STRUM_EARLY,
            ..
        }
    ));
}

/// The importers, the open dialogs and the UI name the same extensions.
#[test]
fn the_import_extensions_agree() {
    let formats = io_gp::FORMATS.iter().flat_map(|f| f.extensions);
    let others = [io_tuxguitar::EXTENSION].into_iter();
    let others = others
        .chain(io_midi::EXTENSIONS)
        .chain(io_mscz::EXTENSIONS)
        .chain(io_musicxml::EXTENSIONS);
    let mut read: Vec<&str> = formats.copied().chain(others).collect();
    read.sort_unstable();
    let mut listed = IMPORT_EXTENSIONS.to_vec();
    listed.sort_unstable();
    assert_eq!(listed, read);

    let ui = include_str!("../../../ui/src/bridge/songs.ts");
    let names: Vec<String> = IMPORT_EXTENSIONS
        .iter()
        .map(|e| format!("\".{e}\""))
        .collect();
    assert!(ui.contains(&format!("IMPORT_EXTENSIONS = [{}]", names.join(", "))));
}
