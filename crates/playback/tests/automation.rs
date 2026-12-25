// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Automation lanes on the performance timeline: unrolled with the repeats, curves cut into
//! straight pieces, across tempo changes.

use model::{
    AutomationLane, AutomationPoint, AutomationTarget, Bar, Clef, CurveShape, Id, Instrument,
    InstrumentKind, KeySignature, MasterBar, Score, Staff, TempoChange, Track, TripletFeel,
};
use playback::Performance;
use playback::automation::{Target, value_at};
use timing::{Rational, TimeSignature};

fn id(counter: u32) -> Id {
    Id { origin: 0, counter }
}

fn master_bar(counter: u32) -> MasterBar {
    MasterBar {
        id: id(counter),
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        key_signature: KeySignature::default(),
        repeat_start: false,
        repeat_end: None,
        alternate_endings: 0,
        targets: Vec::new(),
        jumps: Vec::new(),
        triplet_feel: TripletFeel::None,
        double_bar: false,
        free_time: false,
        fermatas: Vec::new(),
        pickup: false,
    }
}

fn track(counter: u32, bars: usize) -> Track {
    Track {
        drum_lanes: None,
        notation: Default::default(),
        humanize: Default::default(),
        id: id(counter),
        name: String::new(),
        short_name: String::new(),
        color: [0; 3],
        instrument: Instrument {
            kind: InstrumentKind::Fretted,
            gp_type: String::new(),
            midi_program: 29,
            midi_bank: 0,
            drum_pieces: Vec::new(),
            pickup: None,
            gp_sound: model::GpSound::default(),
        },
        staves: vec![Staff {
            id: id(counter + 1),
            tuning: vec![40, 45, 50, 55, 59, 64],
            capo_fret: 0,
            bars: vec![
                Bar {
                    simile: None,
                    clef_octave: None,
                    clef: Clef::Treble,
                    voices: Vec::new(),
                };
                bars
            ],
            regions: Vec::new(),
            chords: Vec::new(),
        }],
    }
}

fn tempo(bar: usize, qpm: f64) -> TempoChange {
    TempoChange {
        id: id(900 + bar as u32),
        bar,
        offset: Rational::ZERO,
        quarters_per_minute: qpm,
        beats_per_minute: qpm,
        beat_unit: Rational::new(1, 4),
        ramp_to_next: false,
        text: String::new(),
    }
}

fn point(n: u32, bar: usize, offset: Rational, value: f32, shape: CurveShape) -> AutomationPoint {
    AutomationPoint {
        id: id(500 + n),
        bar,
        offset,
        value,
        shape,
    }
}

/// Three 4/4 bars at 120 quarters per minute (2 seconds a bar), the first two repeated once:
/// the bars play 0, 1, 0, 1, 2.
fn song(lanes: Vec<AutomationLane>) -> Score {
    let mut bars = vec![master_bar(1), master_bar(2), master_bar(3)];
    bars[0].repeat_start = true;
    bars[1].repeat_end = Some(2);
    Score {
        master_bars: bars,
        tempo_changes: vec![tempo(0, 120.0)],
        tracks: vec![track(10, 3), track(20, 3)],
        automation: lanes,
        ..Score::default()
    }
}

#[test]
fn points_play_again_in_every_pass_of_a_repeat() {
    let z = Rational::ZERO;
    let lane = AutomationLane {
        id: id(100),
        target: AutomationTarget::TrackVolume(id(20)),
        points: vec![
            point(1, 0, z, 0.0, CurveShape::Linear),
            point(2, 1, z, -12.0, CurveShape::Step),
            point(3, 2, z, -6.0, CurveShape::Step),
        ],
    };
    let performance = Performance::compile(&song(vec![lane]));
    assert_eq!(performance.bars.len(), 5);
    assert_eq!(performance.automation.len(), 1);
    let curve = &performance.automation[0];
    // Track 20 is the second track.
    assert_eq!(curve.target, Target::TrackVolume(1));
    let at = |s: f64| curve.value_at(s);
    // First pass: a ramp down over bar 0, held in bar 1.
    assert_eq!(at(0.0), 0.0);
    assert_eq!(at(1.0), -6.0);
    assert_eq!(at(3.0), -12.0);
    // Back at the repeat start the ramp begins again from the first point.
    assert_eq!(at(4.0), 0.0);
    assert_eq!(at(5.0), -6.0);
    assert_eq!(at(7.0), -12.0);
    // The third bar plays once, and its value holds to the end.
    assert_eq!(at(8.0), -6.0);
    assert_eq!(at(60.0), -6.0);
    // Knots are in order.
    assert!(curve.knots.windows(2).all(|w| w[0].seconds <= w[1].seconds));
}

#[test]
fn offsets_inside_a_bar_and_the_master_lane() {
    let lane = AutomationLane {
        id: id(100),
        target: AutomationTarget::MasterVolume,
        points: vec![
            point(1, 0, Rational::new(1, 4), -3.0, CurveShape::Linear),
            point(2, 0, Rational::new(3, 4), -9.0, CurveShape::Linear),
        ],
    };
    let performance = Performance::compile(&song(vec![lane]));
    let curve = &performance.automation[0];
    assert_eq!(curve.target, Target::MasterVolume);
    // A quarter of a 2-second bar is half a second. Before the first point its value holds.
    assert_eq!(curve.value_at(0.0), -3.0);
    assert_eq!(curve.value_at(0.5), -3.0);
    assert_eq!(curve.value_at(1.0), -6.0);
    assert_eq!(curve.value_at(1.5), -9.0);
    // The second pass of bar 0 repeats the pair after bar 1; the lane runs on from the last
    // point of the first pass to the first of the second.
    assert!(curve.value_at(3.0) < -3.0 && curve.value_at(3.0) > -9.0);
    assert_eq!(curve.value_at(4.5), -3.0);
}

#[test]
fn lanes_without_points_or_of_missing_tracks_give_no_curve() {
    let empty = AutomationLane {
        id: id(100),
        target: AutomationTarget::TrackPan(id(10)),
        points: Vec::new(),
    };
    let orphan = AutomationLane {
        id: id(101),
        target: AutomationTarget::TrackVolume(id(77)),
        points: vec![point(1, 0, Rational::ZERO, 0.0, CurveShape::Linear)],
    };
    let performance = Performance::compile(&song(vec![empty, orphan]));
    assert!(performance.automation.is_empty());
}

#[test]
fn linear_is_linear_in_musical_time_across_a_tempo_change() {
    // Bar 0 lasts 2 s (120), bar 1 and 2 last 1 s each (240). A line from bar 0 to bar 2:
    // half way musically is the start of bar 1, 2 s in, not the middle in time (1.5 s).
    let mut score = song(vec![AutomationLane {
        id: id(100),
        target: AutomationTarget::TrackPan(id(10)),
        points: vec![
            point(1, 0, Rational::ZERO, -1.0, CurveShape::Linear),
            point(2, 2, Rational::ZERO, 1.0, CurveShape::Linear),
        ],
    }]);
    // No repeats here, to keep the arithmetic plain.
    for bar in &mut score.master_bars {
        bar.repeat_start = false;
        bar.repeat_end = None;
    }
    score.tempo_changes.push(tempo(1, 240.0));
    let performance = Performance::compile(&score);
    let curve = &performance.automation[0];
    assert_eq!(curve.target, Target::TrackPan(0));
    assert!(
        (curve.value_at(2.0) - 0.0).abs() < 1e-6,
        "{}",
        curve.value_at(2.0)
    );
    assert!((curve.value_at(3.0) - 1.0).abs() < 1e-6);
    // 1 s into the 2-second bar 0: a quarter of the way.
    assert!((curve.value_at(1.0) - (-0.5)).abs() < 1e-6);
    // 2.5 s: three quarters.
    assert!((curve.value_at(2.5) - 0.5).abs() < 1e-3);
}

#[test]
fn curved_shapes_follow_their_formula_within_a_quarter_percent_of_the_span() {
    for shape in [
        CurveShape::Exponential,
        CurveShape::SCurve,
        CurveShape::Linear,
    ] {
        let lane = AutomationLane {
            id: id(100),
            target: AutomationTarget::TrackVolume(id(10)),
            points: vec![
                point(1, 0, Rational::ZERO, -60.0, shape),
                point(2, 1, Rational::ZERO, 0.0, CurveShape::Linear),
            ],
        };
        let mut score = song(vec![lane]);
        for bar in &mut score.master_bars {
            bar.repeat_start = false;
            bar.repeat_end = None;
        }
        let performance = Performance::compile(&score);
        let curve = &performance.automation[0];
        if shape == CurveShape::Linear {
            // Constant tempo: no extra knots.
            assert_eq!(curve.knots.len(), 2);
        }
        for i in 0..=100 {
            let u = f64::from(i) / 100.0;
            let want = -60.0 + 60.0 * shape.ease(u);
            let got = f64::from(value_at(&curve.knots, 2.0 * u));
            assert!(
                (got - want).abs() < 0.15,
                "{shape:?} at {u}: {got} against {want}"
            );
        }
    }
}

#[test]
fn a_point_behind_a_shortened_bar_sits_at_the_bar_line() {
    let lane = AutomationLane {
        id: id(100),
        target: AutomationTarget::MasterVolume,
        points: vec![
            point(1, 0, Rational::ZERO, 0.0, CurveShape::Step),
            point(2, 0, Rational::new(3, 2), -6.0, CurveShape::Step),
        ],
    };
    let mut score = song(vec![lane]);
    score.master_bars[0].repeat_start = false;
    score.master_bars[1].repeat_end = None;
    let performance = Performance::compile(&score);
    let curve = &performance.automation[0];
    // A 4/4 bar is a whole note long; 3/2 is behind it, at the next bar's start (2 s).
    assert_eq!(curve.value_at(1.999), 0.0);
    assert_eq!(curve.value_at(2.0), -6.0);
}
