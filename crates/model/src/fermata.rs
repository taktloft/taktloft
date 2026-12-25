// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fermatas (#175): the whole band holds what sounds at one point of a master bar. They belong
//! to the master bar and not to a beat, so every staff shows them and all tracks wait together.

use timing::Rational;

use crate::{Score, Staff, Voice};

/// How long a fermata holds, and which sign it has.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FermataKind {
    /// The triangle.
    Short,
    /// The round sign.
    #[default]
    Medium,
    /// The square one.
    Long,
}

impl FermataKind {
    /// How many times as long as written the held notes last. Every score leaves that to the
    /// players; these are the usual lengths.
    pub fn stretch(self) -> Rational {
        match self {
            FermataKind::Short => Rational::new(3, 2),
            FermataKind::Medium => Rational::integer(2),
            FermataKind::Long => Rational::integer(3),
        }
    }
}

/// A fermata on a master bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fermata {
    /// Where it is, in whole notes from the bar's start.
    pub offset: Rational,
    pub kind: FermataKind,
    /// The length Guitar Pro stores with it, in percent. What it stands for isn't documented:
    /// it is only kept for the export.
    pub gp_length: Option<u8>,
}

impl Fermata {
    pub fn new(offset: Rational, kind: FermataKind) -> Fermata {
        Fermata {
            offset,
            kind,
            gp_length: None,
        }
    }
}

/// Puts a fermata into a bar's list, which is sorted and has one per position.
pub fn set_fermata(fermatas: &mut Vec<Fermata>, fermata: Fermata) {
    match fermatas.binary_search_by_key(&fermata.offset, |f| f.offset) {
        Ok(k) => fermatas[k] = fermata,
        Err(k) => fermatas.insert(k, fermata),
    }
}

/// A stretch of a master bar that a fermata holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hold {
    /// From where to where, in whole notes from the bar's start.
    pub start: Rational,
    pub end: Rational,
    /// How many times as long as written it lasts.
    pub stretch: Rational,
}

/// The first beat of a voice that starts after `after`, if the voice's bar starts at `start`.
fn next_onset(voice: &Voice, start: Rational, after: Rational) -> Option<Rational> {
    let mut at = start;
    for beat in &voice.beats {
        if at > after {
            return Some(at);
        }
        at += beat.bar_fill();
    }
    None
}

impl Score {
    /// What the fermatas of a master bar hold: each from where it is to where the next beat
    /// starts in any voice of any track, or to the end of the bar.
    pub fn holds(&self, bar: usize) -> Vec<Hold> {
        let Some(master) = self.master_bars.get(bar) else {
            return Vec::new();
        };
        if master.fermatas.is_empty() {
            return Vec::new();
        }
        let length = self.bar_length(bar);
        let here = master.fermatas.iter().filter(|f| f.offset < length);
        here.map(|fermata| {
            let after = |f: &&Fermata| f.offset > fermata.offset;
            let next = master.fermatas.iter().find(after).map(|f| f.offset);
            let staves = self.tracks.iter().flat_map(|t| &t.staves);
            let onsets = staves.filter_map(|s| self.onset_after(s, bar, fermata.offset));
            Hold {
                start: fermata.offset,
                end: onsets.chain(next).fold(length, Rational::min),
                stretch: fermata.kind.stretch(),
            }
        })
        .collect()
    }

    /// Where the next beat of a staff starts after `offset` in a master bar, measured from that
    /// bar's start.
    fn onset_after(&self, staff: &Staff, bar: usize, offset: Rational) -> Option<Rational> {
        let own = staff.bars.get(bar)?;
        if staff.regions.is_empty() && own.simile.is_none() {
            let voices = &own.voices;
            return voices
                .iter()
                .filter_map(|v| next_onset(v, Rational::ZERO, offset))
                .min();
        }
        let start = *self.master_bar_starts().get(bar)?;
        let after = start + offset;
        let bars = self.staff_timeline(staff);
        let near = bars.iter().filter(|b| b.start + b.length > after);
        near.flat_map(|b| b.played.voices.iter().map(move |v| (b.start, v)))
            .filter_map(|(at, v)| next_onset(v, at, after))
            .chain(bars.iter().map(|b| b.start).filter(|&s| s > after))
            .min()
            .map(|at| at - start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duration::tests::duration;
    use crate::meter::tests::score_in_four_four;
    use crate::{Bar, Beat, BeatMarks, Clef, Dynamic, Id, IdGen, LocalBar, MeterRegion, NoteValue};
    use timing::TimeSignature;

    fn bar(ids: &mut IdGen, voices: &[&[NoteValue]]) -> Bar {
        let voice = |(slot, values): (usize, &&[NoteValue])| Voice {
            slot: slot as u8,
            beats: values
                .iter()
                .map(|&value| Beat {
                    id: ids.next_id(),
                    duration: duration(value, 0, None),
                    grace: None,
                    dynamic: Dynamic::MF,
                    stroke: None,
                    marks: BeatMarks::default(),
                    chord: None,
                    lyrics: Vec::new(),
                    text: String::new(),
                    notes: Vec::new(),
                })
                .collect(),
        };
        Bar {
            simile: None,
            clef_octave: None,
            clef: Clef::Treble,
            voices: voices.iter().enumerate().map(voice).collect(),
        }
    }

    fn staff(id: Id, bars: Vec<Bar>, regions: Vec<MeterRegion>) -> Staff {
        Staff {
            id,
            tuning: Vec::new(),
            capo_fret: 0,
            bars,
            regions,
            chords: Vec::new(),
        }
    }

    fn hold(start: Rational, end: Rational, kind: FermataKind) -> Hold {
        Hold {
            start,
            end,
            stretch: kind.stretch(),
        }
    }

    #[test]
    fn a_fermata_holds_until_the_next_beat_of_any_voice() {
        use NoteValue::{Half, Quarter};
        let mut ids = IdGen::new(1);
        let mut score = score_in_four_four(&mut ids, 2);
        let quarter = Rational::new(1, 4);
        let second = bar(&mut ids, &[&[Half, Half], &[Quarter, Quarter]]);
        let first = bar(&mut ids, &[&[Half, Half]]);
        score.tracks[0].staves = vec![staff(ids.next_id(), vec![first, second], Vec::new())];
        for master in &mut score.master_bars {
            for (offset, kind) in [
                (Rational::new(1, 2), FermataKind::Long),
                (Rational::ZERO, FermataKind::Short),
                // Past the bar's end (its meter was changed): holds nothing.
                (Rational::ONE, FermataKind::Medium),
            ] {
                set_fermata(&mut master.fermatas, Fermata::new(offset, kind));
            }
        }
        let half = quarter * Rational::integer(2);
        let last = hold(half, Rational::ONE, FermataKind::Long);
        assert_eq!(
            score.holds(0),
            [hold(Rational::ZERO, half, FermataKind::Short), last]
        );
        // The second voice moves on after a quarter.
        assert_eq!(
            score.holds(1),
            [hold(Rational::ZERO, quarter, FermataKind::Short), last]
        );
        assert_eq!(score.holds(2), []);
        // The next fermata ends a hold too.
        let more = Fermata::new(Rational::new(1, 8), FermataKind::Medium);
        set_fermata(&mut score.master_bars[0].fermatas, more);
        assert_eq!(score.holds(0)[0].end, Rational::new(1, 8));
    }

    /// Beats that run over the end of the bar before don't end a hold.
    #[test]
    fn an_overfull_bar_before_does_not_end_a_hold() {
        use NoteValue::{Quarter, Whole};
        let mut ids = IdGen::new(1);
        let mut score = score_in_four_four(&mut ids, 3);
        let overfull = bar(&mut ids, &[&[Quarter; 6]]);
        let bars = vec![overfull, bar(&mut ids, &[&[Whole]]), bar(&mut ids, &[])];
        let region = MeterRegion {
            id: ids.next_id(),
            first_bar: score.master_bars[2].id,
            last_bar: score.master_bars[2].id,
            bars: vec![LocalBar {
                id: ids.next_id(),
                time_signature: score.master_bars[2].time_signature,
                bar: bar(&mut ids, &[]),
            }],
        };
        score.tracks[0].staves = vec![staff(ids.next_id(), bars, vec![region])];
        let long = Fermata::new(Rational::ZERO, FermataKind::Long);
        score.master_bars[1].fermatas.push(long);
        let whole = hold(Rational::ZERO, Rational::ONE, FermataKind::Long);
        assert_eq!(score.holds(1), [whole]);
    }

    #[test]
    fn beats_of_a_track_in_its_own_meter_end_a_hold() {
        use NoteValue::Quarter;
        let mut ids = IdGen::new(1);
        let mut score = score_in_four_four(&mut ids, 2);
        let three_eight = TimeSignature {
            numerator: 3,
            denominator: 8,
        };
        // Two bars of 4/4 under local bars of 3/8 with one quarter each.
        let local = (0..5)
            .map(|_| LocalBar {
                id: ids.next_id(),
                time_signature: three_eight,
                bar: bar(&mut ids, &[&[Quarter]]),
            })
            .collect();
        let region = MeterRegion {
            id: ids.next_id(),
            first_bar: score.master_bars[0].id,
            last_bar: score.master_bars[1].id,
            bars: local,
        };
        let empty = vec![bar(&mut ids, &[]), bar(&mut ids, &[])];
        score.tracks[0].staves = vec![staff(ids.next_id(), empty, vec![region])];
        let at = Rational::new(1, 4);
        let medium = Fermata::new(at, FermataKind::Medium);
        score.master_bars[1].fermatas.push(medium);
        // The local bars start at 9/8 and 12/8: 1/8 and 4/8 into the second bar.
        assert_eq!(
            score.holds(1),
            [hold(at, Rational::new(1, 2), FermataKind::Medium)]
        );
    }
}
