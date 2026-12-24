// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The main song of the test checklist (#729): `docs/testing/m05/files/m05-test-song.tlft` is
//! the song that `fixtures/m05_song.rs` makes, and has what the checklist's steps look at.
//!
//! After a change of the song, write the file again and check the steps in
//! `docs/testing/m05/README.md`:
//!
//! ```text
//! TAKTLOFT_UPDATE_SONG=1 cargo test -p engine --test checklist
//! ```

use engine::native::{FORMAT_LEVEL, NativeOut, write};
use engine::{Engine, Opened};
use timing::Rational;

#[path = "fixtures/m05_song.rs"]
mod m05_song;

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/testing/m05/files/m05-test-song.tlft"
);

#[test]
fn the_file_is_the_song() {
    let made = Engine::from_score(m05_song::score()).unwrap();
    let song = made.document().score();
    if std::env::var_os("TAKTLOFT_UPDATE_SONG").is_some() {
        let file = write(&NativeOut {
            title: &song.meta.title,
            level: FORMAT_LEVEL,
            snapshot: &made.document().snapshot().unwrap(),
            ..Default::default()
        });
        std::fs::write(FILE, file.unwrap()).unwrap();
    }
    let (opened, kind) = Engine::from_bytes(&std::fs::read(FILE).unwrap()).unwrap();
    assert!(matches!(kind, Opened::Native));
    assert!(
        opened.document().score() == song,
        "the file isn't the song of the code: see the head of this test"
    );
}

/// Every bar that has notes is full.
#[test]
fn the_bars_are_full() {
    let song = m05_song::score();
    for track in &song.tracks {
        assert_eq!(track.staves[0].bars.len(), song.master_bars.len());
        for (n, bar) in track.staves[0].bars.iter().enumerate() {
            for voice in &bar.voices {
                let fill: Rational = voice.beats.iter().map(|b| b.bar_fill()).sum();
                assert_eq!(fill, Rational::ONE, "{}, bar {}", track.name, n + 1);
            }
        }
    }
}
