// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filling the gaps between hits of a voice with rests and notes that fit the pulse of the bar.

use document::{BeatRef, Op, VoiceRef};
use model::{Beat, Duration, Id};
use timing::Rational;

use super::{quotient, rest_beat};
use crate::Error;

/// The pulse of a bar: the beat that note values must not hide (a quarter in 4/4, a dotted
/// quarter in 6/8, 9/8 and 12/8).
pub(crate) fn pulse_of(time: &timing::TimeSignature) -> Rational {
    let (n, d) = (i64::from(time.numerator), i64::from(time.denominator));
    if d >= 8 && n > 3 && n % 3 == 0 {
        Rational::new(3, d)
    } else {
        Rational::new(1, d)
    }
}

/// The hits of a voice (beats with notes, not grace notes): where they start, and their ids.
pub(super) fn hits_of(beats: &[(Rational, Beat)]) -> Vec<(Rational, Id)> {
    beats
        .iter()
        .filter(|(_, b)| b.grace.is_none() && !b.notes.is_empty())
        .map(|(o, b)| (*o, b.id))
        .collect()
}

/// `a / b`, rounded down (`b` > 0).
pub(super) fn floor_div(a: Rational, b: Rational) -> i64 {
    (a.num() * b.den()).div_euclid(a.den() * b.num())
}

/// Whether `r` is a sum of plain note values (its denominator is a power of two).
pub(super) fn is_plain(r: Rational) -> bool {
    let d = r.den();
    d > 0 && d & (d - 1) == 0
}

/// `length` as one plain or dotted note value, if it is one.
fn single_value(length: Rational) -> Option<Duration> {
    Duration::decompose(length, None).and_then(|v| (v.len() == 1).then(|| v[0]))
}

/// Whether `[at, at + length)` stays within one pulse.
fn within_pulse(at: Rational, length: Rational, pulse: Rational) -> bool {
    let k = floor_div(at, pulse);
    at + length <= Rational::new(k + 1, 1) * pulse
}

/// Rests from `from` to `to`, each a value that starts where it fits: on a multiple of its own
/// length, and within a pulse or over whole pulses (a dotted rest only for a dotted pulse).
pub(crate) fn rests_between(
    from: Rational,
    to: Rational,
    pulse: Rational,
) -> Option<Vec<Duration>> {
    use model::NoteValue as V;
    let values = [
        V::Whole,
        V::Half,
        V::Quarter,
        V::Eighth,
        V::Sixteenth,
        V::ThirtySecond,
        V::SixtyFourth,
        V::OneHundredTwentyEighth,
    ];
    let mut out = Vec::new();
    let mut at = from;
    while at < to {
        let fits = |d: Duration| {
            let l = d.length();
            if at + l > to {
                return false;
            }
            if d.dots > 0 {
                return l == pulse && quotient(at, pulse).is_some();
            }
            if l <= pulse {
                within_pulse(at, l, pulse) && quotient(at, l).is_some()
            } else {
                quotient(l, pulse).is_some()
                    && quotient(at, pulse).is_some()
                    && quotient(at, l).is_some()
            }
        };
        let found = values.iter().flat_map(|&value| {
            [1u8, 0].map(|dots| Duration {
                value,
                dots,
                tuplet: None,
            })
        });
        let d = found.into_iter().find(|&d| fits(d))?;
        out.push(d);
        at += d.length();
        if out.len() > 64 {
            return None;
        }
    }
    Some(out)
}

/// A hit at `at` that lasts `gap` (to the next hit or the bar's end): its value first, then the
/// rests that make up the gap (issue #338, point 7). One plain or dotted value where it fits the
/// pulse (within one pulse, or from a pulse over whole pulses where the value's own grid
/// allows); else the hit lasts to the farthest pulse it can reach in one value and rests follow
/// (drum notes aren't tied).
pub(super) fn hit_values(at: Rational, gap: Rational, pulse: Rational) -> Option<Vec<Duration>> {
    let fits = |length: Rational| -> Option<Duration> {
        let v = single_value(length)?;
        let undotted = Duration { dots: 0, ..v }.length();
        let ok = within_pulse(at, length, pulse)
            || (length >= pulse
                && quotient(at, pulse).is_some()
                && quotient(at, undotted).is_some());
        ok.then_some(v)
    };
    if let Some(v) = fits(gap) {
        return Some(vec![v]);
    }
    let end = at + gap;
    let first_boundary = Rational::new(floor_div(at, pulse) + 1, 1) * pulse;
    let mut best = None;
    let mut boundary = first_boundary;
    while boundary < end {
        if let Some(v) = fits(boundary - at) {
            best = Some(v);
        }
        boundary += pulse;
    }
    let first = match best {
        Some(v) => v,
        None => Duration::decompose(first_boundary.min(end) - at, None)?[0],
    };
    let mut out = vec![first];
    out.extend(rests_between(at + first.length(), end, pulse)?);
    Some(out)
}

/// One beat of the part [`fill_between_hits`] writes: a hit that stays (with its new value),
/// or a beat to insert.
pub(super) enum Part {
    Keep(Id, Duration),
    New(Beat),
}

/// Rewrites the part of a voice around an edit at `at` so that every hit lasts until the next
/// one (issue #338, point 7): from the hit before `at` (or the bar's start) to the hit after it
/// (or the bar's end). `hits` are the voice's hits after the edit, in order: a beat that stays,
/// or `None` for `new` at `at`. The part's other beats (rests, a cleared hit) go; the hits
/// before and after the part are not touched. Returns false, writing nothing, where the part
/// can't be written in plain values (tuplets, a triplet grid).
pub(super) fn fill_between_hits(
    doc: &mut document::Document,
    voice: VoiceRef,
    beats: &[(Rational, Beat)],
    at: Rational,
    hits: &[(Rational, Option<Id>)],
    new: Option<Beat>,
    (length, pulse): (Rational, Rational),
) -> Result<bool, Error> {
    let mut start = hits
        .iter()
        .rev()
        .find(|(o, _)| *o < at)
        .map_or(Rational::ZERO, |(o, _)| *o);
    let mut end = hits
        .iter()
        .find(|(o, _)| *o > at)
        .map_or(length, |(o, _)| *o);
    // A triplet group (issue #338, point 8) fills its beat on its own: the part stops at its
    // edges, and the hits in it keep their values.
    for (o, b) in beats
        .iter()
        .filter(|(_, b)| b.grace.is_none() && b.duration.tuplet.is_some())
    {
        let until = *o + b.bar_fill();
        if *o <= at && at < until {
            return Ok(false);
        }
        if until <= at {
            start = start.max(until);
        }
        if *o > at {
            end = end.min(*o);
        }
    }
    let region: Vec<&(Rational, Beat)> = beats
        .iter()
        .filter(|(o, b)| b.grace.is_none() && *o >= start && *o < end)
        .collect();
    if ![start, end, at, pulse].into_iter().all(is_plain)
        || region
            .iter()
            .any(|(o, b)| b.duration.tuplet.is_some() || *o + b.bar_fill() > end)
    {
        return Ok(false);
    }
    // The plan: where each beat of the part starts, and what it is.
    let inside: Vec<&(Rational, Option<Id>)> = hits
        .iter()
        .filter(|(o, _)| *o >= start && *o < end)
        .collect();
    let mut parts: Vec<(Rational, Part)> = Vec::new();
    let first = inside.first().map_or(end, |(o, _)| *o);
    if first > start {
        let Some(rests) = rests_between(start, first, pulse) else {
            return Ok(false);
        };
        let mut p = start;
        for d in rests {
            parts.push((p, Part::New(rest_beat(d))));
            p += d.length();
        }
    }
    for (k, (onset, id)) in inside.iter().enumerate() {
        let next = inside.get(k + 1).map_or(end, |(n, _)| *n);
        let Some(values) = hit_values(*onset, next - *onset, pulse) else {
            return Ok(false);
        };
        match id {
            Some(id) => parts.push((*onset, Part::Keep(*id, values[0]))),
            None => {
                let Some(mut beat) = new.clone() else {
                    return Ok(false);
                };
                beat.duration = values[0];
                parts.push((*onset, Part::New(beat)));
            }
        }
        let mut p = *onset + values[0].length();
        for d in &values[1..] {
            parts.push((p, Part::New(rest_beat(*d))));
            p += d.length();
        }
    }
    apply_plan(doc, voice, beats, &region, parts)?;
    Ok(true)
}

/// Writes a plan for a part of a voice: the part's beats (`region`) that the plan doesn't keep
/// go, the hits that stay get their values, the new beats go in before the first beat that
/// stays after them. `parts` are in order of their onsets.
pub(super) fn apply_plan(
    doc: &mut document::Document,
    voice: VoiceRef,
    beats: &[(Rational, Beat)],
    region: &[&(Rational, Beat)],
    parts: Vec<(Rational, Part)>,
) -> Result<(), Error> {
    let kept: Vec<Id> = parts
        .iter()
        .filter_map(|(_, part)| match part {
            Part::Keep(id, _) => Some(*id),
            Part::New(_) => None,
        })
        .collect();
    let gone: Vec<Id> = region
        .iter()
        .map(|(_, b)| b.id)
        .filter(|id| !kept.contains(id))
        .collect();
    for id in &gone {
        doc.apply(Op::DeleteBeat {
            beat: BeatRef { voice, beat: *id },
        })?;
    }
    let staying: Vec<(Rational, Id)> = beats
        .iter()
        .filter(|(_, b)| !gone.contains(&b.id))
        .map(|(o, b)| (*o, b.id))
        .collect();
    let mut run: Vec<Beat> = Vec::new();
    let mut run_start = Rational::ZERO;
    let flush =
        |doc: &mut document::Document, run: &mut Vec<Beat>, from: Rational| -> Result<(), Error> {
            if run.is_empty() {
                return Ok(());
            }
            let before = staying.iter().find(|(o, _)| *o >= from).map(|(_, id)| *id);
            doc.apply(Op::InsertBeats {
                voice,
                before,
                beats: std::mem::take(run),
            })?;
            Ok(())
        };
    for (onset, part) in parts {
        match part {
            Part::Keep(id, duration) => {
                flush(doc, &mut run, run_start)?;
                let Some((_, beat)) = beats.iter().find(|(_, b)| b.id == id) else {
                    continue;
                };
                if beat.duration != duration {
                    let mut properties = beat.properties();
                    properties.duration = duration;
                    doc.apply(Op::SetBeatProperties {
                        beat: BeatRef { voice, beat: id },
                        properties,
                    })?;
                }
            }
            Part::New(beat) => {
                if run.is_empty() {
                    run_start = onset;
                }
                run.push(beat);
            }
        }
    }
    flush(doc, &mut run, run_start)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Durations as lengths ("3/8"), to compare them in one line.
    fn lengths(values: &[Duration]) -> Vec<String> {
        values.iter().map(|d| d.length().to_string()).collect()
    }

    fn r(n: i64, d: i64) -> Rational {
        Rational::new(n, d)
    }

    #[test]
    fn the_pulse_is_a_quarter_or_a_dotted_quarter_in_compound_time() {
        let pulse = |numerator, denominator| {
            pulse_of(&timing::TimeSignature {
                numerator,
                denominator,
            })
        };
        assert_eq!(pulse(4, 4), r(1, 4));
        assert_eq!(pulse(2, 2), r(1, 2));
        assert_eq!(pulse(3, 8), r(1, 8));
        assert_eq!(pulse(6, 8), r(3, 8));
        assert_eq!(pulse(12, 8), r(3, 8));
        assert_eq!(pulse(7, 8), r(1, 8));
    }

    #[test]
    fn a_gap_is_one_value_where_it_fits_the_pulse_else_a_value_and_rests() {
        let quarter = r(1, 4);
        // One plain or dotted value.
        assert_eq!(
            lengths(&hit_values(r(0, 1), r(1, 4), quarter).unwrap()),
            ["1/4"]
        );
        assert_eq!(
            lengths(&hit_values(r(0, 1), r(3, 8), quarter).unwrap()),
            ["3/8"]
        );
        assert_eq!(
            lengths(&hit_values(r(1, 16), r(3, 16), quarter).unwrap()),
            ["3/16"]
        );
        assert_eq!(
            lengths(&hit_values(r(0, 1), r(1, 1), quarter).unwrap()),
            ["1"]
        );
        // A half note from beat 2 would hide beat 3: a quarter, then a half rest.
        assert_eq!(
            lengths(&hit_values(r(1, 4), r(3, 4), quarter).unwrap()),
            ["1/4", "1/2"]
        );
        // Beat 1 to the "e" of 3: a half note, then a sixteenth rest.
        assert_eq!(
            lengths(&hit_values(r(0, 1), r(9, 16), quarter).unwrap()),
            ["1/2", "1/16"]
        );
        // From the "e" of 1 to the end of the bar: to the beat, then rests on the beats.
        assert_eq!(
            lengths(&hit_values(r(1, 16), r(15, 16), quarter).unwrap()),
            ["3/16", "1/4", "1/2"]
        );
        // In 6/8 a dotted quarter is the pulse: a dotted half fills the bar.
        let dotted = r(3, 8);
        assert_eq!(
            lengths(&hit_values(r(0, 1), r(3, 4), dotted).unwrap()),
            ["3/4"]
        );
        assert_eq!(
            lengths(&hit_values(r(1, 8), r(5, 8), dotted).unwrap()),
            ["1/4", "3/8"]
        );
    }

    #[test]
    fn rests_start_where_they_fit() {
        let quarter = r(1, 4);
        assert_eq!(
            lengths(&rests_between(r(0, 1), r(9, 16), quarter).unwrap()),
            ["1/2", "1/16"]
        );
        assert_eq!(
            lengths(&rests_between(r(1, 16), r(1, 2), quarter).unwrap()),
            ["1/16", "1/8", "1/4"]
        );
        assert_eq!(
            lengths(&rests_between(r(1, 4), r(1, 1), quarter).unwrap()),
            ["1/4", "1/2"]
        );
        assert!(rests_between(r(0, 1), r(0, 1), quarter).unwrap().is_empty());
    }
}
