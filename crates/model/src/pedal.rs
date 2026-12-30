// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The piano's sustain pedal (#238).
//!
//! An instrument has one pedal, whatever hand the notes are in, so a mark counts for the whole
//! track: it can be on any beat of any of its staves. Marks of beats that start together are
//! one ([`Pedal::with`]), and what a mark means depends on whether the pedal is down where it
//! stands ([`Pedal::from`]): marks that make no sense there (a lift while it is up) do nothing.
//! The score, playback and the exports all read the marks with these rules. A bar with a simile
//! sign has no marks itself: it is played with those of the bar it repeats, as with its notes.

use timing::Rational;

use crate::{Bar, Beat, Score, Staff, Track};

/// What happens with the sustain pedal where a beat starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pedal {
    /// It goes down.
    Down,
    /// It comes up and goes down again: what rang stops, the new notes ring.
    Change,
    /// It comes up.
    Up,
}

impl Pedal {
    pub const ALL: [Pedal; 3] = [Pedal::Down, Pedal::Change, Pedal::Up];

    /// Whether the pedal is down after the mark.
    pub fn is_down(self) -> bool {
        self != Pedal::Up
    }

    /// Two marks at the same time as one: up and down together are a change.
    #[must_use]
    pub fn with(self, other: Pedal) -> Pedal {
        if self == other { self } else { Pedal::Change }
    }

    /// What the mark does where the pedal is `down` or up before it; `None` for nothing.
    #[must_use]
    pub fn from(self, down: bool) -> Option<Pedal> {
        match (self, down) {
            (Pedal::Up, false) => None,
            (Pedal::Up, true) => Some(Pedal::Up),
            (Pedal::Down | Pedal::Change, true) => Some(Pedal::Change),
            (Pedal::Down | Pedal::Change, false) => Some(Pedal::Down),
        }
    }
}

/// Puts `mark` at `at` into `marks` (in order of time), together with one that is there.
pub fn add_pedal(marks: &mut Vec<(Rational, Pedal)>, at: Rational, mark: Pedal) {
    let index = marks.partition_point(|(other, _)| *other < at);
    match marks.get_mut(index) {
        Some((other, there)) if *other == at => *there = there.with(mark),
        _ => marks.insert(index, (at, mark)),
    }
}

/// The marks of one bar in all staves of a track, in order of time: where they are in the bar,
/// and what is written there.
fn bar_pedals<'a>(bars: impl IntoIterator<Item = &'a Bar>) -> Vec<(Rational, Pedal)> {
    let mut marks = Vec::new();
    for voice in bars.into_iter().flat_map(|bar| &bar.voices) {
        let mut at = Rational::ZERO;
        for beat in &voice.beats {
            if let Some(mark) = beat.marks.pedal {
                add_pedal(&mut marks, at, mark);
            }
            at += beat.bar_fill();
        }
    }
    marks
}

/// The marks of bar `index` of a track, as [`bar_pedals`].
fn track_pedals(staves: &[Staff], index: usize) -> Vec<(Rational, Pedal)> {
    bar_pedals(staves.iter().filter_map(|staff| staff.bars.get(index)))
}

/// Whether the pedal is written down where bar `index` of a track begins.
fn pedal_before(staves: &[Staff], index: usize) -> bool {
    (0..index)
        .rev()
        .find_map(|bar| {
            track_pedals(staves, bar)
                .last()
                .map(|(_, mark)| mark.is_down())
        })
        .unwrap_or(false)
}

impl Score {
    /// The marks of a track from the start of the song, with what is written there. Also those in
    /// bars of a meter of its own.
    fn pedal_marks(&self, track: &Track) -> Vec<(Rational, Pedal)> {
        let mut marks = Vec::new();
        for staff in &track.staves {
            for entry in self.staff_timeline(staff) {
                for (offset, mark) in bar_pedals([entry.bar]) {
                    add_pedal(&mut marks, entry.start + offset, mark);
                }
            }
        }
        marks
    }

    /// The marks of a track in master bar `index`, in order of time: where they are in the bar,
    /// and what is written there.
    pub fn pedals_in(&self, track: &Track, index: usize) -> Vec<(Rational, Pedal)> {
        if track.staves.iter().all(|staff| staff.regions.is_empty()) {
            return track_pedals(&track.staves, index);
        }
        let starts = self.master_bar_starts();
        let (Some(&start), Some(&end)) = (starts.get(index), starts.get(index + 1)) else {
            return Vec::new();
        };
        let marks = self.pedal_marks(track).into_iter();
        let here = marks.filter(|(at, _)| (start..end).contains(at));
        here.map(|(at, mark)| (at - start, mark)).collect()
    }

    /// Whether the pedal of a track is written down where master bar `index` begins.
    pub fn pedal_before(&self, track: &Track, index: usize) -> bool {
        if track.staves.iter().all(|staff| staff.regions.is_empty()) {
            return pedal_before(&track.staves, index);
        }
        let starts = self.master_bar_starts();
        let start = starts.get(index).copied();
        let marks = self.pedal_marks(track);
        let before = marks
            .iter()
            .take_while(|(at, _)| start.is_none_or(|start| *at < start));
        before.last().is_some_and(|(_, mark)| mark.is_down())
    }
}

/// Writes what a pedal did, `moves` in order of time (the bar, where in it, whether the pedal
/// is down from then on), as marks on the beats of a track: each on the beat that starts
/// nearest, for files that have the pedal beside the notes; what is nearest to the end of the
/// song needs no mark, since the pedal comes up there. `lengths` are those of the bars.
///
/// Returns how many times the pedal was pressed without a trace in the marks, because it came up
/// again before another beat was nearer (or was pressed at the end of the song).
pub fn write_pedal(
    staves: &mut [Staff],
    lengths: &[Rational],
    moves: impl IntoIterator<Item = (usize, Rational, bool)>,
) -> usize {
    let mut starts = vec![Rational::ZERO];
    for &length in lengths {
        starts.push(starts.last().copied().unwrap_or(Rational::ZERO) + length);
    }
    let end = starts.last().copied().unwrap_or(Rational::ZERO);
    let start_of = |bar: usize| starts.get(bar).copied();
    // Where beats start: the time, and the beat there that is nearest to the top of the score.
    let mut places: Vec<(Rational, &mut Beat)> = Vec::new();
    for staff in staves {
        for (index, bar) in staff.bars.iter_mut().enumerate() {
            let Some(start) = start_of(index) else {
                continue;
            };
            for voice in &mut bar.voices {
                let mut at = start;
                for beat in voice.beats.iter_mut().filter(|beat| beat.grace.is_none()) {
                    let next = at + beat.bar_fill();
                    places.push((at, beat));
                    at = next;
                }
            }
        }
    }
    // Stable: of the beats at one time the first one stays.
    places.sort_by_key(|place| place.0);
    places.dedup_by_key(|place| place.0);
    // The end is the last place, one without a beat.
    let times: Vec<Rational> = places.iter().map(|place| place.0).chain([end]).collect();
    let mut place = 0;
    let mut marks: Vec<Option<Pedal>> = vec![None; places.len()];
    let mut down = false;
    // The beat of the last move, and whether the pedal was down before the moves there.
    let mut last: Option<(usize, bool)> = None;
    // The beat where the pedal that is down was pressed, and the pedals that came up there.
    let mut pressed: Option<usize> = None;
    let mut lost = 0;
    for (bar, offset, to) in moves {
        let Some(at) = start_of(bar).map(|start| start + offset) else {
            continue;
        };
        while let Some(&[here, next]) = times.get(place..place + 2)
            && distance(next, at) <= distance(here, at)
        {
            place += 1;
        }
        let was_down = match last {
            Some((same, was_down)) if same == place => was_down,
            _ => down,
        };
        last = Some((place, was_down));
        if to {
            pressed = pressed.or(Some(place));
        } else if pressed.take() == Some(place) {
            lost += 1;
        }
        down = to;
        if let Some(mark) = marks.get_mut(place) {
            *mark = match (was_down, down) {
                (false, true) => Some(Pedal::Down),
                (true, true) => Some(Pedal::Change),
                (true, false) => Some(Pedal::Up),
                (false, false) => None,
            };
        }
    }
    for ((_, beat), mark) in places.into_iter().zip(marks) {
        if mark.is_some() {
            beat.marks.pedal = mark;
        }
    }
    lost + usize::from(pressed == Some(times.len() - 1))
}

fn distance(a: Rational, b: Rational) -> Rational {
    a.max(b) - a.min(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BeatMarks, BeatProperties, Clef, Duration, Id, Instrument, InstrumentKind, LocalBar,
        MasterBar, MeterRegion, NoteValue, Voice,
    };
    use timing::TimeSignature;

    fn quarter(pedal: Option<Pedal>) -> Beat {
        let marks = BeatMarks {
            pedal,
            ..BeatMarks::default()
        };
        Beat::rest(
            id(1),
            BeatProperties {
                duration: Duration {
                    value: NoteValue::Quarter,
                    dots: 0,
                    tuplet: None,
                },
                grace: None,
                dynamic: Default::default(),
                stroke: None,
                marks,
                chord: None,
                lyrics: Vec::new(),
                text: String::new(),
            },
        )
    }

    fn staff(bars: &[&[Option<Pedal>]]) -> Staff {
        let bars = bars.iter().map(|beats| Bar {
            clef: Clef::Treble,
            clef_octave: None,
            simile: None,
            voices: vec![Voice {
                slot: 0,
                beats: beats.iter().map(|&pedal| quarter(pedal)).collect(),
            }],
        });
        Staff {
            id: id(2),
            tuning: Vec::new(),
            capo_fret: 0,
            bars: bars.collect(),
            regions: Vec::new(),
            chords: Vec::new(),
        }
    }

    fn id(counter: u32) -> Id {
        Id { origin: 1, counter }
    }

    const D: Option<Pedal> = Some(Pedal::Down);
    const C: Option<Pedal> = Some(Pedal::Change);
    const U: Option<Pedal> = Some(Pedal::Up);
    const N: Option<Pedal> = None;

    fn at(quarters: i64) -> Rational {
        Rational::new(quarters, 4)
    }

    #[test]
    fn a_mark_means_what_the_pedal_can_do_there() {
        let does = |mark: Pedal| [mark.from(false), mark.from(true)];
        assert_eq!(does(Pedal::Down), [D, C]);
        assert_eq!(does(Pedal::Change), [D, C]);
        assert_eq!(does(Pedal::Up), [N, U]);
        assert_eq!(Pedal::ALL.map(Pedal::is_down), [true, true, false]);
    }

    #[test]
    fn the_marks_of_both_hands_are_one_pedal() {
        let staves = [staff(&[&[D, N, U, D]]), staff(&[&[N, C, D, D]])];
        let marks = track_pedals(&staves, 0);
        let all = [Pedal::Down, Pedal::Change, Pedal::Change, Pedal::Down];
        assert_eq!(marks, (0..4).map(at).zip(all).collect::<Vec<_>>());
        assert_eq!(track_pedals(&staves, 1), []);
    }

    #[test]
    fn the_pedal_stays_as_the_last_bar_with_a_mark_leaves_it() {
        let staves = [
            staff(&[&[N], &[D, N], &[N], &[N, U], &[N]]),
            staff(&[&[N], &[N, N], &[N], &[C, N], &[N]]),
        ];
        let before: Vec<bool> = (0..5).map(|bar| pedal_before(&staves, bar)).collect();
        assert_eq!(before, [false, false, true, true, false]);
    }

    fn quarters(numerator: u8) -> TimeSignature {
        TimeSignature {
            numerator,
            denominator: 4,
        }
    }

    /// Four bars of 4/4 for both hands.
    fn song(right: Staff, left: Staff) -> Score {
        let master_bars = (10..14).map(|counter| MasterBar {
            id: id(counter),
            time_signature: quarters(4),
            key_signature: Default::default(),
            repeat_start: false,
            repeat_end: None,
            alternate_endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel: crate::TripletFeel::None,
            double_bar: false,
            free_time: false,
            fermatas: Vec::new(),
            pickup: false,
        });
        let track = Track {
            id: id(3),
            name: String::new(),
            short_name: String::new(),
            color: [0; 3],
            instrument: Instrument {
                kind: InstrumentKind::Pitched,
                gp_type: String::new(),
                midi_program: 0,
                midi_bank: 0,
                drum_pieces: Vec::new(),
                pickup: None,
                gp_sound: Default::default(),
            },
            staves: vec![right, left],
            drum_lanes: None,
            notation: Default::default(),
            humanize: Default::default(),
        };
        Score {
            master_bars: master_bars.collect(),
            tracks: vec![track],
            ..Score::default()
        }
    }

    /// What is written in each bar, by quarters, and where the pedal is down before each bar
    /// and at the end.
    fn read(score: &Score) -> (Vec<Vec<(i64, Pedal)>>, Vec<bool>) {
        let track = &score.tracks[0];
        let bar = |index| {
            let marks = score.pedals_in(track, index).into_iter();
            marks
                .map(|(offset, mark)| ((0..).find(|&q| at(q) == offset).unwrap(), mark))
                .collect()
        };
        let before = |index| score.pedal_before(track, index);
        ((0..5).map(bar).collect(), (0..5).map(before).collect())
    }

    #[test]
    fn a_hand_in_a_meter_of_its_own_moves_the_same_pedal() {
        use Pedal::{Down, Up};
        let right = staff(&[&[N; 4], &[N; 4], &[N; 4], &[N, U, N, N]]);
        let marks = vec![
            vec![],
            vec![(0, Down)],
            vec![(0, Up), (3, Down)],
            vec![(1, Up)],
            vec![],
        ];
        let before = vec![false, false, true, true, false];

        let left = staff(&[&[N; 4], &[D, N, N, N], &[U, N, N, D], &[N; 4]]);
        assert_eq!(
            read(&song(right.clone(), left)),
            (marks.clone(), before.clone())
        );

        // The same moves in bars of 3/4, 3/4 and 2/4 over the second and third bar; what the
        // staff has under them doesn't count.
        let mut left = staff(&[&[N; 4], &[N, C, N, N], &[N; 4], &[N; 4]]);
        let own = staff(&[&[D, N, N], &[N, U, N], &[N, D]]).bars;
        let own = (20..).zip(own).map(|(counter, bar)| LocalBar {
            id: id(counter),
            time_signature: quarters(bar.voices[0].beats.len() as u8),
            bar,
        });
        left.regions.push(MeterRegion {
            id: id(30),
            first_bar: id(11),
            last_bar: id(12),
            bars: own.collect(),
        });
        assert_eq!(read(&song(right, left)), (marks, before));
    }

    fn written(moves: &[(usize, Rational, bool)]) -> Vec<Option<Pedal>> {
        let mut staves = [staff(&[&[N; 4], &[N; 4]])];
        write_pedal(&mut staves, &[at(4), at(4)], moves.iter().copied());
        staves[0]
            .bars
            .iter()
            .flat_map(Bar::beats)
            .map(|b| b.marks.pedal)
            .collect()
    }

    #[test]
    fn moves_go_to_the_nearest_beat() {
        let late = Rational::new(1, 32);
        let moves = [
            (0, late, true),
            // Up on the chord and down again behind it: one change.
            (0, at(2), false),
            (0, at(2) + late, true),
            // At the end of the bar: where the next one begins.
            (0, at(4), false),
        ];
        assert_eq!(written(&moves), [D, N, C, N, U, N, N, N]);
        // Between two beats: the later one. At the end of the song nothing is left to say.
        let moves = [(0, Rational::new(3, 8), true), (1, at(4), false)];
        assert_eq!(written(&moves), [N, N, D, N, N, N, N, N]);
        // But nearer to the last beat than to the end it is a lift there.
        let moves = [(0, at(0), true), (1, at(3) + late, false)];
        assert_eq!(written(&moves), [D, N, N, N, N, N, N, U]);
        // Nearer to the beat before.
        assert_eq!(written(&[(0, at(1) + late, true)])[1], D);
    }

    #[test]
    fn a_pedal_shorter_than_a_beat_leaves_no_mark() {
        let late = Rational::new(1, 32);
        assert_eq!(
            written(&[(0, at(1), true), (0, at(1) + late, false)]),
            [N; 8]
        );
        assert_eq!(written(&[(0, at(1), false), (7, at(0), true)]), [N; 8]);
    }

    #[test]
    fn pedals_that_leave_no_mark_are_counted() {
        let late = Rational::new(1, 32);
        let lost = |moves: &[(usize, Rational, bool)]| {
            let mut staves = [staff(&[&[N; 4], &[N; 4]])];
            write_pedal(&mut staves, &[at(4), at(4)], moves.iter().copied())
        };
        let short = [(0, at(1), true), (0, at(1) + late, false)];
        assert_eq!(lost(&short), 1);
        // Two of them, and one that is held.
        let more = [(0, at(2), true), (0, at(2) + late, false)];
        let held = [(1, at(0), true), (1, at(1), false)];
        assert_eq!(lost(&[short, more, held].concat()), 2);
        assert_eq!(lost(&held), 0);
        // A change isn't one, and neither is a second press or a lift while it is up.
        let change = [(0, at(0), true), (0, at(1), false), (0, at(1) + late, true)];
        assert_eq!(lost(&change), 0);
        let again = [(0, at(0), true), (0, at(1), true), (0, at(1) + late, false)];
        assert_eq!(lost(&again), 0);
        assert_eq!(lost(&[(0, at(1), false)]), 0);
        // Pressed at the end of the song, with and without a lift.
        let end = [(1, at(4) - late, true), (1, at(4), false)];
        assert_eq!((lost(&end), lost(&end[..1])), (1, 1));
        assert_eq!(lost(&[(1, at(3), true)]), 0);
    }

    #[test]
    fn of_two_beats_at_one_time_the_upper_one_gets_the_mark() {
        let mut staves = [staff(&[&[N, N]]), staff(&[&[N, N]])];
        write_pedal(&mut staves, &[at(4)], [(0, at(0), true)]);
        let marks = staves.map(|s| s.bars[0].voices[0].beats[0].marks.pedal);
        assert_eq!(marks, [D, N]);
        write_pedal(&mut [], &[at(4)], [(0, at(0), true)]);
    }
}
