// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal of a track (#238), of a piano above all. A mark is on a beat, but belongs to the time
//! where the beat starts: the track has one pedal, so there is at most one mark at a time,
//! whichever hand's beat has it.

use document::{BeatRef, Op, VoiceRef};
use model::{Id, Pedal, Score, Track, add_pedal};
use timing::Rational;

use super::cursor::staff_of;
use super::target_beats;
use super::{CursorRef, Selection, selection};

/// A beat of a track that isn't a grace note, or a mark on one.
struct Place {
    at: Rational,
    beat: BeatRef,
    grace: bool,
    mark: Option<Pedal>,
}

/// The beats of a track in all of its staves.
struct Beats<'a> {
    score: &'a Score,
    places: Vec<Place>,
    /// Every mark, those at one time together, in order of time.
    marks: Vec<(Rational, Pedal)>,
}

impl<'a> Beats<'a> {
    fn of(score: &'a Score, track: &Track) -> Beats<'a> {
        let mut places = Vec::new();
        let mut marks = Vec::new();
        for staff in &track.staves {
            for entry in score.staff_timeline(staff) {
                for voice in &entry.bar.voices {
                    let mut at = entry.start;
                    for beat in &voice.beats {
                        let mark = beat.marks.pedal;
                        if let Some(mark) = mark {
                            add_pedal(&mut marks, at, mark);
                        }
                        places.push(Place {
                            at,
                            beat: BeatRef {
                                voice: VoiceRef {
                                    staff: staff.id,
                                    bar: entry.id,
                                    voice: voice.slot,
                                },
                                beat: beat.id,
                            },
                            grace: beat.grace.is_some(),
                            mark,
                        });
                        at += beat.bar_fill();
                    }
                }
            }
        }
        Beats {
            score,
            places,
            marks,
        }
    }

    fn down_before(&self, at: Rational) -> bool {
        let before = self.marks.iter().take_while(|mark| mark.0 < at);
        before.last().is_some_and(|mark| mark.1.is_down())
    }

    /// What the pedal does at a time; `None` also for a mark that does nothing there.
    fn at(&self, at: Rational) -> Option<Pedal> {
        let mark = self.marks.iter().find(|mark| mark.0 == at)?.1;
        mark.from(self.down_before(at))
    }

    /// The operations that make `mark` the one at the time `at`: on the first of `prefer` that
    /// starts there, or on any beat that does.
    fn set(&self, at: Rational, mark: Option<Pedal>, prefer: &[BeatRef]) -> Vec<Op> {
        let here = || self.places.iter().filter(|place| place.at == at);
        let beats = || here().filter(|place| !place.grace).map(|place| place.beat);
        let target = beats().find(|beat| prefer.contains(beat));
        let target = target.or_else(|| beats().next());
        here()
            .filter_map(|place| {
                let new = mark.filter(|_| Some(place.beat) == target);
                (place.mark != new).then(|| self.op(place.beat, new))?
            })
            .collect()
    }

    fn op(&self, target: BeatRef, mark: Option<Pedal>) -> Option<Op> {
        let beat = super::entry::find_beat(self.score, target)?;
        let mut properties = beat.properties();
        properties.marks.pedal = mark;
        Some(Op::SetBeatProperties {
            beat: target,
            properties,
        })
    }

    /// Holds the pedal from `start` to `end`, renewed where a bar starts; or, if it is pressed
    /// at `start` already, takes the marks in between away. What follows stays as it was: a pedal
    /// that was down at `end` isn't lifted there.
    fn toggle_range(&self, start: Rational, end: Rational, prefer: &[BeatRef]) -> Vec<Op> {
        let held = self.down_before(start);
        let on = !self.at(start).is_some_and(Pedal::is_down);
        let mut times: Vec<Rational> = self
            .places
            .iter()
            .filter(|place| (start..end).contains(&place.at))
            .map(|place| place.at)
            .collect();
        times.sort_unstable();
        times.dedup();
        let bars = self.score.master_bar_starts();
        let mut ops = Vec::new();
        for at in times {
            let mark = match (at == start, held) {
                (true, false) => Some(Pedal::Down),
                (true, true) => Some(Pedal::Change),
                (false, _) => bars.contains(&at).then_some(Pedal::Change),
            };
            ops.extend(self.set(at, mark.filter(|_| on), prefer));
        }
        // Where the next beat starts, unless something is written there that says how it goes on.
        let next = self
            .places
            .iter()
            .filter(|place| !place.grace && place.at >= end);
        let Some(next) = next.map(|place| place.at).min() else {
            return ops;
        };
        let written = self.marks.iter().find(|mark| mark.0 == next);
        match written.map(|mark| mark.1) {
            None if on && !self.down_before(next) => {
                ops.extend(self.set(next, Some(Pedal::Up), &[]))
            }
            Some(Pedal::Up) if !on && !held => ops.extend(self.set(next, None, &[])),
            _ => {}
        }
        ops
    }
}

/// Whether the track of a staff has a pedal and fingers.
pub(crate) fn on_staff(score: &Score, staff: Id) -> bool {
    staff_of(score, staff).is_some_and(|(track, _)| track.instrument.has_pedal())
}

/// The track of the cursor or of the first selected beat, the time of that beat, and the beat.
fn first<'a>(
    score: &'a Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
) -> Option<(&'a Track, Rational, BeatRef)> {
    let (staff, at, beat) = match selection {
        None => {
            let (target, _) = target_beats(score, cursor, None).pop()?;
            let span = selection::beat_span(score, &[cursor.staff], cursor.bar, target.beat)?;
            (cursor.staff, span.0, target)
        }
        Some(selection) => {
            let resolved = selection::resolve(score, selection)?;
            let hits = selection::beats_in(score, &resolved);
            let hit = hits.iter().min_by_key(|hit| hit.onset)?;
            (hit.staff, hit.onset, beat_of(hit))
        }
    };
    let track = staff_of(score, staff)?.0;
    track.instrument.has_pedal().then_some((track, at, beat))
}

fn beat_of(hit: &selection::Hit) -> BeatRef {
    BeatRef {
        voice: VoiceRef {
            staff: hit.staff,
            bar: hit.bar,
            voice: hit.voice,
        },
        beat: hit.beat.id,
    }
}

/// What the pedal does at the cursor's beat, or at the first selected one.
pub(crate) fn at(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
) -> Option<Pedal> {
    let (track, at, _) = first(score, cursor, selection)?;
    Beats::of(score, track).at(at)
}

/// Sets what the pedal does there; `None` without a beat on a track with a pedal.
pub(crate) fn set(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
    mark: Option<Pedal>,
) -> Option<Vec<Op>> {
    let (track, at, beat) = first(score, cursor, selection)?;
    Some(Beats::of(score, track).set(at, mark, &[beat]))
}

/// The pedal's key. On one beat: pressed (or renewed, then lifted, where it is down), then
/// nothing again. On a selection: held from its first beat to its end, renewed at every bar; the
/// second time all that goes. `None` if there is no beat on a track with a pedal.
pub(super) fn toggle(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
) -> Option<Vec<Op>> {
    let Some(selection) = selection else {
        let (track, at, beat) = first(score, cursor, None)?;
        let beats = Beats::of(score, track);
        let next = match (beats.at(at), beats.down_before(at)) {
            (None, false) => Some(Pedal::Down),
            (None, true) => Some(Pedal::Change),
            (Some(Pedal::Change), _) => Some(Pedal::Up),
            (Some(Pedal::Down | Pedal::Up), _) => None,
        };
        return Some(beats.set(at, next, &[beat]));
    };
    let resolved = selection::resolve(score, selection)?;
    let hits = selection::beats_in(score, &resolved);
    let mut found = None;
    for track in score
        .tracks
        .iter()
        .filter(|track| track.instrument.has_pedal())
    {
        let own: Vec<&selection::Hit> = hits
            .iter()
            .filter(|hit| track.staves.iter().any(|staff| staff.id == hit.staff))
            .collect();
        let Some(start) = own.iter().map(|hit| hit.onset).min() else {
            continue;
        };
        let ends = own.iter().map(|hit| hit.onset + hit.beat.bar_fill());
        let end = ends.max().unwrap_or(start);
        let prefer: Vec<BeatRef> = own.iter().map(|hit| beat_of(hit)).collect();
        let ops = Beats::of(score, track).toggle_range(start, end, &prefer);
        found.get_or_insert_with(Vec::new).extend(ops);
    }
    found
}
