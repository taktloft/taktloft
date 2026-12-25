// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Simile signs (#179): a bar of a staff that says "the bar before again", or two that say "the
//! two bars before again".
//!
//! A sign only counts in a bar without beats: whoever writes notes there means those. The two
//! halves of a double sign only count together, and the bars of a meter region have none. So
//! ask [`Score::simile`], not [`crate::Bar::simile`], which is only what is stored.

use crate::{Bar, Score, Staff};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Simile {
    /// Repeats the bar before.
    Single,
    /// The first of two bars that repeat the two before them.
    DoubleFirst,
    DoubleSecond,
}

impl Simile {
    /// How many bars back the one is that this one repeats.
    pub fn back(self) -> usize {
        match self {
            Simile::Single => 1,
            Simile::DoubleFirst | Simile::DoubleSecond => 2,
        }
    }

    /// Where the other half of a double sign is, and which half that is.
    fn other(self, bar: usize) -> Option<(usize, Simile)> {
        match self {
            Simile::Single => None,
            Simile::DoubleFirst => Some((bar + 1, Simile::DoubleSecond)),
            // Before the first bar there is none, so this finds no bar.
            Simile::DoubleSecond => Some((bar.wrapping_sub(1), Simile::DoubleFirst)),
        }
    }
}

impl Bar {
    /// Gives the bar a sign from a file. Rests that stand in it go; a bar with notes means
    /// those, so it gets no sign and the answer is `false`.
    pub fn take_simile(&mut self, simile: Simile) -> bool {
        let silent = self.beats().all(|beat| beat.is_rest());
        if silent {
            self.voices.clear();
            self.simile = Some(simile);
        }
        silent
    }
}

impl Score {
    /// The simile sign that a bar of a staff shows and plays, if it counts.
    pub fn simile(&self, staff: &Staff, bar: usize) -> Option<Simile> {
        // Nearly all bars: without this, each would look for the staff's regions.
        staff.bars.get(bar)?.simile?;
        self.simile_outside(staff, bar, &|index| self.in_region(staff, index))
    }

    /// The bar whose beats a bar of a staff plays: itself, or the one its sign repeats.
    pub fn played_bar<'a>(&self, staff: &'a Staff, bar: usize) -> &'a Bar {
        let mut from = bar;
        while let Some(sign) = self.simile(staff, from)
            && let Some(before) = from.checked_sub(sign.back())
        {
            if self.in_region(staff, before) {
                break;
            }
            from = before;
        }
        &staff.bars[from]
    }

    /// [`Score::simile`] for somebody who knows which bars are in a meter region.
    pub(crate) fn simile_outside(
        &self,
        staff: &Staff,
        bar: usize,
        in_region: &dyn Fn(usize) -> bool,
    ) -> Option<Simile> {
        let stored = |index: usize| {
            let bar = staff.bars.get(index)?;
            let counts = bar.beats().next().is_none() && index < self.master_bars.len();
            bar.simile.filter(|_| counts && !in_region(index))
        };
        let simile = stored(bar)?;
        match simile.other(bar) {
            Some((index, half)) => (stored(index) == Some(half)).then_some(simile),
            None => Some(simile),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duration::tests::duration;
    use crate::meter::tests::score_in_four_four;
    use crate::{Beat, BeatMarks, Dynamic, IdGen, MeterRegion, NoteValue, Voice};
    use Simile::*;

    /// A voice with one whole rest.
    fn one_beat(ids: &mut IdGen) -> Voice {
        let beat = Beat {
            id: ids.next_id(),
            duration: duration(NoteValue::Whole, 0, None),
            grace: None,
            dynamic: Dynamic::MF,
            stroke: None,
            marks: BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
            notes: Vec::new(),
        };
        Voice {
            slot: 0,
            beats: vec![beat],
        }
    }

    /// A staff with these signs; the bars without one have a beat.
    fn signs(signs: [Option<Simile>; 4]) -> Score {
        let mut ids = IdGen::default();
        let mut score = score_in_four_four(&mut ids, 4);
        for (bar, simile) in score.tracks[0].staves[0].bars.iter_mut().zip(signs) {
            bar.simile = simile;
            bar.voices.clear();
            if simile.is_none() {
                bar.voices.push(one_beat(&mut ids));
            }
        }
        score
    }

    fn shown(score: &Score) -> Vec<Option<Simile>> {
        let staff = &score.tracks[0].staves[0];
        (0..4).map(|bar| score.simile(staff, bar)).collect()
    }

    /// Which stored bar each bar plays; `None` for one that plays its own.
    fn played(score: &Score) -> Vec<Option<usize>> {
        let staff = &score.tracks[0].staves[0];
        for bar in score.staff_timeline(staff) {
            let index = score.master_bar_index(bar.id).unwrap();
            assert!(std::ptr::eq(score.played_bar(staff, index), bar.played));
        }
        let index = |bar: &Bar| staff.bars.iter().position(|b| std::ptr::eq(b, bar));
        let timeline = score.staff_timeline(staff);
        let other = timeline
            .iter()
            .map(|b| (!std::ptr::eq(b.bar, b.played)).then_some(b.played));
        other.map(|bar| bar.and_then(index)).collect()
    }

    #[test]
    fn a_single_sign_repeats_the_bar_before() {
        let score = signs([None, Some(Single), Some(Single), None]);
        assert_eq!(shown(&score), [None, Some(Single), Some(Single), None]);
        assert_eq!(played(&score), [None, Some(0), Some(0), None]);
    }

    #[test]
    fn a_bar_of_the_staff_the_song_does_not_have_has_no_sign() {
        let mut score = signs([None, None, Some(Single), Some(Single)]);
        score.master_bars.pop();
        assert_eq!(shown(&score), [None, None, Some(Single), None]);
    }

    #[test]
    fn a_double_sign_repeats_the_two_bars_before() {
        let both = [Some(DoubleFirst), Some(DoubleSecond)];
        let score = signs([None, None, both[0], both[1]]);
        assert_eq!(shown(&score), [None, None, both[0], both[1]]);
        assert_eq!(played(&score), [None, None, Some(0), Some(1)]);
        // After a single one it repeats what that one plays.
        let score = signs([None, Some(Single), both[0], both[1]]);
        assert_eq!(played(&score), [None, Some(0), Some(0), Some(0)]);
    }

    #[test]
    fn a_sign_with_nothing_before_it_is_silent() {
        let score = signs([Some(Single), Some(Single), None, None]);
        assert_eq!(shown(&score)[0], Some(Single));
        assert_eq!(played(&score), [None, Some(0), None, None]);
        assert!(score.tracks[0].staves[0].bars[0].voices.is_empty());
        let score = signs([None, Some(DoubleFirst), Some(DoubleSecond), None]);
        assert_eq!(played(&score), [None, None, Some(0), None]);
    }

    #[test]
    fn half_a_double_sign_and_one_over_beats_dont_count() {
        let score = signs([None, None, Some(DoubleFirst), None]);
        assert_eq!(shown(&score), [None; 4]);
        let score = signs([Some(DoubleSecond), None, Some(DoubleSecond), None]);
        assert_eq!(shown(&score), [None; 4]);
        let mut score = signs([None, None, Some(DoubleFirst), Some(DoubleSecond)]);
        let beats = score.tracks[0].staves[0].bars[0].voices.clone();
        score.tracks[0].staves[0].bars[3].voices = beats;
        assert_eq!(shown(&score), [None; 4]);
        assert_eq!(played(&score), [None; 4]);
    }

    #[test]
    fn a_sign_from_a_file_takes_the_place_of_rests_but_not_of_notes() {
        let mut ids = IdGen::default();
        let mut bar = signs([None; 4]).tracks[0].staves[0].bars[0].clone();
        assert!(bar.take_simile(Single));
        assert_eq!((bar.voices.len(), bar.simile), (0, Some(Single)));
        let mut voice = one_beat(&mut ids);
        voice.beats[0].notes.push(crate::Note {
            id: ids.next_id(),
            pitch: crate::NotePitch::Pitched { midi: 60 },
            tied: false,
            effects: Default::default(),
        });
        (bar.voices, bar.simile) = (vec![voice], None);
        assert!(!bar.take_simile(Single));
        assert_eq!((bar.voices.len(), bar.simile), (1, None));
    }

    #[test]
    fn bars_in_a_meter_region_neither_have_one_nor_are_repeated() {
        let mut score = signs([None, Some(Single), Some(Single), None]);
        let (first, id) = (score.master_bars[1].id, score.master_bars[0].id);
        score.tracks[0].staves[0].regions.push(MeterRegion {
            id,
            first_bar: first,
            last_bar: first,
            bars: Vec::new(),
        });
        assert_eq!(shown(&score), [None, None, Some(Single), None]);
        // The region has no bars, so three are left.
        assert_eq!(played(&score), [None, None, None]);
    }
}
