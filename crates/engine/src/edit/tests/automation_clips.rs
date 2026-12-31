// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of automation in clips, sections and pastes.

use super::*;

/// `(bar, offset numerator, offset denominator, value, shape)`.
type Pt = (usize, i64, i64, f32, model::CurveShape);

/// Puts the points of a lane through the engine API: a track's volume or pan, or the master.
fn lane(engine: &mut Engine, target: &str, track: Option<usize>, points: &[Pt]) {
    let points: Vec<_> = points
        .iter()
        .map(|&(bar, n, d, value, shape)| {
            serde_json::json!({"bar": bar, "offset": [n, d], "value": value, "shape": shape.name()})
        })
        .collect();
    let mut request = serde_json::json!({"op": "put", "target": target, "points": points});
    if let Some(track) = track {
        request["track"] = serde_json::json!(score(engine).tracks[track].id.to_string());
    }
    engine.automation_set(&request.to_string()).unwrap();
}

/// The points of a target's lane as `(bar, offset, value, shape)`, in order.
fn points_of(
    engine: &Engine,
    target: model::AutomationTarget,
) -> Vec<(usize, Rational, f32, model::CurveShape)> {
    score(engine)
        .automation
        .iter()
        .find(|l| l.target == target)
        .map(|l| {
            l.points
                .iter()
                .map(|p| (p.bar, p.offset, p.value, p.shape))
                .collect()
        })
        .unwrap_or_default()
}

fn volume(engine: &Engine, track: usize) -> model::AutomationTarget {
    model::AutomationTarget::TrackVolume(score(engine).tracks[track].id)
}

fn pan(engine: &Engine, track: usize) -> model::AutomationTarget {
    model::AutomationTarget::TrackPan(score(engine).tracks[track].id)
}

use model::CurveShape::{Linear, SCurve, Step};

use super::copy_paste::copy;
use super::paste_special::{options, paste_with};

fn q(n: i64, d: i64) -> Rational {
    Rational::new(n, d)
}

/// The demo song with points in bars 8 to 11 on guitar 1's volume, guitar 2's pan and the
/// master volume, and one on bass (track 2) that a copy of tracks 0 and 1 must not take.
fn automated() -> Engine {
    let mut engine = engine();
    lane(
        &mut engine,
        "trackVolume",
        Some(0),
        &[
            (2, 0, 1, 0.0, Step),
            (8, 0, 1, -6.0, Linear),
            (9, 1, 4, -12.0, SCurve),
            (12, 0, 1, 0.0, Linear),
        ],
    );
    lane(
        &mut engine,
        "trackPan",
        Some(1),
        &[(8, 0, 1, -1.0, Linear), (10, 0, 1, 1.0, Step)],
    );
    lane(
        &mut engine,
        "masterVolume",
        None,
        &[(9, 0, 1, -3.0, Linear)],
    );
    lane(
        &mut engine,
        "trackVolume",
        Some(2),
        &[(8, 0, 1, -9.0, Linear)],
    );
    engine
}

fn insert_at(engine: &mut Engine, bar_index: usize, options: PasteOptions) -> Outcome {
    let at = cursor(engine, 0, bar_index, 0, Some(0), 0);
    paste_with(engine, at, 1, options)
}

#[test]
fn a_whole_bar_clip_carries_the_points_of_its_tracks_and_the_master() {
    let mut engine = automated();
    let wanted = selection(&engine, &[0, 1], 8, 9, 15);
    copy(&mut engine, &wanted);
    let clip = engine.clipboard.as_ref().unwrap();
    assert_eq!(clip.automation.len(), 3, "{:?}", clip.automation);
    let find = |target| clip.automation.iter().find(|l| l.target == target).unwrap();
    use crate::edit::clipboard::ClipTarget::*;
    assert_eq!(
        find(TrackVolume).points,
        vec![(q(0, 1), -6.0, Linear), (q(1, 1) + q(1, 4), -12.0, SCurve)]
    );
    assert_eq!(find(TrackPan).staff, 1);
    assert_eq!(find(MasterVolume).points, vec![(q(1, 1), -3.0, Linear)]);
    // The text form carries them to another window.
    let text = clip.to_text();
    assert_eq!(
        crate::edit::clipboard::Clip::from_text(&text)
            .unwrap()
            .automation,
        clip.automation
    );
    // Part of a bar carries none.
    let mut part = selection(&engine, &[0], 8, 8, 15);
    part.whole_bars = false;
    part.start_beat = Some(beat_id(&engine, 0, 8, 0, 0));
    part.end_beat = Some(beat_id(&engine, 0, 8, 0, 1));
    copy(&mut engine, &part);
    assert!(engine.clipboard.as_ref().unwrap().automation.is_empty());
}

#[test]
fn inserting_whole_bars_pastes_the_points_and_pushes_the_rest_along_in_one_undo_step() {
    let mut engine = automated();
    let wanted = selection(&engine, &[0, 1], 8, 9, 15);
    copy(&mut engine, &wanted);
    let before = score(&engine).clone();
    let outcome = insert_at(&mut engine, 4, options());
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    // Guitar 1's volume: the old points moved by two bars, the new ones sit in bars 4 and 5.
    assert_eq!(
        points_of(&engine, volume(&engine, 0)),
        vec![
            (2, q(0, 1), 0.0, Step),
            (4, q(0, 1), -6.0, Linear),
            (5, q(1, 4), -12.0, SCurve),
            (10, q(0, 1), -6.0, Linear),
            (11, q(1, 4), -12.0, SCurve),
            (14, q(0, 1), 0.0, Linear),
        ]
    );
    assert_eq!(
        points_of(&engine, pan(&engine, 1)),
        vec![
            (4, q(0, 1), -1.0, Linear),
            (10, q(0, 1), -1.0, Linear),
            (12, q(0, 1), 1.0, Step)
        ]
    );
    assert_eq!(
        points_of(&engine, model::AutomationTarget::MasterVolume),
        vec![(5, q(0, 1), -3.0, Linear), (11, q(0, 1), -3.0, Linear)]
    );
    // The bass wasn't copied: only its point moved.
    assert_eq!(
        points_of(&engine, volume(&engine, 2)),
        vec![(10, q(0, 1), -9.0, Linear)]
    );
    assert_eq!(
        engine.document().score(),
        &engine.document().read_from_store().unwrap()
    );
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn overwriting_replaces_the_points_in_the_range_and_merging_keeps_them() {
    let mut engine = automated();
    let wanted = selection(&engine, &[0], 8, 9, 15);
    copy(&mut engine, &wanted);
    // Guitar 1's volume has points in bars 2, 8, 9, 12; paste over bars 9 and 10 of track 0.
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 9, 0, Some(0), 0);
    paste_with(&mut engine, at, 0, options());
    assert_eq!(
        points_of(&engine, volume(&engine, 0)),
        vec![
            (2, q(0, 1), 0.0, Step),
            (8, q(0, 1), -6.0, Linear),
            (9, q(0, 1), -6.0, Linear),
            (10, q(1, 4), -12.0, SCurve),
            (12, q(0, 1), 0.0, Linear),
        ]
    );
    // Lanes the clip doesn't carry (the pan of guitar 2, the master) stay.
    assert_eq!(
        points_of(&engine, model::AutomationTarget::MasterVolume).len(),
        1
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);

    // Merge keeps the point of bar 9 and adds the new ones.
    paste_with(&mut engine, at, 2, options());
    let merged = points_of(&engine, volume(&engine, 0));
    assert_eq!(merged.len(), 6, "{merged:?}");
    assert!(merged.contains(&(9, q(1, 4), -12.0, SCurve)));
    assert!(merged.contains(&(9, q(0, 1), -6.0, Linear)));
    assert!(merged.contains(&(10, q(1, 4), -12.0, SCurve)));
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}

#[test]
fn a_paste_into_other_tracks_maps_the_lanes_to_them() {
    let mut engine = automated();
    let wanted = selection(&engine, &[0], 8, 8, 15);
    copy(&mut engine, &wanted);
    // Fan out into guitar 2 and the bass: each gets its own volume lane.
    let chosen = vec![staff(&engine, 1), staff(&engine, 2)];
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            staves: chosen,
            ..options()
        },
    );
    assert_eq!(
        points_of(&engine, volume(&engine, 1)),
        vec![(4, q(0, 1), -6.0, Linear)]
    );
    // The bass had a lane: its point in bar 8 stays, the pasted one is added.
    assert_eq!(
        points_of(&engine, volume(&engine, 2)),
        vec![(4, q(0, 1), -6.0, Linear), (8, q(0, 1), -9.0, Linear)]
    );
    // Guitar 1 itself isn't a target: its lane is as before.
    assert_eq!(points_of(&engine, volume(&engine, 0)).len(), 4);
    // The clip's master lane is not part of this clip (the master point is in bar 9).
    assert_eq!(
        points_of(&engine, model::AutomationTarget::MasterVolume).len(),
        1
    );
    // A repeat lays the points out once per copy.
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    let at = cursor(&engine, 1, 4, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            repeat: 3,
            ..options()
        },
    );
    assert_eq!(
        points_of(&engine, volume(&engine, 1))
            .iter()
            .map(|p| p.0)
            .collect::<Vec<_>>(),
        vec![4, 5, 6]
    );
}

#[test]
fn paste_special_leaves_the_automation_alone() {
    let mut engine = automated();
    let wanted = selection(&engine, &[0], 8, 9, 15);
    copy(&mut engine, &wanted);
    // Its lanes and points; the revision counts the paste.
    let read = |engine: &Engine| {
        let mut read: serde_json::Value = serde_json::from_str(&engine.automation()).unwrap();
        read["revision"].take();
        read
    };
    let before = read(&engine);
    let at = cursor(&engine, 0, 4, 0, Some(0), 0);
    paste_with(
        &mut engine,
        at,
        0,
        PasteOptions {
            what: PasteWhat::Rhythm,
            ..options()
        },
    );
    assert_eq!(read(&engine), before);
}

#[test]
fn duplicating_a_section_copies_its_points_and_deleting_hides_them_until_undo() {
    let mut engine = automated();
    // Section "Verse" is bars 8 to 15 (the second section after "Intro" and "Odd part"?):
    // find it by its first bar.
    let verse = score(&engine)
        .sections
        .iter()
        .find(|s| s.first_bar == 8)
        .unwrap()
        .id;
    let before = score(&engine).clone();
    let at = cursor(&engine, 0, 0, 0, Some(0), 0);
    let mut duplicate = EditCommand::new(EditCode::SectionDuplicate, at);
    duplicate.section = Some(SectionTail {
        section: verse,
        before: None,
    });
    run(&mut engine, &duplicate);
    let bars = score(&engine).master_bars.len();
    let first = bars - 8;
    // The copy's points sit in the same bars of the copy; the originals are untouched.
    assert_eq!(
        points_of(&engine, volume(&engine, 0)),
        vec![
            (2, q(0, 1), 0.0, Step),
            (8, q(0, 1), -6.0, Linear),
            (9, q(1, 4), -12.0, SCurve),
            (12, q(0, 1), 0.0, Linear),
            (first, q(0, 1), -6.0, Linear),
            (first + 1, q(1, 4), -12.0, SCurve),
            (first + 4, q(0, 1), 0.0, Linear),
        ]
    );
    assert_eq!(
        points_of(&engine, model::AutomationTarget::MasterVolume),
        vec![
            (9, q(0, 1), -3.0, Linear),
            (first + 1, q(0, 1), -3.0, Linear)
        ]
    );
    assert_eq!(
        engine.document().score(),
        &engine.document().read_from_store().unwrap()
    );
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);

    // Moving the section moves its points with its bars.
    let mut moved = EditCommand::new(EditCode::SectionMove, at);
    moved.section = Some(SectionTail {
        section: verse,
        before: Some(bar(&engine, 24)),
    });
    run(&mut engine, &moved);
    let at_bars: Vec<usize> = points_of(&engine, volume(&engine, 0))
        .iter()
        .map(|p| p.0)
        .collect();
    assert_eq!(at_bars, vec![2, 16, 17, 20]);
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);

    // Deleting the section hides its points (ADR 0008): the lane keeps only the others, and
    // undo brings them back.
    let mut delete = EditCommand::new(EditCode::SectionDelete, at);
    delete.section = Some(SectionTail {
        section: verse,
        before: None,
    });
    run(&mut engine, &delete);
    assert_eq!(
        points_of(&engine, volume(&engine, 0)),
        vec![(2, q(0, 1), 0.0, Step)]
    );
    assert!(points_of(&engine, model::AutomationTarget::MasterVolume).is_empty());
    run(&mut engine, &EditCommand::new(EditCode::Undo, at));
    assert_eq!(score(&engine), &before);
}
