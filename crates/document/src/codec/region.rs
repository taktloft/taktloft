// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Meter regions.

use super::tables::{CLEFS, OCTAVE_SIGNS};
use super::{Reader, Result, Writer};
use model::{Bar, LocalBar, MeterRegion};

/// Version 2 added the octave signs of the clefs (#177); only a region with one is written as
/// version 2.
const REGION_VERSION: u8 = 2;

/// A region with its local bars' IDs, time signatures and clefs. The notes of the local bars
/// are not part of the value: they live in voice lists, like those of every other bar.
pub fn encode_region(region: &MeterRegion) -> Vec<u8> {
    let octaves = region.bars.iter().any(|b| b.bar.clef_octave.is_some());
    let version = if octaves { REGION_VERSION } else { 1 };
    let mut w = Writer::with_version(48 + region.bars.len() * 16, version);
    w.id(region.id);
    w.id(region.first_bar);
    w.id(region.last_bar);
    w.u16(region.bars.len() as u16);
    for local in &region.bars {
        w.id(local.id);
        w.time_signature(local.time_signature);
        w.u8(local.bar.clef as u8);
        if octaves {
            w.u8(local.bar.clef_octave.map_or(0, |sign| sign as u8 + 1));
        }
    }
    w.bytes
}

/// The decoded local bars have no voices yet.
pub fn decode_region(bytes: &[u8]) -> Result<MeterRegion> {
    let (mut r, version) = Reader::with_versions(bytes, "meter region", REGION_VERSION)?;
    let id = r.id()?;
    let first_bar = r.id()?;
    let last_bar = r.id()?;
    let count = r.u16()?;
    let mut bars = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        let id = r.id()?;
        let time_signature = r.time_signature()?;
        let clef = r.lookup(&CLEFS)?;
        let clef_octave = match version {
            1 => None,
            _ => r.option(&OCTAVE_SIGNS)?,
        };
        bars.push(LocalBar {
            id,
            time_signature,
            bar: Bar {
                simile: None,
                clef_octave,
                clef,
                voices: Vec::new(),
            },
        });
    }
    r.finish()?;
    Ok(MeterRegion {
        id,
        first_bar,
        last_bar,
        bars,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::id;
    use model::*;
    use timing::TimeSignature;

    #[test]
    fn regions_round_trip_without_their_notes() {
        let region = MeterRegion {
            id: id(10),
            first_bar: id(11),
            last_bar: id(12),
            bars: vec![
                LocalBar {
                    id: id(13),
                    time_signature: TimeSignature {
                        numerator: 23,
                        denominator: 16,
                    },
                    bar: Bar {
                        simile: None,
                        clef_octave: None,
                        clef: Clef::Bass,
                        voices: Vec::new(),
                    },
                },
                LocalBar {
                    id: id(14),
                    time_signature: TimeSignature {
                        numerator: 13,
                        denominator: 16,
                    },
                    bar: Bar {
                        simile: None,
                        clef_octave: None,
                        clef: Clef::Bass,
                        voices: Vec::new(),
                    },
                },
            ],
        };
        assert_eq!(decode_region(&encode_region(&region)), Ok(region));
    }
}
