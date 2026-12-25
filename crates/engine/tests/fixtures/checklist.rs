// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes and checks the example files of the checklists in `docs/testing/m06/`.

use engine::Engine;
use engine::native::{FORMAT_LEVEL, NativeOut, write};
use model::Score;

const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/testing/m06/files/");

fn update(name: &str, made: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
    let path = format!("{FILES}{name}");
    if std::env::var_os("TAKTLOFT_UPDATE_SONG").is_some() {
        std::fs::write(&path, made()).unwrap();
    }
    std::fs::read(&path).unwrap()
}

/// Writes a song's Taktloft file, if asked, and compares it.
pub fn taktloft_file(name: &str, song: Score) {
    let title = song.meta.title.clone();
    let made = Engine::from_score(song).unwrap();
    let file = update(name, || {
        let out = NativeOut {
            title: &title,
            level: FORMAT_LEVEL,
            snapshot: &made.document().snapshot().unwrap(),
            ..Default::default()
        };
        write(&out).unwrap()
    });
    let (opened, _) = Engine::from_bytes(&file).unwrap();
    assert!(opened.document().score() == made.document().score());
}

/// The same for its Guitar Pro and MusicXML files; answers those.
pub fn other_files(name: &str, song: &Score) -> [Vec<u8>; 2] {
    let gp = update(&format!("{name}.gp"), || {
        let file = io_gp::export(song.clone(), None, &mut |_| true);
        file.unwrap().unwrap()
    });
    let musicxml = update(&format!("{name}.musicxml"), || {
        let staves = io_musicxml::Staves::Shown;
        let file = io_musicxml::export(song.clone(), None, staves, &mut |_| true);
        file.unwrap().into_bytes()
    });
    [gp, musicxml]
}
