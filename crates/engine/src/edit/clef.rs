// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Setting the clef (#177) of the cursor's bar, or of the selected bars.

use document::Op;
use model::{BarClef, Clef, InstrumentKind, Score, Staff, Switch, Track};

use super::cursor::staff_of;
use super::selection::master_range;
use super::{CursorRef, Problem, Selection};

/// Whether a track's clefs show that it is written an octave higher than it sounds (#823).
fn shows_eight(score: &Score, track: &Track) -> bool {
    track.instrument.written_octave_up() && score.stylesheet.switch(Switch::GuitarClefEight)
}

/// The clef of the cursor's bar and how many octaves its sign says that the notes sound above
/// it, both as the staff shows them; `None` where no five-line staff with pitches is shown.
pub(crate) fn at(score: &Score, cursor: &CursorRef) -> Option<(Clef, i32)> {
    let (track, _) = staff_of(score, cursor.staff)?;
    let kind = track.instrument.kind;
    let shown = track.notation.shown(kind == InstrumentKind::Fretted);
    if kind == InstrumentKind::Drums || !shown.standard {
        return None;
    }
    let clef = super::locate(score, cursor.staff, cursor.bar)?
        .bar
        .bar_clef();
    let octaves = clef.octaves(shows_eight(score, track));
    Some((clef.clef, octaves))
}

/// Gives bars the clef: several selected ones, else the cursor's bar and, `until_next`, the ones
/// after it up to the next clef change. `octaves`: what its sign says, as [`at`] has it.
pub(crate) fn set(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
    (clef, octaves): (Clef, i32),
    until_next: bool,
) -> Result<Vec<Op>, Problem> {
    let of = |track: &Track| BarClef::sounding(clef, octaves, shows_eight(score, track));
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
