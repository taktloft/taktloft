// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tracks and staves: instruments, drum lanes and groups, tunings, colours and ID lists.

use super::tables::{CLEFS, DRUM_GROUPS, INSTRUMENT_KINDS, OCTAVE_SIGNS, PICKUPS, SIMILES};
use super::{Reader, Result, Writer};
use model::{Bar, BarClef, Clef, DrumGroup, DrumLane, DrumPiece, GpSound, Id, Instrument, Simile};

/// Format version of instruments: version 2 added the pickup and Guitar Pro's sound (version 1
/// instruments have neither), version 3 the mixer volume and pan, version 4 the SoundFont bank
/// or drum kit (#487; older instruments play bank 0, kit 0).
const INSTRUMENT_VERSION: u8 = 4;

/// Stored for "no pickup chosen" and "the file doesn't say".
const NONE: u8 = 0xff;

pub fn encode_instrument(instrument: &Instrument) -> Vec<u8> {
    let mut w = Writer::with_version(64, INSTRUMENT_VERSION);
    w.u8(instrument.kind as u8);
    w.text(&instrument.gp_type);
    w.u8(instrument.midi_program);
    w.u16(instrument.drum_pieces.len() as u16);
    for piece in &instrument.drum_pieces {
        w.text(&piece.name);
        w.u8(piece.staff_line as u8);
        w.u8(piece.midi_note);
    }
    w.u8(instrument.pickup.map_or(NONE, |p| p as u8));
    let sound = &instrument.gp_sound;
    w.text(&sound.soundbank);
    w.text(&sound.name);
    w.text(&sound.category);
    w.u8(sound.pickup_setting.unwrap_or(NONE));
    w.u16(sound.effects.len() as u16);
    for effect in &sound.effects {
        w.text(effect);
    }
    for value in [sound.mixer_volume, sound.mixer_pan] {
        w.u8(u8::from(value.is_some()));
        w.f32(value.unwrap_or(0.0));
    }
    w.u8(instrument.midi_bank);
    w.bytes
}

pub fn decode_instrument(bytes: &[u8]) -> Result<Instrument> {
    let (mut r, version) = Reader::with_versions(bytes, "instrument", INSTRUMENT_VERSION)?;
    let kind = r.lookup(&INSTRUMENT_KINDS)?;
    let gp_type = r.text()?;
    let midi_program = r.u8()?;
    let piece_count = r.u16()?;
    let mut drum_pieces = Vec::with_capacity(usize::from(piece_count));
    for _ in 0..piece_count {
        let name = r.text()?;
        let staff_line = r.u8()? as i8;
        let midi_note = r.u8()?;
        drum_pieces.push(DrumPiece {
            name,
            staff_line,
            midi_note,
        });
    }
    let (mut pickup, mut gp_sound) = (None, GpSound::default());
    if version >= 2 {
        pickup = match r.u8()? {
            NONE => None,
            code => Some(*PICKUPS.get(usize::from(code)).ok_or_else(|| r.damaged())?),
        };
        gp_sound.soundbank = r.text()?;
        gp_sound.name = r.text()?;
        gp_sound.category = r.text()?;
        gp_sound.pickup_setting = Some(r.u8()?).filter(|&s| s != NONE);
        let effects = r.u16()?;
        for _ in 0..effects {
            gp_sound.effects.push(r.text()?);
        }
    }
    if version >= 3 {
        let mut values = [None; 2];
        for value in &mut values {
            let present = r.u8()? != 0;
            let number = r.f32()?;
            *value = present.then_some(number).filter(|v| v.is_finite());
        }
        [gp_sound.mixer_volume, gp_sound.mixer_pan] = values;
    }
    let midi_bank = if version >= 4 { r.u8()? } else { 0 };
    r.finish()?;
    Ok(Instrument {
        kind,
        gp_type,
        midi_program,
        midi_bank,
        drum_pieces,
        pickup,
        gp_sound,
    })
}

/// A list of IDs: the staves of a track.
pub fn encode_ids(ids: &[Id]) -> Vec<u8> {
    let mut w = Writer::new(8 + ids.len() * 12);
    w.u32(ids.len() as u32);
    for &id in ids {
        w.id(id);
    }
    w.bytes
}

pub fn decode_ids(bytes: &[u8]) -> Result<Vec<Id>> {
    let mut r = Reader::new(bytes, "list of IDs")?;
    let count = r.u32()?;
    let mut ids = Vec::new();
    for _ in 0..count {
        ids.push(r.id()?);
    }
    r.finish()?;
    Ok(ids)
}

/// A single ID: an entry of the track list.
pub fn encode_id(id: Id) -> Vec<u8> {
    let mut w = Writer::new(13);
    w.id(id);
    w.bytes
}

pub fn decode_id(bytes: &[u8]) -> Result<Id> {
    let mut r = Reader::new(bytes, "ID")?;
    let id = r.id()?;
    r.finish()?;
    Ok(id)
}

pub fn encode_color(color: [u8; 3]) -> Vec<u8> {
    let mut w = Writer::new(4);
    for channel in color {
        w.u8(channel);
    }
    w.bytes
}

pub fn decode_color(bytes: &[u8]) -> Result<[u8; 3]> {
    let mut r = Reader::new(bytes, "colour")?;
    let color = r.array()?;
    r.finish()?;
    Ok(color)
}

/// The drum grid's lanes of a track, in order: a kind byte (0: a piece of the kit, 1: a General
/// MIDI sound the kit lacks), then the piece index (u16) or the MIDI note (u8).
pub fn encode_drum_lanes(lanes: &[DrumLane]) -> Vec<u8> {
    let mut w = Writer::new(3 + lanes.len() * 3);
    w.u16(lanes.len() as u16);
    for lane in lanes {
        match *lane {
            DrumLane::Piece(index) => {
                w.u8(0);
                w.u16(index);
            }
            DrumLane::Sound(midi) => {
                w.u8(1);
                w.u8(midi);
            }
        }
    }
    w.bytes
}

/// The drum grid's collapsed groups of a track (issue #338): a count, then each group's code.
/// Stored under a key of its own next to the lanes, so readers from before it skip it.
pub fn encode_drum_groups(groups: &[DrumGroup]) -> Vec<u8> {
    let mut w = Writer::new(2 + groups.len());
    w.u8(groups.len() as u8);
    for &group in groups {
        w.u8(group as u8);
    }
    w.bytes
}

pub fn decode_drum_groups(bytes: &[u8]) -> Result<Vec<DrumGroup>> {
    let mut r = Reader::new(bytes, "drum groups")?;
    let count = r.u8()?;
    let mut groups = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        groups.push(r.lookup(&DRUM_GROUPS)?);
    }
    r.finish()?;
    Ok(groups)
}

pub fn decode_drum_lanes(bytes: &[u8]) -> Result<Vec<DrumLane>> {
    let mut r = Reader::new(bytes, "drum lanes")?;
    let count = r.u16()?;
    let mut lanes = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        lanes.push(match r.u8()? {
            0 => DrumLane::Piece(r.u16()?),
            1 => DrumLane::Sound(r.u8()?),
            _ => return Err(r.damaged()),
        });
    }
    r.finish()?;
    Ok(lanes)
}

/// The open strings of a staff as MIDI pitches, lowest string first.
pub fn encode_tuning(tuning: &[u8]) -> Vec<u8> {
    let mut w = Writer::new(1 + tuning.len());
    w.bytes.extend_from_slice(tuning);
    w.bytes
}

pub fn decode_tuning(bytes: &[u8]) -> Result<Vec<u8>> {
    let r = Reader::new(bytes, "tuning")?;
    Ok(r.rest.to_vec())
}

/// What a staff stores about one of its bars besides the notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BarProperties {
    pub clef: BarClef,
    pub simile: Option<Simile>,
}

/// A bar without a simile sign.
impl From<BarClef> for BarProperties {
    fn from(clef: BarClef) -> BarProperties {
        BarProperties { clef, simile: None }
    }
}

impl From<Clef> for BarProperties {
    fn from(clef: Clef) -> BarProperties {
        BarClef::from(clef).into()
    }
}

impl From<&Bar> for BarProperties {
    fn from(bar: &Bar) -> BarProperties {
        BarProperties {
            clef: bar.bar_clef(),
            simile: bar.simile,
        }
    }
}

/// Format version of what a staff stores about a bar: version 2 added the simile sign (#179),
/// version 3 the octave sign of the clef (#177), after a simile sign that can be missing. Only
/// a bar with one is written as that version.
const BAR_VERSION: u8 = 3;

pub fn encode_bar_properties(bar: impl Into<BarProperties>) -> Vec<u8> {
    let bar = bar.into();
    let version = match (bar.clef.octave, bar.simile) {
        (Some(_), _) => BAR_VERSION,
        (None, Some(_)) => 2,
        (None, None) => 1,
    };
    let mut w = Writer::with_version(4, version);
    w.u8(bar.clef.clef as u8);
    if let Some(octave) = bar.clef.octave {
        w.u8(bar.simile.map_or(0, |simile| simile as u8 + 1));
        w.u8(octave as u8);
    } else if let Some(simile) = bar.simile {
        w.u8(simile as u8);
    }
    w.bytes
}

pub fn decode_bar_properties(bytes: &[u8]) -> Result<BarProperties> {
    let (mut r, version) = Reader::with_versions(bytes, "bar", BAR_VERSION)?;
    let clef = r.lookup(&CLEFS)?;
    let (simile, octave) = match version {
        1 => (None, None),
        2 => (Some(r.lookup(&SIMILES)?), None),
        _ => (r.option(&SIMILES)?, Some(r.lookup(&OCTAVE_SIGNS)?)),
    };
    r.finish()?;
    let clef = BarClef { clef, octave };
    Ok(BarProperties { clef, simile })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{VERSION, id};
    use model::*;

    /// The tables are the file format: each entry must sit at the position `as u8` writes.
    #[test]
    fn drum_lanes_keep_their_format_and_groups_have_their_own_value() {
        // The lanes' bytes are as before issue #338: a song saved then still opens.
        let lanes = [DrumLane::Piece(3), DrumLane::Sound(47)];
        let bytes = encode_drum_lanes(&lanes);
        assert_eq!(bytes, [VERSION, 2, 0, 0, 3, 0, 1, 47]);
        assert_eq!(decode_drum_lanes(&bytes).unwrap(), lanes);
        let groups = [DrumGroup::Toms, DrumGroup::Crash, DrumGroup::Percussion];
        let bytes = encode_drum_groups(&groups);
        assert_eq!(decode_drum_groups(&bytes).unwrap(), groups);
        assert!(decode_drum_groups(&bytes[..bytes.len() - 1]).is_err());
        assert!(decode_drum_groups(&[VERSION, 1, 99]).is_err());
    }

    #[test]
    fn track_and_staff_values_round_trip() {
        let drums = Instrument {
            kind: InstrumentKind::Drums,
            gp_type: "drumKit".to_string(),
            midi_program: 0,
            // The Jazz kit.
            midi_bank: 32,
            drum_pieces: vec![
                DrumPiece {
                    name: "Snare (side stick)".to_string(),
                    staff_line: -2,
                    midi_note: 37,
                },
                DrumPiece {
                    name: "Kick".to_string(),
                    staff_line: 7,
                    midi_note: 36,
                },
            ],
            pickup: None,
            gp_sound: GpSound::default(),
        };
        assert_eq!(decode_instrument(&encode_instrument(&drums)), Ok(drums));
        let guitar = Instrument {
            kind: InstrumentKind::Fretted,
            gp_type: "electricGuitar".to_string(),
            midi_program: 30,
            midi_bank: 8,
            drum_pieces: Vec::new(),
            pickup: Some(Pickup::BridgeMiddle),
            gp_sound: GpSound {
                soundbank: "Strat-Guitar".to_string(),
                name: "Clean Strat".to_string(),
                category: "Stringed/Electric Guitars/Clean Guitar".to_string(),
                pickup_setting: Some(3),
                effects: vec![
                    "A02_ComboAmericanClean".to_string(),
                    "E30_EqGEq".to_string(),
                ],
                mixer_volume: Some(0.72),
                mixer_pan: Some(-0.5),
            },
        };
        assert_eq!(
            decode_instrument(&encode_instrument(&guitar)),
            Ok(guitar.clone())
        );
        // Version 1 instruments (before the pickup) still load, without one.
        let mut old = vec![1, 0];
        old.extend_from_slice(&0u32.to_le_bytes());
        old.push(29);
        old.extend_from_slice(&0u16.to_le_bytes());
        let old = decode_instrument(&old).unwrap();
        assert_eq!((old.midi_program, old.pickup), (29, None));
        assert_eq!(old.gp_sound, GpSound::default());
        // Version 2 instruments (before the mixer values) still load, without them.
        let mut v2 = encode_instrument(&guitar);
        v2[0] = 2;
        v2.truncate(v2.len() - 11);
        let v2 = decode_instrument(&v2).unwrap();
        assert_eq!(v2.pickup, Some(Pickup::BridgeMiddle));
        assert_eq!(
            (v2.gp_sound.mixer_volume, v2.gp_sound.mixer_pan),
            (None, None)
        );
        assert_eq!(v2.midi_bank, 0);
        // Version 3 instruments (before the bank) load as bank 0, kit 0 (#487).
        let mut v3 = encode_instrument(&guitar);
        v3[0] = 3;
        v3.pop();
        let v3 = decode_instrument(&v3).unwrap();
        assert_eq!((v3.midi_program, v3.midi_bank), (30, 0));
        assert_eq!(v3.gp_sound, guitar.gp_sound);

        let ids = vec![id(1), id(2), id(3)];
        assert_eq!(decode_ids(&encode_ids(&ids)), Ok(ids));
        assert_eq!(decode_ids(&encode_ids(&[])), Ok(Vec::new()));
        assert_eq!(decode_id(&encode_id(id(4))), Ok(id(4)));
        assert_eq!(decode_color(&encode_color([1, 2, 3])), Ok([1, 2, 3]));

        let tuning = vec![33, 40, 45, 50, 55, 59, 64];
        assert_eq!(decode_tuning(&encode_tuning(&tuning)), Ok(tuning));
        assert_eq!(decode_tuning(&encode_tuning(&[])), Ok(Vec::new()));
        assert_eq!(
            decode_bar_properties(&encode_bar_properties(Clef::Neutral)),
            Ok(Clef::Neutral.into())
        );
        // Without a simile sign it stays as older versions read it.
        assert_eq!(encode_bar_properties(Clef::Bass), [1, Clef::Bass as u8]);
        let octave = Some(OctaveSign::Down15);
        for simile in [None, Some(Simile::DoubleSecond)] {
            let clef = BarClef {
                clef: Clef::Bass,
                octave,
            };
            let bar = BarProperties { clef, simile };
            let bytes = encode_bar_properties(bar);
            assert_eq!(bytes[0], BAR_VERSION);
            assert_eq!(decode_bar_properties(&bytes), Ok(bar));
        }
        for simile in SIMILES {
            let bar = BarProperties {
                clef: Clef::Alto.into(),
                simile: Some(simile),
            };
            let bytes = encode_bar_properties(bar);
            assert_eq!(bytes[0], 2);
            assert_eq!(decode_bar_properties(&bytes), Ok(bar));
        }
    }
}
