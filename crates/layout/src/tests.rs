// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::time::Instant;

use model::{
    Bar, Beat, Clef, DrumPiece, Duration, Dynamic, IdGen, Instrument, InstrumentKind, KeySignature,
    LocalBar, MasterBar, MeterRegion, Note, NoteEffects, NotePitch, NoteValue, Score, Staff, Track,
    TripletFeel, Voice,
};
use timing::TimeSignature;

use crate::display::{color, quad_kind};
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
