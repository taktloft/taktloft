// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A technique étude made up in code: short phrases that use every technique the score
//! compiler performs, on a 6-string guitar, a 7-string guitar and a 4-string bass. Tests and
//! the listening test use it, because the songs in `bench/corpus/` are private.
//!
//! Phrases are written in a small text notation, one token per beat:
//! `<duration>:<notes>` with durations `w h q e s t` (whole … 32nd, `.` for dotted) and
//! notes `<string>.<fret><marks>` joined by `+` for chords, or `r` for a rest. Strings count
//! from 0 = the lowest (as in the score model). Marks: `pm` palm mute, `x` dead, `g` ghost,
//! `~` vibrato, `h` hammer-on/pull-off to the next note, `/` legato slide to the next note,
//! `S` shift slide to the next note, `b` full bend, `R` full bend and release, `lr` let
//! ring, `nh` natural harmonic, `>` accent, `!` staccato, `-` tied from the previous note.
//! A duration may carry a stroke mark: `v` pick down, `^` pick up, `{` / `}` a brush (strum)
//! down / up spread over a 32nd, `@` an arpeggio (rolled chord) down.

use model::{
    Bar, Beat, Bend, Clef, Duration, Dynamic, Harmonic, IdGen, Instrument, InstrumentKind,
    KeySignature, MasterBar, Meta, Note, NoteEffects, NotePitch, NoteValue, Score, Staff, Stroke,
    StrokeDirection, StrokeKind, TempoChange, Track, TripletFeel, Voice,
};
use timing::{Rational, TimeSignature};

/// One phrase of the étude: which track plays it, in which bars.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phrase {
    pub name: &'static str,
    pub track: usize,
    /// Master bar indices.
    pub bars: std::ops::Range<usize>,
}

const STANDARD: [u8; 6] = [40, 45, 50, 55, 59, 64];
const SEVEN: [u8; 7] = [35, 40, 45, 50, 55, 59, 64];
const BASS: [u8; 4] = [28, 33, 38, 43];

/// (name, track, first bar, bars as text)
const PHRASES: &[(&str, usize, usize, &[&str])] = &[
    (
        "clean-arpeggio",
        0,
        0,
        &[
            "e:1.0lr e:2.2lr e:3.2lr e:4.1lr e:5.0lr e:4.1lr e:3.2lr e:2.2lr",
            "e:2.3lr e:3.2lr e:4.1lr e:5.0lr e:4.1lr e:3.2lr q:2.3lr+3.2lr+4.1lr+5.0lr",
        ],
    ),
    (
        "strumming",
        0,
        2,
        &[
            "q:0.3+1.2+2.0+3.0+4.0+5.3 e:0.3+1.2+2.0+3.0+4.0+5.3 e:0.3+1.2+2.0+3.0+4.0+5.3 \
             e:1.3+2.2+3.0+4.1+5.0 e:1.3+2.2+3.0+4.1+5.0 q:2.0+3.2+4.3+5.2",
            "q:0.0+1.2+2.2+3.0+4.0+5.0 e:0.0+1.2+2.2+3.0+4.0+5.0 e:1.3+2.2+3.0+4.1+5.0 \
             e:1.3+2.2+3.0+4.1+5.0 e:2.0+3.2+4.3+5.2 q:2.0+3.2+4.3+5.2",
        ],
    ),
    (
        "palm-muted-riff",
        0,
        4,
        &[
            "e:0.0pm e:0.0pm e:0.0>+1.2>+2.2> e:0.0pm e:0.0pm e:0.0x e:0.3+1.5+2.5 e:0.0pm",
            "s:0.0pm s:0.0pm s:0.0pm s:0.0pm e:0.5+1.7+2.7 e:0.0pm q:0.3+1.5+2.5 q:0.0+1.2+2.2",
        ],
    ),
    (
        "lead",
        0,
        6,
        &[
            "e:5.5 e:5.8h e:5.5 q:4.8b e:4.5 e:3.7h e:3.9",
            "e:3.7/ e:3.9 q:4.10R h:5.5~",
        ],
    ),
    (
        "harmonics",
        0,
        8,
        &["q:5.12nh+4.12nh q:3.7nh+2.7nh q:1.5nh+0.5nh q:3.12nh"],
    ),
    (
        // Fingers, not a pick: pinches that skip strings, thumb on the bass strings.
        "fingerstyle",
        0,
        9,
        &[
            "q:0.3+3.0+5.3 e:2.2 e:4.0 q:1.2+4.1 e:3.0 e:5.0",
            "q:0.3+3.0+5.3 e:2.2 e:4.1 q:1.0+3.2+4.1 q:0.0+2.2+5.0",
        ],
    ),
    (
        // Strokes marked in the score: slow brushes, pick directions, a rolled chord.
        "stroke-marks",
        0,
        11,
        &[
            "q{:0.3+1.2+2.0+3.0+4.0+5.3 q}:0.3+1.2+2.0+3.0+4.0+5.3 e^:1.3+2.2+3.0+4.1+5.0 \
             e^:1.3+2.2+3.0+4.1+5.0 q@:0.0+1.2+2.2+3.1+4.0+5.0",
        ],
    ),
    (
        "bass-line",
        1,
        0,
        &[
            "e:0.0 e:0.0 e:0.0x e:0.0 e:1.0 e:1.2/ q:1.5",
            "q:2.2 e:2.2g e:2.4 q:0.3 q:0.5~",
        ],
    ),
    (
        "seven-string-riff",
        2,
        0,
        &[
            "s:0.0pm s:0.0pm s:0.0pm s:0.0pm e:0.0>+1.2>+2.2> e:0.0pm s:0.0pm s:0.0pm \
             e:0.3pm q:0.5+1.7+2.7",
        ],
    ),
];

const BARS: usize = 12;

/// The étude's phrases, in order.
pub fn phrases() -> Vec<Phrase> {
    PHRASES
        .iter()
        .map(|&(name, track, first, bars)| Phrase {
            name,
            track,
            bars: first..first + bars.len(),
        })
        .collect()
}

/// The étude as a score: 12 bars of 4/4 at 100 BPM, tracks "Guitar", "Bass", "7-string".
pub fn score() -> Score {
    let mut ids = IdGen::default();
    let four_four = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let master_bars = (0..BARS)
        .map(|_| MasterBar {
            id: ids.next_id(),
            time_signature: four_four,
            key_signature: KeySignature {
                accidentals: 0,
                minor: true,
            },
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
        })
        .collect();
    let mut tracks = vec![
        track(&mut ids, "Guitar", &STANDARD),
        track(&mut ids, "Bass", &BASS),
        track(&mut ids, "7-string", &SEVEN),
    ];
    for t in &mut tracks {
        let clef = if t.staves[0].tuning.len() == 4 {
            Clef::Bass
        } else {
            Clef::Treble
        };
        t.staves[0].bars = (0..BARS).map(|_| rest_bar(&mut ids, clef)).collect();
    }
    for &(_, track, first, bars) in PHRASES {
        for (i, text) in bars.iter().enumerate() {
            let staff = &mut tracks[track].staves[0];
            staff.bars[first + i].voices[0].beats = parse_bar(&mut ids, text);
        }
    }
    Score {
        stylesheet: Default::default(),
        mixer: Default::default(),
        automation: Vec::new(),
        meta: Meta {
            title: "Technique étude".into(),
            artist: "Taktloft".into(),
            ..Meta::default()
        },
        master_bars,
        sections: Vec::new(),
        tempo_changes: vec![TempoChange {
            id: ids.next_id(),
            bar: 0,
            offset: Rational::ZERO,
            quarters_per_minute: 100.0,
            beats_per_minute: 100.0,
            beat_unit: Rational::new(1, 4),
            ramp_to_next: false,
            text: String::new(),
        }],
        tracks,
    }
}

fn track(ids: &mut IdGen, name: &str, tuning: &[u8]) -> Track {
    let bass = tuning.len() == 4;
    Track {
        drum_lanes: None,
        notation: Default::default(),
        humanize: Default::default(),
        id: ids.next_id(),
        name: name.into(),
        short_name: name.into(),
        color: [200, 80, 60],
        instrument: Instrument {
            kind: InstrumentKind::Fretted,
            gp_type: if bass {
                "electricBass"
            } else {
                "electricGuitar"
            }
            .into(),
            midi_program: if bass { 33 } else { 29 },
            midi_bank: 0,
            drum_pieces: Vec::new(),
            pickup: None,
            gp_sound: model::GpSound::default(),
        },
        staves: vec![Staff {
            id: ids.next_id(),
            tuning: tuning.to_vec(),
            capo_fret: 0,
            bars: Vec::new(),
            regions: Vec::new(),
            chords: Vec::new(),
        }],
    }
}

fn rest_bar(ids: &mut IdGen, clef: Clef) -> Bar {
    Bar {
        simile: None,
        clef_octave: None,
        clef,
        voices: vec![Voice {
            slot: 0,
            beats: vec![Beat {
                id: ids.next_id(),
                duration: Duration {
                    value: NoteValue::Whole,
                    dots: 0,
                    tuplet: None,
                },
                grace: None,
                dynamic: Dynamic::MF,
                stroke: None,
                marks: Default::default(),
                chord: None,
                lyrics: Vec::new(),
                text: String::new(),
                notes: Vec::new(),
            }],
        }],
    }
}

/// Parses one bar of the notation above. Panics on a malformed phrase: they are constants.
fn parse_bar(ids: &mut IdGen, text: &str) -> Vec<Beat> {
    text.split_whitespace()
        .map(|token| {
            let (dur, notes) = token.split_once(':').expect("beat has a duration");
            let marks = ['v', '^', '{', '}', '@'];
            let stroke = dur.chars().find(|c| marks.contains(c)).map(|mark| {
                let brush = StrokeKind::Brush {
                    length: Rational::new(1, 32),
                    early: 0,
                };
                let (direction, kind) = match mark {
                    'v' => (StrokeDirection::Down, StrokeKind::Pick),
                    '^' => (StrokeDirection::Up, StrokeKind::Pick),
                    '{' => (StrokeDirection::Down, brush),
                    '}' => (StrokeDirection::Up, brush),
                    _ => (StrokeDirection::Down, StrokeKind::Arpeggio),
                };
                Stroke { direction, kind }
            });
            let dur = dur.trim_end_matches(marks);
            let value = match dur.trim_end_matches('.') {
                "w" => NoteValue::Whole,
                "h" => NoteValue::Half,
                "q" => NoteValue::Quarter,
                "e" => NoteValue::Eighth,
                "s" => NoteValue::Sixteenth,
                "t" => NoteValue::ThirtySecond,
                other => panic!("unknown duration {other}"),
            };
            let notes = if notes == "r" {
                Vec::new()
            } else {
                notes.split('+').map(|n| parse_note(ids, n)).collect()
            };
            Beat {
                id: ids.next_id(),
                duration: Duration {
                    value,
                    dots: u8::from(dur.ends_with('.')),
                    tuplet: None,
                },
                grace: None,
                dynamic: Dynamic::F,
                stroke,
                marks: Default::default(),
                chord: None,
                lyrics: Vec::new(),
                text: String::new(),
                notes,
            }
        })
        .collect()
}

fn parse_note(ids: &mut IdGen, text: &str) -> Note {
    let (string, rest) = text.split_once('.').expect("note is string.fret");
    let digits = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let fret: u8 = rest[..digits].parse().expect("fret number");
    let mut marks = &rest[digits..];
    let mut effects = NoteEffects::default();
    let mut tied = false;
    while !marks.is_empty() {
        let two = marks.get(..2).unwrap_or("");
        let used = match two {
            "pm" => {
                effects.palm_mute = true;
                2
            }
            "lr" => {
                effects.let_ring = true;
                2
            }
            "nh" => {
                effects.harmonic = Some(Harmonic {
                    kind: "Natural".into(),
                    fret: f32::from(fret),
                });
                2
            }
            _ => {
                match marks.as_bytes()[0] {
                    b'x' => effects.dead = true,
                    b'g' => effects.ghost = true,
                    b'~' => effects.vibrato = Some(model::Vibrato::Slight),
                    b'h' => effects.hammer_pull = true,
                    b'/' => effects.slide_flags |= 2,
                    b'S' => effects.slide_flags |= 1,
                    b'b' => {
                        effects.bend = Some(Bend {
                            origin: (0.0, 0.0),
                            middle1: (15.0, 100.0),
                            middle2: (15.0, 100.0),
                            destination: (100.0, 100.0),
                        });
                    }
                    b'R' => {
                        effects.bend = Some(Bend {
                            origin: (0.0, 0.0),
                            middle1: (20.0, 100.0),
                            middle2: (60.0, 100.0),
                            destination: (85.0, 0.0),
                        });
                    }
                    b'>' => effects.accent_flags |= 0x08,
                    b'!' => effects.accent_flags |= 0x01,
                    b'-' => tied = true,
                    other => panic!("unknown mark {}", other as char),
                }
                1
            }
        };
        marks = &marks[used..];
    }
    Note {
        id: ids.next_id(),
        pitch: NotePitch::Fretted {
            string: string.parse().expect("string number"),
            fret,
        },
        tied,
        effects,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bar_is_full() {
        let score = score();
        for (t, track) in score.tracks.iter().enumerate() {
            for (b, bar) in track.staves[0].bars.iter().enumerate() {
                let filled: Rational = bar.beats().map(Beat::bar_fill).sum();
                assert_eq!(filled, Rational::ONE, "track {t}, bar {b}");
            }
        }
    }

    #[test]
    fn phrases_cover_their_bars() {
        let score = score();
        for p in phrases() {
            assert!(p.bars.end <= score.master_bars.len(), "{}", p.name);
            let bars = &score.tracks[p.track].staves[0].bars;
            assert!(
                p.bars
                    .clone()
                    .all(|b| bars[b].beats().any(|beat| !beat.is_rest()))
            );
        }
    }
}
