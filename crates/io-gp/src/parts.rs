// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `Content/PartConfiguration` of `.gp` and `.gpx` files: which notation each track shows
//! (issue #141). GPIF has no such setting of its own.
//!
//! The format (`knowledge/gp-file-format.md`): a big-endian u32 count of score views; per view
//! a bool byte (multi-rest), a u32 count and one flag byte per track (bit 0 standard notation,
//! bit 1 tab, bit 2 slash (#176), bit 3 numbered); then a u32, the active view. The first view holds
//! every track; the others are the single-track views, which Guitar Pro keeps the same.

use model::{Notation, Score};

use crate::FileInfo;

/// Sets each track's notation from the first score view of `data`. A file without the
/// entry, or one that ends early, leaves the tracks as they are (both notations).
pub(crate) fn apply(data: &[u8], score: &mut Score, info: &mut FileInfo) {
    let Some(flags) = first_view(data) else {
        *info
            .warnings
            .entry("PartConfiguration (unreadable)".to_string())
            .or_default() += 1;
        return;
    };
    for (track, &flags) in score.tracks.iter_mut().zip(flags) {
        // Guitar Pro shows standard notation when no bit is set (alphaTab does the same).
        let flags = if flags & 0x0f == 0 { 0x01 } else { flags };
        if flags & 0x08 != 0 {
            *info
                .not_imported
                .entry("PartConfiguration/numbered notation".to_string())
                .or_default() += 1;
        }
        track.notation = Notation {
            // Numbered notation alone: standard notation stands in for it.
            standard: flags & 0x01 != 0 || flags & 0x07 == 0,
            tab: flags & 0x02 != 0,
            slash: flags & 0x04 != 0,
        };
    }
}

/// The flag bytes of the first score view, one per track.
fn first_view(data: &[u8]) -> Option<&[u8]> {
    let views = u32::from_be_bytes(data.get(..4)?.try_into().ok()?);
    if views == 0 {
        return Some(&[]);
    }
    let count = u32::from_be_bytes(data.get(5..9)?.try_into().ok()?) as usize;
    data.get(9..9usize.checked_add(count)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configuration(flags: &[u8]) -> Vec<u8> {
        let mut data = 1u32.to_be_bytes().to_vec();
        data.push(0);
        data.extend_from_slice(&(flags.len() as u32).to_be_bytes());
        data.extend_from_slice(flags);
        data.extend_from_slice(&0u32.to_be_bytes());
        data
    }

    fn score(tracks: usize) -> Score {
        let track = model::Track {
            id: model::Id {
                origin: 0,
                counter: 0,
            },
            name: String::new(),
            short_name: String::new(),
            color: [0, 0, 0],
            instrument: model::Instrument {
                kind: model::InstrumentKind::Fretted,
                gp_type: String::new(),
                midi_program: 0,
                midi_bank: 0,
                drum_pieces: Vec::new(),
                pickup: None,
                gp_sound: model::GpSound::default(),
            },
            staves: Vec::new(),
            drum_lanes: None,
            notation: Notation::default(),
            humanize: Default::default(),
        };
        Score {
            tracks: vec![track; tracks],
            ..Score::default()
        }
    }

    #[test]
    fn each_track_gets_its_notation() {
        let mut score = score(7);
        let mut info = FileInfo::default();
        apply(
            &configuration(&[3, 2, 1, 0, 6, 4, 8]),
            &mut score,
            &mut info,
        );
        let notations: Vec<Notation> = score.tracks.iter().map(|t| t.notation).collect();
        assert_eq!(
            notations,
            [
                Notation::default(),
                Notation::TAB_ONLY,
                Notation::STANDARD_ONLY,
                // No bit: standard notation, as in Guitar Pro.
                Notation::STANDARD_ONLY,
                Notation {
                    slash: true,
                    ..Notation::TAB_ONLY
                },
                Notation {
                    standard: false,
                    tab: false,
                    slash: true,
                },
                // Numbered notation, which Taktloft doesn't have.
                Notation::STANDARD_ONLY,
            ]
        );
        assert_eq!(info.not_imported["PartConfiguration/numbered notation"], 1);
        assert!(info.warnings.is_empty());
    }

    #[test]
    fn a_damaged_configuration_changes_nothing() {
        let mut score = score(2);
        let mut info = FileInfo::default();
        let data = configuration(&[2, 2]);
        apply(&data[..10], &mut score, &mut info);
        assert!(
            score
                .tracks
                .iter()
                .all(|t| t.notation == Notation::default())
        );
        assert_eq!(info.warnings.len(), 1);
    }
}
