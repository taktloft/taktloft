// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which bars a staff plays in each master bar: its own bar, or inside a meter region
//! (polymeter, plan §9) the region's local bars that start there.
//!
//! Local bars have their own bar lines, so a master bar can hold several of them, or none
//! (when a long local bar started in the master bar before), and one can sound past the end
//! of the master bar it starts in. Each is played where it starts, at its own length.

use model::{Bar, Score, Staff};
use timing::{Rational, TimeSignature};

use crate::Occurrence;

/// A bar as a staff plays it, placed in a master bar.
#[derive(Clone, Copy, Debug)]
pub struct PlacedBar<'a> {
    /// Where it starts, in whole notes from the start of the master bar.
    pub offset: Rational,
    pub length: Rational,
    pub time_signature: TimeSignature,
    /// The bar whose beats it plays: for a simile sign (#179) the one that it repeats.
    pub bar: &'a Bar,
}

impl PlacedBar<'_> {
    /// The occurrence of this bar inside `occurrence` (an occurrence of the master bar it is
    /// placed in), for [`crate::beat_times`].
    pub fn within(&self, occurrence: &Occurrence) -> Occurrence {
        Occurrence {
            start: occurrence.start + self.offset,
            length: self.length,
            ..*occurrence
        }
    }
}

/// The bars of one staff, per master bar.
pub struct StaffBars<'a> {
    by_master: Vec<Vec<PlacedBar<'a>>>,
}

impl<'a> StaffBars<'a> {
    pub fn new(score: &Score, staff: &'a Staff) -> Self {
        let starts = score.master_bar_starts();
        let mut by_master: Vec<Vec<PlacedBar<'a>>> = vec![Vec::new(); score.master_bars.len()];
        let mut master = 0;
        for entry in score.staff_timeline(staff) {
            // The master bar the entry starts in.
            while master + 1 < by_master.len() && starts[master + 1] <= entry.start {
                master += 1;
            }
            let Some(slot) = by_master.get_mut(master) else {
                break;
            };
            slot.push(PlacedBar {
                offset: entry.start - starts[master],
                length: entry.length,
                time_signature: entry.time_signature,
                bar: entry.played,
            });
        }
        StaffBars { by_master }
    }

    /// The bars that start in master bar `master`, in order.
    pub fn in_master(&self, master: usize) -> &[PlacedBar<'a>] {
        self.by_master.get(master).map_or(&[], Vec::as_slice)
    }

    /// Every bar of the staff, in order.
    pub fn all(&self) -> impl Iterator<Item = &PlacedBar<'a>> {
        self.by_master.iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{
        Clef, IdGen, Instrument, InstrumentKind, KeySignature, LocalBar, MasterBar, Meta,
        MeterRegion, Track, TripletFeel,
    };

    fn ts(numerator: u8, denominator: u8) -> TimeSignature {
        TimeSignature {
            numerator,
            denominator,
        }
    }

    fn bar() -> Bar {
        Bar {
            simile: None,
            clef_octave: None,
            clef: Clef::Treble,
            voices: Vec::new(),
        }
    }

    /// Four bars of 4/4; the staff has a region over bars 1–2 with `local` bars.
    fn score(local: &[TimeSignature]) -> Score {
        let mut ids = IdGen::default();
        let master_bars: Vec<MasterBar> = (0..4)
            .map(|_| MasterBar {
                id: ids.next_id(),
                time_signature: ts(4, 4),
                key_signature: KeySignature::default(),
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
        let region = MeterRegion {
            id: ids.next_id(),
            first_bar: master_bars[1].id,
            last_bar: master_bars[2].id,
            bars: local
                .iter()
                .map(|&time_signature| LocalBar {
                    id: ids.next_id(),
                    time_signature,
                    bar: bar(),
                })
                .collect(),
        };
        Score {
            stylesheet: Default::default(),
            mixer: Default::default(),
            automation: Vec::new(),
            meta: Meta::default(),
            master_bars,
            sections: Vec::new(),
            tempo_changes: Vec::new(),
            tracks: vec![Track {
                drum_lanes: None,
                notation: Default::default(),
                humanize: Default::default(),
                id: ids.next_id(),
                name: "Guitar".into(),
                short_name: "Gtr".into(),
                color: [0, 0, 0],
                instrument: Instrument {
                    kind: InstrumentKind::Fretted,
                    gp_type: String::new(),
                    midi_program: 29,
                    midi_bank: 0,
                    drum_pieces: Vec::new(),
                    pickup: None,
                    gp_sound: Default::default(),
                },
                staves: vec![Staff {
                    id: ids.next_id(),
                    tuning: vec![40, 45, 50, 55, 59, 64],
                    capo_fret: 0,
                    bars: (0..4).map(|_| bar()).collect(),
                    regions: vec![region],
                    chords: Vec::new(),
                }],
            }],
        }
    }

    fn offsets(bars: &StaffBars, master: usize) -> Vec<(Rational, Rational)> {
        bars.in_master(master)
            .iter()
            .map(|b| (b.offset, b.length))
            .collect()
    }

    #[test]
    fn local_bars_are_placed_in_the_master_bar_they_start_in() {
        // Two bars of 4/4 = 16 eighths = 7/8 + 7/8 + 2/8.
        let score = score(&[ts(7, 8), ts(7, 8), ts(2, 8)]);
        let staff = &score.tracks[0].staves[0];
        let bars = StaffBars::new(&score, staff);
        let r = Rational::new;
        assert_eq!(offsets(&bars, 0), [(r(0, 1), r(1, 1))]);
        // The second 7/8 starts in master bar 1 and sounds into master bar 2.
        assert_eq!(offsets(&bars, 1), [(r(0, 1), r(7, 8)), (r(7, 8), r(7, 8))]);
        assert_eq!(offsets(&bars, 2), [(r(3, 4), r(1, 4))]);
        assert_eq!(offsets(&bars, 3), [(r(0, 1), r(1, 1))]);
        assert_eq!(bars.all().count(), 5);
    }

    #[test]
    fn a_master_bar_can_hold_no_bar_of_the_staff() {
        // One long local bar covers both master bars.
        let score = score(&[ts(8, 4)]);
        let bars = StaffBars::new(&score, &score.tracks[0].staves[0]);
        assert_eq!(bars.in_master(1).len(), 1);
        assert_eq!(bars.in_master(1)[0].length, Rational::integer(2));
        assert!(bars.in_master(2).is_empty());
    }
}
