// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The presets for a new track (the inspector's "add track"). The engine knows no names:
//! the UI words the track.

use document::{NewStaff, NewTrack};
use model::{Clef, Instrument, InstrumentKind};

use crate::Error;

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
