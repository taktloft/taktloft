// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Random editing on three replicas (plan §16: "random concurrent edits on several replicas
//! converge").
//!
//! Three replicas of the fixture apply random operations, undo and redo, and exchange
//! updates at random moments. The test checks two things:
//!
//! - after every step, the replica's read model equals a fresh read of its whole store, so
//!   the incremental updates never miss or misplace anything;
//! - once everything is exchanged, all replicas show the same score, and it survives saving
//!   and opening.
//!
//! The random numbers come from a fixed seed and the replicas have fixed session numbers, so
//! a failure can be repeated: the message names the seed and the step.

mod common;

use common::*;
use document::{
    BeatRef, Document, NewStaff, NewTrack, NoteRef, Op, SectionText, TrackProperty, VoiceRef,
};
use model::{
    Bar, Beat, Clef, Dynamic, Id, MetaField, NoteEffects, NotePitch, NoteValue, Score, Staff, Tempo,
};

/// xorshift64*: small, fast and good enough to pick test operations.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A number from 0 to `limit - 1`.
    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            None
        } else {
            Some(&items[self.below(items.len())])
        }
    }
}

/// Every bar a staff can be written into: (bar ID, bar), master grid and local bars.
fn bars_of<'a>(score: &'a Score, staff: &'a Staff) -> Vec<(Id, &'a Bar)> {
    let master = score
        .master_bars
        .iter()
        .zip(&staff.bars)
        .map(|(master, bar)| (master.id, bar));
    let local = staff
        .regions
        .iter()
        .flat_map(|region| region.bars.iter())
        .map(|local| (local.id, &local.bar));
    master.chain(local).collect()
}

/// A voice somewhere in the score; it may or may not hold beats.
fn random_voice(random: &mut Random, score: &Score) -> (VoiceRef, Vec<Beat>) {
    let staves: Vec<&Staff> = score.tracks.iter().flat_map(|t| t.staves.iter()).collect();
    let staff = staves[random.below(staves.len())];
    let bars = bars_of(score, staff);
    let (bar, content) = bars[random.below(bars.len())];
    // Mostly the first voice, so that operations meet each other.
    let voice = if random.below(4) == 0 {
        random.below(4) as u8
    } else {
        0
    };
    let beats = content
        .voices
        .iter()
        .find(|v| v.slot == voice)
        .map(|v| v.beats.clone())
        .unwrap_or_default();
    (
        VoiceRef {
            staff: staff.id,
            bar,
            voice,
        },
        beats,
    )
}

fn random_duration(random: &mut Random) -> model::Duration {
    let values = [
        NoteValue::Half,
        NoteValue::Quarter,
        NoteValue::Eighth,
        NoteValue::Sixteenth,
    ];
    model::Duration {
        value: values[random.below(values.len())],
        dots: random.below(2) as u8,
        tuplet: None,
    }
}

fn random_pitch(random: &mut Random) -> NotePitch {
    fret(random.below(6) as u8, random.below(25) as u8)
}

/// An operation that is valid on this score, or `None` if the dice picked something the
/// score has no target for (the step is skipped then).
fn random_op(random: &mut Random, score: &Score) -> Option<Op> {
    let (voice, beats) = random_voice(random, score);
    let beat = random.pick(&beats);
    let beat_ref = beat.map(|beat| BeatRef {
        voice,
        beat: beat.id,
    });
    let note_ref = beat.and_then(|beat| {
        let note = random.pick(&beat.notes)?;
        Some(NoteRef {
            beat: beat_ref?,
            note: note.id,
        })
    });
    let bars: Vec<Id> = score.master_bars.iter().map(|bar| bar.id).collect();
    let any_bar = |random: &mut Random| bars[random.below(bars.len())];
    let any_bar_or_end = |random: &mut Random| {
        let index = random.below(bars.len() + 1);
        bars.get(index).copied()
    };

    // About a third of the steps use the editor's operations.
    if random.below(100) < 35 {
        return random_editor_op(random, score, voice, &beats, beat_ref, note_ref, &bars);
    }

    Some(match random.below(100) {
        0..25 => Op::SetPitch {
            note: note_ref?,
            pitch: random_pitch(random),
        },
        25..35 => Op::AddNote {
            beat: beat_ref?,
            pitch: random_pitch(random),
        },
        35..43 => Op::RemoveNote { note: note_ref? },
        43..51 => Op::SetDuration {
            beat: beat_ref?,
            duration: random_duration(random),
        },
        51..65 => Op::InsertBeat {
            voice,
            // In front of a random beat, or at the end.
            before: if random.below(2) == 0 {
                beat.map(|beat| beat.id)
            } else {
                None
            },
            duration: random_duration(random),
        },
        65..73 => Op::DeleteBeat { beat: beat_ref? },
        73..78 => Op::SetVoice {
            voice,
            beats: random_voice(random, score).1,
        },
        78..84 => Op::InsertMasterBar {
            before: any_bar_or_end(random),
            time_signature: signature(random.below(7) as u8 + 2, 4),
        },
        84..88 => {
            // Keep a few bars, so that there is always something to edit.
            if bars.len() <= 3 {
                return None;
            }
            Op::DeleteMasterBar {
                bar: any_bar(random),
            }
        }
        88..92 => Op::MoveMasterBar {
            bar: any_bar(random),
            before: any_bar_or_end(random),
        },
        92..95 => Op::SetTimeSignature {
            bar: any_bar(random),
            time_signature: signature(random.below(12) as u8 + 1, 8),
        },
        95..98 => {
            // Any two bars: regions that overlap, cross sections or end before they start
            // are allowed to exist and must merge like everything else.
            let count = random.below(3) + 1;
            Op::AddMeterRegion {
                staff: voice.staff,
                first_bar: any_bar(random),
                last_bar: any_bar(random),
                time_signatures: vec![signature(random.below(9) as u8 + 3, 8); count],
            }
        }
        _ => {
            let staves: Vec<&Staff> = score.tracks.iter().flat_map(|t| t.staves.iter()).collect();
            let staff = staves.iter().find(|staff| staff.id == voice.staff)?;
            let region = random.pick(&staff.regions)?;
            Op::RemoveMeterRegion {
                staff: staff.id,
                region: region.id,
            }
        }
    })
}

/// The operations of the editor: effects, ties, moving notes, clearing, inserting beats,
/// bar properties, sections, tempo, song information, tracks, tunings.
fn random_editor_op(
    random: &mut Random,
    score: &Score,
    voice: VoiceRef,
    beats: &[Beat],
    beat_ref: Option<BeatRef>,
    note_ref: Option<NoteRef>,
    bars: &[Id],
) -> Option<Op> {
    let bar = bars[random.below(bars.len())];
    let dynamics = [Dynamic::PP, Dynamic::MF, Dynamic::FF];
    Some(match random.below(100) {
        0..10 => Op::SetNoteEffects {
            note: note_ref?,
            effects: NoteEffects {
                palm_mute: random.below(2) == 0,
                dynamic: Some(dynamics[random.below(3)]),
                ..NoteEffects::default()
            },
        },
        10..16 => Op::SetTie {
            note: note_ref?,
            tied: random.below(2) == 0,
        },
        16..26 => {
            // Another beat, maybe of another voice; the string may be taken, which is a
            // clean error and counts as a skipped step.
            let (to_voice, to_beats) = random_voice(random, score);
            let target = random.pick(&to_beats)?;
            Op::MoveNote {
                note: note_ref?,
                to: BeatRef {
                    voice: to_voice,
                    beat: target.id,
                },
                pitch: random_pitch(random),
            }
        }
        26..34 => Op::ClearNotes { beat: beat_ref? },
        34..42 => {
            let target = beat_ref?;
            let mut properties = beats.iter().find(|b| b.id == target.beat)?.properties();
            properties.duration = random_duration(random);
            properties.dynamic = dynamics[random.below(3)];
            Op::SetBeatProperties {
                beat: target,
                properties,
            }
        }
        42..52 => {
            let template = random_voice(random, score).1;
            let count = random.below(3).min(template.len());
            Op::InsertBeats {
                voice,
                before: if random.below(2) == 0 {
                    beats.first().map(|b| b.id)
                } else {
                    None
                },
                beats: template[..count].to_vec(),
            }
        }
        52..60 => {
            let mut properties = score.master_bars.iter().find(|b| b.id == bar)?.properties();
            properties.repeat_start = random.below(2) == 0;
            properties.double_bar = random.below(2) == 0;
            // Signatures too: they reset the layout, and still have to merge.
            if random.below(4) == 0 {
                properties.key_signature.accidentals = random.below(5) as i8 - 2;
            }
            Op::SetMasterBarProperties { bar, properties }
        }
        60..66 => {
            let count = random.below(2) + 1;
            let properties = score.master_bars.iter().find(|b| b.id == bar)?.properties();
            Op::InsertMasterBars {
                before: Some(bar),
                bars: vec![properties; count],
            }
        }
        66..72 => Op::SetSection {
            bar,
            section: if random.below(3) == 0 {
                None
            } else {
                Some(SectionText {
                    letter: "S".into(),
                    name: format!("part {}", random.below(10)),
                })
            },
        },
        72..78 => {
            let tempo = Tempo {
                quarters_per_minute: 60.0 + random.below(120) as f64,
                beats_per_minute: 100.0,
                beat_unit: timing::Rational::new(1, 4),
                ramp_to_next: false,
                text: String::new(),
            };
            let existing = random.pick(&score.tempo_changes);
            match existing {
                Some(change) if random.below(2) == 0 => {
                    if random.below(2) == 0 {
                        Op::RemoveTempoChange { change: change.id }
                    } else {
                        Op::SetTempoChange {
                            change: change.id,
                            bar,
                            offset: change.offset,
                            tempo,
                        }
                    }
                }
                _ => Op::AddTempoChange {
                    bar,
                    offset: timing::Rational::ZERO,
                    tempo,
                },
            }
        }
        78..84 => Op::SetMeta {
            field: [MetaField::Title, MetaField::Artist, MetaField::Notices][random.below(3)],
            text: if random.below(3) == 0 {
                String::new()
            } else {
                format!("text {}", random.below(100))
            },
        },
        84..90 => {
            if score.tracks.len() > 5 {
                return None;
            }
            Op::AddTrack {
                before: if random.below(2) == 0 {
                    score.tracks.first().map(|t| t.id)
                } else {
                    None
                },
                track: NewTrack {
                    name: "New".into(),
                    short_name: "N".into(),
                    color: [1, 2, 3],
                    instrument: score.tracks[0].instrument.clone(),
                    staves: vec![NewStaff {
                        tuning: vec![40, 45, 50, 55, 59, 64],
                        capo_fret: 0,
                        clef: Clef::Treble,
                    }],
                },
            }
        }
        90..94 => {
            if score.tracks.len() <= 1 {
                return None;
            }
            let track = score.tracks[random.below(score.tracks.len())].id;
            match random.below(3) {
                0 => Op::RemoveTrack { track },
                1 => Op::MoveTrack {
                    track,
                    before: None,
                },
                _ => Op::SetTrackProperty {
                    track,
                    property: TrackProperty::Name(format!("track {}", random.below(10))),
                },
            }
        }
        _ => {
            if random.below(2) == 0 {
                Op::SetTuning {
                    staff: voice.staff,
                    tuning: vec![38 + random.below(4) as u8, 45, 50, 55, 59, 64],
                }
            } else {
                Op::SetCapo {
                    staff: voice.staff,
                    fret: random.below(5) as u8,
                }
            }
        }
    })
}

fn run(seed: u64, steps: usize) {
    let mut random = Random(seed);
    let snapshot = Document::from_score(fixture()).unwrap().snapshot().unwrap();
    // Fixed session numbers: together with the seed they make a run repeatable.
    let mut replicas: Vec<Document> = (1..=3)
        .map(|session| Document::open_as_session(&snapshot, session).unwrap())
        .collect();
    let mut applied = 0;

    for step in 0..steps {
        let who = random.below(replicas.len());
        let context = format!("seed {seed}, step {step}, replica {who}");
        match random.below(100) {
            0..70 => {
                // The dice often pick something the score has no target for (a note in an
                // empty bar); roll again a few times.
                let op = (0..5).find_map(|_| random_op(&mut random, replicas[who].score()));
                if let Some(op) = op {
                    match replicas[who].apply(op.clone()) {
                        Ok(_) => applied += 1,
                        // A move onto a taken string is refused and changes nothing.
                        Err(document::Error::Occupied) => {}
                        Err(error) => panic!("{context}: {op:?} failed: {error}"),
                    }
                }
            }
            70..80 => {
                replicas[who].undo().expect(&context);
            }
            80..85 => {
                replicas[who].redo().expect(&context);
            }
            _ => {
                // Exchange updates with one of the other two.
                let other = (who + 1 + random.below(replicas.len() - 1)) % replicas.len();
                let (low, high) = (who.min(other), who.max(other));
                let (left, right) = replicas.split_at_mut(high);
                sync(&mut left[low], &mut right[0]);
                assert_same_score(
                    replicas[other].score(),
                    &replicas[other].read_from_store().unwrap(),
                    &format!("{context}: replica {other} after sync"),
                );
            }
        }
        assert_same_score(
            replicas[who].score(),
            &replicas[who].read_from_store().unwrap(),
            &context,
        );
    }
    // The dice must not have skipped most operations.
    assert!(
        applied > steps / 2,
        "seed {seed}: only {applied} operations"
    );

    // Exchange everything. Two rounds: the first can hand a replica updates that the
    // others then still need.
    for _ in 0..2 {
        for low in 0..replicas.len() {
            for high in low + 1..replicas.len() {
                let (left, right) = replicas.split_at_mut(high);
                sync(&mut left[low], &mut right[0]);
            }
        }
    }
    for (index, document) in replicas.iter().enumerate() {
        let context = format!("seed {seed}: replica {index}");
        assert_same_score(document.score(), replicas[0].score(), &context);
        assert_same_score(
            document.score(),
            &document.read_from_store().unwrap(),
            &context,
        );
        let opened = Document::open(&document.snapshot().unwrap()).unwrap();
        assert_same_score(opened.score(), document.score(), &context);
        let opened = Document::open(&document.compact_snapshot().unwrap()).unwrap();
        assert_same_score(opened.score(), document.score(), &context);
    }
}

/// How many seeds and how many steps per seed. The default keeps `cargo test` quick (an
/// unoptimized build spends most of the time re-reading the whole store after every step);
/// for a long run: `CONVERGENCE_SEEDS=500 CONVERGENCE_STEPS=600 cargo test --release -p
/// document --test convergence`.
fn effort() -> (u64, usize) {
    let number = |name: &str, default: u64| -> u64 {
        match std::env::var(name) {
            Ok(text) => text.parse().expect("a number"),
            Err(_) => default,
        }
    };
    (
        number("CONVERGENCE_SEEDS", 16),
        number("CONVERGENCE_STEPS", 300) as usize,
    )
}

#[test]
fn random_edits_on_three_replicas_converge() {
    let (seeds, steps) = effort();
    for seed in 1..=seeds {
        run(seed, steps);
    }
}
