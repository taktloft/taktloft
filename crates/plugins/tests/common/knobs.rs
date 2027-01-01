// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Knobs turned in a real plugin's window are reported, and set back in it (#923). Run by
//! `hosting.rs` under the sanitizers, and by the test plugin's own tests everywhere.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use audio::Processor;
use plugins::{AudioSetup, HostInfo, MainLoop, Plugin, Turn};

struct Running {
    plugin: Plugin,
    processor: Box<dyn Processor>,
    main_loop: MainLoop,
    /// Nothing is to be heard of it: it gets no sound, as in a graph.
    bypassed: bool,
}

impl Running {
    /// The level a signal of 1 comes out at.
    fn level(&mut self) -> f32 {
        let (mut left, mut right) = ([1.0f32; 64], [1.0f32; 64]);
        self.processor.process(&[], &mut left, &mut right);
        assert_eq!(left, right);
        left[0]
    }

    /// Opens the window, which turns something, and waits until that rests.
    fn open(&mut self) -> Vec<Vec<Turn>> {
        self.main_loop.close_editor(&mut self.plugin);
        self.main_loop.open_editor(&mut self.plugin).unwrap();
        self.wait(Duration::from_secs(5))
    }

    fn wait(&mut self, most: Duration) -> Vec<Vec<Turn>> {
        let end = Instant::now() + most;
        while Instant::now() < end {
            if self.bypassed {
                self.processor.idle();
            } else {
                self.level();
            }
            let plugins = std::slice::from_mut(&mut self.plugin);
            self.main_loop.run_once(plugins, Duration::from_millis(5));
            let turns = self.plugin.take_turns(false);
            if !turns.is_empty() {
                return turns;
            }
        }
        Vec::new()
    }
}

fn turn(param: u32, from: f64, to: f64) -> Turn {
    let name = ["Gain", "Tone"][param as usize].to_string();
    Turn {
        param,
        name,
        from,
        to,
    }
}

/// Hosts "Taktloft Test Knobs" of the library at `path`, whose window turns its knobs itself.
pub fn are_told_and_set_back(path: PathBuf) {
    let (found, failures) = plugins::scan(&[path]);
    assert!(failures.is_empty(), "{failures:?}");
    let info = (found.iter().find(|p| p.name == "Taktloft Test Knobs")).unwrap();
    let host = HostInfo {
        name: "Taktloft".into(),
        vendor: "Taktloft".into(),
        url: String::new(),
        version: "0".into(),
    };
    let setup = AudioSetup {
        sample_rate: 48_000.0,
        max_frames: audio::MAX_BLOCK as u32,
    };
    let (plugin, mut processor) = Plugin::load(info, &host, setup).unwrap();
    processor.start();
    let mut running = Running {
        plugin,
        processor,
        main_loop: MainLoop::new(),
        bypassed: false,
    };
    assert_eq!(running.level(), 0.5);
    let start = running.plugin.save_state().unwrap();

    // One knob in the hand, then the other.
    assert_eq!(running.open(), [[turn(0, 0.5, 0.25)]]);
    assert_eq!(running.level(), 0.25);
    assert_eq!(running.open(), [[turn(1, 0.0, 5.0)]]);

    // The first is set back: heard at once, the other stays, and it is no turn of the user's.
    running.plugin.set_parameter(0, 0.5);
    assert_eq!(running.level(), 0.5);
    let tone = |state: Option<Vec<u8>>| f64::from_le_bytes(state.unwrap()[8..].try_into().unwrap());
    assert_eq!(tone(running.plugin.save_state()), 5.0);
    assert!(running.wait(Duration::from_millis(600)).is_empty());

    // A preset of the plugin that it reports is one movement, from where the knobs are now.
    let preset = [turn(0, 0.5, 0.75), turn(1, 5.0, 10.0)];
    assert_eq!(running.open(), [preset]);

    // A state brings other values: the next turn starts from those. (The window goes on with
    // the preset.)
    assert!(running.plugin.load_state(&start));
    let again = [turn(0, 0.5, 0.75), turn(1, 0.0, 10.0)];
    assert!(running.wait(Duration::from_millis(600)).is_empty());
    assert_eq!(running.open(), [again]);

    // Bypassed it tells of its knobs all the same, and has what is set in it, to be saved.
    running.bypassed = true;
    running.plugin.set_parameter(0, 0.5);
    running.plugin.set_parameter(1, 1.0);
    running.processor.idle();
    let set: Vec<u8> = [0.5f64, 1.0]
        .into_iter()
        .flat_map(f64::to_le_bytes)
        .collect();
    assert_eq!(running.plugin.save_state(), Some(set));
    assert!(running.wait(Duration::from_millis(600)).is_empty());
    assert_eq!(running.open(), [[turn(0, 0.5, 0.75), turn(1, 1.0, 10.0)]]);

    let Running {
        plugin,
        processor,
        mut main_loop,
        ..
    } = running;
    plugin.shutdown(&mut main_loop, Some(processor.into_any()));
}
