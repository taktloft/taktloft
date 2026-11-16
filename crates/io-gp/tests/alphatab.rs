// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Imports alphaTab's per-feature test files (`tests/alphatab/`, MPL-2.0, see the README
//! there): each shows one Guitar Pro feature, in every format we read.

use std::path::{Path, PathBuf};

fn files(format: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/alphatab")
        .join(format);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == format))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no .{format} files in {}", dir.display());
    files
}

fn import_all(format: &str) -> Vec<(String, io_gp::Import)> {
    let mut failures = Vec::new();
    let mut imports = Vec::new();
    for path in files(format) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        match io_gp::import(&std::fs::read(&path).unwrap()) {
            Ok(import) => imports.push((name, import)),
            Err(err) => failures.push(format!("{name}: {err}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    imports
}

#[test]
fn every_gp7_file_imports() {
    import_all("gp");
}

#[test]
fn every_gpx_file_imports() {
    for (name, import) in import_all("gpx") {
        let score = &import.score;
        assert!(!score.tracks.is_empty(), "{name}: no tracks");
        assert!(!score.master_bars.is_empty(), "{name}: no bars");
        assert!(
            import.info.gpif_revision.starts_with('1'),
            "{name}: {:?}",
            import.info
        );
    }
}

/// The music of a score without what may differ between Guitar Pro versions (effects, layout,
/// sound): bars, tunings, rhythms, pitches and ties.
fn fingerprint(score: &model::Score) -> Vec<String> {
    let mut lines = Vec::new();
    for bar in &score.master_bars {
        lines.push(format!(
            "bar {:?} {:?} start {} end {:?} endings {} {:?} {:?}",
            bar.time_signature,
            bar.key_signature,
            bar.repeat_start,
            bar.repeat_end,
            bar.alternate_endings,
            bar.targets,
            bar.jumps
        ));
    }
    for track in &score.tracks {
        lines.push(format!("track {:?}", track.instrument.kind));
        for staff in &track.staves {
            lines.push(format!("staff {:?} capo {}", staff.tuning, staff.capo_fret));
            for bar in &staff.bars {
                for beat in bar.beats() {
                    let notes: Vec<String> = beat
                        .notes
                        .iter()
                        .map(|n| format!("{:?}{}", n.pitch, if n.tied { "~" } else { "" }))
                        .collect();
                    lines.push(format!("beat {:?} {}", beat.duration, notes.join(" ")));
                }
            }
        }
    }
    lines
}

/// alphaTab's files of a feature in Guitar Pro 6 and 7 hold the same music, so both
/// importers must agree on it.
#[test]
fn gpx_and_gp7_versions_agree() {
    let gp7: std::collections::HashMap<String, io_gp::Import> = import_all("gp")
        .into_iter()
        .map(|(name, import)| (name.trim_end_matches(".gp").to_string(), import))
        .collect();
    let mut compared = 0;
    let mut differences = Vec::new();
    for (name, gpx) in import_all("gpx") {
        let name = name.trim_end_matches(".gpx");
        // These two were written separately for each version: their GP7 files have more
        // bars (checked in the XML, 2026-11-16).
        if matches!(name, "beaming-mode" | "slash") {
            continue;
        }
        let Some(gp7) = gp7.get(name) else { continue };
        compared += 1;
        let (a, b) = (fingerprint(&gpx.score), fingerprint(&gp7.score));
        if a != b {
            let first = a
                .iter()
                .zip(&b)
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(b.len()));
            differences.push(format!(
                "{name}: .gpx {:?} vs .gp {:?}",
                a.get(first),
                b.get(first)
            ));
        }
    }
    assert!(compared >= 25, "only {compared} features in both formats");
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
