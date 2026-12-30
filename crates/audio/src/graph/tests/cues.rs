// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn volume_lane(track: usize, db: f32) -> crate::Lane {
    crate::Lane {
        track,
        param: crate::Param::Volume,
        knots: vec![crate::Knot {
            seconds: 0.0,
            value: db,
        }],
    }
}

#[test]
fn a_cues_automation_applies_from_its_first_frame_without_a_ramp() {
    let mut g = mixed(Arc::new(Mixer::new(3)));
    let half = -6.0206; // 20 log10(0.5)
    let pan = crate::Lane {
        track: 1,
        param: crate::Param::Pan,
        knots: vec![crate::Knot {
            seconds: 0.0,
            value: -1.0,
        }],
    };
    let mut cue = Cue {
        sequences: Vec::new(),
        automation: crate::Automation::once(
            vec![volume_lane(0, half), pan, volume_lane(MASTER, half)],
            1000.0,
        ),
        position: 0,
        at: None,
        keep_notes: false,
        instruments: Vec::new(),
    };
    g.cue(&mut cue);
    g.set_playing(true);
    let (mut l, mut r) = (vec![0.0; 8], vec![0.0; 8]);
    g.render(&mut l, &mut r);
    // Track 0 at half, track 1 hard left (+3 dB there, silent right), track 2 untouched,
    // everything at half through the master.
    let want_l = (0.5 + std::f32::consts::SQRT_2 + 1.0) * 0.5;
    let want_r = (0.5 + 0.0 + 1.0) * 0.5;
    assert!((l[0] - want_l).abs() < 1e-3, "{} {want_l}", l[0]);
    assert!((r[0] - want_r).abs() < 1e-3, "{} {want_r}", r[0]);
    // The cue's old (empty) automation came back in it, for the main thread to free.
    assert!(cue.automation.is_empty());
}

#[test]
fn a_scheduled_cue_swaps_automation_at_its_frame() {
    /// Outputs 1.0 whatever happens (a cue releases notes, which would silence a gate).
    struct One;
    impl Processor for One {
        fn name(&self) -> &str {
            "one"
        }
        fn process(&mut self, _: &[Event], left: &mut [f32], right: &mut [f32]) {
            left.fill(1.0);
            right.fill(1.0);
        }
        fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
            self
        }
    }
    let tracks = (0..3)
        .map(|k| Track {
            name: format!("t{k}"),
            instrument: Box::new(One),
            inserts: Vec::new(),
            sequence: Sequence::default(),
            gain: 1.0,
        })
        .collect();
    let mut g = Graph::with_mixer(tracks, Vec::new(), 0, Arc::new(Mixer::new(3)));
    g.set_playing(true);
    let cue = Box::new(Cue {
        sequences: Vec::new(),
        automation: crate::Automation::once(vec![volume_lane(0, crate::MIN_DB)], 1000.0),
        position: 0,
        at: Some(500),
        keep_notes: false,
        instruments: Vec::new(),
    });
    assert!(g.schedule(cue).is_none());
    let (mut l, mut r) = (vec![0.0; 1000], vec![0.0; 1000]);
    g.render(&mut l, &mut r);
    // Three tracks at unity, then track 0 silent from frame 500: exactly there.
    assert_eq!(l[499], 3.0);
    assert_eq!(l[500], 2.0);
    assert_eq!(l[999], 2.0);
    assert!(g.take_applied().is_some());
}

#[test]
fn a_scheduled_cue_swaps_instruments_at_its_frame_and_a_later_cue_keeps_them() {
    /// Outputs a constant level.
    struct Level(f32);
    impl Processor for Level {
        fn name(&self) -> &str {
            "level"
        }
        fn process(&mut self, _: &[Event], left: &mut [f32], right: &mut [f32]) {
            left.fill(self.0);
            right.fill(self.0);
        }
        fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
            self
        }
    }
    let tracks = (0..2)
        .map(|k| Track {
            name: format!("t{k}"),
            instrument: Box::new(Level(1.0)),
            inserts: Vec::new(),
            sequence: Sequence::default(),
            gain: 1.0,
        })
        .collect();
    let mut g = Graph::with_mixer(tracks, Vec::new(), 0, Arc::new(Mixer::new(2)));
    g.set_playing(true);
    let swap = Box::new(Cue {
        at: Some(500),
        keep_notes: false,
        instruments: vec![NewInstrument {
            track: 1,
            instrument: Box::new(Level(0.25)),
            gain: 2.0,
        }],
        ..Cue::default()
    });
    assert!(g.schedule(swap).is_none());
    // An edit cues the music again before the swap is due: the swap goes with it.
    let edit = Box::new(Cue {
        at: Some(600),
        ..Cue::default()
    });
    let replaced = g.schedule(edit).expect("the waiting cue comes back");
    assert!(replaced.instruments.is_empty());
    let (mut l, mut r) = (vec![0.0; 1000], vec![0.0; 1000]);
    g.render(&mut l, &mut r);
    // Two tracks at unity, then track 1 plays the new instrument at its new gain.
    assert_eq!(l[599], 2.0);
    assert_eq!(l[600], 1.5);
    assert_eq!(r[999], 1.5);
    // The old instrument came back in the cue, for the main thread to free.
    let applied = g.take_applied().expect("applied");
    assert_eq!(applied.instruments.len(), 1);
    assert_eq!(applied.instruments[0].gain, 1.0);
}

#[test]
fn cue_swaps_sequences_and_moves() {
    let mut g = graph();
    let note = Note {
        start: 0.1,
        length: 0.1,
        channel: 0,
        key: 60,
        velocity: 1.0,
    };
    let mut cue = Cue {
        sequences: vec![Sequence::once(&[note], 1000.0)],
        automation: Default::default(),
        position: 50,
        at: None,
        keep_notes: false,
        instruments: Vec::new(),
    };
    g.cue(&mut cue);
    assert_eq!(g.position(), 50);
    // The old sequence came back in the cue.
    assert_eq!(cue.sequences[0].length(), 4000);
    g.set_playing(true);
    let mut l = vec![0.0; 200];
    let mut r = vec![0.0; 200];
    g.render(&mut l, &mut r);
    // The note sounds from frame 100 to 200 of the sequence: 50 to 150 of this block.
    assert_eq!(l[49], 0.0);
    assert_eq!(l[50], 0.25);
    assert_eq!(l[149], 0.25);
    assert_eq!(l[150], 0.0);
    assert_eq!(g.position(), 250);
}

#[test]
fn a_new_start_calls_off_a_cue_that_still_waits() {
    let mut g = mixed(Arc::new(Mixer::new(3)));
    let cue = |at, db| Cue {
        automation: crate::Automation::once(vec![volume_lane(MASTER, db)], 1000.0),
        at,
        ..Cue::default()
    };
    assert!(g.schedule(Box::new(cue(Some(100), -60.0))).is_none());
    g.cue(&mut cue(None, 0.0));
    g.set_playing(true);
    let (mut l, mut r) = (vec![0.0; 200], vec![0.0; 200]);
    g.render(&mut l, &mut r);
    assert!(l[199] > 0.0, "{}", l[199]);
    assert!(g.take_applied().is_none());
    // The next one takes its place, and it comes back to be freed.
    assert!(g.schedule(Box::new(cue(Some(300), -60.0))).is_some());
    g.render(&mut l, &mut r);
    assert_eq!(l[199], 0.0);
}
