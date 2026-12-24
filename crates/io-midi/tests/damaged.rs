// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Damaged and hostile MIDI files give a song or an error, never a panic, and never more than
//! the size of the file explains.

use std::time::{Duration, Instant};

use proptest::prelude::*;
use proptest::sample::Index;

/// A file with these chunks at 96 ticks per quarter.
fn file(format: u8, chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut file = b"MThd\0\0\0\x06\0".to_vec();
    file.push(format);
    file.extend((chunks.len() as u16).to_be_bytes());
    file.extend([0, 96]);
    for chunk in chunks {
        file.extend(b"MTrk");
        file.extend((chunk.len() as u32).to_be_bytes());
        file.extend(chunk);
    }
    file
}

/// A song with a bit of everything.
fn sample() -> Vec<u8> {
    let mut first = vec![
        0, 0xFF, 3, 1, b'S', 0, 0xFF, 0x58, 4, 3, 2, 24, 8, 0, 0xFF, 0x59, 2, 1, 0,
    ];
    first.extend([
        0, 0xFF, 0x51, 3, 7, 0xA1, 0x20, 0x60, 0xFF, 0x51, 3, 8, 0, 0, 0, 0xFF, 6, 1, b'A',
    ]);
    let mut guitar = vec![
        0, 0xC0, 25, 0, 0xB0, 7, 100, 0, 10, 64, 0, 101, 0, 0, 100, 0, 0, 6, 12,
    ];
    for key in [40u8, 52, 59, 64] {
        guitar.extend([
            0, 0x90, key, 90, 10, 0xE0, 0, 0x50, 10, 0xE0, 0, 0x40, 0, 0xFF, 5, 1, b'a',
        ]);
        guitar.extend([0x40, 0x80, key, 0, 0, 0xB0, 7, key]);
    }
    let mut drums = Vec::new();
    for key in [36u8, 42, 38, 99] {
        drums.extend([0x18, 0x99, key, 90, 0x18, 0x89, key, 0]);
    }
    file(1, &[first, guitar, drums])
}

fn check(file: &[u8]) {
    let started = Instant::now();
    if let Ok(import) = io_midi::import(file) {
        for staff in import.score.tracks.iter().flat_map(|t| &t.staves) {
            assert_eq!(staff.bars.len(), import.score.master_bars.len());
        }
    }
    assert!(started.elapsed() < Duration::from_secs(20));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    #[test]
    fn damaged_files_never_panic(
        changes in prop::collection::vec((any::<Index>(), any::<u8>(), 0..4u8), 1..6),
    ) {
        let mut file = sample();
        for (at, byte, kind) in changes {
            let at = 4 + at.index(file.len() - 4);
            match kind {
                0 => file.insert(at, byte),
                1 => { file.remove(at); }
                2 => file[at] = if byte < 128 { 0x7F } else { 0x80 },
                _ => file[at] = byte,
            }
        }
        check(&file);
    }
}

#[test]
fn files_that_end_early_give_errors() {
    let file = sample();
    assert!(io_midi::import(&file).is_ok());
    for end in 0..file.len() {
        assert!(io_midi::import(&file[..end]).is_err(), "up to {end}");
    }
}

/// One note, thousands of times, from the start to a far end: every one would be tied through
/// thousands of bars.
#[test]
fn small_files_stay_small() {
    let mut chunk = Vec::new();
    for k in 0..20_000u32 {
        chunk.extend([1, 0x90, (k % 128) as u8, 90]);
    }
    chunk.extend([0x90, 0x80, 0, 0x80, 0, 0]);
    let end = chunk.clone();
    // 2^21 ticks later: 5461 bars.
    chunk.extend([0x81, 0x80, 0x80, 0, 0x80, 1, 0]);
    check(&file(0, &[chunk]));
    // As many tracks as fit.
    let note = vec![0, 0x90, 60, 90, 0x81, 0x80, 0x80, 0, 0x80, 60, 0];
    check(&file(1, &vec![note; 60_000]));
    let far: Vec<u8> = [0xFF, 0xFF, 0xFF, 0x7F, 0x90, 60, 90].repeat(1000);
    assert!(io_midi::import(&file(0, &[far])).is_err());
    check(&file(0, &[end]));
}
