// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The songs of `docs/testing/m06/02-time.md`: [`song`] has a pickup bar (#399), simile signs
//! (#179) and fermatas (#175), as a Taktloft, a Guitar Pro and a MusicXML file.
//!
//! After a change, write the files again and check the steps:
//!
//! ```text
//! TAKTLOFT_UPDATE_SONG=1 cargo test -p engine --test checklist_time
//! ```

use engine::Engine;
use engine::native::{FORMAT_LEVEL, NativeOut, write};
use model::{
    Bar, Beat, BeatMarks, Duration, Dynamic, Fermata, FermataKind, IdGen, Meta, Note, NoteEffects,
    NotePitch, NoteValue, Score, Simile, Voice,
};
use timing::Rational;

#[path = "fixtures/m05_song.rs"]
mod m05_song;

const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/testing/m06/files/");

/// A bar's notes (string, fret), each this long, or its sign.
enum Content {
    Notes(NoteValue, &'static [(u8, u8)]),
    Sign(Simile),
}

use Content::{Notes, Sign};
use NoteValue::{Eighth, Half, Quarter, Whole};

const RIFF: &[(u8, u8)] = &[(0, 0), (1, 2), (2, 2), (1, 2)];
const UP: &[(u8, u8)] = &[
    (0, 3),
    (0, 3),
    (1, 2),
    (1, 2),
    (2, 0),
    (2, 0),
    (2, 2),
    (2, 2),
];
const DOWN: &[(u8, u8)] = &[(2, 2), (2, 0), (1, 2), (1, 0)];

/// The bars by their numbers in the score: the pickup is bar 0.
const GUITAR: [Content; 11] = [
    Notes(Quarter, &[(1, 2)]),
    Notes(Quarter, RIFF),
    Sign(Simile::Single),
    Notes(Eighth, UP),
    Notes(Quarter, DOWN),
    Sign(Simile::DoubleFirst),
    Sign(Simile::DoubleSecond),
    Notes(Quarter, RIFF),
    Notes(Quarter, DOWN),
    Notes(Quarter, RIFF),
    Notes(Whole, &[(0, 0)]),
];
const BASS: [Content; 11] = [
    Notes(Quarter, &[]),
    Notes(Quarter, &[(0, 0), (0, 0), (0, 0), (0, 0)]),
    Sign(Simile::Single),
    Notes(Half, &[(0, 3), (0, 5)]),
    Notes(Half, &[(1, 2), (1, 0)]),
    Notes(Half, &[(0, 3), (0, 5)]),
    Notes(Half, &[(1, 2), (1, 0)]),
    Notes(Quarter, &[(0, 0), (0, 0), (0, 0), (0, 0)]),
    Notes(Whole, &[(0, 0)]),
    Notes(Quarter, &[(0, 0), (0, 0), (0, 0), (0, 0)]),
    Notes(Whole, &[(0, 0)]),
];

fn beat(ids: &mut IdGen, value: NoteValue, (string, fret): (u8, u8)) -> Beat {
    let note = Note {
        id: ids.next_id(),
        pitch: NotePitch::Fretted { string, fret },
        tied: false,
        effects: NoteEffects::default(),
    };
    Beat {
        id: ids.next_id(),
        duration: Duration {
            value,
            dots: 0,
            tuplet: None,
        },
        grace: None,
        dynamic: Dynamic::MF,
        stroke: None,
        marks: BeatMarks::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes: vec![note],
    }
}

fn fill(bars: &mut [Bar], content: &[Content], ids: &mut IdGen) {
    for (bar, content) in bars.iter_mut().zip(content) {
        bar.voices.clear();
        match content {
            Sign(sign) => bar.simile = Some(*sign),
            Notes(_, []) => {}
            Notes(value, notes) => {
                let beats = notes.iter().map(|&n| beat(ids, *value, n)).collect();
                bar.voices.push(Voice { slot: 0, beats });
            }
        }
    }
}

/// The guitar and the bass of the first milestone's song, with other notes.
fn song() -> Score {
    let mut song = m05_song::score();
    song.tracks
        .retain(|t| ["Guitar", "Bass"].contains(&t.name.as_str()));
    song.master_bars.truncate(GUITAR.len());
    let plain = song.master_bars[0].properties();
    for bar in &mut song.master_bars {
        bar.set_properties(plain.clone());
    }
    song.master_bars[0].pickup = true;
    let holds = [FermataKind::Short, FermataKind::Medium, FermataKind::Long];
    for (bar, kind) in (7..).zip(holds) {
        song.master_bars[bar].fermatas = vec![Fermata::new(Rational::new(3, 4), kind)];
    }
    song.tempo_changes.truncate(1);
    song.sections.clear();
    song.meta = Meta {
        title: "Pickup, similes and fermatas".into(),
        ..Meta::default()
    };
    let mut ids = IdGen::new(6);
    for (track, content) in song.tracks.iter_mut().zip([&GUITAR, &BASS]) {
        let staff = &mut track.staves[0];
        staff.chords.clear();
        staff.bars.truncate(GUITAR.len());
        fill(&mut staff.bars, content, &mut ids);
    }
    song
}

fn update(name: &str, made: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
    let path = format!("{FILES}{name}");
    if std::env::var_os("TAKTLOFT_UPDATE_SONG").is_some() {
        std::fs::write(&path, made()).unwrap();
    }
    std::fs::read(&path).unwrap()
}

#[test]
fn the_taktloft_file_is_the_song() {
    let made = Engine::from_score(song()).unwrap();
    let file = update("time.tlft", || {
        let out = NativeOut {
            title: &song().meta.title,
            level: FORMAT_LEVEL,
            snapshot: &made.document().snapshot().unwrap(),
            ..Default::default()
        };
        write(&out).unwrap()
    });
    let (opened, _) = Engine::from_bytes(&file).unwrap();
    assert!(opened.document().score() == made.document().score());
}

/// What the steps look at also comes out of the other two files.
#[test]
fn the_other_files_have_the_same_marks() {
    let gp = update("time.gp", || {
        let file = io_gp::export(song(), None, &mut |_| true);
        file.unwrap().unwrap()
    });
    let musicxml = update("time.musicxml", || {
        let staves = io_musicxml::Staves::Shown;
        let file = io_musicxml::export(song(), None, staves, &mut |_| true);
        file.unwrap().into_bytes()
    });
    let song = song();
    for file in [gp, musicxml] {
        let (opened, _) = Engine::from_bytes(&file).unwrap();
        let score = opened.document().score();
        assert_eq!(score.bar_length(0), Rational::new(1, 4));
        assert_eq!(score.bar_number(10), 10);
        for (bar, (read, written)) in score.master_bars.iter().zip(&song.master_bars).enumerate() {
            let kinds = |b: &model::MasterBar| -> Vec<_> {
                b.fermatas.iter().map(|f| (f.offset, f.kind)).collect()
            };
            assert_eq!(kinds(read), kinds(written), "bar {bar}");
        }
        for (read, written) in score.tracks.iter().zip(&song.tracks) {
            let signs = |score: &Score, track: &model::Track| -> Vec<_> {
                let bars = 0..score.master_bars.len();
                bars.map(|b| score.simile(&track.staves[0], b)).collect()
            };
            assert_eq!(signs(score, read), signs(&song, written), "{}", read.name);
        }
    }
}
