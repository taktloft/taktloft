// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Meter regions and overfull bars.

use super::*;

#[test]
fn a_meter_region_lines_up_with_the_master_grid_by_time() {
    // Two bars of 3/4 for the drums; the guitar plays four bars of 3/8 over them.
    let mut ids = IdGen::default();
    let master_bars = vec![
        master_bar(&mut ids, ts(3, 4)),
        master_bar(&mut ids, ts(3, 4)),
    ];
    let drum_bars = (0..2)
        .map(|_| {
            bar((0..6)
                .map(|_| beat(&mut ids, NoteValue::Eighth, &[NotePitch::Drum { piece: 1 }]))
                .collect())
        })
        .collect();
    let mut guitar = track(
        &mut ids,
        InstrumentKind::Fretted,
        vec![bar(Vec::new()), bar(Vec::new())],
    );
    let local_bars = (0..4)
        .map(|_| LocalBar {
            id: ids.next_id(),
            time_signature: ts(3, 8),
            bar: bar((0..3)
                .map(|i| beat(&mut ids, NoteValue::Eighth, &[fretted(2, i)]))
                .collect()),
        })
        .collect();
    guitar.staves[0].regions.push(MeterRegion {
        id: ids.next_id(),
        first_bar: master_bars[0].id,
        last_bar: master_bars[1].id,
        bars: local_bars,
    });
    let score = Score {
        master_bars,
        tracks: vec![guitar, track(&mut ids, InstrumentKind::Drums, drum_bars)],
        ..Score::default()
    };
    assert!(score.region_problems(&score.tracks[0].staves[0]).is_empty());
    let layout = all_columns(&score);
    for index in 0..2 {
        let column = layout.column(index).unwrap();
        let guitar: Vec<f32> = column
            .beats
            .iter()
            .filter(|b| b.staff == 0)
            .map(|b| b.x)
            .collect();
        let drums: Vec<f32> = column
            .beats
            .iter()
            .filter(|b| b.staff == 1)
            .map(|b| b.x)
            .collect();
        assert_eq!(guitar, drums, "column {index}: every eighth at the same x");
        // Local bars 2 and 4 start in the middle of the master bars, at the fourth eighth.
        let region_lines: Vec<f32> = column
            .display
            .quads
            .iter()
            .filter(|q| q.color == color::REGION_BAR_LINE)
            .map(|q| q.x1)
            .collect();
        assert_eq!(region_lines.len(), 2, "standard and tab staff");
        assert!(region_lines[0] > drums[2] && region_lines[0] < drums[3]);
        assert_eq!(column.bars.iter().filter(|b| b.local).count(), 2);
    }
}

/// A region starting in the middle of the song shows its time signature there, with room for
/// it, although the master bars' time signature doesn't change.
#[test]
fn a_region_starting_later_gets_room_for_its_time_signature() {
    let mut ids = IdGen::default();
    let master_bars: Vec<MasterBar> = (0..3).map(|_| master_bar(&mut ids, ts(3, 4))).collect();
    let mut content = Vec::new();
    for _ in 0..3 {
        let beats = (0..3)
            .map(|i| beat(&mut ids, NoteValue::Quarter, &[fretted(1, i)]))
            .collect();
        content.push(bar(beats));
    }
    let mut guitar = track(&mut ids, InstrumentKind::Fretted, content);
    let local_bars = (0..4)
        .map(|_| LocalBar {
            id: ids.next_id(),
            time_signature: ts(3, 8),
            bar: bar((0..3)
                .map(|i| beat(&mut ids, NoteValue::Eighth, &[fretted(2, i)]))
                .collect()),
        })
        .collect();
    guitar.staves[0].regions.push(MeterRegion {
        id: ids.next_id(),
        first_bar: master_bars[1].id,
        last_bar: master_bars[2].id,
        bars: local_bars,
    });
    let score = Score {
        master_bars,
        tracks: vec![guitar],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let first = layout.column(1).unwrap();
    let digits: Vec<f32> = first
        .display
        .glyphs
        .iter()
        .filter(|g| {
            (g.glyph.0 as usize) >= crate::glyphs::Smufl::TimeSig0 as usize
                && (g.glyph.0 as usize) <= crate::glyphs::Smufl::TimeSig9 as usize
        })
        .map(|g| g.x + g.glyph.width() * g.size)
        .collect();
    let first_beat = first.beats.iter().map(|b| b.x0).fold(f32::MAX, f32::min);
    assert!(!digits.is_empty());
    assert!(
        digits.iter().all(|&right| right < first_beat),
        "{digits:?} vs {first_beat}"
    );
}

/// A region whose local bars don't add up to its master bars is drawn like an overfull bar
/// (plan §9, rule 4); one that fits isn't.
#[test]
fn a_region_that_does_not_fit_is_marked() {
    let build = |local: usize| {
        let mut ids = IdGen::default();
        let master_bars = vec![
            master_bar(&mut ids, ts(4, 4)),
            master_bar(&mut ids, ts(4, 4)),
        ];
        let mut guitar = track(
            &mut ids,
            InstrumentKind::Fretted,
            vec![bar(Vec::new()), bar(Vec::new())],
        );
        let bars = (0..local)
            .map(|_| LocalBar {
                id: ids.next_id(),
                time_signature: ts(4, 4),
                bar: bar(Vec::new()),
            })
            .collect();
        guitar.staves[0].regions.push(MeterRegion {
            id: ids.next_id(),
            first_bar: master_bars[0].id,
            last_bar: master_bars[1].id,
            bars,
        });
        Score {
            master_bars,
            tracks: vec![guitar],
            ..Score::default()
        }
    };
    let marked = |score: &Score| {
        let layout = all_columns(score);
        (0..2).any(|i| {
            layout
                .column(i)
                .unwrap()
                .display
                .quads
                .iter()
                .any(|q| q.color == color::ERROR)
        })
    };
    assert!(!marked(&build(2)));
    assert!(marked(&build(3)));
}

#[test]
fn an_overfull_bar_is_marked_and_keeps_its_beats() {
    let mut ids = IdGen::default();
    let master_bars = vec![
        master_bar(&mut ids, ts(4, 4)),
        master_bar(&mut ids, ts(4, 4)),
    ];
    let five = bar((0..5)
        .map(|i| beat(&mut ids, NoteValue::Quarter, &[fretted(1, i)]))
        .collect());
    let four = bar((0..4)
        .map(|i| beat(&mut ids, NoteValue::Quarter, &[fretted(1, i)]))
        .collect());
    let score = Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![five, four])],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let overfull = layout.column(0).unwrap();
    let normal = layout.column(1).unwrap();
    assert_eq!(overfull.beats.len(), 5);
    assert!(overfull.width > normal.width);
    assert!(
        overfull
            .display
            .quads
            .iter()
            .any(|q| q.color == color::ERROR)
    );
    assert!(!normal.display.quads.iter().any(|q| q.color == color::ERROR));
}
