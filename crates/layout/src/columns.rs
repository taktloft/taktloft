// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Laying out columns: the first time, and again after an edit.

use super::*;
use crate::column::dynamics::{in_voice, last_dynamic};
use crate::lanes::tempo_bars;

/// How many bars on either side of an edited bar are laid out again for a hairpin or a
/// legato slur that goes on over them.
const MARK_REACH: usize = 64;

/// Columns are laid out in parallel when they have at least this many staves together: less is
/// done before the threads have started.
const PARALLEL_STAVES: usize = 96;

/// `f` on all of `items`, or on a part of them on each core if there are at least `min`.
pub(crate) fn in_parallel<T: Sync, R: Send>(
    items: &[T],
    min: usize,
    f: impl Fn(&[T]) -> Vec<R> + Sync,
) -> Vec<R> {
    if items.len() < min {
        return f(items);
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|scope| {
        let handles: Vec<_> = items
            .chunks(items.len().div_ceil(threads))
            .map(|chunk| scope.spawn(|| f(chunk)))
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("layout thread panicked"))
            .collect()
    })
}

/// Whether a beat of master bar `index` has a mark that can go on over many bars, in any staff: a
/// hairpin or a legato slur.
pub(super) fn mark_goes_on(score: &Score, index: usize) -> bool {
    score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .filter_map(|staff| staff.bars.get(index))
        .flat_map(|bar| bar.beats())
        .any(|beat| beat.marks.hairpin.is_some() || beat.marks.legato)
}

impl Layout {
    /// From how many columns on laying them out is worth starting threads.
    pub(crate) fn parallel_min(&self) -> usize {
        (PARALLEL_STAVES / self.staves.len().max(1)).max(2)
    }

    /// Lays out the columns in `range` that aren't laid out yet. Returns their indices.
    pub fn lay_out(&mut self, score: &Score, range: Range<usize>) -> Vec<usize> {
        let range = range.start.min(self.columns.len())..range.end.min(self.columns.len());
        let missing: Vec<usize> = range.filter(|&i| self.columns[i].is_none()).collect();
        self.lay_out_again(score, &missing);
        missing
    }

    /// Lays out the columns `indices`, whether they are laid out or not.
    fn lay_out_again(&mut self, score: &Score, indices: &[usize]) {
        if indices.is_empty() {
            return;
        }
        let laid_out = {
            let context = column::Context::new(score, self);
            in_parallel(indices, self.parallel_min(), |some| {
                some.iter()
                    .map(|&i| column::lay_out(&context, i, 1.0, false))
                    .collect()
            })
        };
        for (&index, column) in indices.iter().zip(laid_out) {
            self.columns[index] = Some(column);
        }
    }

    /// Lays out again what shows one bar of one staff, after its content changed. `bar` is a
    /// master bar or a local bar. Returns the columns that changed.
    ///
    /// The columns on either side are laid out again too: ties, slurs and technique lines
    /// that cross a bar line are drawn half in each column, and so are the parts of a hairpin
    /// over several bars. They count as changed only if they look different. A changed dynamic
    /// can also change a mark further on ([`Layout::later_dynamics`]).
    pub fn relayout_bar(&mut self, score: &Score, bar: Id) -> Vec<usize> {
        let range = match (self.master_index.get(&bar), self.local_bars.get(&bar)) {
            (Some(&index), _) => index..index + 1,
            (None, Some(range)) => range.clone(),
            (None, None) => return Vec::new(),
        };
        // A hairpin or a legato slur over several bars is drawn part by part, and each part depends
        // on the whole: the bars it reaches into on either side have the mark themselves.
        let mut first = range.start.saturating_sub(1);
        while first > 0 && range.start - first < MARK_REACH && mark_goes_on(score, first) {
            first -= 1;
        }
        let mut last = range.end;
        while last + 1 < self.columns.len()
            && last - range.end < MARK_REACH
            && mark_goes_on(score, last)
        {
            last += 1;
        }
        // All at once, so that the cores share them: in a big score one column takes a
        // millisecond.
        let indices: Vec<usize> = (first..(last + 1).min(self.columns.len()))
            .filter(|&i| range.contains(&i) || self.columns[i].is_some())
            .collect();
        let before: Vec<Option<Column>> = indices.iter().map(|&i| self.columns[i].take()).collect();
        self.lay_out_again(score, &indices);
        let mut dynamics_before = Vec::new();
        let mut changed = Vec::new();
        for (index, old) in indices.into_iter().zip(before) {
            // What a system shows before the column depends on the bar before it.
            self.starts_cache[index] = None;
            if range.contains(&index) {
                dynamics_before.extend(old.into_iter().flat_map(|c| c.dynamics));
            } else if self.columns[index] == old {
                // What the page view draws from it is still right, too.
                continue;
            }
            self.shown[index] = None;
            changed.push(index);
        }
        let mut later = self.later_dynamics(score, range.clone(), &dynamics_before);
        later.extend(self.later_chords(score, range.end));
        later.extend(self.later_pedals(score, last + 1));
        later.sort_unstable();
        later.dedup();
        for index in later {
            self.columns[index] = None;
            self.shown[index] = None;
            self.starts_cache[index] = None;
            changed.extend(self.lay_out(score, index..index + 1));
        }
        changed.sort_unstable();
        changed
    }

    /// The columns after `edited` whose dynamic marks are out of date because a voice leaves
    /// `edited` with another dynamic than `before` the edit. Only the next bar where that
    /// voice has notes can be: rests carry no dynamic, and from there on that bar's own counts.
    /// So however many bars of rests follow, it is at most one column per changed voice.
    fn later_dynamics(
        &self,
        score: &Score,
        edited: Range<usize>,
        before: &[VoiceDynamics],
    ) -> Vec<usize> {
        let after: Vec<VoiceDynamics> = self.columns[edited.clone()]
            .iter()
            .flatten()
            .flat_map(|column| column.dynamics.iter().copied())
            .collect();
        let same = |a: &VoiceDynamics, b: &VoiceDynamics| {
            (a.model, a.voice, a.after) == (b.model, b.voice, b.after)
        };
        let changed = before
            .iter()
            .filter(|b| !after.iter().any(|a| same(a, b)))
            .chain(after.iter().filter(|a| !before.iter().any(|b| same(a, b))));
        let mut out = Vec::new();
        for voice in changed {
            let staff = &self.model_staves[voice.model];
            let bars = &score.tracks[staff.track].staves[staff.staff].bars;
            let dynamic_in = |bar: &model::Bar| {
                in_voice(bar, voice.voice).and_then(|v| last_dynamic(v.beats.iter()))
            };
            let Some(next) =
                (edited.end..bars.len()).find(|&index| dynamic_in(&bars[index]).is_some())
            else {
                continue;
            };
            let in_force = bars[..next]
                .iter()
                .rev()
                .find_map(dynamic_in)
                .unwrap_or_default();
            let stale = self
                .columns
                .get(next)
                .and_then(Option::as_ref)
                .is_some_and(|column| {
                    column.dynamics.iter().any(|d| {
                        (d.model, d.voice) == (voice.model, voice.voice) && d.before != in_force
                    })
                });
            if stale && !out.contains(&next) {
                out.push(next);
            }
        }
        out
    }

    /// The columns from `next` on that were drawn with a pedal down that is up now, or the other
    /// way round: at most up to the next bar with a mark of the pedal.
    fn later_pedals(&self, score: &Score, next: usize) -> Vec<usize> {
        let mut stale = Vec::new();
        for (_, track, _) in self.pedal_lanes() {
            let state = (track, self.pedal_before(score, track, next));
            for (index, column) in self.columns.iter().enumerate().skip(next) {
                if let Some(column) = column {
                    if column.pedals.contains(&state) {
                        break;
                    }
                    stale.push(index);
                }
                if !score.pedals_in(&score.tracks[track], index).is_empty() {
                    break;
                }
            }
        }
        stale
    }

    /// The next column from `end` on where a staff writes a chord, per staff with chords, if
    /// chords look at the one before them (the stylesheet has repeated chords shorter).
    fn later_chords(&self, score: &Score, end: usize) -> Vec<usize> {
        if self.style.choice(Choice::ChordRepeat) == "diagram" {
            return Vec::new();
        }
        self.chords
            .iter()
            .filter_map(|&(model, _)| {
                let staff = &self.model_staves[model];
                let bars = &score.tracks[staff.track].staves[staff.staff].bars;
                (end..bars.len()).find(|&index| column::chords::last_chord(&bars[index]).is_some())
            })
            .filter(|&index| self.columns[index].is_some())
            .collect()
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
