// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Damaged Guitar Pro 3 to 5 files (#158): the reader answers with a song or an error, never
//! with a panic, and what it gives has a bar in every staff for each bar of the song. The
//! files are alphaTab's (`tests/alphatab/`), with bytes changed, cut out and put in.
//! Long fuzzing with coverage is #170.

use std::path::Path;

use proptest::prelude::*;
use proptest::sample::Index;

/// Every fixture of the binary format.
fn fixtures() -> Vec<Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/alphatab");
    let mut paths: Vec<_> = ["gp3", "gp4", "gp5"]
        .iter()
        .flat_map(|format| std::fs::read_dir(root.join(format)).unwrap())
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| std::fs::read(path).unwrap())
        .collect()
}

fn check(file: &[u8]) {
    let Ok(import) = io_gp::import(file) else {
        return;
    };
    for track in &import.score.tracks {
        for staff in &track.staves {
            assert_eq!(staff.bars.len(), import.score.master_bars.len());
        }
    }
}

/// Values that sit at the edge of what a field can hold.
const EDGES: [u8; 6] = [0x00, 0x01, 0x7F, 0x80, 0xFE, 0xFF];

#[derive(Clone, Debug)]
enum Damage {
    Set(Index, u8),
    Edge(Index, usize),
    /// A 32-bit field: counts and lengths.
    Number(Index, i32),
    Remove(Index, usize),
    Insert(Index, Vec<u8>),
    Cut(Index),
}

fn damage() -> impl Strategy<Value = Damage> {
    let at = any::<Index>;
    prop_oneof![
        4 => (at(), any::<u8>()).prop_map(|(i, b)| Damage::Set(i, b)),
        4 => (at(), 0..EDGES.len()).prop_map(|(i, e)| Damage::Edge(i, e)),
        3 => (at(), any::<i32>()).prop_map(|(i, n)| Damage::Number(i, n)),
        1 => (at(), 1..40usize).prop_map(|(i, n)| Damage::Remove(i, n)),
        1 => (at(), prop::collection::vec(any::<u8>(), 1..40)).prop_map(|(i, b)| Damage::Insert(i, b)),
        1 => at().prop_map(Damage::Cut),
    ]
}

fn apply(file: &mut Vec<u8>, damage: &Damage) {
    // The version stays (the first 31 bytes): another one is another file.
    let start = 31;
    if file.len() <= start {
        return;
    }
    let place = |i: &Index| start + i.index(file.len() - start);
    match damage {
        Damage::Set(i, byte) => {
            let at = place(i);
            file[at] = *byte;
        }
        Damage::Edge(i, edge) => {
            let at = place(i);
            file[at] = EDGES[*edge];
        }
        Damage::Number(i, number) => {
            let at = place(i);
            for (byte, new) in file[at..].iter_mut().zip(number.to_le_bytes()) {
                *byte = new;
            }
        }
        Damage::Remove(i, count) => {
            let at = place(i);
            let end = (at + count).min(file.len());
            file.drain(at..end);
        }
        Damage::Insert(i, bytes) => {
            let at = place(i);
            file.splice(at..at, bytes.iter().copied());
        }
        Damage::Cut(i) => {
            let at = place(i);
            file.truncate(at);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    #[test]
    fn damaged_files_never_panic(
        file in prop::sample::select(fixtures()),
        damages in prop::collection::vec(damage(), 1..6),
    ) {
        let mut file = file;
        for damage in &damages {
            apply(&mut file, damage);
        }
        check(&file);
    }

    #[test]
    fn random_bytes_after_a_header_never_panic(
        version in prop::sample::select(vec!["3.00", "4.00", "4.06", "5.00", "5.10"]),
        bytes in prop::collection::vec(any::<u8>(), 0..2000),
    ) {
        let mut file = vec![24];
        file.extend(format!("FICHIER GUITAR PRO v{version}").as_bytes());
        file.resize(31, 0);
        file.extend(bytes);
        check(&file);
    }
}

/// Every place a file can end at.
#[test]
fn files_that_end_early_give_errors() {
    for format in ["gp3/effects.gp3", "gp4/effects.gp4"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/alphatab")
            .join(format);
        let file = std::fs::read(path).unwrap();
        // Guitar Pro 3 writes 4 bytes after the last beat that nothing reads.
        let needed = file.len() - if format.starts_with("gp3") { 4 } else { 0 };
        assert!(io_gp::import(&file[..needed]).is_ok());
        for end in 0..needed {
            assert!(io_gp::import(&file[..end]).is_err(), "{format} up to {end}");
        }
    }
}

/// The smallest number in every place, where a count from 1 is made one from 0.
#[test]
fn the_smallest_number_in_any_place_never_panics() {
    let file = fixtures()
        .into_iter()
        .filter(|file| file[1..31].windows(5).any(|w| w == b"v5.10"))
        .min_by_key(Vec::len)
        .unwrap();
    for at in 31..file.len() - 4 {
        let mut damaged = file.clone();
        damaged[at..at + 4].copy_from_slice(&i32::MIN.to_le_bytes());
        check(&damaged);
    }
}
