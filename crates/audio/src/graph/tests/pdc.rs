// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use std::sync::atomic::AtomicU32;

struct Signal(f32, usize);
impl Processor for Signal {
    fn name(&self) -> &str {
        "signal"
    }
    fn process(&mut self, _: &[Event], l: &mut [f32], r: &mut [f32]) {
        for (x, y) in l.iter_mut().zip(r) {
            self.1 += 1;
            *x = self.0 * (self.1 % 317) as f32;
            *y = self.0 * (self.1 % 157) as f32;
        }
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

struct Latency(Arc<AtomicU32>, [[f32; 2]; 400], usize);
impl Processor for Latency {
    fn name(&self) -> &str {
        "test"
    }
    fn latency_frames(&self) -> Option<u32> {
        Some(self.0.load(Relaxed))
    }
    fn process(&mut self, _: &[Event], l: &mut [f32], r: &mut [f32]) {
        let d = self.0.load(Relaxed) as usize;
        for (x, y) in l.iter_mut().zip(r) {
            self.1[self.2] = [*x, *y];
            [*x, *y] = self.1[(self.2 + 400 - d) % 400];
            self.2 = (self.2 + 1) % 400;
        }
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}
fn line(n: u32) -> (Insert, Arc<AtomicU32>) {
    let d = Arc::new(AtomicU32::new(n));
    (
        Insert::new(n.into(), Box::new(Latency(d.clone(), [[0.; 2]; 400], 0))),
        d,
    )
}
fn signal(g: f32, inserts: Vec<Insert>) -> Track {
    Track {
        name: "pdc".into(),
        instrument: Box::new(Signal(g, 0)),
        gain: 1.,
        sequence: Sequence::default(),
        inserts,
    }
}

#[test]
fn chain_metronome_and_stems_stay_aligned_across_wraps() {
    for workers in [0, 2] {
        let tracks = vec![
            signal(1., vec![line(37).0, line(250).0]),
            signal(1., vec![line(125).0]),
            signal(-2., vec![]),
        ];
        let mut g = Graph::with_workers(tracks, vec![line(29).0], workers);
        g.keep_stems();
        g.start();
        g.set_playing(true);
        for n in [1, 128, 255, 37, 1024, 73].into_iter().cycle().take(400) {
            let mut l = vec![1.; n];
            let mut r = l.clone();
            g.render(&mut l, &mut r);
            assert!(l.iter().chain(&r).all(|x| *x == 0.));
            assert_eq!(g.stem(0), g.stem(1));
        }
        assert!(g.stem(0).unwrap().0.iter().any(|x| *x != 0.));
        g.stop();
    }
}

#[test]
fn changing_lookahead_and_bypass_during_playback() {
    let (a, d) = line(4);
    let bypass = a.bypass.clone();
    let mut g = Graph::with_workers(vec![signal(1., vec![a]), signal(-1., vec![])], vec![], 0);
    g.start();
    g.set_playing(true);
    for frames in [4, 341, 0, 3, 200] {
        d.store(frames, Relaxed);
        assert_eq!(last(&mut g, 512), (0., 0.));
        assert_eq!(last(&mut g, 1), (0., 0.));
    }
    bypass.store(true, Relaxed);
    assert_eq!(last(&mut g, 32), (0., 0.));
    g.stop();
}

struct Key(f32);
impl Processor for Key {
    fn name(&self) -> &str {
        "detector test"
    }
    fn has_sidechain(&self) -> bool {
        true
    }
    fn sidechain(&mut self, l: &[f32], _: &[f32]) {
        self.0 = l[0];
    }
    fn process(&mut self, _: &[Event], l: &mut [f32], r: &mut [f32]) {
        l.fill(self.0);
        r.fill(self.0);
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}
#[test]
fn post_fader_keys_groups_and_nested_returns() {
    let mut g = Graph::with_workers(
        vec![
            signal(0., vec![Insert::new(44, Box::new(Key(0.)))]),
            signal(1., vec![]),
        ],
        vec![],
        2,
    );
    let b = crate::BUS_BASE;
    let group = |from, to| crate::AudioSend {
        from,
        to,
        insert: None,
        pre: false,
        group: true,
        gain: 1.,
    };
    let mut r = crate::Routing {
        inputs: vec![],
        parameters: vec![],
        solo_buses: vec![],
        muted_buses: vec![],
        returns: vec![],
        buses: vec![(b, 0.5, 0.5), (b + 1, 0.5, 0.5)],
        sends: vec![
            group(1, b),
            group(b, b + 1),
            crate::AudioSend {
                from: b + 1,
                to: 0,
                insert: Some(44),
                gain: 0.5,
                pre: false,
                group: false,
            },
        ],
    };
    g.set_routes(r.compile(2).unwrap());
    g.start();
    g.set_playing(true);
    let mut l = [0.; 128];
    let mut right = l;
    g.render(&mut l, &mut right);
    assert_eq!(l[0], 0.375);
    assert_eq!(l[1], 0.625);
    r.sends.push(group(0, b));
    assert!(r.compile(2).is_err());
    g.stop();
}
#[test]
fn parallel_send_aligns_bus_inserts_to_dry_audio() {
    let mut g = Graph::new(vec![signal(1., vec![]), signal(-1.5, vec![])], vec![]);
    let b = crate::BUS_BASE;
    let r = crate::Routing {
        inputs: vec![],
        parameters: vec![],
        solo_buses: vec![],
        muted_buses: vec![],
        returns: vec![],
        buses: vec![(b, 1., 1.)],
        sends: vec![crate::AudioSend {
            from: 0,
            to: b,
            insert: None,
            pre: false,
            group: false,
            gain: 0.5,
        }],
    };
    g.load_bus(b, vec![line(37).0]);
    g.set_routes(r.compile(2).unwrap());
    g.start();
    g.set_playing(true);
    for _ in 0..15 {
        let mut l = [0.; 128];
        let mut right = l;
        g.render(&mut l, &mut right);
        assert!(l.iter().chain(&right).all(|s| *s == 0.));
    }
    g.stop();
}

#[test]
fn instrument_pairs_branch_before_inserts_and_recombine_on_a_bus() {
    struct Kit(Vec<f32>, Vec<f32>);
    impl Processor for Kit {
        fn name(&self) -> &str {
            "Separate kit"
        }
        fn process(&mut self, _: &[Event], l: &mut [f32], r: &mut [f32]) {
            l.fill(1.);
            r.fill(-1.);
        }
        fn output(&self, i: usize) -> Option<(&[f32], &[f32])> {
            match i {
                0 => Some((&self.0, &self.1)),
                1 => Some((&self.1, &self.0)),
                _ => None,
            }
        }
        fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
            self
        }
    }
    let mut track = signal(0., vec![line(37).0]);
    track.instrument = Box::new(Kit(vec![2.; 1024], vec![4.; 1024]));
    let mut g = Graph::with_workers(vec![track, signal(0., vec![])], vec![], 2);
    let b = crate::BUS_BASE;
    let a = b + 16;
    let mut routes = crate::Routing {
        inputs: vec![],
        parameters: vec![],
        solo_buses: vec![],
        muted_buses: vec![],
        returns: vec![(a, 0, 0, false), (a + 1, 0, 1, false)],
        buses: vec![(a, 0.5, 0.5), (a + 1, 0.25, 0.25), (b, 0.5, 0.5)],
        sends: [a, a + 1]
            .into_iter()
            .map(|from| crate::AudioSend {
                from,
                to: b,
                insert: None,
                gain: 1.,
                pre: false,
                group: true,
            })
            .collect(),
    };
    g.load_bus(a, vec![line(17).0]);
    g.set_routes(routes.compile(2).unwrap());
    g.start();
    g.set_playing(true);
    let mut l = [0.; 128];
    let mut r = l;
    g.render(&mut l, &mut r);
    // Main waits 37 frames. The two pairs delay independently by 17 and 0.
    assert!(l[..37].iter().chain(&r[..37]).all(|x| *x == 0.));
    assert!(l[37..].iter().all(|v| *v == 2.));
    assert!(r[37..].iter().all(|v| *v == 0.25));
    assert_eq!(&g.mixer.take_bus_peaks(18)[16..], &[[1., 2.], [1., 0.5]]);
    routes.sends[0].to = a + 1;
    assert!(routes.compile(2).is_err());
    g.stop();
}

/// A synth that plays on a separate output as well (Surge XT's scenes, #695): with that output
/// going into its track, the track's volume, mute and solo cover all of it.
#[test]
fn a_tracks_volume_mute_and_solo_cover_its_separate_outputs() {
    struct Synth([f32; MAX_BLOCK]);
    impl Processor for Synth {
        fn name(&self) -> &str {
            "Scenes"
        }
        fn process(&mut self, _: &[Event], l: &mut [f32], r: &mut [f32]) {
            l.fill(0.25);
            r.fill(0.25);
        }
        fn output(&self, pair: usize) -> Option<(&[f32], &[f32])> {
            (pair == 0).then_some((&self.0, &self.0))
        }
        fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
            self
        }
    }
    let id = crate::BUS_BASE + 16;
    let routes = crate::Routing {
        buses: vec![(id, 1., 1.)],
        returns: vec![(id, 0, 0, false)],
        sends: vec![crate::AudioSend {
            from: id,
            to: 0,
            insert: None,
            gain: 1.,
            group: true,
            pre: false,
        }],
        ..Default::default()
    };
    let mut synth = signal(0., vec![]);
    synth.instrument = Box::new(Synth([0.5; MAX_BLOCK]));
    let other = signal(1., vec![]);
    let mut g = Graph::with_workers(vec![synth, other], vec![], 0);
    g.set_routes(routes.compile(2).unwrap());
    g.start();
    g.set_playing(true);
    let mixer = Arc::clone(g.mixer());
    let mut heard = |change: &dyn Fn(&Mixer)| {
        change(&mixer);
        last(&mut g, 1024);
        last(&mut g, 1024).0
    };
    mixer.set_volume(1, 0.);
    assert_eq!(heard(&|_| ()), 0.75);
    assert_eq!(heard(&|m| m.set_volume(0, 0.5)), 0.375);
    assert_eq!(heard(&|m| m.set_mute(0, true)), 0.);
    assert_eq!(
        heard(&|m| {
            m.set_mute(0, false);
            m.set_volume(0, 1.);
            m.set_volume(1, 1.);
            m.set_solo(0, true);
        }),
        0.75
    );
    // The other track (a rising signal, far above 1) is what a solo of its own leaves.
    let other = heard(&|m| {
        m.set_solo(0, false);
        m.set_solo(1, true);
    });
    assert!(other >= 1. && other.fract() == 0., "{other}");
    g.stop();
}

/// A muted track is silent everywhere: its strips' sends too, before and after their faders.
#[test]
fn a_tracks_mute_covers_the_sends_of_its_strips() {
    struct Synth([f32; MAX_BLOCK]);
    impl Processor for Synth {
        fn name(&self) -> &str {
            "Scenes"
        }
        fn process(&mut self, _: &[Event], l: &mut [f32], r: &mut [f32]) {
            l.fill(0.);
            r.fill(0.);
        }
        fn output(&self, pair: usize) -> Option<(&[f32], &[f32])> {
            (pair == 0).then_some((&self.0, &self.0))
        }
        fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
            self
        }
    }
    let (fx, strip) = (crate::BUS_BASE, crate::BUS_BASE + 16);
    for pre in [false, true] {
        let send = |to, group, gain, pre| crate::AudioSend {
            from: strip,
            to,
            insert: None,
            gain,
            group,
            pre,
        };
        let routes = crate::Routing {
            buses: vec![(fx, 1., 1.), (strip, 1., 1.)],
            returns: vec![(strip, 0, 0, false)],
            sends: vec![send(0, true, 1., false), send(fx, false, 0.5, pre)],
            ..Default::default()
        };
        let mut synth = signal(0., vec![]);
        synth.instrument = Box::new(Synth([0.5; MAX_BLOCK]));
        let mut g = Graph::with_workers(vec![synth], vec![], 0);
        g.set_routes(routes.compile(1).unwrap());
        g.start();
        g.set_playing(true);
        let mixer = Arc::clone(g.mixer());
        let mut heard = |change: &dyn Fn(&Mixer)| {
            change(&mixer);
            last(&mut g, 1024);
            last(&mut g, 1024).0
        };
        assert_eq!(heard(&|_| ()), 0.75, "pre: {pre}");
        assert_eq!(heard(&|m| m.set_mute(0, true)), 0., "pre: {pre}");
        // Solo wins over mute, as on every track.
        assert_eq!(heard(&|m| m.set_solo(0, true)), 0.75, "pre: {pre}");
        g.stop();
    }
}

/// The room the drums share follows each drum's own strip: a muted drum isn't in it (#695).
#[test]
fn a_split_drums_strip_sets_its_share_of_the_room() {
    struct Kit(Arc<std::sync::Mutex<[f32; 128]>>);
    impl Processor for Kit {
        fn name(&self) -> &str {
            "Kit"
        }
        fn process(&mut self, _: &[Event], _: &mut [f32], _: &mut [f32]) {}
        fn drum_levels(&self) -> Option<&crate::DrumLevels> {
            Some(&[[[0.; 2]; 2]; 128])
        }
        fn drum_room(&mut self, gains: &[f32; 128]) {
            *self.0.lock().unwrap() = *gains;
        }
        fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
            self
        }
    }
    let id = crate::BUS_BASE + 16;
    let room = Arc::new(std::sync::Mutex::new([9.; 128]));
    let mut track = signal(0., vec![]);
    track.instrument = Box::new(Kit(Arc::clone(&room)));
    let mut g = Graph::with_workers(vec![track], vec![], 0);
    let strip = |gain: f32| crate::Routing {
        buses: vec![(id, gain, gain)],
        returns: vec![(id, 0, 128 + 38, false)],
        ..Default::default()
    };
    g.start();
    g.set_playing(true);
    let mut share = |routes: crate::Routing| {
        g.set_routes(routes.compile(1).unwrap());
        last(&mut g, 64);
        last(&mut g, 64);
        let room = room.lock().unwrap();
        (room[38], room[36])
    };
    assert_eq!(share(strip(0.5)), (0.5, 1.));
    assert_eq!(share(strip(0.)), (0., 1.));
    // Without its own strip it is back at full.
    assert_eq!(share(crate::Routing::default()), (1., 1.));
}

#[test]
fn pre_sends_ignore_faders_but_follow_mute_and_keep_insert_latency() {
    let b = crate::BUS_BASE;
    let mut routes = crate::Routing {
        buses: vec![(b, 0., 0.), (b + 1, 1., 1.)],
        sends: [(0, b), (b, b + 1)]
            .into_iter()
            .map(|(from, to)| crate::AudioSend {
                from,
                to,
                gain: 0.5,
                pre: true,
                group: false,
                insert: None,
            })
            .collect(),
        ..Default::default()
    };
    let mut g = Graph::new(
        vec![signal(1., vec![line(13).0]), signal(0., vec![])],
        vec![],
    );
    g.mixer.set_volume(0, 0.);
    g.mixer.set_pan(0, 1.);
    g.load_bus(b, vec![line(17).0]);
    g.set_routes(routes.compile(2).unwrap());
    g.start();
    g.set_playing(true);
    // Let the fader ramp and delayed direct path drain before measuring.
    last(&mut g, 1024);
    assert_eq!(
        last(&mut g, 1),
        (
            ((1025 - 30) % 317) as f32 * 0.25,
            ((1025 - 30) % 157) as f32 * 0.25
        )
    );
    g.mixer.set_mute(0, true);
    assert_eq!(last(&mut g, 512), (0., 0.));
    g.mixer.set_mute(0, false);
    routes.muted_buses.push(b);
    g.set_routes(routes.compile(2).unwrap());
    assert_eq!(last(&mut g, 512), (0., 0.));
    routes.muted_buses.clear();
    routes.sends[0].pre = false;
    g.set_routes(routes.compile(2).unwrap());
    assert_eq!(last(&mut g, 512), (0., 0.));
    g.stop();
}

#[test]
fn pre_master_key_is_aligned_even_with_a_closed_fader() {
    let mut g = Graph::new(
        vec![signal(1., vec![]), signal(0., vec![line(17).0])],
        vec![Insert::new(44, Box::new(Key(0.)))],
    );
    g.mixer.set_volume(0, 0.);
    let mut routes = crate::Routing {
        sends: vec![crate::AudioSend {
            from: 0,
            to: MASTER,
            gain: 1.,
            group: false,
            pre: true,
            insert: Some(44),
        }],
        ..Default::default()
    };
    g.set_routes(routes.compile(2).unwrap());
    g.start();
    g.set_playing(true);
    last(&mut g, 128);
    assert_eq!(last(&mut g, 128), (112., 112.));
    last(&mut g, 512);
    routes.sends[0].pre = false;
    g.set_routes(routes.compile(2).unwrap());
    assert_eq!(last(&mut g, 128), (0., 0.));
    g.stop();
}

#[test]
fn signed_input_trim_precedes_inserts_on_channels_buses_and_main() {
    struct Add;
    impl Processor for Add {
        fn name(&self) -> &str {
            "offset"
        }
        fn process(&mut self, _: &[Event], l: &mut [f32], r: &mut [f32]) {
            for x in l.iter_mut().chain(r) {
                *x += 1.;
            }
        }
        fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
            self
        }
    }
    let b = crate::BUS_BASE;
    let mut g = Graph::new(
        vec![
            signal(1., vec![Insert::new(1, Box::new(Add))]),
            signal(0., vec![]),
        ],
        vec![Insert::new(3, Box::new(Add))],
    );
    g.load_bus(b, vec![Insert::new(2, Box::new(Add))]);
    let routes = crate::Routing {
        inputs: vec![(0, -2.), (b, 0.5), (MASTER, -1.)],
        buses: vec![(b, 1., 1.)],
        sends: vec![crate::AudioSend {
            from: 0,
            to: b,
            insert: None,
            group: true,
            pre: false,
            gain: 1.,
        }],
        ..Default::default()
    };
    g.set_routes(routes.compile(2).unwrap());
    g.start();
    g.set_playing(true);
    // ((-2 * x + 1) * 0.5 + 1) * -1 + 1
    assert_eq!(last(&mut g, 4), (3.5, 3.5));
    g.stop();
}

#[test]
fn split_kick_is_summed_exactly_once_with_insert_latency() {
    // A kick whose insert delays it by 128 samples. The parent's instrument
    // pair is silent. Its delay must never pick up the previous drum mix.
    struct Kick([f32; MAX_BLOCK], usize);
    impl Processor for Kick {
        fn name(&self) -> &str {
            "Kick"
        }
        fn drum_levels(&self) -> Option<&[[[f32; 2]; 2]; 128]> {
            Some(&[[[0.; 2]; 2]; 128])
        }
        fn process(&mut self, _: &[Event], l: &mut [f32], r: &mut [f32]) {
            l.fill(0.);
            r.fill(0.);
            for x in &mut self.0[..l.len()] {
                self.1 += 1;
                *x = (self.1 % 317) as f32;
            }
        }
        fn output(&self, pair: usize) -> Option<(&[f32], &[f32])> {
            (pair == 128 + 35).then_some((&self.0, &self.0))
        }
        fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
            self
        }
    }

    let id = crate::BUS_BASE + 16;
    let mut routes = crate::Routing {
        buses: vec![(id, 1., 1.)],
        returns: vec![(id, 0, 128 + 35, true)],
        sends: vec![crate::AudioSend {
            from: id,
            to: 0,
            gain: 1.,
            group: true,
            pre: false,
            insert: None,
        }],
        ..Default::default()
    };
    let mut track = signal(0., vec![]);
    track.instrument = Box::new(Kick([0.; MAX_BLOCK], 0));
    let mut g = Graph::with_workers(vec![track], vec![], 0);
    g.load_bus(id, vec![line(128).0]);
    g.set_routes(routes.compile(1).unwrap());
    g.start();
    g.set_playing(true);
    let mut frame = 0usize;
    for n in [60, 60, 60, 60, 60, 60, 1, 37, 480, 441, 512, 1024] {
        let mut l = vec![0.; n];
        let mut r = l.clone();
        g.render(&mut l, &mut r);
        for (x, y) in l.into_iter().zip(r) {
            frame += 1;
            let expected = (frame.saturating_sub(128) % 317) as f32;
            assert_eq!((x, y), (expected, expected), "frame {frame}");
        }
        if frame == 360 {
            routes.returns[0].3 = false;
            g.set_routes(routes.compile(1).unwrap());
        }
    }
    g.stop();
}
