// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Automation lanes (ADR 0008).

use super::*;

/// Outputs a constant 1.0 whatever it is told, so what comes out of the graph is the gain.
struct Dc;

impl audio::Processor for Dc {
    fn name(&self) -> &str {
        "dc"
    }
    fn process(&mut self, _: &[audio::Event], left: &mut [f32], right: &mut [f32]) {
        left.fill(1.0);
        right.fill(1.0);
    }
    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any + Send> {
        self
    }
}

const AUTO_RATE: u32 = 48_000;

fn point(
    n: u32,
    bar: usize,
    offset: Rational,
    value: f32,
    shape: model::CurveShape,
) -> model::AutomationPoint {
    model::AutomationPoint {
        id: model::Id {
            origin: 5,
            counter: n,
        },
        bar,
        offset,
        value,
        shape,
    }
}

/// `repeat-close.gp5` with a volume lane on its first track: 0 dB at the start of bar 0, falling
/// in a straight line to -20 dB at the start of bar 1, and a pan lane on it: hard left from
/// bar 0, centre at bar 1. A master lane takes -6 dB from bar 1.
fn automated() -> Score {
    use model::{AutomationLane, AutomationTarget, CurveShape::*, Id};
    let mut score = score("gp5/repeat-close.gp5");
    let track = score.tracks[0].id;
    let z = Rational::ZERO;
    let lane = |n: u32, target, points| AutomationLane {
        id: Id {
            origin: 5,
            counter: n,
        },
        target,
        points,
    };
    score.automation = vec![
        lane(
            100,
            AutomationTarget::TrackVolume(track),
            vec![point(1, 0, z, 0.0, Linear), point(2, 1, z, -20.0, Step)],
        ),
        lane(
            101,
            AutomationTarget::TrackPan(track),
            vec![point(3, 0, z, -1.0, Step), point(4, 1, z, 0.0, Step)],
        ),
        lane(
            102,
            AutomationTarget::MasterVolume,
            vec![point(5, 0, z, 0.0, Step), point(6, 1, z, -6.0, Step)],
        ),
    ];
    score
}

/// Renders the first track of `plan` as a constant signal through the graph for `seconds`.
fn render_dc(plan: &Plan, score: &Score, seconds: f64) -> (Vec<f32>, Vec<f32>) {
    use audio::{Cue, Graph};
    let rate = f64::from(AUTO_RATE);
    let track = Track {
        name: "dc".into(),
        instrument: Box::new(Dc),
        inserts: Vec::new(),
        sequence: Sequence::default(),
        gain: 1.0,
    };
    let mut graph = Graph::with_workers(vec![track], Vec::new(), 0);
    let mut sequences = plan.sequences(score, rate, &[0]);
    sequences.truncate(1);
    graph.cue(&mut Cue {
        sequences,
        automation: plan.automation(rate),
        position: 0,
        at: None,
        keep_notes: false,
        instruments: Vec::new(),
    });
    graph.set_playing(true);
    let total = (seconds * rate) as usize;
    let (mut l, mut r) = (vec![0.0; total], vec![0.0; total]);
    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    for (l, r) in l.chunks_mut(128).zip(r.chunks_mut(128)) {
        graph.render(l, r);
    }
    let allocations = audio::audio_thread_allocations() - before;
    audio::set_audio_thread(false);
    assert_eq!(allocations, 0, "evaluating automation must not allocate");
    (l, r)
}

fn db(gain: f32) -> f32 {
    20.0 * gain.log10()
}

#[test]
fn an_automation_lane_changes_a_tracks_level_over_time() {
    let score = automated();
    // The volume lane only: it adds to the fader, which is at unity.
    let mut volume_only = score.clone();
    volume_only.automation.truncate(1);
    let plan = Plan::new(&volume_only, 0, &soundfont()).unwrap();
    let performance = &plan.timeline.performance;
    let bar = (performance.bar_seconds[1] - performance.bar_seconds[0]) * f64::from(AUTO_RATE);
    let (left, _) = render_dc(&plan, &volume_only, performance.bar_seconds[1] + 0.5);
    // Centre pan has unity gain on both sides, so the output is the gain itself.
    assert!((db(left[0]) - 0.0).abs() < 0.2, "start {}", db(left[0]));
    // Half way down the first bar's ramp: -10 dB (a few ms ahead for the block).
    let mid = (bar / 2.0) as usize;
    assert!(
        (db(left[mid]) + 10.0).abs() < 0.5,
        "middle {}",
        db(left[mid])
    );
    // The ramp goes on to -20 dB, which then holds.
    let held = (bar + 4800.0) as usize;
    assert!(
        (db(left[held]) + 20.0).abs() < 0.2,
        "held {}",
        db(left[held])
    );
    // Monotonic fall across the first bar.
    assert!(left[..bar as usize].windows(2).all(|w| w[1] <= w[0] + 1e-6));
}

#[test]
fn pan_replaces_the_faders_and_the_master_lane_scales_everything() {
    let score = automated();
    let plan = Plan::new(&score, 0, &soundfont()).unwrap();
    let performance = &plan.timeline.performance;
    let bar = (performance.bar_seconds[1] - performance.bar_seconds[0]) * f64::from(AUTO_RATE);
    let (left, right) = render_dc(&plan, &score, performance.bar_seconds[1] + 0.5);
    // Bar 0: hard left, the master at 0 dB: only the left channel, +3 dB (constant power).
    let early = (bar / 4.0) as usize;
    assert!(right[early].abs() < 1e-4);
    // Hard left is +3 dB; a quarter into the volume ramp it is at -5 dB.
    assert!(
        (db(left[early]) - (3.01 - 5.0)).abs() < 0.3,
        "{}",
        db(left[early])
    );
    // Bar 1: centred, the volume at -20 dB and the master at -6 dB.
    let held = (bar + 4800.0) as usize;
    assert!((db(left[held]) + 26.0).abs() < 0.3, "{}", db(left[held]));
    assert!((db(right[held]) + 26.0).abs() < 0.3);
}

#[test]
fn playing_from_a_later_bar_starts_at_its_value_without_a_ramp() {
    let score = automated();
    // Starting at bar 1 (first occurrence) with a count-in: the curves hold the value there
    // during the count-in, and the very first frames are already at it.
    let settings = Settings {
        count_in: 1,
        ..soundfont()
    };
    let plan = Plan::new(&score, 1, &settings).unwrap();
    assert!(plan.timeline.count_in > 0.0);
    let (left, right) = render_dc(&plan, &score, 0.2);
    // -20 dB volume, centre pan, -6 dB master.
    for frame in [0, 1, 50, 5000] {
        assert!(
            (db(left[frame]) + 26.0).abs() < 0.1,
            "{frame}: {}",
            db(left[frame])
        );
        assert!((db(right[frame]) + 26.0).abs() < 0.1);
    }
}

#[test]
fn the_curve_repeats_with_the_bars_and_a_loop_keeps_its_value() {
    let score = automated();
    let mut volume_only = score.clone();
    volume_only.automation.truncate(1);
    // The repeat: bar 0 plays again after bar 1 or later; the volume starts from 0 dB again.
    let plan = Plan::new(&volume_only, 0, &soundfont()).unwrap();
    let performance = &plan.timeline.performance;
    let again = performance.bars.iter().skip(1).position(|o| o.bar == 0);
    if let Some(index) = again {
        let start = performance.bar_seconds[index + 1];
        let (left, _) = render_dc(&plan, &volume_only, start + 0.2);
        let frame = (start * f64::from(AUTO_RATE)) as usize + 2400;
        assert!(db(left[frame]) > -3.0, "{}", db(left[frame]));
    }
    // A loop over bars 0 and 1, started in bar 1 (inside it): bar 1 plays once at its value
    // (-20 dB), then the section begins with bar 0's ramp from 0 dB, and again after each pass.
    let settings = Settings {
        looping: Some(0..2),
        ..soundfont()
    };
    let plan = Plan::new(&volume_only, 1, &settings).unwrap();
    let performance = &plan.timeline.performance;
    let rate = f64::from(AUTO_RATE);
    let bar_one = performance.bar_seconds[2] - performance.bar_seconds[1];
    let section = performance.bar_seconds[2] - performance.bar_seconds[0];
    let (left, _) = render_dc(&plan, &volume_only, bar_one + 2.0 * section);
    let at = |seconds: f64| db(left[(seconds * rate) as usize]);
    assert!((at(0.0) + 20.0).abs() < 0.1, "{}", at(0.0));
    assert!((at(bar_one - 0.01) + 20.0).abs() < 0.1);
    assert!(at(bar_one + 0.05) > -3.0, "{}", at(bar_one + 0.05));
    assert!(at(bar_one + section + 0.05) > -3.0);
    assert!(at(bar_one + 2.0 * section - 0.01) < -15.0);
}

#[test]
fn audio_and_playback_agree_about_straight_lines() {
    // The audio crate evaluates knots on its own; it must give what the playback crate does.
    let knots = [(0.0, 0.0f32), (1.0, -12.0), (1.0, -3.0), (2.5, 4.0)];
    let play: Vec<playback::automation::Knot> = knots
        .iter()
        .map(|&(seconds, value)| playback::automation::Knot { seconds, value })
        .collect();
    let lane = audio::Lane {
        track: 0,
        param: audio::Param::Pan,
        knots: knots
            .iter()
            .map(|&(seconds, value)| audio::Knot { seconds, value })
            .collect(),
    };
    let automation = audio::Automation::once(vec![lane], 1000.0);
    for frame in (0..3000u64).step_by(37) {
        let mut out = audio::Levels::new(1);
        automation.evaluate(frame, &mut out);
        let want = playback::automation::value_at(&play, frame as f64 / 1000.0).clamp(-1.0, 1.0);
        assert!((out.pan[0] - want).abs() < 1e-6, "frame {frame}");
    }
}

/// Renders the first guitar track of `plan` from the start for `seconds`, through the graph.
fn render_guitar(score: &Score, plan: &Plan, seconds: f64) -> Vec<f32> {
    use audio::{Cue, Graph};

    let Sound::Guitar(setup) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
    let rate = 48_000;
    let track = Track {
        name: "guitar".into(),
        instrument: Box::new(guitar::GuitarInstrument::new(setup, rate)),
        inserts: Vec::new(),
        sequence: Sequence::default(),
        gain: guitar::GUITAR_GAIN,
    };
    let mut graph = Graph::with_workers(vec![track], Vec::new(), 0);
    let mut sequences = plan.sequences(score, f64::from(rate), &[]);
    sequences.truncate(1);
    graph.cue(&mut Cue {
        sequences,
        automation: Default::default(),
        position: 0,
        at: None,
        keep_notes: false,
        instruments: Vec::new(),
    });
    graph.set_playing(true);
    let mut left = vec![0.0; (seconds * f64::from(rate)) as usize];
    let mut right = left.clone();
    for (l, r) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
        graph.render(l, r);
    }
    left
}

#[test]
fn a_fade_in_on_a_guitar_track_ramps_the_level_up() {
    let score = score("gp/effects.gp");
    let plan = Plan::new(&score, 0, &di()).unwrap();
    let part = &plan.timeline.performance.parts[0];
    // The first note of a beat with a fade-in.
    let note = part
        .notes
        .iter()
        .find(|n| {
            n.curve
                .and_then(|c| part.curves.get(c as usize))
                .is_some_and(|c| c.fades() && c.volume_at(0.0) < 0.01 && c.volume_at(1e3) > 0.99)
        })
        .expect("a fade-in in the file");
    let rate = 48_000.0;
    let seconds = note.start + note.length + 0.2;
    let faded = render_guitar(&score, &plan, seconds);
    // The same track without the fades.
    let mut plain_plan = Plan::new(&score, 0, &di()).unwrap();
    plain_plan.timeline.performance.parts[0].curves.clear();
    let plain = render_guitar(&score, &plain_plan, seconds);
    let rms = |x: &[f32], from: f64, to: f64| {
        let x = &x[(from * rate) as usize..(to * rate) as usize];
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    };
    let (a, b) = (note.start, note.start + note.length);
    let quarter = note.length / 4.0;
    let early = rms(&faded, a, a + quarter) / rms(&plain, a, a + quarter);
    let late = rms(&faded, b - quarter, b) / rms(&plain, b - quarter, b);
    assert!(early < 0.4, "start of the fade {early}");
    assert!(
        late > 0.6 && late > 1.8 * early,
        "end of the fade {late} vs {early}"
    );
    // Before the fade nothing changes.
    let before = rms(&faded, 0.0, a) / rms(&plain, 0.0, a).max(1e-9);
    assert!(
        (before - 1.0).abs() < 0.01 || rms(&plain, 0.0, a) < 1e-6,
        "{before}"
    );
}
