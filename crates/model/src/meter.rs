// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Polymeter: meter regions (plan §9).
//!
//! The master bars are the grid every track shares. A staff can have **meter regions**: a
//! range of master bars in which it uses its own bars with their own time signatures, for
//! example a guitar cycling through 23/16 while the drums stay in 4/4. Sixteen bars of 23/16
//! fill exactly 23 bars of 4/4, so both meet again on a master bar line.
//!
//! A region names its first and last master bar by ID and owns its local bars. Its local bars
//! should add up to the length of the master bars it covers; when a riff doesn't fit, the last
//! local bar is simply shorter. Nothing here is enforced while editing: a region that no
//! longer fits (someone inserted a master bar inside it, deleted its first bar, …) is
//! **reported** by [`Score::region_problems`], never repaired or dropped silently, in the
//! same way as an overfull bar (plan §9, rule 4).

use timing::{Rational, TimeSignature};

use crate::{Bar, Id, Score, Staff};

/// A range of master bars in which a staff has its own bars.
#[derive(Clone, Debug, PartialEq)]
pub struct MeterRegion {
    pub id: Id,
    /// The first master bar the region covers.
    pub first_bar: Id,
    /// The last master bar the region covers (may be the same as `first_bar`).
    pub last_bar: Id,
    /// The staff's own bars, in order. They replace the staff's bars of the covered range.
    pub bars: Vec<LocalBar>,
}

/// A bar that belongs to one staff only, inside a [`MeterRegion`].
#[derive(Clone, Debug, PartialEq)]
pub struct LocalBar {
    pub id: Id,
    pub time_signature: TimeSignature,
    pub bar: Bar,
}

/// What is wrong with a meter region. The score stays usable in every case.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RegionProblem {
    /// The first or last master bar no longer exists, or the last one is before the first.
    /// The region is ignored: the staff shows its ordinary bars.
    BrokenRange,
    /// The region shares master bars with another region of the same staff, which wins (the
    /// one that starts earlier; if both start on the same bar, the one with the smaller ID).
    /// The region is ignored.
    Overlap { other: Id },
    /// The local bars don't add up to the master bars they replace. The region is still
    /// used; the staff is out of step with the others until the next master bar line after
    /// the region.
    LengthMismatch { master: Rational, local: Rational },
    /// A section starts inside the region. Regions must stay inside one section, so that the
    /// arranger can move sections without cutting a region in two. The region is still used.
    CrossesSection,
}

/// One bar of a staff as it is laid out and played: a master bar or a region's local bar.
#[derive(Clone, Copy, Debug)]
pub struct TimelineBar<'a> {
    /// The master bar's ID, or the local bar's.
    pub id: Id,
    /// The region the bar belongs to, if it is a local bar.
    pub region: Option<Id>,
    /// Where the bar starts, in whole notes from the beginning of the song as written
    /// (repeats not unrolled).
    pub start: Rational,
    /// How long the bar is: its time signature's length, less for a pickup bar.
    pub length: Rational,
    pub time_signature: TimeSignature,
    pub bar: &'a Bar,
    /// The bar whose beats it plays: itself, or the one its simile sign repeats (#179).
    pub played: &'a Bar,
}

/// A region whose range exists, with the indices of its first and last master bar.
struct PlacedRegion<'a> {
    first: usize,
    last: usize,
    region: &'a MeterRegion,
}

/// Whether one of the regions that are in use covers the master bar.
fn covered(placed: &[PlacedRegion], bar: usize) -> bool {
    let mut free = 0;
    placed.iter().any(|p| {
        // One that starts inside a region already used loses.
        let used = p.first >= free;
        free = if used { p.last + 1 } else { free };
        used && (p.first..=p.last).contains(&bar)
    })
}

impl Score {
    /// Index of the master bar with this ID.
    pub fn master_bar_index(&self, id: Id) -> Option<usize> {
        self.master_bars.iter().position(|bar| bar.id == id)
    }

    /// Where each master bar starts, in whole notes from the beginning of the song as
    /// written. One entry more than there are master bars: the last one is the song's length.
    pub fn master_bar_starts(&self) -> Vec<Rational> {
        let mut starts = Vec::with_capacity(self.master_bars.len() + 1);
        let mut position = Rational::ZERO;
        starts.push(position);
        for length in self.lengths() {
            position += length;
            starts.push(position);
        }
        starts
    }

    /// How long each master bar is: only the first one can be a pickup.
    fn lengths(&self) -> impl Iterator<Item = Rational> {
        let bars = self.master_bars.iter().enumerate();
        bars.map(|(index, bar)| match index {
            0 => self.bar_length(0),
            _ => bar.time_signature.bar_length(),
        })
    }

    /// The staff's regions whose range exists, ordered by first bar, then by ID. The order
    /// doesn't depend on the order in `staff.regions`, so every replica agrees on which of
    /// two overlapping regions wins.
    fn placed_regions<'a>(&self, staff: &'a Staff) -> Vec<PlacedRegion<'a>> {
        let mut placed: Vec<PlacedRegion<'a>> = staff
            .regions
            .iter()
            .filter_map(|region| {
                let first = self.master_bar_index(region.first_bar)?;
                let last = self.master_bar_index(region.last_bar)?;
                (first <= last).then_some(PlacedRegion {
                    first,
                    last,
                    region,
                })
            })
            .collect();
        placed.sort_by_key(|p| (p.first, p.region.id));
        placed
    }

    /// Whether a staff has a meter region's bars in place of this master bar.
    pub fn in_region(&self, staff: &Staff, bar: usize) -> bool {
        !staff.regions.is_empty() && covered(&self.placed_regions(staff), bar)
    }

    /// Everything that is wrong with the staff's meter regions, as (region ID, problem).
    /// Empty when all regions fit.
    pub fn region_problems(&self, staff: &Staff) -> Vec<(Id, RegionProblem)> {
        // Most staves: without this, layout would add up the whole song for each of them.
        if staff.regions.is_empty() {
            return Vec::new();
        }
        let mut problems = Vec::new();
        let placed = self.placed_regions(staff);
        for region in &staff.regions {
            if !placed.iter().any(|p| p.region.id == region.id) {
                problems.push((region.id, RegionProblem::BrokenRange));
            }
        }

        let starts = self.master_bar_starts();
        // Last master bar of the previous region that is in use, and that region's ID.
        let mut previous: Option<(usize, Id)> = None;
        for p in &placed {
            if let Some((last, other)) = previous
                && p.first <= last
            {
                problems.push((p.region.id, RegionProblem::Overlap { other }));
                continue;
            }
            previous = Some((p.last, p.region.id));

            let master = starts[p.last + 1] - starts[p.first];
            let local: Rational = p
                .region
                .bars
                .iter()
                .map(|bar| bar.time_signature.bar_length())
                .sum();
            if master != local {
                problems.push((p.region.id, RegionProblem::LengthMismatch { master, local }));
            }
            let crosses_section = self
                .sections
                .iter()
                .any(|section| section.first_bar > p.first && section.first_bar <= p.last);
            if crosses_section {
                problems.push((p.region.id, RegionProblem::CrossesSection));
            }
        }
        problems
    }

    /// The bars of a staff in the order they are laid out and played: master bars, and inside
    /// a meter region its local bars instead. Regions with a broken range and regions that
    /// lose an overlap are ignored (see [`RegionProblem`]).
    ///
    /// Local bars start where the previous local bar ends, so inside a region the staff's bar
    /// lines are independent of the master bar lines; layout aligns staves by `start`, not by
    /// bar (plan §11).
    pub fn staff_timeline<'a>(&self, staff: &'a Staff) -> Vec<TimelineBar<'a>> {
        // Every edit asks for this, for whole songs: each length is worked out once.
        let mut end = Rational::ZERO;
        let spans: Vec<(Rational, Rational)> = self
            .lengths()
            .map(|length| {
                let start = end;
                end += length;
                (start, length)
            })
            .collect();
        let placed = self.placed_regions(staff);
        let mut timeline = Vec::with_capacity(self.master_bars.len());
        let mut regions = placed.iter().peekable();
        // What each master bar plays, for the simile signs after it, if there are any.
        let signs = staff.bars.iter().any(|bar| bar.simile.is_some());
        let mut played: Vec<Option<&Bar>> = Vec::new();
        let mut index = 0;
        while index < self.master_bars.len() {
            // Skip regions that start inside a region already used (overlaps).
            while regions.peek().is_some_and(|p| p.first < index) {
                regions.next();
            }
            if let Some(p) = regions.peek()
                && p.first == index
            {
                let mut start = spans[index].0;
                for local in &p.region.bars {
                    timeline.push(TimelineBar {
                        id: local.id,
                        region: Some(p.region.id),
                        start,
                        length: local.time_signature.bar_length(),
                        time_signature: local.time_signature,
                        bar: &local.bar,
                        played: &local.bar,
                    });
                    start += local.time_signature.bar_length();
                }
                index = p.last + 1;
                if signs {
                    played.resize(index, None);
                }
                regions.next();
                continue;
            }
            let master = &self.master_bars[index];
            // A staff normally has one bar per master bar; a staff that is too short simply
            // ends early instead of panicking here.
            let Some(bar) = staff.bars.get(index) else {
                break;
            };
            let mut source = bar;
            if signs {
                let simile = self.simile_outside(staff, index, &|i| covered(&placed, i));
                let before = simile.and_then(|s| index.checked_sub(s.back()));
                source = before.and_then(|b| *played.get(b)?).unwrap_or(bar);
                played.push(Some(source));
            }
            let (start, length) = spans[index];
            timeline.push(TimelineBar {
                id: master.id,
                region: None,
                start,
                length,
                time_signature: master.time_signature,
                bar,
                played: source,
            });
            index += 1;
        }
        timeline
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        Clef, IdGen, Instrument, InstrumentKind, KeySignature, MasterBar, Section, Track,
        TripletFeel,
    };

    fn signature(numerator: u8, denominator: u8) -> TimeSignature {
        TimeSignature {
            numerator,
            denominator,
        }
    }

    fn master_bar(ids: &mut IdGen, time_signature: TimeSignature) -> MasterBar {
        MasterBar {
            id: ids.next_id(),
            time_signature,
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

    /// A score with one track, one staff and `bars` master bars of 4/4.
    pub(crate) fn score_in_four_four(ids: &mut IdGen, bars: usize) -> Score {
        let master_bars: Vec<MasterBar> = (0..bars)
            .map(|_| master_bar(ids, signature(4, 4)))
            .collect();
        let staff = Staff {
            id: ids.next_id(),
            tuning: vec![40, 45, 50, 55, 59, 64],
            capo_fret: 0,
            bars: (0..bars).map(|_| empty_bar()).collect(),
            regions: Vec::new(),
            chords: Vec::new(),
        };
        let track = Track {
            drum_lanes: None,
            notation: Default::default(),
            humanize: Default::default(),
            id: ids.next_id(),
            name: "Guitar".to_string(),
            short_name: "Gtr.".to_string(),
            color: [0, 0, 0],
            instrument: Instrument {
                kind: InstrumentKind::Fretted,
                gp_type: "electricGuitar".to_string(),
                midi_program: 30,
                midi_bank: 0,
                drum_pieces: Vec::new(),
                pickup: None,
                gp_sound: crate::GpSound::default(),
            },
            staves: vec![staff],
        };
        Score {
            master_bars,
            tracks: vec![track],
            ..Score::default()
        }
    }

    fn region(
        ids: &mut IdGen,
        score: &Score,
        first: usize,
        last: usize,
        signatures: &[TimeSignature],
    ) -> MeterRegion {
        MeterRegion {
            id: ids.next_id(),
            first_bar: score.master_bars[first].id,
            last_bar: score.master_bars[last].id,
            bars: signatures
                .iter()
                .map(|&time_signature| LocalBar {
                    id: ids.next_id(),
                    time_signature,
                    bar: empty_bar(),
                })
                .collect(),
        }
    }

    fn staff(score: &Score) -> &Staff {
        &score.tracks[0].staves[0]
    }

    fn add_region(score: &mut Score, region: MeterRegion) {
        score.tracks[0].staves[0].regions.push(region);
    }

    #[test]
    fn sixteen_bars_of_23_16_fill_23_bars_of_4_4() {
        let mut ids = IdGen::default();
        // 2 bars before the region, 23 inside, 2 after.
        let mut score = score_in_four_four(&mut ids, 27);
        let riff = region(&mut ids, &score, 2, 24, &[signature(23, 16); 16]);
        let riff_id = riff.id;
        add_region(&mut score, riff);

        assert_eq!(score.region_problems(staff(&score)), Vec::new());

        let timeline = score.staff_timeline(staff(&score));
        assert_eq!(timeline.len(), 2 + 16 + 2);
        // Before the region: master bars.
        assert_eq!(timeline[1].id, score.master_bars[1].id);
        assert_eq!(timeline[1].region, None);
        assert_eq!(timeline[1].start, Rational::integer(1));
        // Inside: local bars, each 23/16 after the previous one.
        assert_eq!(timeline[2].region, Some(riff_id));
        assert_eq!(timeline[2].start, Rational::integer(2));
        assert_eq!(timeline[2].time_signature, signature(23, 16));
        assert_eq!(
            timeline[3].start,
            Rational::integer(2) + Rational::new(23, 16)
        );
        // After: back on the shared grid, exactly on the master bar line.
        let after = &timeline[2 + 16];
        assert_eq!(after.id, score.master_bars[25].id);
        assert_eq!(after.start, Rational::integer(25));
        let last_local = &timeline[2 + 15];
        assert_eq!(
            last_local.start + last_local.time_signature.bar_length(),
            after.start
        );
    }

    #[test]
    fn a_shorter_last_bar_makes_a_riff_fit() {
        let mut ids = IdGen::default();
        let mut score = score_in_four_four(&mut ids, 4);
        // 4 bars of 4/4 are 64 sixteenths: 23 + 23 + 18.
        let riff = region(
            &mut ids,
            &score,
            0,
            3,
            &[signature(23, 16), signature(23, 16), signature(18, 16)],
        );
        add_region(&mut score, riff);
        assert_eq!(score.region_problems(staff(&score)), Vec::new());
        assert_eq!(score.staff_timeline(staff(&score)).len(), 3);
    }

    #[test]
    fn a_master_bar_inserted_inside_a_region_is_reported_not_repaired() {
        let mut ids = IdGen::default();
        let mut score = score_in_four_four(&mut ids, 4);
        let riff = region(&mut ids, &score, 1, 2, &[signature(2, 4); 4]);
        let riff_id = riff.id;
        add_region(&mut score, riff);
        assert_eq!(score.region_problems(staff(&score)), Vec::new());

        // A collaborator inserts a 3/4 bar between the region's two master bars.
        score
            .master_bars
            .insert(2, master_bar(&mut ids, signature(3, 4)));
        score.tracks[0].staves[0].bars.insert(2, empty_bar());

        assert_eq!(
            score.region_problems(staff(&score)),
            vec![(
                riff_id,
                RegionProblem::LengthMismatch {
                    master: Rational::new(11, 4),
                    local: Rational::integer(2),
                }
            )]
        );
        // The region is still used, and the staff is back on the grid after it.
        let timeline = score.staff_timeline(staff(&score));
        assert_eq!(timeline.len(), 1 + 4 + 1);
        assert_eq!(timeline[5].id, score.master_bars[4].id);
        assert_eq!(timeline[5].start, Rational::new(15, 4));
    }

    #[test]
    fn a_region_whose_first_bar_was_deleted_is_ignored_and_reported() {
        let mut ids = IdGen::default();
        let mut score = score_in_four_four(&mut ids, 4);
        let riff = region(&mut ids, &score, 1, 2, &[signature(2, 4); 4]);
        let riff_id = riff.id;
        add_region(&mut score, riff);

        score.master_bars.remove(1);
        score.tracks[0].staves[0].bars.remove(1);

        assert_eq!(
            score.region_problems(staff(&score)),
            vec![(riff_id, RegionProblem::BrokenRange)]
        );
        let timeline = score.staff_timeline(staff(&score));
        assert_eq!(timeline.len(), 3);
        assert!(timeline.iter().all(|bar| bar.region.is_none()));
    }

    #[test]
    fn a_region_that_ends_before_it_starts_is_broken() {
        let mut ids = IdGen::default();
        let mut score = score_in_four_four(&mut ids, 4);
        let mut riff = region(&mut ids, &score, 1, 2, &[signature(4, 4); 2]);
        // An arranger move put the last bar in front of the first.
        (riff.first_bar, riff.last_bar) = (riff.last_bar, riff.first_bar);
        let riff_id = riff.id;
        add_region(&mut score, riff);
        assert_eq!(
            score.region_problems(staff(&score)),
            vec![(riff_id, RegionProblem::BrokenRange)]
        );
    }

    #[test]
    fn a_region_that_loses_an_overlap_covers_no_bar() {
        let mut ids = IdGen::new(1);
        let mut score = score_in_four_four(&mut ids, 5);
        let four = [signature(4, 4), signature(4, 4)];
        // The second starts on the first one's last bar, the third right after it.
        for (first, last) in [(1, 2), (2, 3), (4, 4)] {
            let region = region(&mut ids, &score, first, last, &four);
            add_region(&mut score, region);
        }
        let covered: Vec<bool> = (0..5).map(|b| score.in_region(staff(&score), b)).collect();
        assert_eq!(covered, [false, true, true, false, true]);
        let next = region(&mut ids, &score, 3, 3, &four);
        add_region(&mut score, next);
        assert!(score.in_region(staff(&score), 3));
    }

    #[test]
    fn of_two_overlapping_regions_the_earlier_one_wins() {
        let mut ids = IdGen::default();
        let mut score = score_in_four_four(&mut ids, 6);
        let early = region(&mut ids, &score, 1, 3, &[signature(3, 4); 4]);
        let late = region(&mut ids, &score, 3, 4, &[signature(2, 4); 4]);
        let (early_id, late_id) = (early.id, late.id);
        // Stored in the "wrong" order on purpose: the result must not depend on it.
        add_region(&mut score, late);
        add_region(&mut score, early);

        assert_eq!(
            score.region_problems(staff(&score)),
            vec![(late_id, RegionProblem::Overlap { other: early_id })]
        );
        let timeline = score.staff_timeline(staff(&score));
        let regions: Vec<Option<Id>> = timeline.iter().map(|bar| bar.region).collect();
        assert_eq!(
            regions,
            vec![
                None,
                Some(early_id),
                Some(early_id),
                Some(early_id),
                Some(early_id),
                None,
                None
            ]
        );
    }

    #[test]
    fn a_region_must_stay_inside_one_section() {
        let mut ids = IdGen::default();
        let mut score = score_in_four_four(&mut ids, 6);
        score.sections = vec![
            Section {
                id: ids.next_id(),
                first_bar: 0,
                letter: "A".to_string(),
                name: "Verse".to_string(),
                groove: None,
            },
            Section {
                id: ids.next_id(),
                first_bar: 3,
                letter: "B".to_string(),
                name: "Chorus".to_string(),
                groove: None,
            },
        ];
        let inside = region(&mut ids, &score, 0, 2, &[signature(3, 4); 4]);
        let across = region(&mut ids, &score, 3, 4, &[signature(4, 4); 2]);
        add_region(&mut score, inside);
        add_region(&mut score, across);
        // A region may start exactly where a section starts.
        assert_eq!(score.region_problems(staff(&score)), Vec::new());

        score.sections[1].first_bar = 4;
        let across_id = score.tracks[0].staves[0].regions[1].id;
        assert_eq!(
            score.region_problems(staff(&score)),
            vec![(across_id, RegionProblem::CrossesSection)]
        );
    }

    #[test]
    fn master_bar_starts_add_up_time_signatures() {
        let mut ids = IdGen::default();
        let mut score = score_in_four_four(&mut ids, 2);
        score
            .master_bars
            .push(master_bar(&mut ids, signature(7, 8)));
        assert_eq!(
            score.master_bar_starts(),
            vec![
                Rational::ZERO,
                Rational::integer(1),
                Rational::integer(2),
                Rational::new(23, 8)
            ]
        );
        assert_eq!(score.master_bar_index(score.master_bars[2].id), Some(2));
    }
}
