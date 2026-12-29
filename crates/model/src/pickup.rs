// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pickup bar (anacrusis, #399): a first bar that is only as long as what its beats hold.
//!
//! A bar's length comes from [`Score::bar_length`], never from its time signature alone. The
//! time signature still says how much a bar **can** hold: a pickup bar's beats may fill it, and
//! what goes beyond is overfull like in any other bar. In the meter, a pickup sits at the end
//! of a bar ([`Score::pickup_gap`]): one quarter before 4/4 is the bar's fourth beat.

use std::cmp::Ordering;

use timing::Rational;

use crate::{Bar, Beat, BeatProperties, Duration, Id, Score, Tuplet, Voice};

impl Voice {
    /// The sum of the voice's beats.
    pub fn length(&self) -> Rational {
        self.beats.iter().map(|b| b.bar_fill()).sum()
    }
}

/// Whether a beat is a rest with nothing written over it.
fn is_silent(beat: &Beat) -> bool {
    let words = !beat.text.is_empty() || beat.lyrics.iter().any(|l| !l.is_empty());
    beat.is_rest() && beat.chord.is_none() && !words
}

/// How long a pickup bar with these staves' bars is, if a whole bar has the length `full`: the
/// longest voice. A voice that only rests for the whole bar says "nothing here", not how long
/// the pickup is. `None` if nothing says it.
fn pickup_length<'a>(bars: impl Iterator<Item = &'a Bar>, full: Rational) -> Option<Rational> {
    bars.flat_map(|b| &b.voices)
        .map(|v| (v.length(), v.beats.iter().all(is_silent)))
        .filter(|&(length, rests)| !length.is_zero() && !(rests && length >= full))
        .map(|(length, _)| length.min(full))
        .max()
}

/// Rests that are `length` long together: in plain note values, or in the tuplet that has such
/// lengths (none if they would be shorter than any note value).
fn rests(length: Rational) -> Vec<Beat> {
    // What can't be halved to a whole number: 3 for a triplet's lengths.
    let parts = length.den() >> length.den().trailing_zeros();
    let tuplet = u8::try_from(parts).ok().filter(|&parts| parts > 1);
    let tuplet = tuplet.map(|parts| Tuplet::new(parts, 1 << parts.ilog2()));
    let durations = Duration::decompose(length, tuplet).unwrap_or_default();
    // Nothing refers to them.
    let id = Id {
        origin: 0,
        counter: 0,
    };
    let rest = |duration| {
        let properties = BeatProperties {
            duration,
            grace: None,
            dynamic: Default::default(),
            stroke: None,
            marks: Default::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
        };
        Beat::rest(id, properties)
    };
    durations.into_iter().map(rest).collect()
}

impl Score {
    /// Leaves only the tracks at these indices, for a file of a part. A pickup bar keeps its
    /// length: where only a track that goes says how long it is, one that stays gets rests, as far
    /// as note values can say the length.
    pub fn keep_tracks(&mut self, wanted: &[usize]) {
        let length = self.bar_length(0);
        let mut index = 0;
        self.tracks.retain(|_| {
            index += 1;
            wanted.contains(&(index - 1))
        });
        let now = self.bar_length(0);
        let master = self.master_bars.first();
        let full = master.map_or(Rational::ZERO, |b| b.time_signature.bar_length());
        let staves = self.tracks.iter_mut().flat_map(|t| &mut t.staves);
        let mut bars = staves.filter_map(|s| s.bars.first_mut());
        match now.cmp(&length) {
            Ordering::Equal => {}
            // Nothing says how long it is.
            Ordering::Greater => {
                if let Some(bar) = bars.next() {
                    let beats = rests(length);
                    bar.voices = vec![Voice { slot: 0, beats }];
                }
            }
            Ordering::Less => {
                let voices = bars.flat_map(|b| &mut b.voices);
                let mut voices: Vec<_> = voices.filter(|v| !v.length().is_zero()).collect();
                // A voice that rests for a whole bar says nothing: one with notes has to, or all
                // are filled up, so that none says less.
                if length == full {
                    let sounds = |v: &&mut Voice| !v.beats.iter().all(is_silent);
                    if voices.iter().any(sounds) {
                        voices.retain(sounds);
                        voices.sort_by_key(|v| std::cmp::Reverse(v.length()));
                        voices.truncate(1);
                    }
                } else {
                    let longest = voices.into_iter().find(|v| v.length() == now);
                    voices = longest.into_iter().collect();
                }
                for voice in voices {
                    let beats = rests(length - voice.length());
                    voice.beats.extend(beats);
                }
            }
        }
    }

    /// Whether the master bar is a pickup bar: shorter than its time signature on purpose.
    pub fn is_pickup(&self, bar: usize) -> bool {
        bar == 0 && self.master_bars.first().is_some_and(|b| b.pickup)
    }

    /// How long a master bar is: as long as its time signature says, or, as a pickup bar, as
    /// long as its longest voice. Zero for a bar that doesn't exist.
    pub fn bar_length(&self, bar: usize) -> Rational {
        let Some(master) = self.master_bars.get(bar) else {
            return Rational::ZERO;
        };
        let full = master.time_signature.bar_length();
        if !self.is_pickup(bar) {
            return full;
        }
        // Also the first bars that meter regions hide: a region that starts here must fit the
        // bar it was made for.
        let staves = self.tracks.iter().flat_map(|t| &t.staves);
        let bars = staves.filter_map(|s| s.bars.first());
        pickup_length(bars, full).unwrap_or(full)
    }

    /// The lengths of all master bars, in order.
    pub fn bar_lengths(&self) -> Vec<Rational> {
        let bars = 0..self.master_bars.len();
        bars.map(|bar| self.bar_length(bar)).collect()
    }

    /// How much of its meter a bar leaves out at its start: a pickup of one quarter before 4/4
    /// starts at 3/4 of a bar. Zero for every other bar.
    pub fn pickup_gap(&self, bar: usize) -> Rational {
        let full = self.master_bars.get(bar);
        let full = full.map_or(Rational::ZERO, |b| b.time_signature.bar_length());
        full - self.bar_length(bar)
    }

    /// The number a master bar has in the score. The first full bar is number 1, so a pickup
    /// bar has number 0.
    pub fn bar_number(&self, bar: usize) -> usize {
        bar + usize::from(!self.is_pickup(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duration::tests::duration;
    use crate::meter::tests::score_in_four_four;
    use crate::{
        BeatMarks, Clef, Dynamic, Grace, IdGen, MeterRegion, Note, NotePitch, NoteValue, Staff,
    };

    fn beat(ids: &mut IdGen, value: NoteValue, sounds: bool) -> Beat {
        let mut beat = Beat {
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
        };
        if sounds {
            beat.notes.push(Note {
                id: ids.next_id(),
                pitch: NotePitch::Fretted { string: 0, fret: 0 },
                tied: false,
                effects: Default::default(),
            });
        }
        beat
    }

    /// A 4/4 song of two bars, one staff per entry; the entry is the staff's first bar as
    /// (value, whether it sounds). The first bar is a pickup.
    fn song(ids: &mut IdGen, staves: &[&[(NoteValue, bool)]]) -> Score {
        let mut score = score_in_four_four(ids, 2);
        score.master_bars[0].pickup = true;
        score.tracks[0].staves = staves
            .iter()
            .map(|beats| {
                let first = Bar {
                    simile: None,
                    clef_octave: None,
                    clef: Clef::Treble,
                    voices: vec![Voice {
                        slot: 0,
                        beats: beats.iter().map(|&(v, s)| beat(ids, v, s)).collect(),
                    }],
                };
                let second = Bar {
                    simile: None,
                    clef_octave: None,
                    clef: Clef::Treble,
                    voices: Vec::new(),
                };
                Staff {
                    id: ids.next_id(),
                    tuning: Vec::new(),
                    capo_fret: 0,
                    bars: vec![first, second],
                    regions: Vec::new(),
                    chords: Vec::new(),
                }
            })
            .collect();
        score
    }

    use NoteValue::{DoubleWhole, Eighth, Half, Quarter, Whole};

    #[test]
    fn a_pickup_is_as_long_as_its_longest_voice() {
        let mut ids = IdGen::default();
        let score = song(
            &mut ids,
            &[
                &[(Eighth, false), (Quarter, true)],
                &[(Quarter, true)],
                &[(Whole, false)],
            ],
        );
        assert!(score.is_pickup(0) && !score.is_pickup(1));
        assert_eq!(score.bar_length(0), Rational::new(3, 8));
        assert_eq!(score.pickup_gap(0), Rational::new(5, 8));
        assert_eq!(score.bar_length(1), Rational::ONE);
        assert_eq!(score.pickup_gap(1), Rational::ZERO);
        assert_eq!(score.bar_length(2), Rational::ZERO);
        assert_eq!(score.pickup_gap(2), Rational::ZERO);
        assert_eq!((score.bar_number(0), score.bar_number(1)), (0, 1));
        assert_eq!(
            score.master_bar_starts(),
            [
                Rational::ZERO,
                Rational::new(3, 8),
                Rational::new(3, 8) + Rational::ONE
            ]
        );
        let timeline = score.staff_timeline(&score.tracks[0].staves[1]);
        assert_eq!(timeline[0].length, Rational::new(3, 8));
        assert_eq!(timeline[1].start, Rational::new(3, 8));
        assert_eq!(timeline[1].length, Rational::ONE);
    }

    /// A voice that rests for the whole bar says something once a word or a text is in it.
    #[test]
    fn a_rest_with_words_counts() {
        let mut ids = IdGen::default();
        let plain = song(&mut ids, &[&[(Quarter, true)], &[(Whole, false)]]);
        let length = |change: &dyn Fn(&mut Beat)| {
            let mut score = plain.clone();
            change(&mut score.tracks[0].staves[1].bars[0].voices[0].beats[0]);
            score.bar_length(0)
        };
        assert_eq!(length(&|b| b.text = "solo".into()), Rational::ONE);
        assert_eq!(length(&|b| b.lyrics = vec!["la".into()]), Rational::ONE);
        // A line of lyrics without a word here.
        let quarter = Rational::new(1, 4);
        assert_eq!(length(&|b| b.lyrics = vec![String::new()]), quarter);
    }

    #[test]
    fn what_a_pickup_can_not_be_shorter_or_longer_than() {
        let mut ids = IdGen::default();
        // Rests count if they are not the whole bar.
        let rests = song(&mut ids, &[&[(Quarter, false)], &[(Whole, false)]]);
        assert_eq!(rests.bar_length(0), Rational::new(1, 4));
        // Nothing that says how long it is: a whole bar.
        let empty = song(&mut ids, &[&[(Whole, false)], &[]]);
        assert_eq!(empty.bar_length(0), Rational::ONE);
        // More than the meter holds is overfull, as in any bar.
        let overfull = song(&mut ids, &[&[(DoubleWhole, true)]]);
        assert_eq!(overfull.bar_length(0), Rational::ONE);
        assert_eq!(overfull.pickup_gap(0), Rational::ZERO);
        // A sounding whole bar counts.
        let full = song(
            &mut ids,
            &[&[(Half, true), (Half, true)], &[(Quarter, true)]],
        );
        assert_eq!(full.bar_length(0), Rational::ONE);
        // Grace notes take no time.
        let mut grace = song(&mut ids, &[&[(Eighth, true), (Quarter, true)]]);
        grace.tracks[0].staves[0].bars[0].voices[0].beats[0].grace = Some(Grace::BeforeBeat);
        assert_eq!(grace.bar_length(0), Rational::new(1, 4));
    }

    /// One track per entry instead of one staff.
    fn band(ids: &mut IdGen, tracks: &[&[(NoteValue, bool)]]) -> Score {
        let mut score = song(ids, tracks);
        let staves = std::mem::take(&mut score.tracks[0].staves);
        let track = score.tracks[0].clone();
        let alone = staves.into_iter().map(|staff| crate::Track {
            id: ids.next_id(),
            staves: vec![staff],
            ..track.clone()
        });
        score.tracks = alone.collect();
        score
    }

    #[test]
    fn a_part_keeps_the_length_of_the_pickup() {
        let mut ids = IdGen::default();
        let tracks: [&[(NoteValue, bool)]; 4] = [
            &[(Quarter, true), (Eighth, true)],
            &[(Whole, false)],
            &[(Quarter, true)],
            &[],
        ];
        let whole = band(&mut ids, &tracks);
        let part = |wanted: &[usize]| {
            let mut score = whole.clone();
            score.keep_tracks(wanted);
            score
        };
        let beats = |score: &Score, track: usize| -> Vec<(NoteValue, u8, bool)> {
            let voices = &score.tracks[track].staves[0].bars[0].voices;
            let beats = voices.iter().flat_map(|v| &v.beats);
            let beat = |b: &Beat| (b.duration.value, b.duration.dots, !b.is_rest());
            beats.map(beat).collect()
        };
        // The track that says it stays: nothing changes.
        let first = part(&[0, 1]);
        assert_eq!(first.tracks, whole.tracks[..2]);
        for silent in [1, 3] {
            let part = part(&[silent]);
            assert_eq!(part.tracks[0].id, whole.tracks[silent].id);
            assert_eq!(part.bar_length(0), Rational::new(3, 8));
            assert_eq!(beats(&part, 0), [(Quarter, 1, false)]);
        }
        // A shorter one is filled up behind its notes, also if it isn't the first.
        let shorter = part(&[1, 2]);
        assert_eq!(shorter.bar_length(0), Rational::new(3, 8));
        assert_eq!(beats(&shorter, 0), [(Whole, 0, false)]);
        assert_eq!(beats(&shorter, 1), [(Quarter, 0, true), (Eighth, 0, false)]);
        assert!(part(&[]).tracks.is_empty());
    }

    /// A pickup as long as its meter: rests for the whole bar don't say so.
    #[test]
    fn a_part_keeps_a_pickup_that_fills_its_meter() {
        let mut ids = IdGen::default();
        let tracks: [&[(NoteValue, bool)]; 5] = [
            &[(Whole, true)],
            &[(Quarter, false)],
            &[(Half, false)],
            &[(Eighth, true)],
            &[(Quarter, true)],
        ];
        let whole = band(&mut ids, &tracks);
        let lengths = |wanted: &[usize]| -> Vec<Rational> {
            let mut part = whole.clone();
            part.keep_tracks(wanted);
            assert_eq!(part.bar_length(0), Rational::ONE, "{wanted:?}");
            let bars = part.tracks.iter().map(|t| &t.staves[0].bars[0]);
            bars.map(|b| b.voices[0].length()).collect()
        };
        let (half, eighth) = (Rational::new(1, 2), Rational::new(1, 8));
        // Only rests: all of them are filled up.
        assert_eq!(lengths(&[1]), [Rational::ONE]);
        assert_eq!(lengths(&[1, 2]), [Rational::ONE, Rational::ONE]);
        // The longest voice with notes is filled up, also if one with rests is longer.
        assert_eq!(lengths(&[2, 3]), [half, Rational::ONE]);
        assert_eq!(lengths(&[2, 3, 4]), [half, eighth, Rational::ONE]);
    }

    #[test]
    fn a_part_of_a_song_without_pickup_only_loses_tracks() {
        let mut ids = IdGen::default();
        let mut score = band(&mut ids, &[&[(Quarter, true)], &[(Eighth, true)], &[]]);
        score.master_bars[0].pickup = false;
        let tracks = score.tracks.clone();
        score.keep_tracks(&[1, 2]);
        assert_eq!(score.tracks, tracks[1..]);
    }

    #[test]
    fn rests_have_the_length_asked_for() {
        let shown = |length: Rational| -> Vec<_> {
            let found = rests(length);
            let sum: Rational = found.iter().map(Beat::bar_fill).sum();
            assert_eq!(sum, length);
            assert!(found.iter().all(Beat::is_rest));
            let tuplet = |b: &Beat| b.duration.tuplet;
            found.iter().map(tuplet).collect()
        };
        assert_eq!(shown(Rational::new(1, 2)), [None]);
        assert_eq!(shown(Rational::new(5, 8)), [None, None]);
        assert_eq!(shown(Rational::new(1, 6)), [Some(Tuplet::new(3, 2))]);
        assert_eq!(shown(Rational::new(1, 20)), [Some(Tuplet::new(5, 4))]);
        // A triplet's and a quintuplet's length together.
        shown(Rational::new(1, 12) + Rational::new(1, 20));
        assert!(rests(Rational::new(1, 1000)).is_empty());
        assert!(rests(Rational::new(1, 257)).is_empty());
    }

    #[test]
    fn only_the_first_bar_can_be_a_pickup() {
        let mut ids = IdGen::default();
        let mut score = song(&mut ids, &[&[(Quarter, true)]]);
        score.master_bars[1].pickup = true;
        assert!(!score.is_pickup(1));
        score.master_bars[0].pickup = false;
        assert_eq!(score.bar_length(0), Rational::ONE);
        assert_eq!(score.pickup_gap(0), Rational::ZERO);
        assert_eq!((score.bar_number(0), score.bar_number(1)), (1, 2));
        assert_eq!(Score::default().bar_length(0), Rational::ZERO);
        assert!(!Score::default().is_pickup(0));
    }

    #[test]
    fn a_region_over_the_pickup_does_not_change_its_length() {
        let mut ids = IdGen::default();
        let mut score = song(&mut ids, &[&[(Quarter, true)], &[(Half, true)]]);
        let first = score.master_bars[0].id;
        score.tracks[0].staves[1].regions.push(MeterRegion {
            id: ids.next_id(),
            first_bar: first,
            last_bar: first,
            bars: Vec::new(),
        });
        assert_eq!(score.bar_length(0), Rational::new(1, 2));
    }
}
