// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Damaged TuxGuitar files: the reader answers with a song or an error, never with a panic, and
//! what it gives has a bar in every track for each bar of the song. Format 2 is damaged inside
//! its archive, whose checksum would catch everything otherwise.

use std::io::{Cursor, Read, Write};

use proptest::prelude::*;
use proptest::sample::Index;
use zip::write::SimpleFileOptions;

fn fixture(version: &str) -> Vec<u8> {
    let path = format!(
        "{}/tests/files/song-{version}.tg",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).unwrap()
}

fn content() -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(fixture("2.0"))).unwrap();
    let mut text = String::new();
    let mut entry = archive.by_name("content.xml").unwrap();
    entry.read_to_string(&mut text).unwrap();
    text
}

fn archive(content: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let files: [(&str, &[u8]); 2] = [
        ("version.txt", b"TuxGuitar_file_format 2.0"),
        ("content.xml", content),
    ];
    for (name, bytes) in files {
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

fn check(file: &[u8]) {
    let Ok(import) = io_tuxguitar::import(file) else {
        return;
    };
    for track in &import.score.tracks {
        assert_eq!(track.staves[0].bars.len(), import.score.master_bars.len());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    #[test]
    fn damaged_binary_files_never_panic(
        version in prop::sample::select(vec!["1.0", "1.1", "1.2", "1.3", "1.5"]),
        changes in prop::collection::vec((any::<Index>(), any::<u8>(), 0..4u8), 1..6),
    ) {
        let mut file = fixture(version);
        // The version stays: another one is another file.
        let start = 1 + usize::from(file[0]) * 2;
        for (at, byte, kind) in changes {
            let at = start + at.index(file.len() - start);
            match kind {
                0 => file.insert(at, byte),
                1 if file.len() > start + 1 => { file.remove(at); }
                2 => file[at] = if byte < 128 { 0x7F } else { 0x80 },
                _ => file[at] = byte,
            }
        }
        check(&file);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(600))]

    /// Numbers of the XML are replaced: attributes and texts that are digits only.
    #[test]
    fn strange_numbers_never_panic(
        changes in prop::collection::vec((
            any::<Index>(),
            prop_oneof![
                Just(i64::MAX), Just(i64::MIN), Just(-1), Just(0), Just(128), Just(1 << 47),
                Just(i64::from(i32::MAX)), Just(i64::from(i32::MIN)), -300..300i64,
            ],
        ), 1..8),
    ) {
        let text = content();
        let mut parts: Vec<&str> = text.split_inclusive(['"', '>', '<']).collect();
        let numbers: Vec<usize> = (0..parts.len())
            .filter(|&i| {
                let part = parts[i].trim_end_matches(['"', '<']);
                !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())
            })
            .collect();
        let new: Vec<(usize, String)> = changes
            .iter()
            .map(|(at, number)| {
                let i = numbers[at.index(numbers.len())];
                (i, format!("{number}{}", &parts[i][parts[i].len() - 1..]))
            })
            .collect();
        for (i, number) in &new {
            parts[*i] = number;
        }
        check(&archive(parts.concat().as_bytes()));
    }
}

#[test]
fn files_that_end_early_give_errors() {
    for version in ["1.0", "1.1", "1.2", "1.3", "1.5"] {
        let file = fixture(version);
        assert!(io_tuxguitar::import(&file).is_ok());
        for end in 0..file.len() {
            assert!(
                io_tuxguitar::import(&file[..end]).is_err(),
                "{version} up to {end}"
            );
        }
    }
    let content = content();
    for end in (0..content.len()).step_by(997) {
        assert!(io_tuxguitar::import(&archive(&content.as_bytes()[..end])).is_err());
    }
}
