// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::time::Instant;

use model::{
    Bar, Beat, Clef, DrumPiece, Duration, Dynamic, IdGen, Instrument, InstrumentKind, KeySignature,
    LocalBar, MasterBar, MeterRegion, Notation, Note, NoteEffects, NotePitch, NoteValue, Score,
    Staff, Track, TripletFeel, Tuplet, Voice,
};
use timing::TimeSignature;

use crate::display::{color, quad_kind};
use crate::glyphs::{Smufl, text_glyph};
use crate::{Layout, Options, StaffKind};

fn ts(numerator: u8, denominator: u8) -> TimeSignature {
    TimeSignature {
        numerator,
        denominator,
    }
}

fn duration(value: NoteValue) -> Duration {
    Duration {
        value,
        dots: 0,
        tuplet: None,
    }
}

fn beat(ids: &mut IdGen, value: NoteValue, pitches: &[NotePitch]) -> Beat {
    Beat {
        id: ids.next_id(),
        duration: duration(value),
        grace: None,
        dynamic: Dynamic::MF,
        stroke: None,
        marks: Default::default(),
        chord: None,
        lyrics: Vec::new(),
        notes: pitches
            .iter()
            .map(|&pitch| Note {
                id: ids.next_id(),
                pitch,
                tied: false,
                effects: NoteEffects::default(),
            })
            .collect(),
    }
}

fn fretted(string: u8, fret: u8) -> NotePitch {
    NotePitch::Fretted { string, fret }
}

fn bar(beats: Vec<Beat>) -> Bar {
    Bar {
        clef: Clef::Treble,
        voices: vec![Voice { slot: 0, beats }],
    }
}

fn master_bar(ids: &mut IdGen, time_signature: TimeSignature) -> MasterBar {
    MasterBar {
        id: ids.next_id(),
        time_signature,
        key_signature: KeySignature::default(),
        repeat_start: false,
        repeat_end: None,
        alternate_endings: 0,
        targets: Vec::new(),
        jumps: Vec::new(),
        triplet_feel: TripletFeel::None,
        double_bar: false,
        free_time: false,
    }
}

fn track(ids: &mut IdGen, kind: InstrumentKind, bars: Vec<Bar>) -> Track {
    let tuning = match kind {
        InstrumentKind::Fretted => vec![40, 45, 50, 55, 59, 64],
        _ => Vec::new(),
    };
    Track {
        drum_lanes: None,
        notation: Default::default(),
        id: ids.next_id(),
        name: String::new(),
        short_name: String::new(),
        color: [0, 0, 0],
        instrument: Instrument {
            kind,
            gp_type: String::new(),
            midi_program: 0,
            drum_pieces: vec![
                DrumPiece {
                    name: "Snare".into(),
                    staff_line: 3,
                    midi_note: 38,
                },
                DrumPiece {
                    name: "Hi-hat".into(),
                    staff_line: -1,
                    midi_note: 42,
                },
            ],
            pickup: None,
            gp_sound: model::GpSound::default(),
        },
        staves: vec![Staff {
            id: ids.next_id(),
            tuning,
            capo_fret: 0,
            bars,
            regions: Vec::new(),
            chords: Vec::new(),
        }],
    }
}

/// A guitar playing `per_bar` quarter notes in each of `bars` 4/4 bars.
fn guitar_score(bars: usize) -> Score {
    let mut ids = IdGen::default();
    let master_bars = (0..bars).map(|_| master_bar(&mut ids, ts(4, 4))).collect();
    let content = (0..bars)
        .map(|b| {
            bar((0..4)
                .map(|i| {
                    beat(
                        &mut ids,
                        NoteValue::Quarter,
                        &[fretted(i % 6, (b + i as usize) as u8)],
                    )
                })
                .collect())
        })
        .collect();
    Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, content)],
        ..Score::default()
    }
}

fn all_columns(score: &Score) -> Layout {
    let mut layout = Layout::new(score, Options::default());
    let count = layout.column_count();
    layout.lay_out(score, 0..count);
    layout
}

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
fn every_column_gets_a_width_items_and_targets() {
    let score = guitar_score(3);
    let layout = all_columns(&score);
    assert_eq!(layout.staves().len(), 2, "standard notation and tab");
    assert_eq!(layout.staves()[0].kind, StaffKind::Standard);
    assert_eq!(layout.staves()[1].kind, StaffKind::Tab);
    for index in 0..3 {
        let column = layout.column(index).unwrap();
        assert!(column.width > 8.0, "column {index}: {}", column.width);
        assert!(!column.display.glyphs.is_empty());
        assert_eq!(column.beats.len(), 4);
        assert_eq!(column.notes.len(), 4);
        // Beats from left to right, inside the column.
        for pair in column.beats.windows(2) {
            assert!(pair[0].x < pair[1].x);
        }
        let last = column.beats.last().unwrap();
        assert!(last.x1 < column.width);
        for note in &column.notes {
            assert!(!note.y_standard.is_nan() && !note.y_tab.is_nan());
        }
    }
    let offsets = layout.offsets();
    assert_eq!(offsets.len(), 4);
    assert!(offsets.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn staves_line_up_by_time() {
    let mut ids = IdGen::default();
    let master_bars = vec![master_bar(&mut ids, ts(4, 4))];
    let quarters = bar((0..4)
        .map(|i| beat(&mut ids, NoteValue::Quarter, &[fretted(0, i)]))
        .collect());
    let eighths = bar((0..8)
        .map(|_| beat(&mut ids, NoteValue::Eighth, &[NotePitch::Drum { piece: 0 }]))
        .collect());
    let score = Score {
        master_bars,
        tracks: vec![
            track(&mut ids, InstrumentKind::Fretted, vec![quarters]),
            track(&mut ids, InstrumentKind::Drums, vec![eighths]),
        ],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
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
    assert_eq!(guitar.len(), 4);
    assert_eq!(drums.len(), 8);
    for (k, x) in guitar.iter().enumerate() {
        assert_eq!(*x, drums[2 * k], "quarter {k} and eighth {}", 2 * k);
    }
}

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

#[test]
fn an_edit_lays_out_only_its_column_again() {
    let mut score = guitar_score(4);
    let mut layout = all_columns(&score);
    let before: Vec<_> = (0..4).map(|i| layout.column(i).unwrap().clone()).collect();
    let offsets_before = layout.offsets();

    // A two-digit fret makes the beat wider.
    let note = &mut score.tracks[0].staves[0].bars[1].voices[0].beats[0].notes[0];
    note.pitch = fretted(0, 12);
    let bar_id = score.master_bars[1].id;
    let changed = layout.relayout_bar(&score, bar_id);
    assert_eq!(changed, vec![1]);
    assert_eq!(layout.column(0), Some(&before[0]));
    assert_eq!(layout.column(2), Some(&before[2]));
    assert_ne!(layout.column(1), Some(&before[1]));
    // The columns after it only move, by the change in width.
    let offsets = layout.offsets();
    let change = layout.column(1).unwrap().width - before[1].width;
    assert_eq!(offsets[1], offsets_before[1]);
    assert!((offsets[3] - offsets_before[3] - change).abs() < 1e-4);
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

#[test]
fn eighths_are_beamed_in_quarter_note_groups() {
    let mut ids = IdGen::default();
    let master_bars = vec![master_bar(&mut ids, ts(4, 4))];
    let eighths = bar((0..8)
        .map(|i| beat(&mut ids, NoteValue::Eighth, &[fretted(2, i)]))
        .collect());
    let score = Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![eighths])],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    let beams = column
        .display
        .quads
        .iter()
        .filter(|q| q.kind == quad_kind::BEAM)
        .count();
    assert_eq!(beams, 8, "four groups in standard notation and four in tab");
}

/// Every Guitar Pro file in `bench/corpus/` (private, git-ignored) lays out without a
/// non-finite coordinate. Prints the time it takes. Passes without a corpus.
#[test]
fn corpus_files_lay_out() {
    for path in corpus_files() {
        let bytes = std::fs::read(&path).unwrap();
        let score = io_gp::import(&bytes).unwrap().score;
        let started = Instant::now();
        let layout = all_columns(&score);
        let elapsed = started.elapsed();
        let mut glyphs = 0;
        let mut quads = 0;
        for index in 0..layout.column_count() {
            let column = layout.column(index).unwrap();
            assert!(column.width.is_finite() && column.width > 0.0);
            glyphs += column.display.glyphs.len();
            quads += column.display.quads.len();
            for glyph in &column.display.glyphs {
                assert!(glyph.x.is_finite() && glyph.y.is_finite());
            }
            for quad in &column.display.quads {
                assert!(quad.x1.is_finite() && quad.y1.is_finite() && quad.x2.is_finite());
            }
        }
        // File names are private: print sizes only.
        eprintln!(
            "corpus file of {} bytes: {} columns, {} glyphs, {} quads, laid out in {:.1} ms ({} build)",
            bytes.len(),
            layout.column_count(),
            glyphs,
            quads,
            elapsed.as_secs_f64() * 1000.0,
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            }
        );
    }
}

fn corpus_files() -> Vec<PathBuf> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/corpus");
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "gp"))
        .collect();
    files.sort();
    files
}

#[test]
fn items_are_sorted_into_staff_bands() {
    let score = guitar_score(2);
    let layout = all_columns(&score);
    let staves = layout.staves();
    for index in 0..2 {
        let column = layout.column(index).unwrap();
        assert_eq!(column.glyph_bands.len(), staves.len() + 1);
        assert_eq!(
            *column.glyph_bands.last().unwrap() as usize,
            column.display.glyphs.len()
        );
        assert_eq!(
            *column.quad_bands.last().unwrap() as usize,
            column.display.quads.len()
        );
        // Tab numbers are in the tab staff's band.
        let tab = staves
            .iter()
            .position(|s| s.kind == StaffKind::Tab)
            .unwrap();
        let range = column.glyph_bands[tab] as usize..column.glyph_bands[tab + 1] as usize;
        assert!(
            column.display.glyphs[range]
                .iter()
                .any(|g| g.color == color::TAB_NUMBER)
        );
    }
}

fn glyph_count(column: &crate::Column, glyph: impl Into<crate::glyphs::GlyphId>) -> usize {
    let glyph = glyph.into();
    column
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == glyph)
        .count()
}

#[test]
fn repeat_signs_endings_and_the_repeat_count() {
    let mut score = guitar_score(3);
    score.master_bars[0].repeat_start = true;
    score.master_bars[1].repeat_end = Some(3);
    score.master_bars[1].alternate_endings = 0b1;
    score.master_bars[2].alternate_endings = 0b10;
    let layout = all_columns(&score);
    let lanes = layout.system_lanes();
    let volta = lanes.volta.expect("a lane for the endings");
    assert!(lanes.direction.is_some(), "a lane for the repeat count");
    assert!(volta < layout.staves()[0].top);

    let dot = Smufl::RepeatDot;
    let (first, second, third) = (
        layout.column(0).unwrap(),
        layout.column(1).unwrap(),
        layout.column(2).unwrap(),
    );
    // Two dots per staff (standard notation and tab) for the start and the end sign.
    assert_eq!(glyph_count(first, dot), 4);
    assert_eq!(glyph_count(second, dot), 4);
    assert_eq!(glyph_count(third, dot), 0);
    let thick = |column: &crate::Column| {
        column
            .display
            .quads
            .iter()
            .filter(|q| (q.thickness - 0.5).abs() < 1e-4)
            .count()
    };
    assert_eq!(thick(first), 2, "start sign");
    assert_eq!(thick(second), 2, "end sign");
    assert_eq!(thick(third), 2, "final bar line");
    // The start sign comes after the time signature, before the first note.
    let first_beat = first.beats.iter().map(|b| b.x0).fold(f32::MAX, f32::min);
    let dots_x = first
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == dot.into())
        .map(|g| g.x)
        .fold(0.0, f32::max);
    assert!(dots_x < first_beat);
    // The repeat count, and the volta brackets with their labels.
    assert_eq!(glyph_count(second, text_glyph('\u{d7}')), 1);
    let volta_lines = |column: &crate::Column| {
        column
            .display
            .quads
            .iter()
            .filter(|q| q.y1 == volta && q.y2 == volta)
            .count()
    };
    assert_eq!(volta_lines(second), 1);
    assert_eq!(volta_lines(third), 1);
    // The labels "1." and "2.", next to a fret number with the same digit.
    assert_eq!(glyph_count(second, text_glyph('1')), 1 + 1);
    assert_eq!(glyph_count(third, text_glyph('2')), 1 + 1);
}

#[test]
fn a_tie_across_a_bar_line_is_drawn_half_in_each_column() {
    let mut score = guitar_score(2);
    // The last beat of bar 1 is tied to the first beat of bar 2 (same string and fret).
    let last = score.tracks[0].staves[0].bars[0].voices[0].beats[3].notes[0].pitch;
    let next = &mut score.tracks[0].staves[0].bars[1].voices[0].beats[0].notes[0];
    next.pitch = last;
    next.tied = true;
    let layout = all_columns(&score);
    let standard = layout.staves()[0];
    let (first, second) = (layout.column(0).unwrap(), layout.column(1).unwrap());
    let in_staff = |q: &&crate::display::QuadItem| {
        q.kind == quad_kind::LINE
            && q.y1 > standard.top - 3.0
            && q.y1 < standard.bottom() + 3.0
            && q.thickness < 0.25
            && q.y1 != q.y2
    };
    // The first half ends at the right edge, the second starts at the left edge, and they
    // meet at the same height.
    let end = first
        .display
        .quads
        .iter()
        .filter(in_staff)
        .max_by(|a, b| a.x2.total_cmp(&b.x2))
        .unwrap();
    assert!(
        (end.x2 - first.width).abs() < 1e-3,
        "{} vs {}",
        end.x2,
        first.width
    );
    let start = second
        .display
        .quads
        .iter()
        .filter(in_staff)
        .min_by(|a, b| a.x1.total_cmp(&b.x1))
        .unwrap();
    assert!(start.x1.abs() < 1e-3);
    assert!((start.y1 - end.y2).abs() < 1e-3);
    // In tab the tied note starts its bar, so it is shown in parentheses.
    assert_eq!(glyph_count(second, text_glyph('(')), 1);
}

#[test]
fn a_tied_note_inside_a_bar_is_left_out_of_the_tab() {
    let mut score = guitar_score(1);
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    beats[1].notes[0].pitch = beats[0].notes[0].pitch;
    beats[1].notes[0].tied = true;
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    let numbers = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.color == color::TAB_NUMBER || g.color == color::SECONDARY)
        .count();
    assert_eq!(numbers, 3, "four notes, one of them left out");
    assert_eq!(glyph_count(column, text_glyph('(')), 0);
}

#[test]
fn hammer_ons_and_pull_offs_are_marked_over_the_tab() {
    let mut score = guitar_score(1);
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    for (beat, fret) in beats.iter_mut().zip([5, 7, 5, 3]) {
        beat.notes[0].pitch = fretted(3, fret);
    }
    beats[0].notes[0].effects.hammer_pull = true;
    beats[1].notes[0].effects.hammer_pull = true;
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, text_glyph('H')), 1);
    assert_eq!(glyph_count(column, text_glyph('P')), 1);
}

#[test]
fn unbeamed_tuplets_get_a_bracket() {
    let mut ids = IdGen::default();
    let master_bars = vec![master_bar(&mut ids, ts(4, 4))];
    let triplet = Some(Tuplet {
        actual: 3,
        normal: 2,
    });
    let mut beats: Vec<Beat> = (0..3)
        .map(|i| beat(&mut ids, NoteValue::Quarter, &[fretted(2, i)]))
        .collect();
    for beat in &mut beats {
        beat.duration.tuplet = triplet;
    }
    beats.push(beat(&mut ids, NoteValue::Half, &[fretted(2, 5)]));
    let score = Score {
        master_bars,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![bar(beats)])],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    assert_eq!(
        glyph_count(column, Smufl::Tuplet3),
        2,
        "standard notation and tab"
    );
    // A horizontal bracket from the first triplet to the third, in two pieces around the
    // number, on each staff.
    let (x0, x2) = (column.beats[0].x, column.beats[2].x);
    let pieces = column
        .display
        .quads
        .iter()
        .filter(|q| q.y1 == q.y2 && (q.thickness - 0.12).abs() < 1e-4)
        .filter(|q| q.x1 < x0 || q.x2 > x2)
        .count();
    assert_eq!(pieces, 4);
}

#[test]
fn a_staff_gets_lanes_only_for_the_techniques_it_uses() {
    let plain = guitar_score(1);
    let mut muted = guitar_score(1);
    muted.tracks[0].staves[0].bars[0].voices[0].beats[0].notes[0]
        .effects
        .palm_mute = true;
    let plain = Layout::new(&plain, Options::default());
    let muted_layout = Layout::new(&muted, Options::default());
    let tab = 1;
    assert_eq!(plain.lanes()[tab], crate::Lanes::default());
    let lanes = muted_layout.lanes()[tab];
    let palm_mute = lanes.palm_mute.expect("a palm mute lane");
    assert!(lanes.let_ring.is_none() && lanes.bend.is_none());
    let staff = muted_layout.staves()[tab];
    assert!(palm_mute < staff.top);
    assert!(palm_mute > muted_layout.staves()[0].bottom());
    // The tab moves down to make room.
    assert!(staff.top > plain.staves()[tab].top);

    let mut layout = muted_layout;
    layout.lay_out(&muted, 0..1);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, text_glyph('M')), 1, "P.M.");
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

// ---- The page view ----------------------------------------------------------------------

fn paged(score: &Score, width: f32) -> Layout {
    let mut layout = Layout::new(score, Options::default());
    layout.set_page(score, width);
    layout
}

#[test]
fn systems_cover_every_bar_once_and_none_is_wider_than_the_view() {
    let score = guitar_score(40);
    let width = 120.0;
    let layout = paged(&score, width);
    let systems = layout.systems();
    assert!(systems.len() > 3, "{} systems", systems.len());
    assert_eq!(systems[0].first, 0);
    assert_eq!(systems.last().unwrap().end, 40);
    for pair in systems.windows(2) {
        assert_eq!(pair[0].end, pair[1].first);
    }
    for (k, system) in systems.iter().enumerate() {
        assert!(system.end > system.first);
        assert!(
            system.width <= width + 1e-3,
            "system {k} is {} wide",
            system.width
        );
        // The first system's first column has its own clef; the others get a start.
        assert_eq!(system.start_width == 0.0, k == 0);
        assert!(system.scale >= 1.0);
    }
}

#[test]
fn systems_are_justified_except_the_last_which_stretches_a_little() {
    let score = guitar_score(40);
    let width = 120.0;
    let layout = paged(&score, width);
    let systems = layout.systems();
    let (last, others) = systems.split_last().unwrap();
    for system in others {
        // Stretched to the full width, give or take the cap.
        assert!(
            (system.width - width).abs() < 0.01 || system.scale >= 1.99,
            "{system:?}"
        );
    }
    assert!(last.scale <= 1.3 + 1e-4, "{last:?}");
    // The offsets are consistent with the widths.
    let offsets = layout.offsets();
    assert_eq!(offsets.len(), 41);
    for system in systems {
        assert_eq!(offsets[system.first], system.start_width);
        assert!(
            offsets[system.first..system.end]
                .windows(2)
                .all(|w| w[0] < w[1])
        );
    }
}

#[test]
fn a_stretched_column_keeps_its_glyphs_and_widens_only_the_space_between_beats() {
    let score = guitar_score(40);
    let mut layout = paged(&score, 120.0);
    let (_, system) = layout.system_of(1).unwrap();
    assert!(system.scale > 1.0);
    layout.ensure_shown(&score, &[1]);
    let natural = layout.column(1).unwrap().clone();
    let shown = layout.shown_column(1).unwrap();
    assert_eq!(shown.display.glyphs.len(), natural.display.glyphs.len());
    assert_eq!(shown.fixed, natural.fixed);
    let expected = natural.fixed + (natural.width - natural.fixed) * system.scale;
    assert!((shown.width - expected).abs() < 1e-3);
    for (a, b) in natural.beats.iter().zip(&shown.beats) {
        let x = natural.fixed + (a.x - natural.fixed) * system.scale;
        assert!((b.x - x).abs() < 1e-3);
        // A note's head is as wide as before.
        assert!(((b.x1 - b.x0) - (a.x1 - a.x0)).abs() < 1e-3);
    }
    // A wide view fits everything in one system, stretched at most a little.
    let wide = paged(&score, 5000.0);
    assert!(wide.systems().len() == 1 || wide.systems().last().unwrap().scale <= 1.3 + 1e-4);
}

#[test]
fn a_system_starts_with_clefs_and_the_key_but_the_time_signature_only_where_it_changes() {
    let mut score = guitar_score(40);
    for bar in &mut score.master_bars[..20] {
        bar.key_signature.accidentals = 2;
    }
    let mut layout = paged(&score, 120.0);
    let systems = layout.systems().to_vec();
    assert!(systems.len() > 4);
    let mut keyed = 0;
    for system in &systems[1..] {
        layout.ensure_start(&score, system.first);
        let start = layout.start_column(system.first).unwrap();
        // A clef on the standard staff and the tab clef.
        assert_eq!(glyph_count(start, Smufl::GClef8vb), 1);
        assert_eq!(glyph_count(start, Smufl::SixStringTabClef), 1);
        assert_eq!(glyph_count(start, Smufl::TimeSig4), 0, "no time signature");
        assert!((start.width - system.start_width).abs() < 1e-4);
        // The key in force: sharps while the previous bar has them.
        let sharps = glyph_count(start, Smufl::AccidentalSharp);
        assert_eq!(sharps, if system.first <= 20 { 2 } else { 0 });
        keyed += sharps;
        // The column itself draws no clef: it follows the start.
        layout.ensure_shown(&score, &[system.first]);
        let first = layout.shown_column(system.first).unwrap();
        assert_eq!(glyph_count(first, Smufl::GClef8vb), 0);
        assert_eq!(glyph_count(first, Smufl::TimeSig4), 0);
    }
    assert!(keyed > 0);
    // The song's first column has its clef, key and time signature itself.
    layout.ensure_shown(&score, &[0]);
    let first = layout.shown_column(0).unwrap();
    assert_eq!(glyph_count(first, Smufl::GClef8vb), 1);
    assert_eq!(
        glyph_count(first, Smufl::TimeSig4),
        4,
        "two staves, two digits"
    );
}

#[test]
fn an_ending_that_goes_on_in_the_next_system_continues_its_bracket() {
    let mut score = guitar_score(40);
    for bar in &mut score.master_bars[8..14] {
        bar.alternate_endings = 0b1;
    }
    let mut layout = paged(&score, 100.0);
    let y = layout.system_lanes().volta.unwrap();
    let mut continued = 0;
    for system in layout.systems().to_vec().iter().skip(1) {
        layout.ensure_start(&score, system.first);
        let start = layout.start_column(system.first).unwrap();
        let line = start.display.quads.iter().any(|q| {
            q.y1 == y && q.y2 == y && q.x1 == 0.0 && (q.x2 - system.start_width).abs() < 1e-3
        });
        let inside = (9..14).contains(&system.first);
        assert_eq!(line, inside, "system at bar {}", system.first);
        continued += usize::from(line);
    }
    assert!(continued > 0, "the test needs a break inside the ending");
}

#[test]
fn an_edit_breaks_again_from_its_system_and_agrees_with_a_fresh_break() {
    let mut score = guitar_score(60);
    let mut layout = paged(&score, 120.0);
    // Wide bars early on push bars into the next systems.
    let beats = &mut score.tracks[0].staves[0].bars[2].voices[0].beats;
    for (k, beat) in beats.iter_mut().enumerate() {
        beat.notes[0].pitch = fretted(k as u8, 12 + k as u8);
    }
    let bar_id = score.master_bars[2].id;
    let changed = layout.relayout_bar(&score, bar_id);
    let first = *changed.first().unwrap();
    let last = *changed.last().unwrap();
    let updated = layout.rebreak(&score, first..last + 1);
    assert!(!updated.is_empty());
    let fresh = paged(&score, 120.0);
    assert_eq!(layout.systems(), fresh.systems());
    assert_eq!(layout.offsets(), fresh.offsets());
}

fn first_beat(score: &mut Score) -> &mut Beat {
    &mut score.tracks[0].staves[0].bars[0].voices[0].beats[0]
}

#[test]
fn tremolo_picking_draws_slashes_on_the_standard_and_the_tab_stem() {
    let mut score = guitar_score(1);
    let plain = all_columns(&score);
    assert_eq!(glyph_count(plain.column(0).unwrap(), Smufl::Tremolo2), 0);
    first_beat(&mut score).marks.tremolo_picking = 2;
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    // One on the stem in standard notation, one on the tab's rhythm stem.
    assert_eq!(glyph_count(column, Smufl::Tremolo2), 2);
    assert_eq!(glyph_count(column, Smufl::Tremolo1), 0);
    let (standard, tab) = (layout.staves()[0], layout.staves()[1]);
    let slashes: Vec<_> = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == crate::glyphs::GlyphId::from(Smufl::Tremolo2))
        .collect();
    assert!(slashes[0].y > standard.top - 4.0 && slashes[0].y < standard.bottom() + 5.0);
    assert!(slashes[1].y > tab.bottom() && slashes[1].y < tab.bottom() + 4.5);
}

#[test]
fn tremolo_picking_goes_on_the_notes_side_of_a_beam() {
    let mut ids = IdGen::default();
    let master = vec![master_bar(&mut ids, ts(4, 4))];
    let mut beats: Vec<Beat> = (0..8)
        .map(|_| beat(&mut ids, NoteValue::Eighth, &[fretted(3, 5)]))
        .collect();
    beats[0].marks.tremolo_picking = 3;
    let score = Score {
        master_bars: master,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![bar(beats)])],
        ..Score::default()
    };
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    let slash = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == crate::glyphs::GlyphId::from(Smufl::Tremolo3))
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .expect("a slash glyph");
    let beam = column
        .display
        .quads
        .iter()
        .find(|q| q.kind == quad_kind::BEAM && q.color == color::INK)
        .expect("a beam");
    let staff = layout.staves()[0];
    // The tab's slash (below the staves) is the other one; this is the standard staff's.
    assert!(slash.y < staff.bottom() + 6.0);
    if beam.y1 > staff.middle() {
        assert!(slash.y < beam.y1, "above the beam of a down stem");
    } else {
        assert!(slash.y > beam.y1, "below the beam of an up stem");
    }
}

#[test]
fn trills_slaps_fades_and_the_whammy_bar_get_their_lanes() {
    let plain = Layout::new(&guitar_score(1), Options::default());
    let tab = 1;
    assert_eq!(plain.lanes()[tab], crate::Lanes::default());

    let mut score = guitar_score(1);
    first_beat(&mut score).notes[0].effects.trill = Some(3);
    first_beat(&mut score).marks.slap = Some(model::Slap::Pop);
    first_beat(&mut score).marks.fade = Some(model::Fade::In);
    score.tracks[0].staves[0].bars[0].voices[0].beats[1]
        .marks
        .whammy = Some(model::Bend {
        origin: (0.0, 0.0),
        middle1: (50.0, -100.0),
        middle2: (50.0, -100.0),
        destination: (100.0, 0.0),
    });
    let layout = all_columns(&score);
    let lanes = layout.lanes()[tab];
    let marks = lanes.marks.expect("a marks lane");
    let whammy = lanes.whammy.expect("a whammy lane");
    assert!(marks < whammy, "the text lanes lie above the whammy lane");
    assert!(marks < layout.staves()[tab].top);
    assert!(lanes.palm_mute.is_none() && lanes.bend.is_none());
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::OrnamentTrill), 1);
    assert_eq!(glyph_count(column, text_glyph('P')), 1, "pop");
    // The label "-full" is drawn below the curve's resting line.
    assert!(
        column
            .display
            .glyphs
            .iter()
            .any(|g| g.glyph == text_glyph('f') && g.y > whammy)
    );
}

#[test]
fn a_note_far_above_the_staff_moves_the_bar_number_up() {
    let plain = Layout::new(&guitar_score(1), Options::default());
    let mut high = guitar_score(1);
    first_beat(&mut high).notes[0].pitch = fretted(5, 24);
    let high = Layout::new(&high, Options::default());
    let (a, b) = (plain.staves()[0], high.staves()[0]);
    // The bar numbers keep clear of the ledger lines.
    assert!(high.system_lanes().bar_number - b.top < plain.system_lanes().bar_number - a.top);
    // Notes below the staff never take room away.
    let mut low = guitar_score(1);
    first_beat(&mut low).notes[0].pitch = fretted(0, 0);
    let low = Layout::new(&low, Options::default());
    assert!(low.staves()[1].top >= plain.staves()[1].top);
}

#[test]
fn reach_above_and_below_the_five_lines() {
    let mut ids = IdGen::default();
    let bar_of = |ids: &mut IdGen, pitch| bar(vec![beat(ids, NoteValue::Quarter, &[pitch])]);
    let tuning = [40, 45, 50, 55, 59, 64];
    // Written an octave up: open high E is E5, inside the staff.
    let inside = [bar_of(&mut ids, fretted(5, 0))];
    assert_eq!(
        crate::notation::pitch_reach(inside.iter(), &tuning, 0, true),
        (0.0, 0.0)
    );
    // Fret 24 on the high string: E7, far above the top line.
    let high = [bar_of(&mut ids, fretted(5, 24))];
    let (above, below) = crate::notation::pitch_reach(high.iter(), &tuning, 0, true);
    assert!(above >= 3.0 && below == 0.0, "{above} {below}");
    // The low E string, open: E3 written as E4, one ledger line below the staff.
    let low = [bar_of(&mut ids, fretted(0, 0))];
    let (above, below) = crate::notation::pitch_reach(low.iter(), &tuning, 0, true);
    assert!(above == 0.0 && below >= 0.5, "{above} {below}");
}

#[test]
fn labels_of_a_lane_never_overlap() {
    use crate::column::marks::spread;
    // Two labels 0.5 apart, each 2 wide: the second moves right of the first.
    let lefts = spread(&[10.0, 10.5, 30.0], &[2.0, 2.0, 2.0]);
    assert!(lefts[1] >= lefts[0] + 2.0);
    assert_eq!(lefts[2], 29.0, "a label with room stays centred");
    assert_eq!(spread(&[5.0], &[2.0]), vec![4.0]);
}

#[test]
fn a_section_name_is_cut_short_before_the_next_section() {
    use crate::column::fit_text;
    assert_eq!(fit_text("Intro", 1.5, 100.0), "Intro");
    let cut = fit_text("A very long section name", 1.5, 8.0);
    assert!(cut.ends_with("..") && cut.len() < 24);
    assert!(crate::glyphs::text_width(&cut) * 1.5 <= 8.0);
    assert_eq!(fit_text("Intro", 1.5, 0.1), "");
}

#[test]
fn a_bar_with_a_sign_and_a_jump_gets_a_second_row_of_directions() {
    let mut score = guitar_score(2);
    score.sections.push(model::Section {
        id: IdGen::default().next_id(),
        first_bar: 0,
        letter: String::new(),
        name: "Intro".into(),
        groove: None,
    });
    let plain = Layout::new(&score, Options::default());
    assert_eq!(plain.system_lanes().direction_rows, 0);
    score.master_bars[0]
        .targets
        .push(model::DirectionTarget::Segno);
    score.master_bars[0]
        .jumps
        .push(model::DirectionJump::DaCapo);
    let layout = Layout::new(&score, Options::default());
    assert_eq!(layout.system_lanes().direction_rows, 2);
    // A sign alone fits one row.
    score.master_bars[0].jumps.clear();
    let single = Layout::new(&score, Options::default());
    assert_eq!(single.system_lanes().direction_rows, 1);
    // The section name above the directions moves up by the second row.
    let section =
        |l: &Layout| l.system_lanes().section.unwrap() - l.system_lanes().direction.unwrap();
    assert!(section(&layout) < section(&single), "the lane is taller");
}

#[test]
fn bar_targets_say_which_voices_are_full() {
    let mut score = guitar_score(3);
    // Bar 1 has only three quarters; bar 2 gets a second voice with one half note.
    score.tracks[0].staves[0].bars[1].voices[0].beats.pop();
    let mut ids = IdGen::new(9);
    let half = beat(&mut ids, NoteValue::Half, &[fretted(0, 0)]);
    score.tracks[0].staves[0].bars[2].voices.push(model::Voice {
        slot: 1,
        beats: vec![half],
    });
    let layout = all_columns(&score);
    let full = |column: usize| layout.column(column).unwrap().bars[0].full;
    assert_eq!(full(0), 0b0001, "four quarters fill voice 0");
    assert_eq!(full(1), 0, "three quarters don't");
    assert_eq!(full(2), 0b0001, "a half note in voice 1 doesn't fill it");
}

#[test]
fn the_first_ending_mark_or_section_outdates_the_system_lanes() {
    let mut score = guitar_score(2);
    let layout = Layout::new(&score, Options::default());
    assert!(!layout.system_lanes_outdated(&score));
    score.master_bars[1].alternate_endings = 0b10;
    assert!(
        layout.system_lanes_outdated(&score),
        "the endings need their lane"
    );
    let layout = Layout::new(&score, Options::default());
    assert!(!layout.system_lanes_outdated(&score));
    // A second ending on another bar fits the lane that is there.
    score.master_bars[0].alternate_endings = 0b01;
    assert!(!layout.system_lanes_outdated(&score));
    score.master_bars[0]
        .targets
        .push(model::DirectionTarget::Segno);
    assert!(
        layout.system_lanes_outdated(&score),
        "a mark needs the direction lane"
    );
    let layout = Layout::new(&score, Options::default());
    // A jump on the same bar as the sign needs the second row.
    score.master_bars[0]
        .jumps
        .push(model::DirectionJump::DaCapo);
    assert!(layout.system_lanes_outdated(&score));
    // Removing everything again gives the room back.
    let layout = Layout::new(&score, Options::default());
    for bar in &mut score.master_bars {
        bar.alternate_endings = 0;
        bar.targets.clear();
        bar.jumps.clear();
    }
    assert!(layout.system_lanes_outdated(&score));
}

#[test]
fn a_staffs_first_palm_mute_needs_a_new_lane() {
    let mut score = guitar_score(2);
    let layout = Layout::new(&score, Options::default());
    let staff = score.tracks[0].staves[0].id;
    let bar = score.master_bars[1].id;
    assert!(!layout.bar_needs_new_lanes(&score, staff, bar));
    score.tracks[0].staves[0].bars[1].voices[0].beats[0].notes[0]
        .effects
        .palm_mute = true;
    assert!(layout.bar_needs_new_lanes(&score, staff, bar));
    // Once the layout has the lane, another palm mute fits it.
    let layout = Layout::new(&score, Options::default());
    score.tracks[0].staves[0].bars[0].voices[0].beats[0].notes[0]
        .effects
        .palm_mute = true;
    assert!(!layout.bar_needs_new_lanes(&score, staff, score.master_bars[0].id));
}

fn chord(ids: &mut IdGen, name: &str, frets: &[Option<u8>], show_diagram: bool) -> model::Chord {
    model::Chord {
        id: ids.next_id(),
        name: name.to_string(),
        diagram: model::ChordDiagram {
            first_fret: 1,
            frets: frets.to_vec(),
            fingers: Vec::new(),
            barres: Vec::new(),
        },
        show_diagram,
    }
}

const OPEN_C: [Option<u8>; 6] = [None, Some(3), Some(2), Some(0), Some(1), Some(0)];

#[test]
fn the_first_chord_gets_a_lane_and_a_diagram_is_drawn() {
    let mut score = guitar_score(2);
    let before = Layout::new(&score, Options::default());
    assert!(before.system_lanes().chord_name.is_none());
    assert!(before.system_lanes().chord_diagram.is_none());

    let mut ids = IdGen::new(7);
    let c = chord(&mut ids, "C", &OPEN_C, true);
    let id = c.id;
    score.tracks[0].staves[0].chords.push(c);
    // A chord that no beat uses needs no lane.
    assert!(!before.system_lanes_outdated(&score));
    score.tracks[0].staves[0].bars[0].voices[0].beats[0].chord = Some(id);
    assert!(
        before.system_lanes_outdated(&score),
        "the first chord needs its lane"
    );

    let mut layout = all_columns(&score);
    assert!(!layout.system_lanes_outdated(&score));
    let lanes = layout.system_lanes();
    assert!(
        lanes.chord_name.is_none(),
        "only diagrams: no name-only row"
    );
    let top = lanes.chord_diagram.expect("a lane for the diagram");
    assert!(top < lanes.bar_number, "above the bar numbers");
    assert!(
        layout.staves()[0].top > before.staves()[0].top,
        "the staves move down for it"
    );
    layout.lay_out(&score, 0..2);
    let column = layout.column(0).unwrap();
    // C is x32010: one x, two open strings, three pressed.
    assert_eq!(glyph_count(column, Smufl::FretboardX), 1);
    assert_eq!(glyph_count(column, Smufl::FretboardO), 2);
    assert_eq!(glyph_count(column, Smufl::FretboardFilledCircle), 3);
    // The name sits above the diagram.
    let name = column
        .display
        .glyphs
        .iter()
        .find(|g| g.glyph == text_glyph('C'))
        .expect("the name");
    assert!(name.y < top);
    // The second column has no chord.
    assert_eq!(
        glyph_count(layout.column(1).unwrap(), Smufl::FretboardFilledCircle),
        0
    );

    // Hiding the diagram leaves the name, in a lane of its own just above the staff.
    score.tracks[0].staves[0].chords[0].show_diagram = false;
    let mut layout = all_columns(&score);
    let lanes = layout.system_lanes();
    assert!(lanes.chord_diagram.is_none());
    assert!(lanes.chord_name.is_some());
    layout.lay_out(&score, 0..1);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::FretboardFilledCircle), 0);
    assert_eq!(glyph_count(column, text_glyph('C')), 1);

    // The stylesheet hides every diagram: names only.
    score.tracks[0].staves[0].chords[0].show_diagram = true;
    score
        .stylesheet
        .set_switch(model::Switch::HideChordDiagrams, true);
    let mut layout = all_columns(&score);
    assert!(layout.system_lanes().chord_diagram.is_none());
    layout.lay_out(&score, 0..1);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::FretboardFilledCircle), 0);
    assert_eq!(glyph_count(column, text_glyph('C')), 1);
}

/// How many items of a column are drawn in `role`.
fn items_in(column: &crate::Column, role: u8) -> usize {
    column
        .display
        .glyphs
        .iter()
        .filter(|g| g.color == role)
        .count()
        + column
            .display
            .quads
            .iter()
            .filter(|q| q.color == role)
            .count()
}

#[test]
fn the_stylesheet_hides_the_tab_rhythm_under_standard_notation() {
    let mut score = guitar_score(2);
    let layout = all_columns(&score);
    assert!(items_in(layout.column(0).unwrap(), color::TAB_RHYTHM) > 0);
    let height = layout.height();

    score
        .stylesheet
        .set_switch(model::Switch::HideTabRhythm, true);
    let layout = all_columns(&score);
    assert_eq!(items_in(layout.column(0).unwrap(), color::TAB_RHYTHM), 0);
    assert!(layout.height() < height, "no room kept below the tab");

    // Tab alone keeps its rhythm: it is the only one there is.
    score.tracks[0].notation = Notation::TAB_ONLY;
    let mut layout = Layout::new(&score, Options::default());
    layout.lay_out(&score, 0..2);
    assert!(items_in(layout.column(0).unwrap(), color::TAB_RHYTHM) > 0);
}

#[test]
fn the_stylesheet_switches_bar_numbers_off() {
    let mut score = guitar_score(2);
    let layout = all_columns(&score);
    assert_eq!(items_in(layout.column(1).unwrap(), color::BAR_NUMBER), 1);
    score
        .stylesheet
        .set_switch(model::Switch::BarNumbers, false);
    let layout = all_columns(&score);
    assert_eq!(items_in(layout.column(1).unwrap(), color::BAR_NUMBER), 0);
}

#[test]
fn a_barre_chord_up_the_neck_shows_its_first_fret_and_a_bar() {
    let mut score = guitar_score(1);
    let mut ids = IdGen::new(7);
    let mut f = chord(
        &mut ids,
        "F",
        &[Some(8), Some(10), Some(10), Some(9), Some(8), Some(8)],
        true,
    );
    f.diagram.first_fret = 8;
    f.diagram.barres = vec![8];
    let id = f.id;
    score.tracks[0].staves[0].chords.push(f);
    score.tracks[0].staves[0].bars[0].voices[0].beats[0].chord = Some(id);
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::FretboardFilledCircle), 6);
    // The number of the first fret is text, drawn next to the grid.
    assert_eq!(glyph_count(column, text_glyph('8')), 1);
    let above_staves = layout.staves()[0].top;
    let bars = column
        .display
        .quads
        .iter()
        .filter(|q| q.thickness == 0.7 && q.y1 < above_staves)
        .count();
    assert_eq!(bars, 1);
}

#[test]
fn only_a_shown_track_writes_its_chords() {
    let mut score = guitar_score(1);
    let second = score.tracks[0].clone();
    score.tracks.push(second);
    let mut ids = IdGen::new(7);
    let c = chord(&mut ids, "C", &OPEN_C, true);
    let id = c.id;
    score.tracks[1].staves[0].chords.push(c);
    score.tracks[1].staves[0].bars[0].voices[0].beats[0].chord = Some(id);
    let only = |track: usize| Options {
        tracks: Some(vec![track]),
    };
    assert!(
        Layout::new(&score, only(0))
            .system_lanes()
            .chord_diagram
            .is_none()
    );
    assert!(
        Layout::new(&score, only(1))
            .system_lanes()
            .chord_diagram
            .is_some()
    );
    // With both shown, the chords of the second track are written above its own staff, and
    // the first track gets no room for them.
    let both = Layout::new(&score, Options::default());
    assert!(both.system_lanes().chord_diagram.is_none());
    assert!(both.lanes().iter().all(|l| l.chord_name.is_none()));
    let drawn = both
        .lanes()
        .iter()
        .position(|l| l.chord_diagram.is_some())
        .expect("a lane above the second track");
    assert!(
        both.model_staves[1].standard == Some(drawn) || both.model_staves[1].tab == Some(drawn)
    );
}

#[test]
fn every_track_with_chords_writes_them_above_its_own_staff() {
    let mut score = guitar_score(2);
    let second = score.tracks[0].clone();
    score.tracks.push(second);
    let mut ids = IdGen::new(7);
    let plain = Layout::new(&score, Options::default());
    for (track, show_diagram) in [(0, true), (1, false)] {
        let c = chord(&mut ids, "C", &OPEN_C, show_diagram);
        let id = c.id;
        score.tracks[track].staves[0].chords.push(c);
        score.tracks[track].staves[0].bars[0].voices[0].beats[0].chord = Some(id);
    }
    let mut layout = all_columns(&score);
    assert!(!layout.system_lanes_outdated(&score));
    assert!(plain.system_lanes_outdated(&score));
    // The first track's diagram is in the system lanes, the second track's name in its own.
    let first_top = layout.system_lanes().chord_diagram.expect("first track");
    let drawn = layout.model_staves[1]
        .standard
        .unwrap_or_else(|| layout.model_staves[1].tab.unwrap());
    let second_name = layout.lanes()[drawn].chord_name.expect("second track");
    let second_staff = layout.staves()[drawn].top;
    assert!(first_top < layout.staves()[0].top);
    assert!(second_name < second_staff && second_name > layout.staves()[0].bottom());
    assert!(layout.lanes()[drawn].chord_diagram.is_none());
    // Both tracks' staves are pushed down by their own chord rows, and no further.
    assert!(layout.staves()[drawn].top - plain.staves()[drawn].top > 1.5);
    layout.lay_out(&score, 0..1);
    let column = layout.column(0).unwrap();
    // Two names (one with a diagram, one without), one diagram: C is x32010.
    assert_eq!(glyph_count(column, text_glyph('C')), 2);
    assert_eq!(glyph_count(column, Smufl::FretboardFilledCircle), 3);
    let ys: Vec<f32> = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.glyph == text_glyph('C'))
        .map(|g| g.y)
        .collect();
    assert!(ys.iter().any(|&y| y < layout.staves()[0].top));
    assert!(
        ys.iter()
            .any(|&y| y > layout.staves()[0].bottom() && y < second_staff)
    );

    // Without chords on the second track it takes no room.
    score.tracks[1].staves[0].bars[0].voices[0].beats[0].chord = None;
    let one = all_columns(&score);
    assert!(
        one.lanes()
            .iter()
            .all(|l| l.chord_name.is_none() && l.chord_diagram.is_none())
    );
    assert!(
        (one.staves()[drawn].top
            - one.staves()[0].top
            - (plain.staves()[drawn].top - plain.staves()[0].top))
            .abs()
            < 1e-3
    );
}

#[test]
fn fingering_adds_height_only_when_the_chord_has_it() {
    let mut score = guitar_score(1);
    let mut ids = IdGen::new(7);
    let mut c = chord(&mut ids, "C", &OPEN_C, true);
    let id = c.id;
    score.tracks[0].staves[0].bars[0].voices[0].beats[0].chord = Some(id);
    score.tracks[0].staves[0].chords.push(c.clone());
    let mut without = all_columns(&score);
    without.lay_out(&score, 0..1);
    let counts = |layout: &Layout| {
        ['1', '2', '3', 'T'].map(|c| glyph_count(layout.column(0).unwrap(), text_glyph(c)))
    };
    let before = counts(&without);
    let top_without = without.staves()[0].top;

    c.diagram.fingers = vec![
        None,
        Some(model::Finger::Ring),
        Some(model::Finger::Middle),
        None,
        Some(model::Finger::Index),
        Some(model::Finger::Thumb),
    ];
    score.tracks[0].staves[0].chords[0] = c;
    assert!(without.system_lanes_outdated(&score));
    let mut with = all_columns(&score);
    assert!(with.staves()[0].top > top_without + 1.0);
    assert!(!with.system_lanes_outdated(&score));
    // The diagram's top stays where it is relative to the name; the room grows below it.
    with.lay_out(&score, 0..1);
    // Each finger written once more (the thumb as T).
    let after = counts(&with);
    for k in 0..4 {
        assert_eq!(after[k], before[k] + 1, "finger {k}");
    }
    // Fingering of a chord whose diagram is hidden takes no room.
    score.tracks[0].staves[0].chords[0].show_diagram = false;
    let hidden = all_columns(&score);
    assert!(hidden.staves()[0].top < top_without);
}

#[test]
fn lyrics_get_lines_below_the_standard_staff_and_a_hyphen_between_syllables() {
    let mut score = guitar_score(2);
    let before = Layout::new(&score, Options::default());
    let staff = score.tracks[0].staves[0].id;
    let bar_id = score.master_bars[0].id;
    assert!(before.lanes()[0].lyrics.is_none());

    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    beats[0].lyrics = vec!["Hel-".to_string()];
    beats[1].lyrics = vec!["lo".to_string()];
    assert!(
        before.bar_needs_new_lanes(&score, staff, bar_id),
        "the first syllable needs its lane"
    );
    let layout = all_columns(&score);
    assert!(!layout.bar_needs_new_lanes(&score, staff, bar_id));
    // Standard notation above the tab: the lyrics go below the standard staff.
    let lanes = layout.lanes();
    assert_eq!(lanes[0].lyric_lines, 1);
    assert!(lanes[1].lyrics.is_none());
    let baseline = lanes[0].lyrics.expect("a lyric lane");
    assert!(baseline > layout.staves()[0].bottom());
    assert!(baseline < layout.staves()[1].top, "between the two staves");
    assert!(layout.staves()[1].top > before.staves()[1].top);
    // No lyrics in a plain staff's technique lanes.
    assert_eq!(lanes[1].techniques(), crate::Lanes::default());

    let column = layout.column(0).unwrap();
    let on_line = |g: &&crate::display::GlyphItem| (g.y - baseline).abs() < 0.01;
    let drawn: Vec<_> = column.display.glyphs.iter().filter(on_line).collect();
    assert_eq!(drawn.len(), 5, "Hel and lo");
    let hyphens: Vec<_> = column
        .display
        .quads
        .iter()
        .filter(|q| (q.y1 - (baseline - 0.35)).abs() < 0.01)
        .collect();
    assert_eq!(hyphens.len(), 1);
    // The hyphen lies between the two syllables: right of "Hel", left of "lo".
    let h = glyph_x(&drawn, 'H');
    let l = glyph_x(&drawn[3..], 'l');
    assert!(hyphens[0].x1 > h && hyphens[0].x2 < l);

    // A second line needs more room.
    score.tracks[0].staves[0].bars[0].voices[0].beats[2].lyrics =
        vec![String::new(), "x".to_string()];
    assert!(layout.bar_needs_new_lanes(&score, staff, bar_id));
    let layout = all_columns(&score);
    assert_eq!(layout.lanes()[0].lyric_lines, 2);

    // Without standard notation the lyrics sit below the tab.
    score.tracks[0].notation = Notation::TAB_ONLY;
    let layout = {
        let mut layout = Layout::new(&score, Options::default());
        layout.lay_out(&score, 0..1);
        layout
    };
    assert_eq!(layout.staves().len(), 1);
    let lyrics = layout.lanes()[0].lyrics.unwrap();
    assert!(lyrics > layout.staves()[0].bottom());
}

fn glyph_x(glyphs: &[&crate::display::GlyphItem], character: char) -> f32 {
    glyphs
        .iter()
        .find(|g| g.glyph == text_glyph(character))
        .expect("the character")
        .x
}

#[test]
fn a_melisma_extender_is_a_line_and_scores_without_lyrics_are_unchanged() {
    let mut score = guitar_score(1);
    let plain = all_columns(&score);
    let plain_height = plain.height();
    let beats = &mut score.tracks[0].staves[0].bars[0].voices[0].beats;
    beats[0].lyrics = vec!["la".to_string()];
    beats[1].lyrics = vec!["_".to_string()];
    let layout = all_columns(&score);
    assert!(layout.height() > plain_height);
    let baseline = layout.lanes()[0].lyrics.unwrap();
    let column = layout.column(0).unwrap();
    // "_" itself is not written; its line is.
    assert_eq!(glyph_count(column, text_glyph('_')), 0);
    assert!(
        column
            .display
            .quads
            .iter()
            .any(|q| (q.y1 - (baseline - 0.25)).abs() < 0.01 && q.x2 > q.x1)
    );
}

// ---- Dynamics ---------------------------------------------------------------------------

/// Sets the dynamics of the beats of bar `bar` of the first staff.
fn set_dynamics(score: &mut Score, bar: usize, dynamics: &[Dynamic]) {
    let beats = &mut score.tracks[0].staves[0].bars[bar].voices[0].beats;
    for (beat, &dynamic) in beats.iter_mut().zip(dynamics) {
        beat.dynamic = dynamic;
    }
}

#[test]
fn dynamics_are_drawn_under_the_standard_staff_where_they_change() {
    let plain = Layout::new(&guitar_score(2), Options::default());
    assert!(plain.lanes().iter().all(|l| l.dynamics.is_none()));

    let mut score = guitar_score(2);
    set_dynamics(
        &mut score,
        0,
        &[Dynamic::MF, Dynamic::F, Dynamic::F, Dynamic::P],
    );
    set_dynamics(
        &mut score,
        1,
        &[Dynamic::P, Dynamic::MF, Dynamic::MF, Dynamic::MF],
    );
    let layout = all_columns(&score);
    let (standard, tab) = (layout.staves()[0], layout.staves()[1]);
    let baseline = layout.lanes()[0].dynamics.expect("a dynamics lane");
    assert!(baseline > standard.bottom() + 2.0 && baseline < tab.top);
    assert!(
        layout.lanes()[1].dynamics.is_none(),
        "not under the tab too"
    );
    // The tab moves down only if the room below the standard staff isn't enough.
    assert!(tab.top >= plain.staves()[1].top);

    // Bar 1: f where it changes (the first mf isn't drawn), then p.
    let first = layout.column(0).unwrap();
    assert_eq!(glyph_count(first, Smufl::DynamicForte), 1);
    assert_eq!(glyph_count(first, Smufl::DynamicPiano), 1);
    assert_eq!(glyph_count(first, Smufl::DynamicMF), 0);
    let mark = first
        .display
        .glyphs
        .iter()
        .find(|g| g.glyph == Smufl::DynamicForte.into())
        .unwrap();
    assert_eq!(mark.y, baseline);
    // Bar 2: p goes on from bar 1, mf comes back once.
    let second = layout.column(1).unwrap();
    assert_eq!(glyph_count(second, Smufl::DynamicPiano), 0);
    assert_eq!(glyph_count(second, Smufl::DynamicMF), 1);
}

#[test]
fn rests_carry_no_dynamic() {
    let mut score = guitar_score(1);
    set_dynamics(
        &mut score,
        0,
        &[Dynamic::F, Dynamic::FF, Dynamic::F, Dynamic::F],
    );
    score.tracks[0].staves[0].bars[0].voices[0].beats[1]
        .notes
        .clear();
    let layout = all_columns(&score);
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::DynamicForte), 1);
    assert_eq!(glyph_count(column, Smufl::DynamicFF), 0);
}

#[test]
fn dynamics_go_under_the_tab_without_standard_notation_and_under_drums() {
    let mut score = guitar_score(1);
    set_dynamics(&mut score, 0, &[Dynamic::PP]);
    score.tracks[0].notation = Notation::TAB_ONLY;
    let mut tab_only = Layout::new(&score, Options::default());
    let tab = tab_only.staves()[0];
    assert_eq!(tab.kind, StaffKind::Tab);
    assert!(tab_only.lanes()[0].dynamics.expect("a dynamics lane") > tab.bottom());
    tab_only.lay_out(&score, 0..1);
    assert_eq!(
        glyph_count(tab_only.column(0).unwrap(), Smufl::DynamicPP),
        1
    );

    let mut ids = IdGen::default();
    let mut hits: Vec<Beat> = (0..4)
        .map(|_| {
            beat(
                &mut ids,
                NoteValue::Quarter,
                &[NotePitch::Drum { piece: 0 }],
            )
        })
        .collect();
    hits[2].dynamic = Dynamic::FFF;
    let drums = Score {
        master_bars: vec![master_bar(&mut ids, ts(4, 4))],
        tracks: vec![track(&mut ids, InstrumentKind::Drums, vec![bar(hits)])],
        ..Score::default()
    };
    let layout = all_columns(&drums);
    assert_eq!(layout.staves()[0].kind, StaffKind::Percussion);
    assert!(layout.lanes()[0].dynamics.expect("a dynamics lane") > layout.staves()[0].bottom());
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::DynamicFFF), 1);
    assert_eq!(
        glyph_count(column, Smufl::DynamicMF),
        1,
        "back to mf after it"
    );
}

#[test]
fn the_stylesheet_hides_dynamics_and_a_first_dynamic_needs_new_lanes() {
    let plain = guitar_score(1);
    let layout = Layout::new(&plain, Options::default());
    let mut score = plain.clone();
    set_dynamics(&mut score, 0, &[Dynamic::P]);
    let (staff, bar) = (score.tracks[0].staves[0].id, score.master_bars[0].id);
    assert!(layout.bar_needs_new_lanes(&score, staff, bar));

    score
        .stylesheet
        .set_switch(model::Switch::HideDynamics, true);
    let hidden = all_columns(&score);
    assert!(hidden.lanes().iter().all(|l| l.dynamics.is_none()));
    assert_eq!(
        glyph_count(hidden.column(0).unwrap(), Smufl::DynamicPiano),
        0
    );
    assert_eq!(
        hidden.staves(),
        Layout::new(&plain, Options::default()).staves()
    );
    let mut plain_hidden = plain;
    plain_hidden
        .stylesheet
        .set_switch(model::Switch::HideDynamics, true);
    let layout = Layout::new(&plain_hidden, Options::default());
    assert!(!layout.bar_needs_new_lanes(&score, staff, bar));
}

// ---- Hairpins -------------------------------------------------------------------------------

/// Gives beats `beats` of bar `bar` of the first staff a hairpin.
fn set_hairpin(
    score: &mut Score,
    bar: usize,
    beats: std::ops::Range<usize>,
    hairpin: Option<model::Hairpin>,
) {
    for beat in &mut score.tracks[0].staves[0].bars[bar].voices[0].beats[beats] {
        beat.marks.hairpin = hairpin;
    }
}

/// The hairpins' lines of a column (drawn 0.11 thick): pairs of (x1, half the opening at x1,
/// x2, half the opening at x2), from the two lines of each hairpin.
fn hairpin_parts(column: &crate::Column) -> Vec<(f32, f32, f32, f32)> {
    let lines: Vec<_> = column
        .display
        .quads
        .iter()
        .filter(|q| q.kind == quad_kind::LINE && (q.thickness - 0.11).abs() < 1e-4)
        .collect();
    assert_eq!(lines.len() % 2, 0, "two lines per hairpin");
    lines
        .chunks(2)
        .map(|pair| {
            let (upper, lower) = (pair[0], pair[1]);
            assert_eq!((upper.x1, upper.x2), (lower.x1, lower.x2));
            (
                upper.x1,
                (lower.y1 - upper.y1) / 2.0,
                upper.x2,
                (lower.y2 - upper.y2) / 2.0,
            )
        })
        .collect()
}

#[test]
fn a_crescendo_opens_from_its_first_beat_to_the_target_dynamic() {
    let mut score = guitar_score(1);
    set_hairpin(&mut score, 0, 0..2, Some(model::Hairpin::Crescendo));
    set_dynamics(
        &mut score,
        0,
        &[Dynamic::P, Dynamic::P, Dynamic::F, Dynamic::F],
    );
    let layout = all_columns(&score);
    let baseline = layout.lanes()[0].dynamics.expect("a dynamics lane");
    let column = layout.column(0).unwrap();
    let parts = hairpin_parts(column);
    assert_eq!(parts.len(), 1);
    let (x1, open1, x2, open2) = parts[0];
    assert!(
        open1.abs() < 1e-4 && (open2 - 0.45).abs() < 1e-4,
        "{parts:?}"
    );
    // It starts after the p under its first beat and stops before the f.
    let x_of = |glyph: Smufl| {
        column
            .display
            .glyphs
            .iter()
            .find(|g| g.glyph == glyph.into())
            .map(|g| g.x)
            .unwrap()
    };
    assert!(x1 > x_of(Smufl::DynamicPiano));
    assert!(x2 < x_of(Smufl::DynamicForte));
    let middle = column
        .display
        .quads
        .iter()
        .find(|q| (q.thickness - 0.11).abs() < 1e-4)
        .map(|q| q.y1)
        .unwrap();
    assert!((middle - (baseline - 0.45)).abs() < 1e-4);
}

#[test]
fn a_hairpin_over_a_bar_line_is_drawn_in_parts_that_meet() {
    let mut score = guitar_score(3);
    set_hairpin(&mut score, 0, 2..4, Some(model::Hairpin::Decrescendo));
    set_hairpin(&mut score, 1, 0..4, Some(model::Hairpin::Decrescendo));
    set_hairpin(&mut score, 2, 0..2, Some(model::Hairpin::Decrescendo));
    let layout = all_columns(&score);
    // Eight quarters: two in bar 1, four in bar 2, two in bar 3.
    let first = hairpin_parts(layout.column(0).unwrap());
    let middle = hairpin_parts(layout.column(1).unwrap());
    let last = hairpin_parts(layout.column(2).unwrap());
    assert_eq!((first.len(), middle.len(), last.len()), (1, 1, 1));
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    assert!(
        near(first[0].1, 0.45) && near(first[0].3, 0.45 * 0.75),
        "{first:?}"
    );
    assert!(
        near(first[0].2, layout.column(0).unwrap().width),
        "to the bar line"
    );
    assert!(near(middle[0].0, 0.0) && near(middle[0].2, layout.column(1).unwrap().width));
    assert!(near(middle[0].1, 0.45 * 0.75) && near(middle[0].3, 0.45 * 0.25));
    assert!(near(last[0].0, 0.0) && near(last[0].1, 0.45 * 0.25) && near(last[0].3, 0.0));

    // Taking the hairpin from the last bar lays out the first again: its part opens less
    // steeply now.
    let mut layout = layout;
    set_hairpin(&mut score, 2, 0..2, None);
    let bar = score.master_bars[2].id;
    let changed = layout.relayout_bar(&score, bar);
    assert!(changed.contains(&0), "{changed:?}");
    let first = hairpin_parts(layout.column(0).unwrap());
    assert!(near(first[0].3, 0.45 * (1.0 - 2.0 / 6.0)), "{first:?}");
}

#[test]
fn hide_dynamics_hides_hairpins_and_a_first_hairpin_needs_new_lanes() {
    let plain = guitar_score(1);
    let layout = Layout::new(&plain, Options::default());
    let mut score = plain;
    set_hairpin(&mut score, 0, 1..3, Some(model::Hairpin::Crescendo));
    let (staff, bar) = (score.tracks[0].staves[0].id, score.master_bars[0].id);
    assert!(layout.bar_needs_new_lanes(&score, staff, bar));
    assert_eq!(
        hairpin_parts(all_columns(&score).column(0).unwrap()).len(),
        1
    );

    score
        .stylesheet
        .set_switch(model::Switch::HideDynamics, true);
    let hidden = all_columns(&score);
    assert!(hidden.lanes().iter().all(|l| l.dynamics.is_none()));
    assert!(hairpin_parts(hidden.column(0).unwrap()).is_empty());
}

// ---- Tempo marks ----------------------------------------------------------------------------

fn tempo(
    ids: &mut IdGen,
    bar: usize,
    offset: timing::Rational,
    bpm: f64,
    unit: timing::Rational,
) -> model::TempoChange {
    model::TempoChange {
        id: ids.next_id(),
        bar,
        offset,
        quarters_per_minute: bpm * unit.to_f64() * 4.0,
        beats_per_minute: bpm,
        beat_unit: unit,
        ramp_to_next: false,
        text: String::new(),
    }
}

/// Three bars: "Moderate ♩ = 120" ramping at bar 1, "♩. = 60" in the middle of bar 3.
fn tempo_score() -> Score {
    use timing::Rational;
    let mut score = guitar_score(3);
    let mut ids = IdGen::new(7);
    let mut first = tempo(&mut ids, 0, Rational::ZERO, 120.0, Rational::new(1, 4));
    first.text = "Moderate".into();
    first.ramp_to_next = true;
    let second = tempo(&mut ids, 2, Rational::new(1, 2), 60.0, Rational::new(3, 8));
    score.tempo_changes = vec![first, second];
    score
}

fn texts(column: &crate::Column, text: &str) -> usize {
    glyph_count(column, text_glyph(text.chars().next().unwrap()))
}

#[test]
fn tempo_marks_are_drawn_above_the_system_at_their_beat() {
    let plain = Layout::new(&guitar_score(3), Options::default());
    assert!(plain.system_lanes().tempo.is_none());

    let score = tempo_score();
    let layout = all_columns(&score);
    let baseline = layout.system_lanes().tempo.expect("a tempo lane");
    assert!(baseline < layout.staves()[0].top);
    assert!(baseline < layout.system_lanes().bar_number);

    // Bar 1: text, quarter note, count, and "rit." (the next tempo is slower).
    let first = layout.column(0).unwrap();
    assert_eq!(glyph_count(first, Smufl::MetNoteQuarterUp), 1);
    assert_eq!(glyph_count(first, Smufl::MetAugmentationDot), 0);
    assert_eq!(texts(first, "M"), 1);
    assert_eq!(texts(first, "="), 1);
    assert!(texts(first, "r") >= 2, "Moderate and rit.");
    let note = first
        .display
        .glyphs
        .iter()
        .find(|g| g.glyph == Smufl::MetNoteQuarterUp.into())
        .unwrap();
    assert_eq!(note.y, baseline);
    // Bar 2 has none.
    let second = layout.column(1).unwrap();
    assert_eq!(glyph_count(second, Smufl::MetNoteQuarterUp), 0);
    assert_eq!(texts(second, "="), 0);
    // Bar 3: a dotted quarter at its third beat, right of the bar's second beat.
    let third = layout.column(2).unwrap();
    assert_eq!(glyph_count(third, Smufl::MetNoteQuarterUp), 1);
    assert_eq!(glyph_count(third, Smufl::MetAugmentationDot), 1);
    let note = third
        .display
        .glyphs
        .iter()
        .find(|g| g.glyph == Smufl::MetNoteQuarterUp.into())
        .unwrap();
    let beats: Vec<f32> = third
        .beats
        .iter()
        .filter(|b| b.staff == 0)
        .map(|b| b.x)
        .collect();
    assert!(
        note.x > beats[1] && note.x < beats[3],
        "{} {beats:?}",
        note.x
    );
}

#[test]
fn a_ramp_to_a_faster_tempo_says_accel() {
    let mut score = tempo_score();
    score.tempo_changes[1].beats_per_minute = 160.0;
    score.tempo_changes[1].quarters_per_minute = 240.0;
    let layout = all_columns(&score);
    let first = layout.column(0).unwrap();
    assert_eq!(texts(first, "a"), 2, "Moderate and accel.");
    assert_eq!(texts(first, "c"), 2);
}

#[test]
fn the_stylesheet_hides_tempo_marks() {
    let mut score = tempo_score();
    score.stylesheet.set_switch(model::Switch::HideTempo, true);
    let hidden = all_columns(&score);
    assert!(hidden.system_lanes().tempo.is_none());
    assert_eq!(
        glyph_count(hidden.column(0).unwrap(), Smufl::MetNoteQuarterUp),
        0
    );
    assert_eq!(
        hidden.staves(),
        Layout::new(&guitar_score(3), Options::default()).staves()
    );
}

#[test]
fn tempo_edits_lay_out_the_bars_with_tempo_marks_again() {
    let mut score = tempo_score();
    let mut layout = all_columns(&score);
    let before = layout.column(2).unwrap().clone();
    score.tempo_changes[1].text = "Half time feel".into();
    assert!(!layout.system_lanes_outdated(&score));
    let changed = layout.relayout_tempo(&score);
    assert!(changed.contains(&2), "{changed:?}");
    assert_ne!(layout.column(2).unwrap(), &before);
    assert_eq!(texts(layout.column(2).unwrap(), "H"), 1);
    // The marks fit in the bar.
    let column = layout.column(2).unwrap();
    let right = column
        .display
        .glyphs
        .iter()
        .filter(|g| g.y == layout.system_lanes().tempo.unwrap())
        .map(|g| g.x)
        .fold(f32::MIN, f32::max);
    assert!(right < column.width, "{right} {}", column.width);

    // Removing the only tempo removes the lane: the layout must be made again.
    score.tempo_changes.clear();
    assert!(layout.system_lanes_outdated(&score));
}

// ---- Stroke marks (#140) ------------------------------------------------------------------

/// A 4/4 bar of a guitar: a chord over three strings with `stroke`, then three single notes.
fn stroked_chord(stroke: Option<model::Stroke>) -> Score {
    let mut ids = IdGen::default();
    let master = vec![master_bar(&mut ids, ts(4, 4))];
    let mut beats = vec![beat(
        &mut ids,
        NoteValue::Quarter,
        &[fretted(0, 3), fretted(2, 2), fretted(4, 1)],
    )];
    beats[0].stroke = stroke;
    for _ in 0..3 {
        beats.push(beat(&mut ids, NoteValue::Quarter, &[fretted(2, 2)]));
    }
    Score {
        master_bars: master,
        tracks: vec![track(&mut ids, InstrumentKind::Fretted, vec![bar(beats)])],
        ..Score::default()
    }
}

fn stroke(direction: model::StrokeDirection, kind: model::StrokeKind) -> Option<model::Stroke> {
    Some(model::Stroke { direction, kind })
}

/// The vertical lines of a column left of its first beat's x, on staff `staff` (between its
/// top and bottom, a little beyond), with their colour.
fn arrow_lines(layout: &Layout, staff: usize) -> Vec<crate::display::QuadItem> {
    let column = layout.column(0).unwrap();
    let beat_x = column.beats[0].x;
    let s = layout.staves()[staff];
    column
        .display
        .quads
        .iter()
        .filter(|q| q.kind == quad_kind::LINE && (q.thickness - 0.12).abs() < 0.001)
        .filter(|q| q.x1.min(q.x2) > beat_x - 3.0 && q.x1.max(q.x2) < beat_x - 0.5)
        .filter(|q| q.y1.min(q.y2) > s.top - 5.0 && q.y1.max(q.y2) < s.bottom() + 5.0)
        .filter(|q| (q.y2 - q.y1).abs() > 0.1)
        .copied()
        .collect()
}

#[test]
fn a_brush_is_an_arrow_left_of_the_chord_on_both_staves() {
    use model::{StrokeDirection, StrokeKind};
    let plain = all_columns(&stroked_chord(None));
    assert!(arrow_lines(&plain, 0).is_empty() && arrow_lines(&plain, 1).is_empty());
    assert_eq!(
        glyph_count(plain.column(0).unwrap(), Smufl::ArrowheadBlackUp),
        0
    );

    let brush = StrokeKind::Brush {
        length: timing::Rational::new(1, 32),
    };
    let down = all_columns(&stroked_chord(stroke(StrokeDirection::Down, brush)));
    let column = down.column(0).unwrap();
    // A down-stroke goes from the low strings to the high ones: the arrows point up.
    assert_eq!(glyph_count(column, Smufl::ArrowheadBlackUp), 2);
    assert_eq!(glyph_count(column, Smufl::ArrowheadBlackDown), 0);
    for staff in [0, 1] {
        let lines = arrow_lines(&down, staff);
        assert_eq!(
            lines.len(),
            1,
            "one straight line on staff {staff}: {lines:?}"
        );
        assert!((lines[0].x1 - lines[0].x2).abs() < 0.001);
    }
    // The tab's arrow spans the strings of the chord: string 4 (line 1) to string 0 (line 5).
    let tab = down.staves()[1];
    let line = arrow_lines(&down, 1)[0];
    let (top, bottom) = (line.y1.min(line.y2), line.y1.max(line.y2));
    assert!(top < tab.top + tab.line_spacing && bottom > tab.top + 4.0 * tab.line_spacing);
    assert_eq!(line.color, color::TAB_NUMBER);
    // The chord's beat gets wider for it.
    assert!(column.width > plain.column(0).unwrap().width);

    let up = all_columns(&stroked_chord(stroke(StrokeDirection::Up, brush)));
    let column = up.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::ArrowheadBlackDown), 2);
    assert_eq!(glyph_count(column, Smufl::ArrowheadBlackUp), 0);
}

#[test]
fn an_arpeggio_is_a_wavy_arrow() {
    use model::{StrokeDirection, StrokeKind};
    let layout = all_columns(&stroked_chord(stroke(
        StrokeDirection::Up,
        StrokeKind::Arpeggio,
    )));
    assert_eq!(
        glyph_count(layout.column(0).unwrap(), Smufl::ArrowheadBlackDown),
        2
    );
    for staff in [0, 1] {
        let lines = arrow_lines(&layout, staff);
        assert!(lines.len() > 3, "a wave of short lines on staff {staff}");
        assert!(lines.iter().any(|q| (q.x1 - q.x2).abs() > 0.1));
    }
}

#[test]
fn pick_strokes_are_bow_signs_in_the_marks_lane() {
    use model::{StrokeDirection, StrokeKind};
    let plain = Layout::new(&stroked_chord(None), Options::default());
    assert!(plain.lanes()[1].marks.is_none());

    let mut score = stroked_chord(stroke(StrokeDirection::Down, StrokeKind::Pick));
    score.tracks[0].staves[0].bars[0].voices[0].beats[1].stroke =
        stroke(StrokeDirection::Up, StrokeKind::Pick);
    let layout = all_columns(&score);
    let marks = layout.lanes()[1].marks.expect("a marks lane above the tab");
    let column = layout.column(0).unwrap();
    assert_eq!(glyph_count(column, Smufl::StringsDownBow), 1);
    assert_eq!(glyph_count(column, Smufl::StringsUpBow), 1);
    let sign = column
        .display
        .glyphs
        .iter()
        .find(|g| g.glyph == Smufl::StringsDownBow.into())
        .unwrap();
    assert_eq!(sign.y, marks);
    // No arrows for a pick stroke.
    assert_eq!(glyph_count(column, Smufl::ArrowheadBlackUp), 0);
    assert!(arrow_lines(&layout, 1).is_empty());
}
