// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The presets for a new track (the inspector's "add track"; the engine knows no names: the
//! UI words the track), and a track's staff setup: single or grand staff (issue #141).

use document::{NewStaff, NewTrack, Op, VoiceRef};
use model::{Bar, Beat, Clef, Instrument, InstrumentKind, NotePitch, Score, Track, Voice};

use crate::Error;
use crate::edit::Problem;

/// Colours new tracks cycle through.
const COLORS: [[u8; 3]; 6] = [
    [0xd9, 0x6c, 0x2f],
    [0x3a, 0x8f, 0xb7],
    [0x6a, 0xa8, 0x4f],
    [0xb0, 0x5f, 0xb8],
    [0xc9, 0xa2, 0x27],
    [0xc2, 0x4d, 0x4d],
];

/// E2 A2 D3 G3 B3 E4.
const GUITAR: [u8; 6] = [40, 45, 50, 55, 59, 64];
/// E1 A1 D2 G2.
const BASS: [u8; 4] = [28, 33, 38, 43];

fn instrument(kind: InstrumentKind, gp_type: &str, program: u8) -> Instrument {
    Instrument {
        kind,
        gp_type: gp_type.to_string(),
        midi_program: program,
        midi_bank: 0,
        drum_pieces: Vec::new(),
        pickup: None,
        gp_sound: model::GpSound::default(),
    }
}

/// A new track of a preset: "electricGuitar", "acousticGuitar", "bass", "drums" or "piano".
/// `index` (the number of tracks so far) picks its colour.
pub fn new_track(preset: &str, name: String, index: usize) -> Result<NewTrack, Error> {
    let strings = |tuning: &[u8]| NewStaff {
        tuning: tuning.to_vec(),
        capo_fret: 0,
        clef: Clef::Treble,
    };
    let (instrument, staves) = match preset {
        "electricGuitar" => (
            instrument(InstrumentKind::Fretted, "electricGuitar", 27),
            vec![strings(&GUITAR)],
        ),
        "acousticGuitar" => (
            instrument(InstrumentKind::Fretted, "acousticGuitar", 25),
            vec![strings(&GUITAR)],
        ),
        "bass" => (
            instrument(InstrumentKind::Fretted, "electricBass", 33),
            vec![NewStaff {
                clef: Clef::Bass,
                ..strings(&BASS)
            }],
        ),
        "drums" => {
            let mut drums = instrument(InstrumentKind::Drums, "drumKit", 0);
            drums.drum_pieces = model::drums::gm_kit();
            (
                drums,
                vec![NewStaff {
                    tuning: Vec::new(),
                    capo_fret: 0,
                    clef: Clef::Neutral,
                }],
            )
        }
        "piano" => (
            instrument(InstrumentKind::Pitched, "piano", 0),
            vec![
                NewStaff {
                    tuning: Vec::new(),
                    capo_fret: 0,
                    clef: Clef::Treble,
                },
                NewStaff {
                    tuning: Vec::new(),
                    capo_fret: 0,
                    clef: Clef::Bass,
                },
            ],
        ),
        other => return Err(Error::Request(format!("not a track preset: {other}"))),
    };
    Ok(NewTrack {
        short_name: name.chars().take(4).collect(),
        name,
        color: COLORS[index % COLORS.len()],
        instrument,
        staves,
    })
}

/// Makes a single staff a grand staff: a second, empty staff with a bass clef below it.
/// Only for instruments without strings or drums (a piano, a synth): their notes are pitches.
pub fn split_staff(track: &Track) -> Result<Vec<Op>, Error> {
    if track.staves.len() != 1 {
        return Ok(Vec::new());
    }
    if track.instrument.kind != InstrumentKind::Pitched {
        return Err(Error::Request(
            "only a track without strings or drums gets a grand staff".into(),
        ));
    }
    Ok(vec![Op::AddStaff {
        track: track.id,
        staff: NewStaff {
            tuning: Vec::new(),
            capo_fret: 0,
            clef: Clef::Bass,
        },
    }])
}

/// Makes a grand staff (or any track with several staves) a single staff: the notes of the
/// other staves move onto the first, and the others are removed (undo brings them back).
///
/// Bar by bar, a voice of another staff goes into the same voice of the first staff if that
/// one is empty; if both have the same rhythm, its notes join the first staff's beats; else
/// it takes a free voice. When a bar has no voice left for it, nothing changes and
/// [`Problem::CannotMerge`] names the bar (1-based). Staves with a meter of their own aren't
/// merged ([`Problem::CannotMerge`] without a bar).
pub fn merge_staves(score: &Score, track: &Track) -> Result<Vec<Op>, Error> {
    let Some((first, others)) = track.staves.split_first() else {
        return Ok(Vec::new());
    };
    if others.is_empty() {
        return Ok(Vec::new());
    }
    if track.staves.iter().any(|staff| !staff.regions.is_empty()) {
        return Err(Error::Rejected(Problem::CannotMerge, String::new()));
    }
    let mut ops = Vec::new();
    for (index, master) in score.master_bars.iter().enumerate() {
        let Some(original) = first.bars.get(index) else {
            continue;
        };
        let mut merged = original.clone();
        for other in others {
            let Some(bar) = other.bars.get(index) else {
                continue;
            };
            for voice in &bar.voices {
                let mut voice = voice.clone();
                // Chords belong to a staff: those of another staff aren't the first one's.
                for beat in &mut voice.beats {
                    if beat
                        .chord
                        .is_some_and(|chord| !first.chords.iter().any(|c| c.id == chord))
                    {
                        beat.chord = None;
                    }
                }
                if !merge_voice(&mut merged, voice) {
                    return Err(Error::Rejected(
                        Problem::CannotMerge,
                        (index + 1).to_string(),
                    ));
                }
            }
        }
        for voice in &merged.voices {
            let before = original.voices.iter().find(|v| v.slot == voice.slot);
            if before != Some(voice) {
                ops.push(Op::SetVoice {
                    voice: VoiceRef {
                        staff: first.id,
                        bar: master.id,
                        voice: voice.slot,
                    },
                    beats: voice.beats.clone(),
                });
            }
        }
    }
    for other in others {
        ops.push(Op::RemoveStaff {
            track: track.id,
            staff: other.id,
        });
    }
    Ok(ops)
}

/// Puts `voice` into `bar`; false if there is no room for it.
fn merge_voice(bar: &mut Bar, voice: Voice) -> bool {
    if voice.beats.iter().all(Beat::is_rest) {
        return true;
    }
    match bar.voices.iter_mut().find(|v| v.slot == voice.slot) {
        None => {
            insert_voice(bar, voice);
            return true;
        }
        Some(target) if target.beats.iter().all(Beat::is_rest) => {
            target.beats = voice.beats;
            return true;
        }
        Some(target) if same_rhythm(&target.beats, &voice.beats) => {
            if let Some(beats) = joined(&target.beats, &voice.beats) {
                target.beats = beats;
                return true;
            }
        }
        Some(_) => {}
    }
    let Some(slot) = (0..VOICES).find(|&s| !bar.voices.iter().any(|v| v.slot == s)) else {
        return false;
    };
    insert_voice(bar, Voice { slot, ..voice });
    true
}

/// A bar has at most this many voices.
const VOICES: u8 = 4;

fn insert_voice(bar: &mut Bar, voice: Voice) {
    let at = bar.voices.partition_point(|v| v.slot < voice.slot);
    bar.voices.insert(at, voice);
}

fn same_rhythm(a: &[Beat], b: &[Beat]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.duration == b.duration && a.grace == b.grace)
}

/// The beats of `a` with the notes of `b` added, beat by beat; `None` if two notes would
/// meet (the same string or pitch).
fn joined(a: &[Beat], b: &[Beat]) -> Option<Vec<Beat>> {
    a.iter()
        .zip(b)
        .map(|(a, b)| {
            if a.is_rest() {
                return Some(b.clone());
            }
            let mut beat = a.clone();
            for note in &b.notes {
                if beat.notes.iter().any(|n| meet(n.pitch, note.pitch)) {
                    return None;
                }
                beat.notes.push(note.clone());
            }
            Some(beat)
        })
        .collect()
}

fn meet(a: NotePitch, b: NotePitch) -> bool {
    match (a, b) {
        (NotePitch::Fretted { string: a, .. }, NotePitch::Fretted { string: b, .. }) => a == b,
        (a, b) => a == b,
    }
}
