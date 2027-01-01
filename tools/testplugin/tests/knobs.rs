// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hosts the knob plugins (#923). Cargo builds them (`src/knobs.rs`, as `examples/testknobs.rs`)
//! before it runs this test.

#[path = "../../../crates/plugins/tests/common/knobs.rs"]
mod knobs;

use std::path::PathBuf;

/// The library, copied to a name the scan takes for a CLAP plugin.
fn library(dir: &std::path::Path) -> PathBuf {
    let test = std::env::current_exe().unwrap();
    let name = format!(
        "{}testknobs{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    );
    let to = dir.join("Taktloft Test Knobs.clap");
    let built = (test.ancestors().map(|dir| dir.join("examples").join(&name)))
        .find(|file| file.is_file())
        .expect("cargo built the example testknobs");
    std::fs::copy(built, &to).unwrap();
    to
}

#[test]
fn knobs_turned_in_the_window_are_told_and_set_back() {
    let dir = std::env::temp_dir().join(format!("taktloft-knobs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    knobs::are_told_and_set_back(library(&dir));
    // Windows keeps a library that was loaded.
    let _ = std::fs::remove_dir_all(&dir);
}
