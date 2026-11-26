// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Polymeter in the inspector's API (plan §9): what the cursor's staff has for meter regions
//! as JSON, and the changes that give a staff its own meter over some master bars, change the
//! time signatures inside it, put it right after the master bars changed, or take it away
//! (`Changes::meter`; see [`crate::api`]).
//!
//! All of them work the same way: the beats of the affected bars are flowed into one stream
//! per voice, cut again at the bar lines of the new bars (a beat that crosses a new bar line
//! is split into tied parts), and written back with [`Op::SetVoice`]. A region is changed by
//! removing it and adding a new one, so a change is one undo step like any other. Everything
//! that can fail is checked before the first operation, because a group that fails halfway
//! keeps what it did.

use document::{Document, Op, VoiceRef};
use model::{
    Bar, Beat, BeatMarks, Duration, Dynamic, Id, MeterRegion, RegionProblem, Score, Staff,
};
use serde_json::{Value, json};
use timing::{Rational, TimeSignature};

use crate::Error;
use crate::api::{MeterChange, Scope};
use crate::edit::{self, CursorRef, Problem, Selection};

const NONE_ID: Id = Id {
    origin: 0,
    counter: 0,
};

/// Voices a bar can have.
const VOICES: u8 = 4;

fn rejected(problem: Problem) -> Error {
    Error::Rejected(problem, String::new())
}

fn staff_of(score: &Score, id: Id) -> Option<&Staff> {
    score
        .tracks
        .iter()
        .flat_map(|track| &track.staves)
        .find(|staff| staff.id == id)
}

fn text(signature: TimeSignature) -> Value {
    json!([signature.numerator, signature.denominator])
}

fn length_json(length: Rational) -> Value {
    json!([length.num(), length.den()])
}

/// The region of the staff that has a local bar with this ID, and the bar's index in it.
fn region_of(staff: &Staff, bar: Id) -> Option<(&MeterRegion, usize)> {
    staff
        .regions
        .iter()
        .find_map(|r| Some((r, r.bars.iter().position(|b| b.id == bar)?)))
}

/// The master bars a region covers, as indices, if its range exists.
fn range_of(score: &Score, region: &MeterRegion) -> Option<(usize, usize)> {
    let first = score.master_bar_index(region.first_bar)?;
    let last = score.master_bar_index(region.last_bar)?;
    (first <= last).then_some((first, last))
}

/// What the inspector shows about the meter of the cursor's staff: `{"staff", "local"` (the
/// cursor is in a local bar), `"region"` (`null` or `{"id", "firstBar", "lastBar"` (indices),
/// `"signatures"`, `"index"` (of the cursor's local bar), `"problem"` (`null`, or
/// `{"kind", "master", "local"}`), `"fixable"}`), `"create"` (what making a region over the
/// target would do: `{"firstBar", "lastBar", "problem"` (a problem code or `null`)`}`).
pub(crate) fn meter_json(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
) -> Value {
    let Some(staff) = staff_of(score, cursor.staff) else {
        return Value::Null;
    };
    let region = region_of(staff, cursor.bar).and_then(|(region, index)| {
        let (first, last) = range_of(score, region)?;
        let problem = score
            .region_problems(staff)
            .into_iter()
            .find(|(id, _)| *id == region.id)
            .map(|(_, problem)| match problem {
                RegionProblem::LengthMismatch { master, local } => json!({
                    "kind": "lengthMismatch",
                    "master": length_json(master),
                    "local": length_json(local),
                }),
                RegionProblem::CrossesSection => json!({"kind": "crossesSection"}),
                RegionProblem::BrokenRange => json!({"kind": "brokenRange"}),
                RegionProblem::Overlap { .. } => json!({"kind": "overlap"}),
            });
        let fixable = problem
            .as_ref()
            .is_some_and(|p| p["kind"] == "lengthMismatch");
        Some(json!({
            "id": region.id.to_string(),
            "firstBar": first,
            "lastBar": last,
            "signatures": region.bars.iter().map(|b| text(b.time_signature)).collect::<Vec<_>>(),
            "index": index,
            "problem": problem,
            "fixable": fixable,
        }))
    });
    let create = match target_range(score, staff, cursor, selection) {
        Ok((first, last)) => json!({"firstBar": first, "lastBar": last, "problem": null}),
        Err(problem) => json!({"firstBar": null, "lastBar": null, "problem": problem as u32}),
    };
    json!({
        "staff": staff.id.to_string(),
        "local": region_of(staff, cursor.bar).is_some(),
        "region": region,
        "create": create,
    })
}

/// The master bars (first and last index) a new region would cover: the selected bars, else
/// the cursor's. Refused when it crosses a section, or meets a region of the staff already.
fn target_range(
    score: &Score,
    staff: &Staff,
    cursor: &CursorRef,
    selection: Option<&Selection>,
) -> Result<(usize, usize), Problem> {
    let range = match selection {
        Some(selection) => edit::master_range(score, selection),
        None => edit::master_index(score, cursor.bar).map(|i| i..i + 1),
    };
    let Some(range) = range.filter(|r| r.end <= score.master_bars.len() && !r.is_empty()) else {
        return Err(Problem::NothingSelected);
    };
    let (first, last) = (range.start, range.end - 1);
    for region in &staff.regions {
        if let Some((a, b)) = range_of(score, region)
            && a <= last
            && b >= first
        {
            return Err(Problem::RegionExists);
        }
    }
    if score
        .sections
        .iter()
        .any(|s| s.first_bar > first && s.first_bar <= last)
    {
        return Err(Problem::RegionSection);
    }
    Ok((first, last))
}

fn check_signature(signature: [u8; 2]) -> Result<TimeSignature, Error> {
    let [numerator, denominator] = signature;
    if numerator == 0 || denominator == 0 || !denominator.is_power_of_two() || denominator > 64 {
        return Err(Error::Request("not a time signature".into()));
    }
    Ok(TimeSignature {
        numerator,
        denominator,
    })
}

/// A time signature for a bar of this length, preferring `denominator` (13/16 for a short
/// last bar in sixteenths). `None` if no signature up to 255/64 writes it.
fn signature_of(length: Rational, denominator: u8) -> Option<TimeSignature> {
    let mut den = denominator.max(1);
    while den <= 64 {
        let scaled = length * Rational::new(i64::from(den), 1);
        if scaled.den() == 1 && (1..=255).contains(&scaled.num()) {
            return Some(TimeSignature {
                numerator: scaled.num() as u8,
                denominator: den,
            });
        }
        den *= 2;
    }
    None
}

/// Local bars that add up to `total`: `list` as far as it goes, then `then` again and again;
/// the bar that crosses the end is cut short (13/16 after 23/16 bars, say).
fn fit(
    list: &[TimeSignature],
    then: TimeSignature,
    total: Rational,
) -> Result<Vec<TimeSignature>, Error> {
    let mut out = Vec::new();
    let mut sum = Rational::ZERO;
    let mut next = list.iter().copied();
    while sum < total {
        let signature = next.next().unwrap_or(then);
        let length = signature.bar_length();
        if sum + length <= total {
            out.push(signature);
            sum += length;
        } else {
            let rest = signature_of(total - sum, signature.denominator)
                .ok_or_else(|| rejected(Problem::RegionRemainder))?;
            out.push(rest);
            sum = total;
        }
    }
    Ok(out)
}

/// The beats of one voice of consecutive bars as one stream: (onset from the start of the
/// first bar, beat).
fn flow(bars: &[(&Bar, Rational)], slot: u8) -> Vec<(Rational, Beat)> {
    let mut out = Vec::new();
    let mut offset = Rational::ZERO;
    for (bar, length) in bars {
        if let Some(voice) = bar.voices.iter().find(|v| v.slot == slot) {
            let mut at = offset;
            for beat in &voice.beats {
                out.push((at, beat.clone()));
                at += beat.bar_fill();
            }
        }
        offset += *length;
    }
    out
}

fn rest(duration: Duration) -> Beat {
    Beat {
        id: NONE_ID,
        duration,
        grace: None,
        dynamic: Dynamic::default(),
        stroke: None,
        marks: BeatMarks::default(),
        chord: None,
        lyrics: Vec::new(),
        notes: Vec::new(),
    }
}

/// Whether `next` only carries on `beat` and can be written as part of it without losing
/// anything: two plain rests of the same kind, or notes that are all tied to the same notes
/// of `beat` with the same techniques, and nothing on `next` that is its own (grace, lyrics,
/// chord, a different dynamic or mark). Tuplets stay as they are.
fn continues(beat: &Beat, next: &Beat) -> bool {
    if beat.grace.is_some()
        || next.grace.is_some()
        || beat.duration.tuplet.is_some()
        || next.duration.tuplet.is_some()
        || next.chord.is_some()
        || next.lyrics.iter().any(|l| !l.is_empty())
        || beat.dynamic != next.dynamic
        || beat.stroke != next.stroke
        || beat.marks != next.marks
        || beat.notes.len() != next.notes.len()
    {
        return false;
    }
    let mut used = vec![false; beat.notes.len()];
    next.notes.iter().all(|n| {
        n.tied
            && beat.notes.iter().enumerate().any(|(i, o)| {
                let hit = !used[i] && o.pitch == n.pitch && o.effects == n.effects;
                used[i] |= hit;
                hit
            })
    })
}

/// Joins beats that only continue each other (see [`continues`]) into one longer beat where
/// the length can be written as one duration, and where the result stays inside one of the
/// new bars. This undoes what [`cut`] did to a beat over a bar line that is gone, so a
/// meter region added and taken away again leaves the notes as they were. The first beat
/// keeps its ID.
fn join_ties(items: Vec<(Rational, Beat)>, lengths: &[Rational]) -> Vec<(Rational, Beat)> {
    let mut starts = Vec::with_capacity(lengths.len());
    let mut at = Rational::ZERO;
    for length in lengths {
        starts.push(at);
        at += *length;
    }
    let mut out = Vec::with_capacity(items.len());
    let mut i = 0;
    while i < items.len() {
        let (onset, first) = &items[i];
        let k = starts.partition_point(|&s| s <= *onset).saturating_sub(1);
        let limit = starts.get(k + 1).copied();
        // The longest run from here that is one duration, inside the bar.
        let mut total = first.bar_fill();
        let mut best = None;
        for (j, (at, next)) in items.iter().enumerate().skip(i + 1) {
            let end = *onset + total;
            total += next.bar_fill();
            if *at != end || limit.is_some_and(|l| *onset + total > l) || !continues(first, next) {
                break;
            }
            if let Some([duration]) = Duration::decompose(total, None).as_deref() {
                // A rest must not hide the beat: it starts at a multiple of its undotted length.
                let base = duration.value.length();
                let steps = (*onset - starts[k]) * Rational::new(base.den(), base.num());
                if !first.notes.is_empty() || steps.den() == 1 {
                    best = Some((j, *duration));
                }
            }
        }
        let mut beat = first.clone();
        match best {
            Some((j, duration)) => {
                beat.duration = duration;
                i = j + 1;
            }
            None => i += 1,
        }
        out.push((*onset, beat));
    }
    out
}

/// Cuts a stream at the bar lines of bars with these lengths. Beats that only continue each
/// other are joined first. A beat over a bar line becomes tied parts (rests just parts);
/// gaps in front of a beat are filled with rests, so that nothing moves. What is left over
/// after the last bar stays in the last bar.
fn cut(items: Vec<(Rational, Beat)>, lengths: &[Rational]) -> Result<Vec<Vec<Beat>>, Error> {
    let cannot = || rejected(Problem::CannotSplit);
    let items = join_ties(items, lengths);
    let mut starts = Vec::with_capacity(lengths.len());
    let mut at = Rational::ZERO;
    for length in lengths {
        starts.push(at);
        at += *length;
    }
    let last = lengths.len() - 1;
    let mut out: Vec<Vec<Beat>> = vec![Vec::new(); lengths.len()];
    let mut fills = vec![Rational::ZERO; lengths.len()];
    for (onset, beat) in items {
        let mut k = starts.partition_point(|&s| s <= onset).saturating_sub(1);
        let whole = beat.bar_fill();
        let end = onset + whole;
        let mut at = onset;
        let mut first = true;
        loop {
            let piece_end = if k < last {
                end.min(starts[k + 1])
            } else {
                end
            };
            // The gap in front of the beat in its new bar.
            let relative = at - starts[k];
            if relative > fills[k] {
                let gap = Duration::decompose(relative - fills[k], None).ok_or_else(cannot)?;
                out[k].extend(gap.into_iter().map(rest));
                fills[k] = relative;
            }
            let part = piece_end - at;
            if part == whole {
                out[k].push(beat.clone());
            } else {
                let parts = Duration::decompose(part, beat.duration.tuplet).ok_or_else(cannot)?;
                for duration in parts {
                    let mut piece = beat.clone();
                    piece.duration = duration;
                    if !first {
                        piece.grace = None;
                        piece.lyrics.clear();
                        piece.chord = None;
                        for note in &mut piece.notes {
                            note.tied = true;
                        }
                    }
                    first = false;
                    out[k].push(piece);
                }
            }
            fills[k] += part;
            at = piece_end;
            if at >= end {
                break;
            }
            k += 1;
        }
    }
    Ok(out)
}

/// What a change will do, worked out before anything is written.
struct Plan {
    staff: Id,
    /// A region to remove first.
    remove: Option<Id>,
    /// Voices of master bars to write: bar, voice, beats.
    master: Vec<(Id, u8, Vec<Beat>)>,
    /// A region to add, with the content of its local bars.
    add: Option<Add>,
    /// Where the cursor goes.
    focus: Focus,
}

struct Add {
    first: Id,
    last: Id,
    signatures: Vec<TimeSignature>,
    /// Per local bar: voice and beats.
    content: Vec<Vec<(u8, Vec<Beat>)>>,
}

enum Focus {
    /// The local bar with this index in the new region.
    Local(usize),
    Master(Id),
}

fn lengths(signatures: &[TimeSignature]) -> Vec<Rational> {
    signatures.iter().map(|s| s.bar_length()).collect()
}

/// The new region's local bars filled from `bars` (the bars the staff had there).
fn fill_region(
    first: Id,
    last: Id,
    signatures: Vec<TimeSignature>,
    bars: &[(&Bar, Rational)],
) -> Result<Add, Error> {
    let lengths = lengths(&signatures);
    let mut content: Vec<Vec<(u8, Vec<Beat>)>> = vec![Vec::new(); lengths.len()];
    for slot in 0..VOICES {
        let items = flow(bars, slot);
        if items.is_empty() {
            continue;
        }
        for (k, beats) in cut(items, &lengths)?.into_iter().enumerate() {
            if !beats.is_empty() {
                content[k].push((slot, beats));
            }
        }
    }
    Ok(Add {
        first,
        last,
        signatures,
        content,
    })
}

/// The staff's bars over the master bars `first..=last` of the grid, with their lengths.
fn master_bars<'a>(
    score: &Score,
    staff: &'a Staff,
    first: usize,
    last: usize,
) -> Vec<(&'a Bar, Rational)> {
    (first..=last)
        .filter_map(|i| {
            Some((
                staff.bars.get(i)?,
                score.master_bars[i].time_signature.bar_length(),
            ))
        })
        .collect()
}

fn master_total(score: &Score, first: usize, last: usize) -> Rational {
    (first..=last)
        .map(|i| score.master_bars[i].time_signature.bar_length())
        .sum()
}

/// The staff's own bars of a region (nothing else is in the way).
fn local_bars(region: &MeterRegion) -> Vec<(&Bar, Rational)> {
    region
        .bars
        .iter()
        .map(|b| (&b.bar, b.time_signature.bar_length()))
        .collect()
}

/// A last bar that is shorter than the one before it is the rest a region was filled up
/// with, not a bar someone chose.
fn without_filler(list: &[TimeSignature]) -> &[TimeSignature] {
    match list {
        [.., before, last] if last.bar_length() < before.bar_length() => &list[..list.len() - 1],
        _ => list,
    }
}

fn plan(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
    change: &MeterChange,
) -> Result<Plan, Error> {
    let staff = staff_of(score, cursor.staff).ok_or(crate::not_found("staff", cursor.staff))?;
    let existing = region_of(staff, cursor.bar);
    match change {
        MeterChange::Create { time_signature } => {
            let signature = check_signature(*time_signature)?;
            let (first, last) = target_range(score, staff, cursor, selection).map_err(rejected)?;
            let signatures = fit(&[], signature, master_total(score, first, last))?;
            let add = fill_region(
                score.master_bars[first].id,
                score.master_bars[last].id,
                signatures,
                &master_bars(score, staff, first, last),
            )?;
            // What the master bars under the region held is now in the local bars.
            let mut master = Vec::new();
            for (index, master_bar) in score.master_bars[first..=last].iter().enumerate() {
                if let Some(bar) = staff.bars.get(first + index) {
                    for voice in bar.voices.iter().filter(|v| !v.beats.is_empty()) {
                        master.push((master_bar.id, voice.slot, Vec::new()));
                    }
                }
            }
            Ok(Plan {
                staff: staff.id,
                remove: None,
                master,
                add: Some(add),
                focus: Focus::Local(0),
            })
        }
        MeterChange::SetSignature {
            time_signature,
            scope,
        } => {
            let signature = check_signature(*time_signature)?;
            let (region, at) = existing.ok_or_else(|| rejected(Problem::NoRegion))?;
            let (first, last) =
                range_of(score, region).ok_or_else(|| rejected(Problem::NoRegion))?;
            let old: Vec<TimeSignature> = region.bars.iter().map(|b| b.time_signature).collect();
            // The rest bar that filled the region up is made again, unless it is the one
            // changed.
            let kept = without_filler(&old);
            let mut list = if at < kept.len() { kept } else { &old[..] }.to_vec();
            let then = match scope {
                Scope::Bar => {
                    list[at] = signature;
                    list.last().copied().unwrap_or(signature)
                }
                Scope::UntilNextChange => {
                    // The run of bars with the signature of this one.
                    let mut end = at;
                    while end < list.len() && list[end] == list[at] {
                        end += 1;
                    }
                    for s in &mut list[at..end] {
                        *s = signature;
                    }
                    if end == list.len() {
                        signature
                    } else {
                        list.last().copied().unwrap_or(signature)
                    }
                }
            };
            let signatures = fit(&list, then, master_total(score, first, last))?;
            let add = fill_region(
                region.first_bar,
                region.last_bar,
                signatures,
                &local_bars(region),
            )?;
            Ok(Plan {
                staff: staff.id,
                remove: Some(region.id),
                master: Vec::new(),
                add: Some(add),
                focus: Focus::Local(at),
            })
        }
        MeterChange::Fix => {
            let (region, at) = existing.ok_or_else(|| rejected(Problem::NoRegion))?;
            let (first, last) =
                range_of(score, region).ok_or_else(|| rejected(Problem::NoRegion))?;
            let old: Vec<TimeSignature> = region.bars.iter().map(|b| b.time_signature).collect();
            let kept = without_filler(&old);
            // With nothing but a rest bar left, that bar's signature is what to repeat.
            let then = kept
                .last()
                .or(old.last())
                .copied()
                .ok_or_else(|| rejected(Problem::NoRegion))?;
            let signatures = fit(kept, then, master_total(score, first, last))?;
            let add = fill_region(
                region.first_bar,
                region.last_bar,
                signatures,
                &local_bars(region),
            )?;
            Ok(Plan {
                staff: staff.id,
                remove: Some(region.id),
                master: Vec::new(),
                add: Some(add),
                focus: Focus::Local(at),
            })
        }
        MeterChange::Remove => {
            let (region, _) = existing.ok_or_else(|| rejected(Problem::NoRegion))?;
            let (first, last) =
                range_of(score, region).ok_or_else(|| rejected(Problem::NoRegion))?;
            let lengths: Vec<Rational> = (first..=last)
                .map(|i| score.master_bars[i].time_signature.bar_length())
                .collect();
            let local = local_bars(region);
            let mut master = Vec::new();
            for slot in 0..VOICES {
                let items = flow(&local, slot);
                let held = |index: usize| {
                    staff.bars.get(index).is_some_and(|b| {
                        b.voices
                            .iter()
                            .any(|v| v.slot == slot && !v.beats.is_empty())
                    })
                };
                let cut = if items.is_empty() {
                    vec![Vec::new(); lengths.len()]
                } else {
                    cut(items, &lengths)?
                };
                for (k, beats) in cut.into_iter().enumerate() {
                    // Voices that were empty on both sides stay as they are.
                    if !beats.is_empty() || held(first + k) {
                        master.push((score.master_bars[first + k].id, slot, beats));
                    }
                }
            }
            Ok(Plan {
                staff: staff.id,
                remove: Some(region.id),
                master,
                add: None,
                focus: Focus::Master(region.first_bar),
            })
        }
    }
}

fn locate_beat(score: &Score, staff: Id, bar: Id, voice: u8) -> Option<Id> {
    let staff = staff_of(score, staff)?;
    let timeline = score.staff_timeline(staff);
    let entry = timeline.iter().find(|b| b.id == bar)?;
    entry
        .bar
        .voices
        .iter()
        .find(|v| v.slot == voice)?
        .beats
        .first()
        .map(|b| b.id)
}

/// Makes the change in `doc` as part of the caller's undo step. Answers where the cursor
/// goes. Changes nothing if it fails.
pub(crate) fn apply(
    doc: &mut Document,
    cursor: &CursorRef,
    selection: Option<&Selection>,
    change: &MeterChange,
) -> Result<CursorRef, Error> {
    let plan = plan(doc.score(), cursor, selection, change)?;
    let staff = plan.staff;
    let voice = |bar: Id, slot: u8| VoiceRef {
        staff,
        bar,
        voice: slot,
    };
    let mut bar = match plan.focus {
        Focus::Master(id) => id,
        Focus::Local(_) => cursor.bar,
    };
    doc.group(|doc| {
        if let Some(region) = plan.remove {
            doc.apply(Op::RemoveMeterRegion { staff, region })?;
        }
        for (bar, slot, beats) in plan.master {
            doc.apply(Op::SetVoice {
                voice: voice(bar, slot),
                beats,
            })?;
        }
        if let Some(add) = plan.add {
            doc.apply(Op::AddMeterRegion {
                staff,
                first_bar: add.first,
                last_bar: add.last,
                time_signatures: add.signatures,
            })?;
            // The region first, then its local bars.
            let created = doc.created().to_vec();
            for (k, content) in add.content.into_iter().enumerate() {
                for (slot, beats) in content {
                    doc.apply(Op::SetVoice {
                        voice: voice(created[1 + k], slot),
                        beats,
                    })?;
                }
            }
            if let Focus::Local(k) = plan.focus {
                bar = created[1 + k.min(created.len() - 2)];
            }
        }
        Ok(())
    })?;
    // On the first beat of the bar the cursor lands in, if its voice has one.
    let beat = locate_beat(doc.score(), staff, bar, cursor.voice);
    Ok(CursorRef {
        staff,
        bar,
        beat,
        ..*cursor
    })
}
