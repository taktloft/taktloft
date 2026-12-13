// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A new track from the instrument catalogue (`model::instruments`, #483), and a track's staff
//! setup: single or grand staff (issue #141; with strings on both staves since #553).

use document::{NewStaff, NewTrack, Op, VoiceRef};
use model::{Bar, Beat, Clef, Instrument, InstrumentKind, NotePitch, Score, Track, Voice};

use crate::Error;
use crate::edit::Problem;
use crate::edit::fingering::{Refinger, Stats};

/// Colours new tracks cycle through.
const COLORS: [[u8; 3]; 6] = [
    [0xd9, 0x6c, 0x2f],
    [0x3a, 0x8f, 0xb7],
    [0x6a, 0xa8, 0x4f],
    [0xb0, 0x5f, 0xb8],
    [0xc9, 0xa2, 0x27],
    [0xc2, 0x4d, 0x4d],
];

/// The ids the five presets of the first Add Track dropdown stand for. Anything that still
/// sends one of these words (scripts, older clients) gets the instrument it always did.
const PRESET_ALIASES: [(&str, &str); 5] = [
    ("electricGuitar", "clean-guitar"),
    ("acousticGuitar", "steel-guitar"),
    ("bass", "finger-bass"),
    ("drums", model::instruments::DRUM_KIT),
    ("piano", "acoustic-grand-piano"),
];

/// The catalogue entry for `id`: an id of `model::instruments`, or one of the old preset words
/// ([`PRESET_ALIASES`]).
pub fn instrument_entry(id: &str) -> Result<model::instruments::Entry, Error> {
    let id = PRESET_ALIASES
        .iter()
        .find_map(|&(word, alias)| (word == id).then_some(alias))
        .unwrap_or(id);
    model::instruments::find(id)
        .ok_or_else(|| Error::Request(format!("not an instrument of the catalogue: {id}")))
}

/// A new track of the catalogue entry `instrument` (an id, see [`instrument_entry`]) that
/// starts on the SoundFont's bank (or drum kit) `bank` (0 if `None`). `index` (the number of
/// tracks so far) picks its colour; the engine knows no names: the UI words the track and its
/// abbreviation `short_name` (#573). Without one (a script that sends none) the short name is
/// the first four characters of the name.
pub fn new_track(
    instrument: &str,
    name: String,
    short_name: Option<String>,
    index: usize,
    bank: Option<u8>,
) -> Result<NewTrack, Error> {
    let entry = instrument_entry(instrument)?;
    let bank = bank.unwrap_or(0);
    if bank > 127 {
        return Err(Error::Request(format!("no bank or kit {bank}: 0–127")));
    }
    let staves = entry
        .staves()
        .iter()
        .map(|staff| NewStaff {
            tuning: staff.tuning.to_vec(),
            capo_fret: 0,
            clef: staff.clef,
        })
        .collect();
    Ok(NewTrack {
        short_name: short_name.unwrap_or_else(|| name.chars().take(4).collect()),
        name,
        color: COLORS[index % COLORS.len()],
        instrument: model::Instrument {
            midi_bank: bank,
            ..entry.instrument()
        },
        staves,
    })
}

/// Whether a track of `instrument` can have a grand staff: any instrument but the drums and
/// the guitars and basses (General MIDI 24–39), whose notes belong on one staff.
pub fn takes_grand_staff(instrument: &Instrument) -> bool {
    match instrument.kind {
        InstrumentKind::Drums => false,
        InstrumentKind::Pitched => true,
        InstrumentKind::Fretted => !(24..=39).contains(&instrument.midi_program),
    }
}

/// Makes a single staff a grand staff: a second, empty staff with a bass clef below it, on
/// bass strings where the track has strings (#553). Not for drums, guitars and basses
/// ([`takes_grand_staff`]).
pub fn split_staff(track: &Track) -> Result<Vec<Op>, Error> {
    if track.staves.len() != 1 {
        return Ok(Vec::new());
    }
    if !takes_grand_staff(&track.instrument) {
        return Err(Error::Request(
            "drums, guitars and basses don't get a grand staff".into(),
        ));
    }
    let tuning = if track.instrument.kind == InstrumentKind::Fretted {
        model::instruments::BASS.to_vec()
    } else {
        Vec::new()
    };
    Ok(vec![Op::AddStaff {
        track: track.id,
        staff: NewStaff {
            tuning,
            capo_fret: 0,
            clef: Clef::Bass,
        },
    }])
}

/// Makes a grand staff (or any track with several staves) a single staff: the notes of the
/// other staves move onto the first, and the others are removed (undo brings them back).
/// Notes from a staff with other strings keep their pitch and are fingered again on the
/// first staff's strings (moved by octaves, or left out, as `stats` counts).
///
/// Bar by bar, a voice of another staff goes into the same voice of the first staff if that
/// one is empty; if both have the same rhythm, its notes join the first staff's beats; else
/// it takes a free voice. When a bar has no voice left for it, nothing changes and
/// [`Problem::CannotMerge`] names the bar (1-based). Staves with a meter of their own aren't
/// merged ([`Problem::CannotMerge`] without a bar).
pub fn merge_staves(score: &Score, track: &Track, stats: &mut Stats) -> Result<Vec<Op>, Error> {
    let Some((first, others)) = track.staves.split_first() else {
        return Ok(Vec::new());
    };
    if others.is_empty() {
        return Ok(Vec::new());
    }
    if track.staves.iter().any(|staff| !staff.regions.is_empty()) {
        return Err(Error::Rejected(Problem::CannotMerge, String::new()));
    }
    // Where the strings differ, a note keeps its pitch and gets a place on the first staff's.
    let target_kind = if first.tuning.is_empty() {
        InstrumentKind::Pitched
    } else {
        InstrumentKind::Fretted
    };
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
            let convert = (&other.tuning, other.capo_fret) != (&first.tuning, first.capo_fret);
            for voice in &bar.voices {
                let mut voice = voice.clone();
                if convert {
                    let mut refinger = Refinger::new(
                        &other.tuning,
                        other.capo_fret,
                        target_kind,
                        &first.tuning,
                        first.capo_fret,
                        0,
                    );
                    for beat in &mut voice.beats {
                        refinger.beat(beat, stats);
                    }
                }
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
