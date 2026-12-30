// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A small song made up in code for the tests, which rely on its exact bars and notes (the
//! songs in `bench/corpus/` are private). The demo song that users open is
//! [`crate::showcase`] (#849).
//!
//! 32 bars for two guitars, bass and drums, in three sections. Guitar 2 plays bars 17–23 in
//! 7/8 against everybody else's 4/4: eight bars of 7/8 fill seven of 4/4 (a meter region,
//! plan §9).

use model::{
    Bar, Beat, Chord, Clef, DrumPiece, Duration, Dynamic, IdGen, Instrument, InstrumentKind,
    KeySignature, LocalBar, MasterBar, Meta, MeterRegion, Note, NoteEffects, NotePitch, NoteValue,
    Score, Section, Staff, TempoChange, Track, TripletFeel, Voice,
};
use timing::{Rational, TimeSignature};

/// Its title: how a session of the tests tells it from the demo song.
pub const TITLE: &str = "Demo";

const BARS: usize = 32;
const REGION: std::ops::Range<usize> = 16..23;

const KICK: u16 = 0;
const SNARE: u16 = 1;
const HI_HAT: u16 = 2;
const CRASH: u16 = 3;

pub fn score() -> Score {
    let mut ids = IdGen::default();
    let four_four = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let master_bars: Vec<MasterBar> = (0..BARS)
        .map(|_| MasterBar {
            id: ids.next_id(),
            time_signature: four_four,
            key_signature: KeySignature {
                accidentals: 1,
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
    let sections = [
        (0, "A", "Intro"),
        (8, "B", "Verse"),
        (16, "C", "Odd part"),
        (24, "D", "Chorus"),
    ]
    .iter()
    .map(|&(first_bar, letter, name)| Section {
        id: ids.next_id(),
        first_bar,
        letter: letter.into(),
        name: name.into(),
        groove: None,
    })
    .collect();

    let mut guitar1 = fretted_track(&mut ids, "Guitar 1", [40, 45, 50, 55, 59, 64]);
    let mut guitar2 = fretted_track(&mut ids, "Guitar 2", [40, 45, 50, 55, 59, 64]);
    let mut bass = fretted_track(&mut ids, "Bass", [28, 33, 38, 43]);
    bass.staves[0].bars.clear();
    guitar1.staves[0].bars.clear();
    guitar2.staves[0].bars.clear();
    let mut drums = drum_track(&mut ids);

    for bar in 0..BARS {
        let root = [0u8, 0, 3, 5][(bar / 2) % 4];
        guitar1.staves[0].bars.push(riff(&mut ids, bar, root));
        guitar2.staves[0].bars.push(if REGION.contains(&bar) {
            empty_bar()
        } else {
            arpeggio(&mut ids, bar, root)
        });
        let mut bass_bar = bass_line(&mut ids, root);
        bass_bar.clef = Clef::Bass;
        bass.staves[0].bars.push(bass_bar);
        drums.staves[0].bars.push(groove(&mut ids, bar));
    }

    // Guitar 1 names its power chords: E5, G5 and A5 (the riff's roots), with diagrams.
    let tuning = guitar1.staves[0].tuning.clone();
    let mut chord_ids = Vec::new();
    for (root, frets) in [(0u8, [0u8, 2, 2]), (3, [3, 5, 5]), (5, [5, 7, 7])] {
        let notes: Vec<(u8, u8)> = frets
            .iter()
            .enumerate()
            .map(|(string, &fret)| (string as u8, fret))
            .collect();
        let (name, diagram) = model::chord_from_notes(&tuning, 0, &notes);
        let id = ids.next_id();
        guitar1.staves[0].chords.push(Chord {
            id,
            name,
            diagram,
            show_diagram: true,
        });
        chord_ids.push((root, id));
    }
    for bar in [0, 4, 6, 24, 28, 30] {
        let root = [0u8, 0, 3, 5][(bar / 2) % 4];
        let chord = chord_ids.iter().find(|c| c.0 == root).map(|c| c.1);
        guitar1.staves[0].bars[bar].voices[0].beats[0].chord = chord;
    }

    // A line of lyrics on the riff, one syllable per struck note from the third bar on.
    model::apply_lyrics_text(
        &mut guitar1.staves[0],
        0,
        2,
        "Up the stairs to the loft we go, [chorus] ev-ery note a step in the glow",
    );

    // Guitar 2: eight bars of 7/8 over seven bars of 4/4.
    let seven_eight = TimeSignature {
        numerator: 7,
        denominator: 8,
    };
    let local_bars = (0..8)
        .map(|k| LocalBar {
            id: ids.next_id(),
            time_signature: seven_eight,
            bar: seven_eight_riff(&mut ids, k),
        })
        .collect();
    guitar2.staves[0].regions.push(MeterRegion {
        id: ids.next_id(),
        first_bar: master_bars[REGION.start].id,
        last_bar: master_bars[REGION.end - 1].id,
        bars: local_bars,
    });

    let tempo = TempoChange {
        id: ids.next_id(),
        bar: 0,
        offset: Rational::ZERO,
        quarters_per_minute: 112.0,
        beats_per_minute: 112.0,
        beat_unit: Rational::new(1, 4),
        ramp_to_next: false,
        text: String::new(),
    };
    Score {
        stylesheet: Default::default(),
        mixer: Default::default(),
        automation: Vec::new(),
        meta: Meta {
            title: TITLE.into(),
            artist: "Taktloft".into(),
            ..Meta::default()
        },
        master_bars,
        sections,
        tempo_changes: vec![tempo],
        tracks: vec![guitar1, guitar2, bass, drums],
    }
}

/// How many bars a new song starts with.
const BLANK_BARS: usize = 16;

/// A new, empty song: one six-string guitar track (standard tuning) named `track`, 16 empty
/// bars of 4/4 at 120 beats per minute, no title.
pub fn blank(track: &str) -> Score {
    let mut ids = IdGen::default();
    let master_bars = (0..BLANK_BARS)
        .map(|_| MasterBar {
            id: ids.next_id(),
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            key_signature: KeySignature {
                accidentals: 0,
                minor: false,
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
    let mut guitar = fretted_track(&mut ids, track, [40, 45, 50, 55, 59, 64]);
    guitar.staves[0].bars = (0..BLANK_BARS).map(|_| empty_bar()).collect();
    let tempo = TempoChange {
        id: ids.next_id(),
        bar: 0,
        offset: Rational::ZERO,
        quarters_per_minute: 120.0,
        beats_per_minute: 120.0,
        beat_unit: Rational::new(1, 4),
        ramp_to_next: false,
        text: String::new(),
    };
    Score {
        stylesheet: Default::default(),
        mixer: Default::default(),
        automation: Vec::new(),
        meta: Meta::default(),
        master_bars,
        sections: Vec::new(),
        tempo_changes: vec![tempo],
        tracks: vec![guitar],
    }
}

fn fretted_track<const N: usize>(ids: &mut IdGen, name: &str, tuning: [u8; N]) -> Track {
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
            gp_type: if N == 4 {
                "electricBass".into()
            } else {
                "electricGuitar".into()
            },
            midi_program: if N == 4 { 33 } else { 29 },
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

fn drum_track(ids: &mut IdGen) -> Track {
    let piece = |name: &str, staff_line, midi_note| DrumPiece {
        name: name.into(),
        staff_line,
        midi_note,
    };
    Track {
        drum_lanes: None,
        notation: Default::default(),
        humanize: Default::default(),
        id: ids.next_id(),
        name: "Drums".into(),
        short_name: "Drums".into(),
        color: [60, 120, 200],
        instrument: Instrument {
            kind: InstrumentKind::Drums,
            gp_type: "drumKit".into(),
            midi_program: 0,
            midi_bank: 0,
            drum_pieces: vec![
                piece("Kick", 8, 35),
                piece("Snare", 3, 38),
                piece("Hi-hat (closed)", -1, 42),
                piece("Crash", -2, 49),
            ],
            pickup: None,
            gp_sound: model::GpSound::default(),
        },
        staves: vec![Staff {
            id: ids.next_id(),
            tuning: Vec::new(),
            capo_fret: 0,
            bars: Vec::new(),
            regions: Vec::new(),
            chords: Vec::new(),
        }],
    }
}

fn duration(value: NoteValue, dots: u8) -> Duration {
    Duration {
        value,
        dots,
        tuplet: None,
    }
}

fn beat(ids: &mut IdGen, duration: Duration, pitches: &[NotePitch]) -> Beat {
    Beat {
        id: ids.next_id(),
        duration,
        grace: None,
        dynamic: Dynamic::MF,
        stroke: None,
        marks: Default::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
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

fn fret(string: u8, fret: u8) -> NotePitch {
    NotePitch::Fretted { string, fret }
}

fn one_voice(beats: Vec<Beat>) -> Bar {
    Bar {
        simile: None,
        clef_octave: None,
        clef: Clef::Treble,
        voices: vec![Voice { slot: 0, beats }],
    }
}

fn empty_bar() -> Bar {
    Bar {
        simile: None,
        clef_octave: None,
        clef: Clef::Treble,
        voices: Vec::new(),
    }
}

/// Power chords in eighths, with a dotted rhythm in every fourth bar.
fn riff(ids: &mut IdGen, bar: usize, root: u8) -> Bar {
    let chord = [fret(0, root), fret(1, root + 2), fret(2, root + 2)];
    let eighth = duration(NoteValue::Eighth, 0);
    let mut beats = Vec::new();
    if bar % 4 == 3 {
        beats.push(beat(ids, duration(NoteValue::Quarter, 1), &chord));
        beats.push(beat(ids, eighth, &chord));
        beats.push(beat(ids, duration(NoteValue::Quarter, 0), &[]));
        beats.push(beat(ids, eighth, &[fret(0, root)]));
        beats.push(beat(ids, eighth, &[fret(0, root + 3)]));
    } else {
        for k in 0..8 {
            let pitches: &[NotePitch] = if k % 4 == 3 { &[fret(0, root)] } else { &chord };
            beats.push(beat(ids, eighth, pitches));
        }
    }
    one_voice(beats)
}

/// Sixteenth-note arpeggios in the verse, held chords elsewhere.
fn arpeggio(ids: &mut IdGen, bar: usize, root: u8) -> Bar {
    if (8..16).contains(&bar) {
        let shape = [(1, root + 2), (2, root + 2), (3, root + 1), (4, root)];
        let beats = (0..16)
            .map(|k| {
                let (string, f) = shape[k % 4];
                beat(ids, duration(NoteValue::Sixteenth, 0), &[fret(string, f)])
            })
            .collect();
        one_voice(beats)
    } else {
        let chord = [fret(2, root + 2), fret(3, root + 2), fret(4, root + 2)];
        one_voice(vec![
            beat(ids, duration(NoteValue::Half, 0), &chord),
            beat(ids, duration(NoteValue::Quarter, 0), &chord),
            beat(ids, duration(NoteValue::Quarter, 0), &[]),
        ])
    }
}

fn bass_line(ids: &mut IdGen, root: u8) -> Bar {
    let eighth = duration(NoteValue::Eighth, 0);
    let beats = (0..8)
        .map(|k| {
            let pitch = if k == 7 {
                fret(0, root + 2)
            } else {
                fret(0, root)
            };
            beat(ids, eighth, &[pitch])
        })
        .collect();
    one_voice(beats)
}

/// Hands (hi-hat, snare, crash) in voice 1, the kick in voice 2.
fn groove(ids: &mut IdGen, bar: usize) -> Bar {
    let drum = |piece| NotePitch::Drum { piece };
    let eighth = duration(NoteValue::Eighth, 0);
    let hands = (0..8)
        .map(|k| {
            let mut pitches = vec![drum(if k == 0 && bar.is_multiple_of(8) {
                CRASH
            } else {
                HI_HAT
            })];
            if k == 2 || k == 6 {
                pitches.push(drum(SNARE));
            }
            beat(ids, eighth, &pitches)
        })
        .collect();
    let quarter = duration(NoteValue::Quarter, 0);
    let feet = vec![
        beat(ids, quarter, &[drum(KICK)]),
        beat(ids, quarter, &[]),
        beat(ids, eighth, &[drum(KICK)]),
        beat(ids, eighth, &[drum(KICK)]),
        beat(ids, quarter, &[]),
    ];
    Bar {
        simile: None,
        clef_octave: None,
        clef: Clef::Neutral,
        voices: vec![
            Voice {
                slot: 0,
                beats: hands,
            },
            Voice {
                slot: 1,
                beats: feet,
            },
        ],
    }
}

/// 7/8 as 2 + 2 + 3 eighths.
fn seven_eight_riff(ids: &mut IdGen, k: usize) -> Bar {
    let eighth = duration(NoteValue::Eighth, 0);
    let frets = [[5u8, 7, 5, 7, 8, 7, 5], [3, 5, 3, 5, 7, 5, 3]][k % 2];
    let beats = frets
        .iter()
        .enumerate()
        .map(|(i, &f)| beat(ids, eighth, &[fret(if i % 2 == 0 { 3 } else { 4 }, f)]))
        .collect();
    one_voice(beats)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_demo_is_a_valid_document_with_a_fitting_region() {
        let score = super::score();
        for staff in score.tracks.iter().flat_map(|t| &t.staves) {
            assert!(score.region_problems(staff).is_empty());
            for bar in &staff.bars {
                for voice in &bar.voices {
                    let fill: timing::Rational = voice.beats.iter().map(|b| b.bar_fill()).sum();
                    assert_eq!(fill, timing::Rational::ONE);
                }
            }
        }
        document::Document::from_score(score).expect("the demo becomes a document");
    }
}
