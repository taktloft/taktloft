// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A selection as a window in time: the beats in it, on which staves and voices.

use model::{Bar, Beat, Id, Note, NotePitch, Score, TimelineBar};
use timing::Rational;

use super::Selection;
use super::cursor::staff_of;

/// A selection in whole notes from the start of the song, so that staves with their own bar
/// lines (meter regions) are cut at the same time.
#[derive(Clone, Debug)]
pub(crate) struct Resolved {
    pub start: Rational,
    /// Exclusive: a beat is in if its onset is before this.
    pub end: Rational,
    pub staves: Vec<Id>,
    pub voices: u8,
    pub pieces: Option<Vec<u16>>,
    /// Only these notes; `None`: all (see [`Selection::notes`]).
    pub notes: Option<Vec<Id>>,
}

impl Resolved {
    /// Whether a note of a selected beat is selected: it is one of the selected notes (if the
    /// selection names notes) and one of the selected drum pieces (if it names pieces).
    pub fn takes(&self, note: &Note) -> bool {
        if let Some(notes) = &self.notes
            && !notes.contains(&note.id)
        {
            return false;
        }
        match (&self.pieces, note.pitch) {
            (Some(pieces), NotePitch::Drum { piece }) => pieces.contains(&piece),
            _ => true,
        }
    }

    /// The same window with every note of its beats (beat commands that need the rhythm).
    pub fn all_notes(&self) -> Resolved {
        Resolved {
            notes: None,
            ..self.clone()
        }
    }
}

/// One beat in a selection.
pub(crate) struct Hit<'a> {
    pub staff: Id,
    pub bar: Id,
    pub voice: u8,
    pub beat: &'a Beat,
    /// Absolute onset.
    pub onset: Rational,
}

/// Start and end of a master bar or of a local bar of any staff.
pub(crate) fn bar_span(score: &Score, bar: Id) -> Option<(Rational, Rational)> {
    if let Some(index) = score.master_bar_index(bar) {
        let starts = score.master_bar_starts();
        return Some((starts[index], starts[index + 1]));
    }
    for staff in score.tracks.iter().flat_map(|t| &t.staves) {
        if staff.regions.is_empty() {
            continue;
        }
        for entry in score.staff_timeline(staff) {
            if entry.id == bar {
                return Some((entry.start, entry.start + entry.length));
            }
        }
    }
    None
}

/// Onset (absolute) and end of a beat, looked up in a bar of any of `staves`.
pub(crate) fn beat_span(
    score: &Score,
    staves: &[Id],
    bar: Id,
    beat: Id,
) -> Option<(Rational, Rational)> {
    for &staff in staves {
        let Some((_, staff)) = staff_of(score, staff) else {
            continue;
        };
        for entry in score.staff_timeline(staff) {
            if entry.id != bar {
                continue;
            }
            for voice in &entry.bar.voices {
                let mut at = entry.start;
                for b in &voice.beats {
                    if b.id == beat {
                        return Some((at, at + b.bar_fill()));
                    }
                    at += b.bar_fill();
                }
            }
        }
    }
    None
}

pub(crate) fn resolve(score: &Score, selection: &Selection) -> Option<Resolved> {
    let (first_start, _) = bar_span(score, selection.start_bar)?;
    let (_, last_end) = bar_span(score, selection.end_bar)?;
    let start = match selection.start_beat {
        Some(beat) => beat_span(score, &selection.staves, selection.start_bar, beat)?.0,
        None => first_start,
    };
    let end = match selection.end_beat {
        Some(beat) => beat_span(score, &selection.staves, selection.end_bar, beat)?.1,
        None => last_end,
    };
    let end = end.max(start);
    Some(Resolved {
        start,
        end,
        staves: selection.staves.clone(),
        voices: selection.voices,
        pieces: selection.pieces.clone(),
        notes: selection.notes.clone(),
    })
}

/// The beats whose onset is in the window, on the selected staves and voices, in the order
/// of staves, time and voices. A selection of single notes takes only the beats that hold one
/// of them.
pub(crate) fn beats_in<'a>(score: &'a Score, selection: &Resolved) -> Vec<Hit<'a>> {
    beats_of(score, selection, |entry| entry.bar)
}

/// The same, with the beats that a bar with a simile sign repeats (#179): what a copy of it has.
pub(crate) fn played_in<'a>(score: &'a Score, selection: &Resolved) -> Vec<Hit<'a>> {
    beats_of(score, selection, |entry| entry.played)
}

fn beats_of<'a>(
    score: &'a Score,
    selection: &Resolved,
    bar: impl Fn(&TimelineBar<'a>) -> &'a Bar,
) -> Vec<Hit<'a>> {
    let mut hits = Vec::new();
    for &staff_id in &selection.staves {
        let Some((_, staff)) = staff_of(score, staff_id) else {
            continue;
        };
        for entry in score.staff_timeline(staff) {
            let length = entry.length;
            if entry.start >= selection.end || entry.start + length <= selection.start {
                continue;
            }
            for voice in &bar(&entry).voices {
                if selection.voices & (1 << voice.slot) == 0 {
                    continue;
                }
                let mut at = entry.start;
                for beat in &voice.beats {
                    let held = selection
                        .notes
                        .as_ref()
                        .is_none_or(|notes| beat.notes.iter().any(|n| notes.contains(&n.id)));
                    if at >= selection.start && at < selection.end && held {
                        hits.push(Hit {
                            staff: staff_id,
                            bar: entry.id,
                            voice: voice.slot,
                            beat,
                            onset: at,
                        });
                    }
                    at += beat.bar_fill();
                }
            }
        }
    }
    hits
}

/// The master bars a selection touches, rounded outwards to whole bars, as indices.
pub(crate) fn master_range(score: &Score, selection: &Selection) -> Option<std::ops::Range<usize>> {
    let (a, b) = (
        master_of(score, selection.start_bar)?,
        master_of(score, selection.end_bar)?,
    );
    Some(a.min(b)..a.max(b) + 1)
}

/// The index of a master bar, or of the first master bar the region of a local bar covers.
pub(crate) fn master_of(score: &Score, bar: Id) -> Option<usize> {
    if let Some(index) = score.master_bar_index(bar) {
        return Some(index);
    }
    score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .flat_map(|s| &s.regions)
        .find(|r| r.bars.iter().any(|b| b.id == bar))
        .and_then(|r| score.master_bar_index(r.first_bar))
}

/// How the master bars `range` meet the staves' meter regions: the regions wholly inside it
/// as (staff, region), or `Err` if one reaches over its edge (or, with `inside_only`, if
/// `range` is empty and sits inside one).
pub(crate) fn regions_in(
    score: &Score,
    range: &std::ops::Range<usize>,
) -> Result<Vec<(Id, Id)>, ()> {
    let mut inside = Vec::new();
    for staff in score.tracks.iter().flat_map(|t| &t.staves) {
        for region in &staff.regions {
            let (Some(a), Some(b)) = (
                score.master_bar_index(region.first_bar),
                score.master_bar_index(region.last_bar),
            ) else {
                continue;
            };
            if a >= range.end || b < range.start {
                continue;
            }
            if a >= range.start && b < range.end {
                inside.push((staff.id, region.id));
            } else {
                return Err(());
            }
        }
    }
    Ok(inside)
}

/// The index of the last master bar a bar covers: the bar itself, or the end of the region
/// of a local bar.
pub(crate) fn master_end_of(score: &Score, bar: Id) -> Option<usize> {
    if let Some(index) = score.master_bar_index(bar) {
        return Some(index);
    }
    score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .flat_map(|s| &s.regions)
        .find(|r| r.bars.iter().any(|b| b.id == bar))
        .and_then(|r| score.master_bar_index(r.last_bar))
}
