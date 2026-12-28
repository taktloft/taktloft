// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Delay compensation with a real plugin that reports its latency (#236): a track through it
//! and the same signal inverted cancel out. Cargo builds the plugin (`examples/testdelay.rs`)
//! before it runs this test.

use std::any::Any;
use std::path::PathBuf;

use audio::{Event, Graph, Insert, Processor, Sequence, Track};
use plugins::{AudioSetup, HostInfo, MainLoop, Plugin};

/// The example's library from `target/<profile>/examples`, copied to a name the scan takes for
/// a CLAP plugin. How deep below the profile's folder a test runs depends on Cargo's version.
fn delay_plugin(dir: &std::path::Path) -> PathBuf {
    let test = std::env::current_exe().unwrap();
    let name = format!(
        "{}testdelay{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    );
    let to = dir.join("Taktloft Test Delay.clap");
    let built = test
        .ancestors()
        .map(|dir| dir.join("examples").join(&name))
        .find(|file| file.is_file())
        .expect("cargo built the example testdelay");
    std::fs::copy(built, &to).unwrap();
    to
}

struct Source(f32, usize);
impl Processor for Source {
    fn name(&self) -> &str {
        "test signal"
    }
    fn process(&mut self, _: &[Event], left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            self.1 += 1;
            *l = (self.1 % 199) as f32 * self.0;
            *r = (self.1 % 89) as f32 * self.0;
        }
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

#[test]
fn a_plugins_reported_delay_is_compensated() {
    let dir = std::env::temp_dir().join(format!("taktloft-delay-null-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (mut found, failures) = plugins::scan(&[delay_plugin(&dir)]);
    assert!(failures.is_empty(), "{failures:?}");
    let info = found.remove(0);
    let host = HostInfo {
        name: "Taktloft".into(),
        vendor: "Taktloft".into(),
        url: String::new(),
        version: "1".into(),
    };
    let (plugin, processor) = Plugin::load(
        &info,
        &host,
        AudioSetup {
            sample_rate: 48000.,
            max_frames: 1024,
        },
    )
    .unwrap();
    assert_eq!(plugin.latency(), 137);
    let track = |level, inserts| Track {
        name: "track".into(),
        instrument: Box::new(Source(level, 0)),
        inserts,
        sequence: Sequence::default(),
        gain: 1.,
    };
    let mut g = Graph::with_workers(
        vec![
            track(0.001, vec![Insert::new(1, processor)]),
            track(-0.001, vec![]),
        ],
        vec![],
        1,
    );
    g.keep_stems();
    g.start();
    g.set_playing(true);
    for frames in [1, 17, 128, 63, 512, 256, 1024]
        .into_iter()
        .cycle()
        .take(240)
    {
        let mut l = vec![0.; frames];
        let mut r = l.clone();
        g.render(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|s| *s == 0.));
    }
    assert!(g.stem(0).unwrap().0.iter().any(|x| *x != 0.));
    g.stop();
    let processor = g.take_inserts().into_iter().next().unwrap().1.processor;
    plugin.shutdown(&mut MainLoop::new(), Some(processor.into_any()));
    // Windows keeps a loaded library's file: leave it to the temp folder then.
    let _ = std::fs::remove_dir_all(&dir);
}
