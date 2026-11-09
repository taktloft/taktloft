// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Imports every `.gp` file in `bench/corpus/` (git-ignored, private songs; plan §13).
//!
//! Without a corpus (e.g. in CI) the test passes without checking anything. With one, every
//! file must import and every staff must have one bar per master bar.
//!
//! Optional expected counts: next to `song.gp`, a file `song.gp.counts` with lines such as
//! `notes = 25407`. Keys: tracks, master_bars, bars, beats, notes, and uneven_voices (voices
//! that don't fill their bar exactly; Guitar Pro allows those). The file stays in the
//! git-ignored corpus folder, so nothing about the song ends up in the repository.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use model::Score;
use timing::Rational;

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/corpus")
}

fn corpus_files() -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(corpus_dir()) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|ext| ext == "gp"))
        .collect();
    files.sort();
    files
}

fn counts(score: &Score) -> BTreeMap<&'static str, usize> {
    let bars = score.bars().count();
    let beats = score.bars().map(|b| b.beats().count()).sum();
    let notes = score
        .bars()
        .flat_map(|b| b.beats())
        .map(|b| b.notes.len())
        .sum();
    let mut uneven_voices = 0;
    for staff in score.tracks.iter().flat_map(|t| t.staves.iter()) {
        for (bar, master) in staff.bars.iter().zip(&score.master_bars) {
            for voice in &bar.voices {
                let filled: Rational = voice.beats.iter().map(|b| b.bar_fill()).sum();
                if filled != master.time_signature.bar_length() {
                    uneven_voices += 1;
                }
            }
        }
    }
    BTreeMap::from([
        ("uneven_voices", uneven_voices),
        ("tracks", score.tracks.len()),
        ("master_bars", score.master_bars.len()),
        ("bars", bars),
        ("beats", beats),
        ("notes", notes),
    ])
}

fn expected_counts(path: &Path) -> Option<BTreeMap<String, usize>> {
    let mut counts_path = path.as_os_str().to_owned();
    counts_path.push(".counts");
    let text = std::fs::read_to_string(counts_path).ok()?;
    let mut expected = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=').expect("lines look like `notes = 123`");
        let value = value.trim().parse().expect("counts are numbers");
        expected.insert(key.trim().to_string(), value);
    }
    Some(expected)
}

#[test]
fn every_corpus_file_imports() {
    for path in corpus_files() {
        let name = path.file_name().unwrap().to_string_lossy();
        let file = std::fs::read(&path).unwrap();
        let import = io_gp::import(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
        let score = &import.score;

        for staff in score.tracks.iter().flat_map(|t| t.staves.iter()) {
            assert_eq!(staff.bars.len(), score.master_bars.len(), "{name}");
        }

        if let Some(expected) = expected_counts(&path) {
            let actual = counts(score);
            for (key, value) in &expected {
                assert_eq!(
                    actual.get(key.as_str()),
                    Some(value),
                    "{name}: {key} differs"
                );
            }
        }
    }
}
