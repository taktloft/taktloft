// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Laying out columns: the first time, and again after an edit.

use super::*;
use crate::lanes::tempo_bars;

/// How many bars on either side of an edited bar are laid out again for a hairpin that goes
/// on over them.
const HAIRPIN_REACH: usize = 64;

/// Columns laid out in parallel when at least this many are asked for at once.
pub(super) const PARALLEL_MIN: usize = 16;

/// Whether a beat of master bar `index` has a hairpin, in any staff.
pub(super) fn bar_has_hairpin(score: &Score, index: usize) -> bool {
    score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .filter_map(|staff| staff.bars.get(index))
        .flat_map(|bar| bar.beats())
        .any(|beat| beat.marks.hairpin.is_some())
}

impl Layout {
    /// Lays out the columns in `range` that aren't laid out yet. Returns their indices.
    pub fn lay_out(&mut self, score: &Score, range: Range<usize>) -> Vec<usize> {
        let range = range.start.min(self.columns.len())..range.end.min(self.columns.len());
        let missing: Vec<usize> = range.filter(|&i| self.columns[i].is_none()).collect();
        if missing.is_empty() {
            return missing;
        }
        let laid_out = {
            let context = column::Context::new(score, self);
            if missing.len() < PARALLEL_MIN {
                missing
                    .iter()
                    .map(|&i| column::lay_out(&context, i, 1.0))
                    .collect::<Vec<_>>()
            } else {
                let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
                let chunk = missing.len().div_ceil(threads);
                std::thread::scope(|scope| {
                    let handles: Vec<_> = missing
                        .chunks(chunk)
                        .map(|indices| {
                            let context = &context;
                            scope.spawn(move || {
                                indices
                                    .iter()
                                    .map(|&i| column::lay_out(context, i, 1.0))
                                    .collect::<Vec<_>>()
                            })
                        })
                        .collect();
                    handles
                        .into_iter()
                        .flat_map(|handle| handle.join().expect("layout thread panicked"))
                        .collect()
                })
            }
        };
        for (&index, column) in missing.iter().zip(laid_out) {
            self.columns[index] = Some(column);
        }
        missing
    }

    /// Lays out again what shows one bar of one staff, after its content changed. `bar` is a
    /// master bar or a local bar. Returns the columns that changed.
    ///
    /// The columns on either side are laid out again too: ties, slurs and technique lines
    /// that cross a bar line are drawn half in each column, and so are the parts of a hairpin
    /// over several bars. They count as changed only if they look different.
    pub fn relayout_bar(&mut self, score: &Score, bar: Id) -> Vec<usize> {
        let range = match (self.master_index.get(&bar), self.local_bars.get(&bar)) {
            (Some(&index), _) => index..index + 1,
            (None, Some(range)) => range.clone(),
            (None, None) => return Vec::new(),
        };
        // A hairpin over several bars is drawn part by part, each as open as the time it has
        // covered: the bars it reaches into on either side have hairpins themselves.
        let mut first = range.start.saturating_sub(1);
        while first > 0 && range.start - first < HAIRPIN_REACH && bar_has_hairpin(score, first) {
            first -= 1;
        }
        let mut last = range.end;
        while last + 1 < self.columns.len()
            && last - range.end < HAIRPIN_REACH
            && bar_has_hairpin(score, last)
        {
            last += 1;
        }
        let neighbours: Vec<usize> = (first..range.start)
            .chain(range.end..last + 1)
            .filter(|&i| self.columns.get(i).is_some_and(Option::is_some))
            .collect();
        let before: Vec<Option<Column>> =
            neighbours.iter().map(|&i| self.columns[i].take()).collect();
        for index in range.clone() {
            self.columns[index] = None;
        }
        // What is drawn from these in the page view is stale too.
        for index in first..(last + 1).min(self.columns.len()) {
            self.shown[index] = None;
            self.starts_cache[index] = None;
        }
        let mut changed = self.lay_out(score, range);
        for (&index, old) in neighbours.iter().zip(before) {
            self.lay_out(score, index..index + 1);
            if self.columns[index] != old {
                changed.push(index);
            }
        }
        changed.sort_unstable();
        changed
    }

    /// Lays out again the columns whose tempo marks may have changed after the song's tempo
    /// changes did: those of the bars with a tempo change before or after (a ramp's mark
    /// also depends on the next change). Returns the columns that changed, like
    /// [`Layout::relayout_bar`].
    pub fn relayout_tempo(&mut self, score: &Score) -> Vec<usize> {
        let new = tempo_bars(score);
        let mut bars = std::mem::replace(&mut self.tempo_bars, new.clone());
        if self.style.switch(Switch::HideTempo) {
            return Vec::new();
        }
        bars.extend(new);
        bars.sort_unstable();
        bars.dedup();
        let mut changed = Vec::new();
        for index in bars {
            if let Some(bar) = score.master_bars.get(index) {
                changed.extend(self.relayout_bar(score, bar.id));
            }
        }
        changed.sort_unstable();
        changed.dedup();
        changed
    }
}
