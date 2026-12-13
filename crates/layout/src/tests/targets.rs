// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where an empty bar's cursor goes: `BarTarget::start` (issue #560).

use super::*;

/// A score of `bars` 4/4 master bars with one fretted track whose bars are all empty, except
/// that bar `filled` (if any) holds one quarter note.
fn one_track(bars: usize, filled: Option<usize>) -> Score {
    let mut ids = IdGen::default();
    let master_bars = (0..bars).map(|_| master_bar(&mut ids, ts(4, 4))).collect();
    let content = (0..bars)
        .map(|b| {
            let beats = if filled == Some(b) {
                vec![beat(&mut ids, NoteValue::Quarter, &[fretted(2, 3)])]
            } else {
                Vec::new()
            };
            bar(beats)
        })
        .collect();
    Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, content)],
        ..Score::default()
    }
}

#[test]
fn an_empty_first_bar_starts_where_its_first_beat_goes() {
    let empty = all_columns(&one_track(2, None));
    let filled = all_columns(&one_track(2, Some(0)));
    let start = empty.column(0).unwrap().bars[0].start;
    let first = filled.column(0).unwrap().beats[0].x;
    assert_eq!(
        start, first,
        "an empty bar's cursor is where its first note appears"
    );
    // It is behind the clef, key and time signature, not at the column's left edge.
    assert!(start > 4.0, "{start}");
}

#[test]
fn a_bar_that_opens_a_later_column_starts_at_its_first_beat_too() {
    let empty = all_columns(&one_track(2, None));
    let filled = all_columns(&one_track(2, Some(1)));
    let start = empty.column(1).unwrap().bars[0].start;
    assert_eq!(start, filled.column(1).unwrap().beats[0].x);
    // The first column carries the header, the second does not.
    assert!(start < empty.column(0).unwrap().bars[0].start);
}

#[test]
fn empty_first_bars_of_several_tracks_start_at_the_same_x_as_the_notes_of_another() {
    let mut ids = IdGen::default();
    let master_bars = vec![master_bar(&mut ids, ts(4, 4))];
    let played = bar(vec![beat(&mut ids, NoteValue::Quarter, &[fretted(0, 5)])]);
    let tracks = vec![
        track(&mut ids, InstrumentKind::Fretted, vec![bar(Vec::new())]),
        track(&mut ids, InstrumentKind::Fretted, vec![played]),
        track(&mut ids, InstrumentKind::Fretted, vec![bar(Vec::new())]),
    ];
    let score = Score {
        master_bars,
        tracks,
        ..Score::default()
    };
    let column = all_columns(&score).column(0).unwrap().clone();
    let played_x = column.beats[0].x;
    assert_eq!(column.bars.len(), 3);
    for bar in &column.bars {
        assert_eq!(bar.start, played_x, "staff {}", bar.staff);
    }
}

#[test]
fn an_empty_voice_next_to_a_voice_with_beats_starts_at_the_first_beat() {
    let mut score = one_track(1, Some(0));
    score.tracks[0].staves[0].bars[0].voices.push(Voice {
        slot: 1,
        beats: Vec::new(),
    });
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    assert_eq!(column.bars[0].start, column.beats[0].x);
}

#[test]
fn an_empty_local_bar_starts_where_its_first_beat_goes() {
    // Two 3/4 master bars; the guitar plays four 3/8 local bars over them. Local bar 2
    // starts in the middle of the first column, with its own time signature in front.
    let build = |filled: bool| {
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
            .map(|k| {
                let beats = if k == 1 && !filled {
                    Vec::new()
                } else {
                    (0..3)
                        .map(|i| beat(&mut ids, NoteValue::Eighth, &[fretted(2, i)]))
                        .collect()
                };
                LocalBar {
                    id: ids.next_id(),
                    time_signature: ts(3, 8),
                    bar: bar(beats),
                }
            })
            .collect();
        guitar.staves[0].regions.push(MeterRegion {
            id: ids.next_id(),
            first_bar: master_bars[0].id,
            last_bar: master_bars[1].id,
            bars: local_bars,
        });
        Score {
            master_bars,
            tracks: vec![guitar, track(&mut ids, InstrumentKind::Drums, drum_bars)],
            ..Score::default()
        }
    };
    let empty = all_columns(&build(false));
    let filled = all_columns(&build(true));
    let empty = empty.column(0).unwrap();
    let filled = filled.column(0).unwrap();
    let locals: Vec<_> = empty.bars.iter().filter(|b| b.local).collect();
    assert_eq!(locals.len(), 2);
    // The guitar's second local bar: its first beat is the fourth beat of the guitar's staff.
    // The empty bar has no shapes to measure, so its start is an estimate of that beat's x.
    let first_beat = filled
        .beats
        .iter()
        .filter(|b| b.staff == 0)
        .nth(3)
        .unwrap()
        .x;
    assert!(
        (locals[1].start - first_beat).abs() < 0.3,
        "{} vs {first_beat}",
        locals[1].start
    );
    // It is right of the local bar's time signature, and of the bar line before it.
    let digits_right = filled
        .display
        .glyphs
        .iter()
        .filter(|g| {
            (g.glyph.0 as usize) >= crate::glyphs::Smufl::TimeSig0 as usize
                && (g.glyph.0 as usize) <= crate::glyphs::Smufl::TimeSig9 as usize
        })
        .map(|g| g.x + g.glyph.width() * g.size)
        .fold(0.0, f32::max);
    assert!(
        locals[1].start > digits_right,
        "{} vs {digits_right}",
        locals[1].start
    );
    // The first local bar opens the column, so it starts at the column's first beat.
    assert_eq!(locals[0].start, filled.beats[0].x);
    assert!(locals[1].start > locals[0].start);
}
