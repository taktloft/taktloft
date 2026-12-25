// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Setting the clef (#177) of the cursor's bar, or of the selected bars.

use document::Op;
use model::{BarClef, Clef, InstrumentKind, Score, Staff, Track};

use super::cursor::staff_of;
use super::selection::master_range;
use super::{CursorRef, Problem, Selection};

/// The clef of the cursor's bar as it is written, and how many octaves above it the notes
/// sound; `None` where no five-line staff with pitches is shown.
pub(crate) fn at(score: &Score, cursor: &CursorRef) -> Option<(Clef, i32)> {
    let (track, _) = staff_of(score, cursor.staff)?;
    let kind = track.instrument.kind;
    let (standard, _) = track.notation.shown(kind == InstrumentKind::Fretted);
    if kind == InstrumentKind::Drums || !standard {
        return None;
    }
    let clef = super::locate(score, cursor.staff, cursor.bar)?
        .bar
        .bar_clef();
    let octaves = clef.octaves(track.instrument.written_octave_up());
    Some((clef.clef, octaves))
}

/// Gives bars the clef: several selected ones, else the cursor's bar and, `until_next`, the ones
/// after it up to the next clef change. `octaves`: how far above the written notes it sounds.
pub(crate) fn set(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
    (clef, octaves): (Clef, i32),
    until_next: bool,
) -> Result<Vec<Op>, Problem> {
    let of = |track: &Track| BarClef::sounding(clef, octaves, track.instrument.written_octave_up());
    let op = |staff: &Staff, bar, clef| Op::SetBarClef {
        staff: staff.id,
        bar,
        clef,
    };
    let selected = selection.and_then(|s| Some((s, master_range(score, s)?)));
    if let Some((selection, range)) = selected.filter(|(_, range)| range.len() > 1) {
        let starts = score.master_bar_starts();
        let (start, end) = (starts.get(range.start), starts.get(range.end));
        let mut ops = Vec::new();
        for (track, staff) in selection
            .staves
            .iter()
            .filter_map(|&id| staff_of(score, id))
        {
            // Drums have no other clef.
            if track.instrument.kind == InstrumentKind::Drums {
                continue;
            }
            for bar in score.staff_timeline(staff) {
                let inside = start.is_some_and(|start| bar.start >= *start)
                    && end.is_none_or(|end| bar.start < *end);
                if inside && bar.bar.bar_clef() != of(track) {
                    ops.push(op(staff, bar.id, of(track)));
                }
            }
        }
        return Ok(ops);
    }
    let (track, staff) = staff_of(score, cursor.staff).ok_or(Problem::NothingSelected)?;
    if track.instrument.kind == InstrumentKind::Drums {
        return Ok(Vec::new());
    }
    let timeline = score.staff_timeline(staff);
    let after = timeline.iter().skip_while(|bar| bar.id != cursor.bar);
    let mut old = None;
    let mut ops = Vec::new();
    for bar in after {
        let clef = bar.bar.bar_clef();
        if *old.get_or_insert(clef) != clef {
            break;
        }
        if clef != of(track) {
            ops.push(op(staff, bar.id, of(track)));
        }
        if !until_next {
            break;
        }
    }
    Ok(ops)
}
