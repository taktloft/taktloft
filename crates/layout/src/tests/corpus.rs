// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The private corpus: every file lays out.

use super::*;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Every Guitar Pro file in `bench/corpus/` (private, git-ignored) lays out without a
/// non-finite coordinate. Prints the time it takes. Passes without a corpus.
#[test]
fn corpus_files_lay_out() {
    for path in corpus_files() {
        let bytes = std::fs::read(&path).unwrap();
        let score = io_gp::import(&bytes).unwrap().score;
        let started = Instant::now();
        let layout = all_columns(&score);
        let elapsed = started.elapsed();
        let mut glyphs = 0;
        let mut quads = 0;
        for index in 0..layout.column_count() {
            let column = layout.column(index).unwrap();
            assert!(column.width.is_finite() && column.width > 0.0);
            glyphs += column.display.glyphs.len();
            quads += column.display.quads.len();
            for glyph in &column.display.glyphs {
                assert!(glyph.x.is_finite() && glyph.y.is_finite());
            }
            for quad in &column.display.quads {
                assert!(quad.x1.is_finite() && quad.y1.is_finite() && quad.x2.is_finite());
            }
        }
        // File names are private: print sizes only.
        eprintln!(
            "corpus file of {} bytes: {} columns, {} glyphs, {} quads, laid out in {:.1} ms ({} build)",
            bytes.len(),
            layout.column_count(),
            glyphs,
            quads,
            elapsed.as_secs_f64() * 1000.0,
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            }
        );
    }
}

fn corpus_files() -> Vec<PathBuf> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/corpus");
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "gp"))
        .collect();
    files.sort();
    files
}
