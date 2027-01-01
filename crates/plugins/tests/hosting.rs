// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hosts a real plugin library, so the `unsafe` loading and calling code runs under the
//! sanitizer job (#631). Needs the test plugin as a `.clap` file named in
//! `TAKTLOFT_TEST_CLAP` (`cargo build -p testplugin`, then copy `libtestplugin.so` to
//! `Taktloft Test Gain.clap`); without it the tests return at once.

#[path = "common/knobs.rs"]
mod knobs;

use std::path::PathBuf;

use plugins::{AudioSetup, Format, HostInfo, MainLoop, Plugin, PluginInfo};

fn test_plugin() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("TAKTLOFT_TEST_CLAP")?);
    assert!(
        path.is_file(),
        "TAKTLOFT_TEST_CLAP: no file {}",
        path.display()
    );
    Some(path)
}

fn find(path: &PathBuf) -> PluginInfo {
    let (found, failures) = plugins::scan(std::slice::from_ref(path));
    assert!(failures.is_empty(), "{failures:?}");
    found
        .into_iter()
        .find(|p| p.format == Format::Clap && p.name == "Taktloft Test Gain")
        .expect("the test plugin is found")
}

#[test]
fn the_test_plugin_loads_processes_and_shuts_down() {
    let Some(path) = test_plugin() else { return };
    let info = find(&path);
    let host = HostInfo {
        name: "Taktloft tests".into(),
        vendor: "Taktloft".into(),
        url: String::new(),
        version: "0".into(),
    };
    let setup = AudioSetup {
        sample_rate: 48_000.0,
        max_frames: audio::MAX_BLOCK as u32,
    };
    let (mut plugin, mut processor) = Plugin::load(&info, &host, setup).expect("loads");
    processor.start();
    for frames in [audio::MAX_BLOCK, 1, 64] {
        let mut left = vec![1.0f32; frames];
        let mut right = vec![-1.0f32; frames];
        processor.process(&[], &mut left, &mut right);
        assert!(
            left.iter().all(|&s| (s - 0.5).abs() < 1e-6),
            "{:?}",
            &left[..1]
        );
        assert!(right.iter().all(|&s| (s + 0.5).abs() < 1e-6));
    }
    processor.stop();
    if let Some(state) = plugin.save_state() {
        assert!(plugin.load_state(&state));
    }
    let mut main_loop = MainLoop::new();
    plugin.shutdown(&mut main_loop, Some(processor.into_any()));
}

#[test]
fn knobs_turned_in_the_window_are_told_and_set_back() {
    if let Some(path) = test_plugin() {
        knobs::are_told_and_set_back(path);
    }
}

/// #433: scans on several threads at once corrupted the heap before they took turns.
#[test]
fn scans_on_several_threads_at_once() {
    let Some(path) = test_plugin() else { return };
    let threads: Vec<_> = (0..4)
        .map(|_| {
            let path = path.clone();
            std::thread::spawn(move || find(&path))
        })
        .collect();
    for t in threads {
        t.join().expect("a scan thread");
    }
}
