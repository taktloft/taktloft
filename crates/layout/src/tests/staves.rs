// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which staves are drawn, the grand staff and its brace.

use super::*;

/// Each track shows the notation chosen for it (issue #141); a grand staff is two staves.
#[test]
fn each_track_shows_its_own_notation() {
    let mut score = guitar_score(2);
    let guitar = score.tracks[0].clone();
    score.tracks = vec![guitar.clone(), guitar.clone(), guitar];
    score.tracks[1].notation = Notation::STANDARD_ONLY;
    score.tracks[2].notation = Notation::TAB_ONLY;
    let layout = all_columns(&score);
    let kinds: Vec<StaffKind> = layout.staves().iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [
            StaffKind::Standard,
            StaffKind::Tab,
            StaffKind::Standard,
            StaffKind::Tab
        ]
    );
    let models = layout.model_staves();
    assert_eq!((models[1].standard, models[1].tab), (Some(2), None));
    assert_eq!((models[2].standard, models[2].tab), (None, Some(3)));

    // Neither chosen: standard notation, as Guitar Pro does.
    score.tracks[0].notation = Notation {
        standard: false,
        tab: false,
    };
    let layout = all_columns(&score);
    assert_eq!(layout.staves()[0].kind, StaffKind::Standard);
    assert_eq!(layout.model_staves()[0].tab, None);

    // A piano on a grand staff: two five-line staves, whatever the choice says about tab.
    let mut ids = IdGen::default();
    let master_bars = vec![master_bar(&mut ids, ts(4, 4))];
    let mut piano = track(&mut ids, InstrumentKind::Pitched, vec![bar(Vec::new())]);
    let mut lower = piano.staves[0].clone();
    lower.id = ids.next_id();
    lower.bars[0].clef = Clef::Bass;
    piano.staves.push(lower);
    piano.notation = Notation::TAB_ONLY;
    let score = Score {
        master_bars,
        tracks: vec![piano],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let kinds: Vec<StaffKind> = layout.staves().iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [StaffKind::Standard, StaffKind::Standard]);
    assert!(layout.staves()[1].top > layout.staves()[0].bottom());
}

/// A piano's grand staff (issue #142): one brace in front of each system, and bar lines that
/// run from the top line of the upper staff to the bottom line of the lower one. A guitar
/// beside it keeps its own bar lines.
#[test]
fn a_grand_staff_has_a_brace_and_shared_bar_lines() {
    let mut ids = IdGen::default();
    let master_bars: Vec<MasterBar> = (0..12).map(|_| master_bar(&mut ids, ts(4, 4))).collect();
    let quarter = |ids: &mut IdGen, midi: u8| {
        bar((0..4)
            .map(|_| beat(ids, NoteValue::Quarter, &[NotePitch::Pitched { midi }]))
            .collect())
    };
    let upper: Vec<Bar> = (0..12).map(|_| quarter(&mut ids, 72)).collect();
    let mut piano = track(&mut ids, InstrumentKind::Pitched, upper);
    let mut lower = piano.staves[0].clone();
    lower.id = ids.next_id();
    lower.bars = (0..12)
        .map(|_| Bar {
            clef: Clef::Bass,
            ..quarter(&mut ids, 48)
        })
        .collect();
    piano.staves.push(lower);
    let guitar = guitar_score(12).tracks.remove(0);
    let score = Score {
        master_bars,
        tracks: vec![guitar, piano],
        ..Score::default()
    };
    let mut layout = all_columns(&score);
    let staves = layout.staves().to_vec();
    assert_eq!(
        staves.len(),
        4,
        "guitar standard and tab, piano upper and lower"
    );
    assert_eq!(layout.braces(), &[(2, 3)]);
    assert_eq!(
        staves.iter().map(|s| s.joined).collect::<Vec<_>>(),
        [false, false, true, false]
    );
    let (top, bottom) = (staves[2].top, staves[3].bottom());
    let bar_lines = |column: &crate::Column| -> Vec<(f32, f32)> {
        column
            .display
            .quads
            .iter()
            .filter(|q| q.color == color::BAR_LINE && q.x1 == q.x2 && q.x1 >= 0.0)
            .map(|q| (q.y1, q.y2))
            .collect()
    };
    for index in [0, 5, 11] {
        let lines = bar_lines(layout.column(index).unwrap());
        assert!(lines.contains(&(top, staves[3].top)), "{index}: {lines:?}");
        assert!(
            lines.contains(&(staves[3].top, bottom)),
            "{index}: {lines:?}"
        );
        assert!(lines.contains(&(staves[0].top, staves[0].bottom())));
    }
    // The brace: left of the first column, from the upper staff's top to the lower one's
    // bottom; no other column has one.
    let brace = |column: &crate::Column| -> Vec<crate::display::QuadItem> {
        column
            .display
            .quads
            .iter()
            .filter(|q| q.x1 < 0.0 || q.x2 < 0.0)
            .copied()
            .collect()
    };
    let first = brace(layout.column(0).unwrap());
    assert!(!first.is_empty());
    let low = first
        .iter()
        .map(|q| q.y1.min(q.y2))
        .fold(f32::MAX, f32::min);
    let high = first
        .iter()
        .map(|q| q.y1.max(q.y2))
        .fold(f32::MIN, f32::max);
    assert!((low - top).abs() < 1e-3 && (high - bottom).abs() < 1e-3);
    assert!(brace(layout.column(5).unwrap()).is_empty());

    // The page view: every later system starts with a brace too.
    layout.set_page(&score, 60.0);
    let systems = layout.systems().to_vec();
    assert!(systems.len() > 1);
    let firsts: Vec<usize> = systems.iter().skip(1).map(|s| s.first).collect();
    layout.ensure_start(&score, systems[1].first);
    let start = layout.start_column(firsts[0]).unwrap();
    assert!(!brace(start).is_empty());
    let opening: Vec<(f32, f32)> = bar_lines(start);
    assert!(opening.contains(&(top, staves[3].top)), "{opening:?}");
}

#[test]
fn hidden_tracks_get_no_staves() {
    let mut score = guitar_score(2);
    let mut second = score.tracks[0].clone();
    second.instrument.kind = InstrumentKind::Pitched;
    second.staves[0].tuning.clear();
    score.tracks.push(second);
    let all = Layout::new(&score, Options::default());
    assert_eq!(
        all.staves().len(),
        3,
        "guitar: standard and tab; second: standard"
    );

    let only = |tracks: Vec<usize>| Options {
        tracks: Some(tracks),
        ..Options::default()
    };
    let mut second_only = Layout::new(&score, only(vec![1]));
    assert_eq!(second_only.model_staves().len(), 1);
    assert_eq!(second_only.model_staves()[0].track, 1);
    assert_eq!(second_only.staves().len(), 1);
    assert_eq!(second_only.staves()[0].kind, StaffKind::Standard);
    assert!(second_only.height() < all.height());
    second_only.lay_out(&score, 0..2);
    let column = second_only.column(0).unwrap();
    assert!(!column.beats.is_empty());
    assert!(column.beats.iter().all(|b| b.staff == 0));

    // Tracks that don't exist are ignored; with none left, every track is shown.
    assert_eq!(Layout::new(&score, only(vec![0, 7])).staves().len(), 2);
    assert_eq!(Layout::new(&score, only(vec![7])).staves().len(), 3);
    assert_eq!(Layout::new(&score, only(vec![])).staves().len(), 3);
}

#[test]
fn a_short_track_gets_the_room_asked_for() {
    let mut score = guitar_score(2);
    score.tracks.push(score.tracks[0].clone());
    let plain = Layout::new(&score, Options::default());
    let gap = plain.staves()[2].top - plain.staves()[0].top;
    // Less than the tracks have already: nothing moves.
    let small = Layout::new(
        &score,
        Options {
            track_room: 4,
            ..Options::default()
        },
    );
    assert_eq!(small.staves(), plain.staves());
    assert_eq!(small.height(), plain.height());
    // More: every track is that tall, the second one starts lower, the staves of a track
    // keep their distance.
    let room = (gap + 10.0).ceil() as u16;
    let tall = Layout::new(
        &score,
        Options {
            track_room: room,
            ..Options::default()
        },
    );
    let moved = tall.staves()[2].top - plain.staves()[2].top;
    assert!(moved > 9.0, "{moved}");
    assert_eq!(
        tall.staves()[1].top - tall.staves()[0].top,
        plain.staves()[1].top - plain.staves()[0].top
    );
    assert!(tall.height() >= plain.height() + 2.0 * 9.0);
}
