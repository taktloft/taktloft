// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Build the fixture with cargo build -p testplugin --release --example testdelay
//! and set TAKTLOFT_TEST_DELAY to its absolute library path.
use super::*;
use audio::{Event, Graph, Insert, Processor, Sequence, Track};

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
#[ignore = "requires the testdelay CLAP library"]
fn clap_delay_null() {
    let path = PathBuf::from(std::env::var_os("TAKTLOFT_TEST_DELAY").expect("fixture path"));
    let info = clap::scan(&path).unwrap().remove(0);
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
}
