// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fermatas (#175) are set on a beat, but belong to the place in the master bar where it starts.
//! A selection has one place for them: where its last beat starts.

use document::Op;
use model::{Fermata, FermataKind, Score, set_fermata};
use timing::Rational;

use super::selection::{self, beat_span};
use super::{CursorRef, Selection};

/// The master bar and the place in it where a fermata for the cursor or the selection goes.
/// `None` without a beat, or if the beat starts after the end of its bar.
pub(crate) fn place(
    score: &Score,
    cursor: &CursorRef,
    selection: Option<&Selection>,
) -> Option<(usize, Rational)> {
    let (at, bar) = match selection {
        Some(selection) => {
            let resolved = selection::resolve(score, selection)?;
            let hits = selection::beats_in(score, &resolved).into_iter();
            hits.map(|hit| (hit.onset, hit.bar)).max_by_key(|h| h.0)?
        }
        None => {
            let span = beat_span(score, &[cursor.staff], cursor.bar, cursor.beat?)?;
            (span.0, cursor.bar)
        }
    };
    let starts = score.master_bar_starts();
    let index = starts
        .partition_point(|&start| start <= at)
        .checked_sub(1)?;
    let own = score.master_bar_index(bar).is_none_or(|own| own == index);
    (own && index < score.master_bars.len()).then(|| (index, at - starts[index]))
}

pub(crate) fn kind_at(score: &Score, (bar, offset): (usize, Rational)) -> Option<FermataKind> {
    let mut fermatas = score.master_bars.get(bar)?.fermatas.iter();
    fermatas.find(|f| f.offset == offset).map(|f| f.kind)
}

/// Sets the fermata there, or takes it away.
pub(crate) fn set(
    score: &Score,
    (bar, offset): (usize, Rational),
    kind: Option<FermataKind>,
) -> Op {
    let master = &score.master_bars[bar];
    let mut properties = master.properties();
    let fermatas = &mut properties.fermatas;
    match kind {
        None => fermatas.retain(|f| f.offset != offset),
        Some(kind) => {
            let same = fermatas.iter().find(|f| f.offset == offset);
            let new = Fermata::new(offset, kind);
            let changed = same.map_or(new, |&f| Fermata { kind, ..f });
            set_fermata(fermatas, changed);
        }
    }
    Op::SetMasterBarProperties {
        bar: master.id,
        properties,
    }
}
