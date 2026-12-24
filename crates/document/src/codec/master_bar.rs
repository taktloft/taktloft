// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Master bars and the sections that start at them.

use super::tables::{
    DIRECTION_JUMPS, DIRECTION_TARGETS, FERMATA_KINDS, SWING_GRIDS, TRIPLET_FEELS,
};
use super::{DecodeError, Reader, Result, Writer};
use model::{Fermata, Groove, GrooveTemplate, Id, KeySignature, MasterBar, set_fermata};
use timing::Rational;

/// Format version of master bars: version 2 added the groove of the section that starts there.
/// Only a bar whose section has a groove is written as version 2, so an older build refuses
/// exactly those bars as too new instead of dropping the groove. Version 3 added a second
/// byte of flags at the end, for a pickup bar and fermatas; only a bar with one of them is
/// written as version 3.
const MASTER_BAR_VERSION: u8 = 3;
const MASTER_BAR_VERSION_GROOVE: u8 = 2;

// Master bar flags.
const REPEAT_START: u8 = 1 << 0;
const REPEAT_END: u8 = 1 << 1;
const DOUBLE_BAR: u8 = 1 << 2;
const FREE_TIME: u8 = 1 << 3;
const HAS_SECTION: u8 = 1 << 4;
const MINOR_KEY: u8 = 1 << 5;
/// Master bar version 2: the section has a groove (written after the section's name).
const HAS_GROOVE: u8 = 1 << 6;

// The second byte of flags (master bar version 3).
const PICKUP: u8 = 1 << 0;
/// The fermatas follow: how many, then each one's kind, Guitar Pro length and position.
const FERMATAS: u8 = 1 << 1;
/// The Guitar Pro length of a fermata that has none.
const NO_LENGTH: u8 = u8::MAX;

/// The section that starts at a master bar. It is stored with the bar, so it moves with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionMark {
    pub id: Id,
    pub letter: String,
    pub name: String,
    pub groove: Option<Groove>,
}

pub fn encode_master_bar(bar: &MasterBar, section: Option<&SectionMark>) -> Vec<u8> {
    let groove = section.and_then(|s| s.groove);
    let version = if bar.pickup || !bar.fermatas.is_empty() {
        MASTER_BAR_VERSION
    } else if groove.is_some() {
        MASTER_BAR_VERSION_GROOVE
    } else {
        1
    };
    let mut w = Writer::with_version(40, version);
    w.id(bar.id);
    w.time_signature(bar.time_signature);
    w.u8(bar.key_signature.accidentals as u8);
    let mut flags = 0;
    for (flag, on) in [
        (REPEAT_START, bar.repeat_start),
        (REPEAT_END, bar.repeat_end.is_some()),
        (DOUBLE_BAR, bar.double_bar),
        (FREE_TIME, bar.free_time),
        (HAS_SECTION, section.is_some()),
        (HAS_GROOVE, groove.is_some()),
        (MINOR_KEY, bar.key_signature.minor),
    ] {
        if on {
            flags |= flag;
        }
    }
    w.u8(flags);
    w.u32(bar.repeat_end.unwrap_or(0));
    w.u32(bar.alternate_endings);
    w.u8(bar.triplet_feel as u8);
    w.u8(bar.targets.len() as u8);
    for &target in &bar.targets {
        w.u8(target as u8);
    }
    w.u8(bar.jumps.len() as u8);
    for &jump in &bar.jumps {
        w.u8(jump as u8);
    }
    if let Some(section) = section {
        w.id(section.id);
        w.text(&section.letter);
        w.text(&section.name);
        if let Some(groove) = &section.groove {
            w.u8(SWING_GRIDS
                .iter()
                .position(|&g| g == groove.grid)
                .unwrap_or(0) as u8);
            // A valid swing is between 1/2 and 3/4: both parts fit in 16 bits.
            w.u16(groove.swing.num() as u16);
            w.u16(groove.swing.den() as u16);
            w.u8(groove.template.map_or(0, |t| {
                GrooveTemplate::ALL
                    .iter()
                    .position(|&a| a == t)
                    .unwrap_or(0) as u8
                    + 1
            }));
            w.u8(groove.amount);
        }
    }
    if version >= MASTER_BAR_VERSION {
        let mut more = 0;
        if bar.pickup {
            more |= PICKUP;
        }
        if !bar.fermatas.is_empty() {
            more |= FERMATAS;
        }
        w.u8(more);
        if !bar.fermatas.is_empty() {
            // One per position: more than 255 can't be drawn, let alone played.
            let fermatas = bar.fermatas.iter().take(usize::from(u8::MAX));
            w.u8(fermatas.len() as u8);
            for fermata in fermatas {
                w.u8(fermata.kind as u8);
                w.u8(fermata.gp_length.unwrap_or(NO_LENGTH));
                w.rational(fermata.offset);
            }
        }
    }
    w.bytes
}

/// The ID of an encoded master bar, without decoding the rest.
pub fn master_bar_id(bytes: &[u8]) -> Result<Id> {
    Reader::with_versions(bytes, "master bar", MASTER_BAR_VERSION)?
        .0
        .id()
}

pub fn decode_master_bar(bytes: &[u8]) -> Result<(MasterBar, Option<SectionMark>)> {
    let (mut r, version) = Reader::with_versions(bytes, "master bar", MASTER_BAR_VERSION)?;
    let id = r.id()?;
    let time_signature = r.time_signature()?;
    let accidentals = r.u8()? as i8;
    let flags = r.u8()?;
    let repeat_count = r.u32()?;
    let alternate_endings = r.u32()?;
    let triplet_feel = r.lookup(&TRIPLET_FEELS)?;
    let target_count = r.u8()?;
    let mut targets = Vec::with_capacity(usize::from(target_count));
    for _ in 0..target_count {
        targets.push(r.lookup(&DIRECTION_TARGETS)?);
    }
    let jump_count = r.u8()?;
    let mut jumps = Vec::with_capacity(usize::from(jump_count));
    for _ in 0..jump_count {
        jumps.push(r.lookup(&DIRECTION_JUMPS)?);
    }
    let section = if flags & HAS_SECTION != 0 {
        let id = r.id()?;
        let letter = r.text()?;
        let name = r.text()?;
        let groove = if flags & HAS_GROOVE != 0 {
            let grid = r.lookup(&SWING_GRIDS)?;
            let (num, den) = (r.u16()?, r.u16()?);
            let template = match r.u8()? {
                0 => None,
                n => Some(
                    *GrooveTemplate::ALL
                        .get(usize::from(n) - 1)
                        .ok_or(DecodeError::Damaged { what: "master bar" })?,
                ),
            };
            let amount = r.u8()?;
            if den == 0 {
                return Err(DecodeError::Damaged { what: "master bar" });
            }
            let groove = Groove {
                grid,
                swing: Rational::new(i64::from(num), i64::from(den)),
                template,
                amount,
            };
            if !groove.is_valid() {
                return Err(DecodeError::Damaged { what: "master bar" });
            }
            Some(groove)
        } else {
            None
        };
        Some(SectionMark {
            id,
            letter,
            name,
            groove,
        })
    } else {
        None
    };
    let more = if version >= MASTER_BAR_VERSION {
        r.u8()?
    } else {
        0
    };
    let mut fermatas = Vec::new();
    if more & FERMATAS != 0 {
        for _ in 0..r.u8()? {
            let kind = r.lookup(&FERMATA_KINDS)?;
            let length = r.u8()?;
            let offset = r.rational()?;
            let gp_length = (length != NO_LENGTH).then_some(length);
            let fermata = Fermata {
                offset,
                kind,
                gp_length,
            };
            set_fermata(&mut fermatas, fermata);
        }
    }
    r.finish()?;
    let bar = MasterBar {
        id,
        time_signature,
        key_signature: KeySignature {
            accidentals,
            minor: flags & MINOR_KEY != 0,
        },
        repeat_start: flags & REPEAT_START != 0,
        repeat_end: (flags & REPEAT_END != 0).then_some(repeat_count),
        alternate_endings,
        targets,
        jumps,
        triplet_feel,
        double_bar: flags & DOUBLE_BAR != 0,
        free_time: flags & FREE_TIME != 0,
        pickup: more & PICKUP != 0,
        fermatas,
    };
    Ok((bar, section))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::id;
    use model::*;
    use timing::{Rational, TimeSignature};

    #[test]
    fn master_bars_round_trip() {
        let bar = MasterBar {
            id: id(5),
            time_signature: TimeSignature {
                numerator: 23,
                denominator: 16,
            },
            key_signature: KeySignature {
                accidentals: -3,
                minor: true,
            },
            repeat_start: true,
            repeat_end: Some(4),
            alternate_endings: 0b101,
            targets: vec![DirectionTarget::Segno, DirectionTarget::Fine],
            jumps: vec![DirectionJump::DaDoubleCoda],
            triplet_feel: TripletFeel::Scottish16th,
            double_bar: true,
            free_time: true,
            pickup: false,
            fermatas: Vec::new(),
        };
        let section = SectionMark {
            id: id(6),
            letter: "B".to_string(),
            name: "Chorus ♯2".to_string(),
            groove: None,
        };
        let bytes = encode_master_bar(&bar, Some(&section));
        assert_eq!(bytes[0], 1, "a bar without a groove stays version 1");
        assert_eq!(
            decode_master_bar(&bytes),
            Ok((bar.clone(), Some(section.clone())))
        );
        assert_eq!(master_bar_id(&bytes), Ok(bar.id));

        let grooved = SectionMark {
            groove: Some(Groove {
                grid: SwingGrid::Sixteenth,
                swing: Rational::new(7, 12),
                template: Some(GrooveTemplate::Backbeat),
                amount: 65,
            }),
            ..section
        };
        let bytes = encode_master_bar(&bar, Some(&grooved));
        assert_eq!(bytes[0], 2);
        assert_eq!(
            decode_master_bar(&bytes),
            Ok((bar.clone(), Some(grooved.clone())))
        );
        assert_eq!(master_bar_id(&bytes), Ok(bar.id));
        // A damaged groove (swing beyond 3/4) is refused, not played.
        let mut damaged = bytes.clone();
        let at = damaged.len() - 6;
        damaged[at..at + 4].copy_from_slice(&[9, 0, 10, 0]);
        assert_eq!(
            decode_master_bar(&damaged),
            Err(DecodeError::Damaged { what: "master bar" })
        );

        let plain = MasterBar {
            repeat_start: false,
            repeat_end: None,
            targets: Vec::new(),
            jumps: Vec::new(),
            ..bar
        };
        let bytes = encode_master_bar(&plain, None);
        assert_eq!(decode_master_bar(&bytes), Ok((plain.clone(), None)));

        // Only a pickup bar or a fermata needs version 3.
        let pickup = MasterBar {
            pickup: true,
            ..plain
        };
        let bytes = encode_master_bar(&pickup, None);
        assert_eq!(bytes[0], 3);
        assert_eq!(decode_master_bar(&bytes), Ok((pickup.clone(), None)));
        let bytes = encode_master_bar(&pickup, Some(&grooved));
        assert_eq!(
            decode_master_bar(&bytes),
            Ok((pickup.clone(), Some(grooved)))
        );
        let long = Fermata::new(Rational::new(3, 4), FermataKind::Long);
        let held = MasterBar {
            pickup: false,
            fermatas: vec![
                Fermata {
                    offset: Rational::new(1, 12),
                    kind: FermataKind::Short,
                    gp_length: Some(100),
                },
                long,
            ],
            ..pickup.clone()
        };
        let bytes = encode_master_bar(&held, None);
        assert_eq!(bytes[0], 3);
        assert_eq!(decode_master_bar(&bytes), Ok((held.clone(), None)));
        let both = MasterBar {
            pickup: true,
            ..held
        };
        let bytes = encode_master_bar(&both, None);
        assert_eq!(decode_master_bar(&bytes), Ok((both, None)));
    }
}
