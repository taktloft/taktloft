// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Automation lanes in the document (ADR 0008): operations with exact undo, what track and bar
//! operations do to them, snapshots, and merging.

mod common;

use common::*;
use document::{Change, Document, Error, Op, PointAt};
use model::{AutomationTarget, CurveShape, Id, Score};
use timing::{Rational, TimeSignature};

fn document() -> Document {
    Document::from_score(fixture()).unwrap()
}

/// Applies `op`, checks the read model against the store, undoes it exactly, redoes it, and
/// returns the score after it and the changes it reported.
fn round_trip(document: &mut Document, op: Op) -> (Score, Vec<Change>) {
    let before = document.score().clone();
    document.take_changes();
    document
        .apply(op.clone())
        .unwrap_or_else(|error| panic!("{op:?}: {error}"));
    let changes = document.take_changes();
    let after = document.score().clone();
    assert_ne!(after, before, "{op:?} changed nothing");
    assert_read_model_is_current(document);
    assert!(document.undo().unwrap());
    assert_eq!(document.score(), &before, "undo of {op:?}");
    assert_read_model_is_current(document);
    assert!(document.redo().unwrap());
    assert_eq!(document.score(), &after, "redo of {op:?}");
    assert_read_model_is_current(document);
    document.take_changes();
    (after, changes)
}

fn at(score: &Score, bar: usize, offset: Rational, value: f32, shape: CurveShape) -> PointAt {
    PointAt {
        id: None,
        bar: bar_id(score, bar),
        offset,
        value,
        shape,
    }
}

fn volume_points(score: &Score) -> Vec<PointAt> {
    vec![
        at(score, 2, Rational::ZERO, -12.0, CurveShape::Step),
        at(score, 0, Rational::ZERO, 0.0, CurveShape::Linear),
        at(score, 0, Rational::new(1, 2), -6.0, CurveShape::SCurve),
    ]
}

fn lane_of(score: &Score, target: AutomationTarget) -> &model::AutomationLane {
    score
        .automation
        .iter()
        .find(|lane| lane.target == target)
        .unwrap_or_else(|| panic!("no lane for {target:?}"))
}

#[test]
fn a_lane_is_added_changed_and_removed_with_exact_undo() {
    let mut d = document();
    let track = d.score().tracks[0].id;
    let target = AutomationTarget::TrackVolume(track);
    let points = volume_points(d.score());
    let (score, changes) = round_trip(&mut d, Op::AddAutomationLane { target, points });
    assert_eq!(changes, vec![Change::Automation]);
    let lane = lane_of(&score, target);
    // The points come back ordered by position, however they were given.
    let positions: Vec<(usize, Rational)> = lane.points.iter().map(|p| (p.bar, p.offset)).collect();
    assert_eq!(
        positions,
        [
            (0, Rational::ZERO),
            (0, Rational::new(1, 2)),
            (2, Rational::ZERO)
        ]
    );
    assert_eq!(lane.points[1].value, -6.0);
    assert_eq!(lane.points[1].shape, CurveShape::SCurve);

    // Replacing the points: the ones that keep their ID keep their identity.
    let lane_id = lane.id;
    let kept = lane.points[0];
    let replacement = vec![
        PointAt {
            id: Some(kept.id),
            bar: bar_id(&score, 1),
            offset: Rational::new(1, 4),
            value: 3.0,
            shape: CurveShape::Exponential,
        },
        at(&score, 3, Rational::ZERO, -60.0, CurveShape::Linear),
    ];
    let (score, _) = round_trip(
        &mut d,
        Op::SetAutomationPoints {
            lane: lane_id,
            points: replacement,
        },
    );
    let lane = lane_of(&score, target);
    assert_eq!(lane.id, lane_id);
    assert_eq!(lane.points.len(), 2);
    assert_eq!(lane.points[0].id, kept.id);
    assert_eq!((lane.points[0].bar, lane.points[0].value), (1, 3.0));
    assert_eq!(lane.points[1].value, -60.0);

    // Clearing all points leaves the lane.
    let (score, _) = round_trip(
        &mut d,
        Op::SetAutomationPoints {
            lane: lane_id,
            points: Vec::new(),
        },
    );
    assert!(lane_of(&score, target).points.is_empty());

    let (score, _) = round_trip(&mut d, Op::RemoveAutomationLane { lane: lane_id });
    assert!(score.automation.is_empty());
}

#[test]
fn a_new_lane_reports_the_ids_it_created() {
    let mut d = document();
    let track = d.score().tracks[1].id;
    let points = volume_points(d.score());
    d.apply(Op::AddAutomationLane {
        target: AutomationTarget::TrackPan(track),
        points: points
            .into_iter()
            .map(|p| PointAt { value: 0.5, ..p })
            .collect(),
    })
    .unwrap();
    let lane = &d.score().automation[0];
    let mut expected = vec![lane.id];
    expected.extend(lane.points.iter().map(|p| p.id));
    let mut created = d.created().to_vec();
    created.sort();
    expected.sort();
    assert_eq!(created, expected);
}

#[test]
fn invalid_lanes_are_refused_and_change_nothing() {
    let mut d = document();
    let score = d.score().clone();
    let track = score.tracks[0].id;
    let volume = AutomationTarget::TrackVolume(track);
    let pan = AutomationTarget::TrackPan(track);
    let point = |bar: Id, offset: Rational, value: f32| PointAt {
        id: None,
        bar,
        offset,
        value,
        shape: CurveShape::Linear,
    };
    let bar = bar_id(&score, 0);
    let missing = Id {
        origin: 77,
        counter: 7,
    };
    let refused = [
        // Out of range, not a number, wrong unit for the target.
        (volume, vec![point(bar, Rational::ZERO, 10.5)]),
        (volume, vec![point(bar, Rational::ZERO, -101.0)]),
        (volume, vec![point(bar, Rational::ZERO, f32::NAN)]),
        (pan, vec![point(bar, Rational::ZERO, 1.5)]),
        // Before the bar; in a bar that isn't there.
        (volume, vec![point(bar, Rational::new(-1, 8), 0.0)]),
        (volume, vec![point(missing, Rational::ZERO, 0.0)]),
    ];
    for (target, points) in refused {
        assert!(
            d.apply(Op::AddAutomationLane { target, points }).is_err(),
            "{target:?}"
        );
        assert!(!d.can_undo());
        assert_eq!(d.score(), &score);
    }
    // A track that doesn't exist.
    assert!(matches!(
        d.apply(Op::AddAutomationLane {
            target: AutomationTarget::TrackVolume(missing),
            points: Vec::new()
        }),
        Err(Error::NotFound("track", _))
    ));
    // One lane per target.
    d.apply(Op::AddAutomationLane {
        target: volume,
        points: Vec::new(),
    })
    .unwrap();
    assert!(matches!(
        d.apply(Op::AddAutomationLane {
            target: volume,
            points: Vec::new()
        }),
        Err(Error::AlreadyExists("automation lane", _))
    ));
    let lane = d.score().automation[0].id;
    // The same ID twice, and a lane that doesn't exist.
    let twice = PointAt {
        id: Some(missing),
        ..point(bar, Rational::ZERO, 0.0)
    };
    assert!(
        d.apply(Op::SetAutomationPoints {
            lane,
            points: vec![twice, twice]
        })
        .is_err()
    );
    assert!(matches!(
        d.apply(Op::RemoveAutomationLane { lane: missing }),
        Err(Error::NotFound("automation lane", _))
    ));
    // The master volume has no track to look for.
    d.apply(Op::AddAutomationLane {
        target: AutomationTarget::MasterVolume,
        points: vec![point(bar, Rational::ZERO, 6.0)],
    })
    .unwrap();
}

#[test]
fn removing_a_track_hides_its_lanes_and_undo_brings_them_back() {
    let mut d = document();
    let track = d.score().tracks[0].id;
    let other = d.score().tracks[1].id;
    let points = volume_points(d.score());
    d.apply(Op::AddAutomationLane {
        target: AutomationTarget::TrackVolume(track),
        points: points.clone(),
    })
    .unwrap();
    d.apply(Op::AddAutomationLane {
        target: AutomationTarget::TrackPan(other),
        points: points
            .iter()
            .map(|p| PointAt { value: 0.0, ..*p })
            .collect(),
    })
    .unwrap();
    d.apply(Op::AddAutomationLane {
        target: AutomationTarget::MasterVolume,
        points: Vec::new(),
    })
    .unwrap();
    let before = d.score().clone();
    assert_eq!(before.automation.len(), 3);

    d.take_changes();
    d.apply(Op::RemoveTrack { track }).unwrap();
    let changes = d.take_changes();
    assert!(changes.contains(&Change::Automation));
    let score = d.score();
    assert_eq!(score.automation.len(), 2);
    assert!(
        score
            .automation
            .iter()
            .all(|lane| lane.target.track() != Some(track))
    );
    assert_read_model_is_current(&d);
    // A snapshot keeps the hidden lane too.
    let reopened = Document::open(&d.snapshot().unwrap()).unwrap();
    assert_eq!(reopened.score(), d.score());

    assert!(d.undo().unwrap());
    assert_eq!(d.score(), &before);
    assert_read_model_is_current(&d);
}

#[test]
fn bar_operations_move_hide_and_restore_points() {
    let mut d = document();
    let track = d.score().tracks[0].id;
    let target = AutomationTarget::TrackVolume(track);
    let points = volume_points(d.score());
    d.apply(Op::AddAutomationLane { target, points }).unwrap();
    let before = d.score().clone();
    let bars = |score: &Score| -> Vec<usize> {
        lane_of(score, target)
            .points
            .iter()
            .map(|p| p.bar)
            .collect()
    };
    assert_eq!(bars(&before), [0, 0, 2]);

    // A bar inserted in front: the points follow their bars.
    d.apply(Op::InsertMasterBar {
        before: Some(bar_id(&before, 0)),
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
    })
    .unwrap();
    assert_eq!(bars(d.score()), [1, 1, 3]);
    assert_read_model_is_current(&d);
    assert!(d.undo().unwrap());
    assert_eq!(d.score(), &before);

    // A deleted bar takes its points out of sight; undo brings them back.
    d.apply(Op::DeleteMasterBar {
        bar: bar_id(&before, 2),
    })
    .unwrap();
    assert_eq!(bars(d.score()), [0, 0]);
    assert_read_model_is_current(&d);
    // Changing the lane meanwhile does not lose the hidden point.
    let lane = lane_of(d.score(), target);
    let kept: Vec<PointAt> = lane
        .points
        .iter()
        .take(1)
        .map(|p| PointAt {
            id: Some(p.id),
            bar: bar_id(&before, p.bar),
            offset: p.offset,
            value: -3.0,
            shape: p.shape,
        })
        .collect();
    let lane_id = lane.id;
    d.apply(Op::SetAutomationPoints {
        lane: lane_id,
        points: kept,
    })
    .unwrap();
    assert_eq!(bars(d.score()), [0]);
    assert!(d.undo().unwrap());
    assert!(d.undo().unwrap());
    assert_eq!(d.score(), &before);
    // And without the undo: the bar comes back by itself.
    d.apply(Op::DeleteMasterBar {
        bar: bar_id(&before, 2),
    })
    .unwrap();
    d.apply(Op::SetAutomationPoints {
        lane: lane_id,
        points: Vec::new(),
    })
    .unwrap();
    assert!(lane_of(d.score(), target).points.is_empty());
    // Undoing the replacement puts the stored lane back exactly, hidden point included.
    assert!(d.undo().unwrap());
    assert_eq!(bars(d.score()), [0, 0]);
    assert!(d.undo().unwrap());
    assert_eq!(bars(d.score()), [0, 0, 2]);
}

#[test]
fn lanes_survive_snapshots_and_come_with_a_score() {
    let mut d = document();
    let track = d.score().tracks[0].id;
    let points = volume_points(d.score());
    d.apply(Op::AddAutomationLane {
        target: AutomationTarget::TrackVolume(track),
        points,
    })
    .unwrap();
    d.apply(Op::AddAutomationLane {
        target: AutomationTarget::MasterVolume,
        points: vec![at(d.score(), 1, Rational::ZERO, -2.0, CurveShape::Step)],
    })
    .unwrap();
    let reopened = Document::open(&d.snapshot().unwrap()).unwrap();
    assert_eq!(reopened.score(), d.score());
    assert_read_model_is_current(&reopened);
    // A document made from a score that has lanes keeps them, with the same IDs.
    let again = Document::from_score(d.score().clone()).unwrap();
    assert_eq!(again.score().automation, d.score().automation);
    // A score with a lane that can't be stored is refused.
    let mut broken = d.score().clone();
    broken.automation[0].points[0].value = 99.0;
    assert!(Document::from_score(broken).is_err());
    let mut broken = d.score().clone();
    broken.automation[0].points[0].bar = 99;
    assert!(Document::from_score(broken).is_err());
    let mut broken = d.score().clone();
    let mut twin = broken.automation[0].clone();
    twin.id.counter += 1000;
    broken.automation.push(twin);
    assert!(Document::from_score(broken).is_err());
}

#[test]
fn lanes_added_at_the_same_time_converge() {
    let mut a = document();
    let mut b = replica(&a);
    let track = a.score().tracks[0].id;
    let other = a.score().tracks[1].id;
    let points = volume_points(a.score());
    a.apply(Op::AddAutomationLane {
        target: AutomationTarget::TrackVolume(track),
        points: points.clone(),
    })
    .unwrap();
    b.apply(Op::AddAutomationLane {
        target: AutomationTarget::TrackVolume(other),
        points: points.clone(),
    })
    .unwrap();
    sync(&mut a, &mut b);
    assert_eq!(a.score().automation.len(), 2);
    assert_eq!(a.score(), b.score());
    assert_read_model_is_current(&a);
    assert_read_model_is_current(&b);

    // The same target at the same time: both lanes are in the store, one is shown, the same
    // on both.
    a.apply(Op::AddAutomationLane {
        target: AutomationTarget::MasterVolume,
        points: Vec::new(),
    })
    .unwrap();
    b.apply(Op::AddAutomationLane {
        target: AutomationTarget::MasterVolume,
        points: points
            .iter()
            .map(|p| PointAt { value: 0.0, ..*p })
            .collect(),
    })
    .unwrap();
    sync(&mut a, &mut b);
    assert_eq!(a.score().automation.len(), 3);
    assert_eq!(a.score(), b.score());
    assert_read_model_is_current(&a);

    // Two edits of the same lane: one wins, on both.
    let lane = a.score().automation[0].id;
    a.apply(Op::SetAutomationPoints {
        lane,
        points: vec![at(a.score(), 0, Rational::ZERO, -1.0, CurveShape::Linear)],
    })
    .unwrap();
    b.apply(Op::SetAutomationPoints {
        lane,
        points: vec![at(b.score(), 1, Rational::ZERO, -2.0, CurveShape::Linear)],
    })
    .unwrap();
    sync(&mut a, &mut b);
    assert_eq!(a.score(), b.score());
    assert_eq!(a.score().automation[0].points.len(), 1);
}

#[test]
fn undo_only_takes_back_the_own_automation() {
    let a = document();
    let b = replica(&a);
    let (mut a, mut b) = (a, b);
    let track = a.score().tracks[0].id;
    a.apply(Op::AddAutomationLane {
        target: AutomationTarget::TrackVolume(track),
        points: Vec::new(),
    })
    .unwrap();
    sync(&mut a, &mut b);
    let lane = b.score().automation[0].id;
    // The other replica removes the lane; our undo of "add" then finds nothing and is skipped.
    b.apply(Op::RemoveAutomationLane { lane }).unwrap();
    sync(&mut a, &mut b);
    assert!(a.score().automation.is_empty());
    a.undo().unwrap();
    assert!(a.score().automation.is_empty());
    assert_read_model_is_current(&a);
}
