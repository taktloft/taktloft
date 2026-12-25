// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compiles every alphaTab test file, and every song in `bench/corpus/` if there is one
//! (private, git-ignored; plan §13), and checks that the result is playable.

use std::path::{Path, PathBuf};

use playback::Performance;

fn files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in [
        root.join("../io-gp/tests/alphatab/gp3"),
        root.join("../io-gp/tests/alphatab/gp4"),
        root.join("../io-gp/tests/alphatab/gp5"),
        root.join("../io-gp/tests/alphatab/gpx"),
        root.join("../io-gp/tests/alphatab/gp"),
        root.join("../../bench/corpus"),
    ] {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        files.extend(
            entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension()
                        .is_some_and(|e| ["gp", "gpx", "gp5", "gp4", "gp3"].iter().any(|f| e == *f))
                }),
        );
    }
    files.sort();
    files
}

fn check(name: &str, performance: &Performance) {
    let end = performance.seconds();
    assert!(end.is_finite() && end >= 0.0, "{name}: length {end}");
    assert!(
        performance.bar_seconds.windows(2).all(|w| w[0] < w[1]),
        "{name}: bar starts must increase"
    );
    for part in &performance.parts {
        assert!(
            part.notes.windows(2).all(|w| w[0].start <= w[1].start),
            "{name}: notes unsorted"
        );
        for note in &part.notes {
            assert!(
                note.start.is_finite() && note.length.is_finite() && note.length > 0.0,
                "{name}: bad note {note:?}"
            );
            // Grace notes start a little before their bar; let ring may sound past the end.
            assert!(
                note.start > -1.0 && note.start < end,
                "{name}: note outside {note:?}"
            );
            assert!(note.key < 128 && (0.0..=1.0).contains(&note.velocity));
        }
    }
    // The playhead finds the bar every occurrence starts in.
    for (i, &start) in performance
        .bar_seconds
        .iter()
        .enumerate()
        .take(performance.bars.len())
    {
        let cursor = performance.locate(start + 1e-9).unwrap();
        assert_eq!(cursor.occurrence, i, "{name}: locate bar {i}");
        assert!(cursor.offset < 1e-6, "{name}: offset {}", cursor.offset);
    }
    assert!(performance.locate(end + 1.0).is_none());
}

#[test]
fn every_file_compiles() {
    let files = files();
    assert!(files.len() >= 100, "test files missing");
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(&path).unwrap();
        let score = io_gp::import(&bytes).unwrap().score;
        let performance = Performance::compile(&score);
        assert_eq!(performance.parts.len(), score.tracks.len());
        check(&name, &performance);
    }
}

#[test]
fn notes_play_in_time() {
    // alphaTab's notes.gp: a single track at 120 quarters per minute, no repeats.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp/notes.gp");
    let score = io_gp::import(&std::fs::read(path).unwrap()).unwrap().score;
    let performance = Performance::compile(&score);
    let qpm = performance.tempo.qpm(timing::Rational::ZERO);
    let bar = 240.0 / qpm * score.master_bars[0].time_signature.bar_length().to_f64();
    assert!((performance.bar_seconds[1] - bar).abs() < 1e-9);
    let notes: usize = score
        .bars()
        .flat_map(|b| b.beats())
        .map(|b| b.notes.len())
        .sum();
    let played: usize = performance.parts.iter().map(|p| p.notes.len()).sum();
    // Tied notes merge into the note they continue.
    assert!(played > 0 && played <= notes);
}

#[test]
fn ties_merge_and_repeats_replay() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp5");
    let score = io_gp::import(&std::fs::read(dir.join("repeat-close.gp5")).unwrap())
        .unwrap()
        .score;
    let performance = Performance::compile(&score);
    // Bars 0 and 1 play twice: the notes of the first occurrence of bar 0 come again,
    // shifted by the length of two bars.
    let shift = performance.bar_seconds[2] - performance.bar_seconds[0];
    let part = &performance.parts[0];
    let first: Vec<_> = part
        .notes
        .iter()
        .filter(|n| n.start < performance.bar_seconds[1])
        .collect();
    assert!(!first.is_empty());
    for note in first {
        assert!(
            part.notes
                .iter()
                .any(|m| m.id == note.id && (m.start - note.start - shift).abs() < 1e-9),
            "note {note:?} isn't repeated"
        );
    }
}

#[test]
fn metronome_and_count_in() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp");
    let score = io_gp::import(&std::fs::read(dir.join("time-signatures.gp")).unwrap())
        .unwrap()
        .score;
    let performance = Performance::compile(&score);
    let clicks = performance.metronome(0..performance.bars.len());
    let accents = clicks.iter().filter(|c| c.accent).count();
    assert_eq!(accents, performance.bars.len());
    assert!(clicks.windows(2).all(|w| w[0].start < w[1].start));
    let (count_in, length) = performance.count_in(0, 1);
    assert!(!count_in.is_empty() && count_in[0].accent && count_in[0].start == 0.0);
    assert!(count_in.last().unwrap().start < length);

    // Two bars: the first again, with its accent.
    let (two, both) = performance.count_in(0, 2);
    let beats = performance.beats_of(0) as usize;
    assert_eq!((count_in.len(), two.len()), (beats, 2 * beats));
    assert!((both - 2.0 * length).abs() < 1e-9);
    for (one, again) in count_in.iter().zip(&two[beats..]) {
        assert!((again.start - one.start - length).abs() < 1e-9);
        assert_eq!(one.accent, again.accent);
    }
    assert_eq!(two.iter().filter(|c| c.accent).count(), 2);
    // It clicks as the metronome does in the bar it leads to (one tempo in this song).
    for from in 0..performance.bars.len() {
        let bar = performance.metronome(from..from + 1);
        let (clicks, _) = performance.count_in(from, 1);
        assert_eq!(clicks.len(), bar.len());
        for (click, beat) in clicks.iter().zip(&bar) {
            let start = beat.start - performance.bar_seconds[from];
            assert!((click.start - start).abs() < 1e-9, "bar {from}");
        }
    }
    let none = performance.count_in(performance.bars.len(), 1);
    assert_eq!(none, (Vec::new(), 0.0));
}

#[test]
fn the_metronomes_beat_goes_with_the_playhead() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab/gp");
    let score = io_gp::import(&std::fs::read(dir.join("time-signatures.gp")).unwrap())
        .unwrap()
        .score;
    let performance = Performance::compile(&score);
    for (occurrence, bar) in performance.bars.iter().enumerate() {
        let clicks = performance.metronome(occurrence..occurrence + 1);
        let beats = performance.beats_of(occurrence);
        assert_eq!(beats as usize, clicks.len());
        for (k, click) in clicks.iter().enumerate() {
            let beat = (k as u32 + 1, beats);
            // At the click, and until the next one.
            let next = clicks
                .get(k + 1)
                .map_or(performance.bar_seconds[occurrence + 1], |c| c.start);
            for seconds in [click.start, next - 1e-4] {
                let cursor = performance.locate(seconds + 1e-9).unwrap();
                assert_eq!(cursor.bar, bar.bar);
                assert_eq!(
                    performance.beat_at(&cursor),
                    beat,
                    "{seconds} s in bar {occurrence}"
                );
            }
        }
    }
    // A place past the bar's end is on its last beat.
    let mut cursor = performance.locate(0.0).unwrap();
    cursor.offset = 100.0;
    let beats = performance.beats_of(0);
    assert_eq!(performance.beat_at(&cursor), (beats, beats));
}

#[test]
fn a_notes_own_dynamic_sets_its_velocity() {
    use model::{
        Bar, Beat, BeatMarks, Clef, Duration, Dynamic, IdGen, Instrument, InstrumentKind,
        KeySignature, MasterBar, Note, NoteEffects, NotePitch, NoteValue, Score, Staff, Track,
        TripletFeel, Voice,
    };
    use timing::TimeSignature;

    let mut ids = IdGen::default();
    let mut note = |dynamic: Option<Dynamic>, fret: u8| Note {
        id: ids.next_id(),
        pitch: NotePitch::Fretted { string: 0, fret },
        tied: false,
        effects: NoteEffects {
            dynamic,
            ..NoteEffects::default()
        },
    };
    let beat = |id, notes| Beat {
        id,
        duration: Duration {
            value: NoteValue::Quarter,
            dots: 0,
            tuplet: None,
        },
        grace: None,
        dynamic: Dynamic::MF,
        stroke: None,
        marks: BeatMarks::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes,
    };
    // Same beat dynamic (mf) on both; the second note asks for ff, the third for pp.
    let beats = vec![
        beat(ids_next(&mut 100), vec![note(None, 1)]),
        beat(ids_next(&mut 101), vec![note(Some(Dynamic::FF), 2)]),
        beat(ids_next(&mut 102), vec![note(Some(Dynamic::PP), 3)]),
    ];
    let score = Score {
        master_bars: vec![MasterBar {
            id: ids.next_id(),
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
        }],
        tracks: vec![Track {
            drum_lanes: None,
            notation: Default::default(),
            humanize: Default::default(),
            id: ids.next_id(),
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
                id: ids.next_id(),
                tuning: vec![40, 45, 50, 55, 59, 64],
                capo_fret: 0,
                bars: vec![Bar {
                    simile: None,
                    clef_octave: None,
                    clef: Clef::Treble,
                    voices: vec![Voice { slot: 0, beats }],
                }],
                regions: Vec::new(),
                chords: Vec::new(),
            }],
        }],
        ..Score::default()
    };
    let performance = Performance::compile(&score);
    let mut velocities: Vec<(u8, f32)> = performance.parts[0]
        .notes
        .iter()
        .map(|n| (n.key, n.velocity))
        .collect();
    velocities.sort_by_key(|&(key, _)| key);
    let (mf, ff, pp) = (velocities[0].1, velocities[1].1, velocities[2].1);
    assert!(ff > mf && mf > pp, "{velocities:?}");
}

fn ids_next(counter: &mut u32) -> model::Id {
    model::Id {
        origin: 7,
        counter: *counter,
    }
}
