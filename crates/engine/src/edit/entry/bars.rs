// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inserting and deleting bars.

use document::{Document, Error, Op};
use model::{Id, MasterBarProperties, TripletFeel};

use crate::edit::selection::{self};
use crate::edit::{CursorRef, EditCommand, FLAG_AFTER, Outcome, Problem};

use super::{missing, nothing_selected};

pub(super) fn insert_bars(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    let index = selection::master_of(score, cursor.bar).ok_or_else(|| missing(command))?;
    let reference = &score.master_bars[index];
    let properties = MasterBarProperties {
        time_signature: reference.time_signature,
        key_signature: reference.key_signature,
        repeat_start: false,
        repeat_end: None,
        alternate_endings: 0,
        targets: Vec::new(),
        jumps: Vec::new(),
        triplet_feel: TripletFeel::None,
        double_bar: false,
        free_time: false,
        fermatas: Vec::new(),
        pickup: false,
    };
    let count = usize::from(command.a.max(1));
    // After a local bar means after its whole region.
    let after = selection::master_end_of(score, cursor.bar).unwrap_or(index) + 1;
    let before = if command.flags & FLAG_AFTER != 0 {
        score.master_bars.get(after).map(|b| b.id)
    } else {
        Some(reference.id)
    };
    // A bar inside a track's own meter would cut it in two.
    let at = if command.flags & FLAG_AFTER != 0 {
        after
    } else {
        index
    };
    let cuts = score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .flat_map(|s| &s.regions)
        .any(|r| {
            matches!(
                (score.master_bar_index(r.first_bar), score.master_bar_index(r.last_bar)),
                (Some(a), Some(b)) if a < at && at <= b
            )
        });
    if cuts {
        return Ok(Outcome::stopped(Problem::RegionInside, "", cursor));
    }
    doc.apply(Op::InsertMasterBars {
        before,
        bars: vec![properties; count],
    })?;
    let first = doc.created()[0];
    Ok(Outcome::at(CursorRef {
        bar: first,
        beat: None,
        ..cursor
    }))
}

pub(super) fn delete_bars(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    let range = match &command.selection {
        Some(selection) => selection::master_range(score, selection),
        None => selection::master_of(score, cursor.bar).map(|i| i..i + 1),
    };
    let Some(range) = range else {
        return Ok(nothing_selected(command));
    };
    if range.len() >= score.master_bars.len() {
        return Ok(Outcome::stopped(Problem::LastBar, "", cursor));
    }
    let ids: Vec<Id> = score.master_bars[range.clone()]
        .iter()
        .map(|b| b.id)
        .collect();
    // The bar after, or the one before if the end of the song was deleted.
    let next = score
        .master_bars
        .get(range.end)
        .or_else(|| score.master_bars.get(range.start.saturating_sub(1)))
        .map(|b| b.id)
        .unwrap_or(cursor.bar);
    // Regions wholly inside the range go with their bars; one that reaches over the edge
    // would be cut in two.
    let Ok(regions) = selection::regions_in(score, &range) else {
        return Ok(Outcome::stopped(Problem::RegionInside, "", cursor));
    };
    for (staff, region) in regions {
        doc.apply(Op::RemoveMeterRegion { staff, region })?;
    }
    for bar in ids {
        doc.apply(Op::DeleteMasterBar { bar })?;
    }
    Ok(Outcome::at(CursorRef {
        bar: next,
        beat: None,
        ..cursor
    }))
}
