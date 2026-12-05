// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The page view: cutting the columns into systems and stretching them to fill the width.

use super::*;

/// How far the elastic space of a system may stretch: the last system stays closer to its
/// natural width than the others, which have to fill the line.
const MAX_SCALE: f32 = 2.0;
const MAX_SCALE_LAST: f32 = 1.3;

impl Layout {
    /// x of each column's left edge, and the end of the last one. Columns not laid out yet
    /// count with their estimated width.
    pub fn offsets(&self) -> Vec<f32> {
        if let Some(page) = &self.page {
            return page.offsets.clone();
        }
        let mut offsets = Vec::with_capacity(self.columns.len() + 1);
        let mut x = 0.0;
        offsets.push(x);
        for index in 0..self.columns.len() {
            x += self.width_or_estimate(index);
            offsets.push(x);
        }
        offsets
    }

    /// Whether the layout is cut into systems.
    pub fn is_page(&self) -> bool {
        self.page.is_some()
    }

    /// The systems of the page view; empty in the horizontal view.
    pub fn systems(&self) -> &[SystemBreak] {
        self.page.as_ref().map_or(&[], |p| &p.systems)
    }

    /// Back to the horizontal view.
    pub fn clear_page(&mut self) {
        self.page = None;
        self.shown.iter_mut().for_each(|c| *c = None);
    }

    /// Cuts the song into systems of `width` staff spaces (the page view). Lays out every
    /// column first: breaking needs their natural widths.
    pub fn set_page(&mut self, score: &Score, width: f32) {
        let count = self.columns.len();
        self.lay_out(score, 0..count);
        self.shown.iter_mut().for_each(|c| *c = None);
        let systems = self.break_from(score, 0, width);
        self.page = Some(Page {
            avail: width,
            systems,
            offsets: Vec::new(),
        });
        self.update_offsets();
    }

    /// The systems from the one that holds column `changed.start` on, after the natural
    /// columns in `changed` were laid out again. Stops when a system boundary after the
    /// changed columns agrees with the old ones again: the systems after it are as they were.
    /// Returns the indices of the systems that differ now (the table may have grown or
    /// shrunk; the later systems moved up or down in it).
    pub fn rebreak(&mut self, score: &Score, changed: Range<usize>) -> Range<usize> {
        let count = self.columns.len();
        self.lay_out(score, 0..count);
        let Some(page) = self.page.take() else {
            return 0..0;
        };
        let old = page.systems;
        let k = old
            .partition_point(|s| s.end <= changed.start)
            .min(old.len().saturating_sub(1));
        let mut fresh = Vec::new();
        let mut at = old.get(k).map_or(0, |s| s.first);
        let mut replaced = old.len();
        while at < count {
            let system = self.system_from(score, at, page.avail);
            at = system.end;
            fresh.push(system);
            if at >= changed.end
                && at < count
                && let Ok(next) = old.binary_search_by_key(&at, |s| s.first)
                && next > k
            {
                replaced = next;
                break;
            }
        }
        let mut systems = old;
        systems.splice(k..replaced, fresh.iter().copied());
        self.page = Some(Page {
            avail: page.avail,
            systems,
            offsets: Vec::new(),
        });
        self.update_offsets();
        k..k + fresh.len()
    }

    /// Greedy line breaking from master bar `first` to the end.
    pub(super) fn break_from(&self, score: &Score, first: usize, avail: f32) -> Vec<SystemBreak> {
        let mut systems = Vec::new();
        let mut at = first;
        while at < self.columns.len() {
            let system = self.system_from(score, at, avail);
            at = system.end;
            systems.push(system);
        }
        systems
    }

    /// The system that starts with column `first`: as many columns as fit, at least one,
    /// justified to `avail`.
    pub(super) fn system_from(&self, score: &Score, first: usize, avail: f32) -> SystemBreak {
        let count = self.columns.len();
        let start_width = if first == 0 {
            0.0
        } else {
            column::start_width_of(score, first)
        };
        let natural = |i: usize| {
            self.columns[i]
                .as_ref()
                .map_or((0.0, 0.0), |c| (c.width, c.fixed))
        };
        let (mut fixed, mut elastic) = (start_width, 0.0);
        let mut end = first;
        while end < count {
            let (width, fix) = natural(end);
            if end > first && fixed + elastic + width > avail {
                break;
            }
            fixed += fix;
            elastic += width - fix;
            end += 1;
        }
        let cap = if end == count {
            MAX_SCALE_LAST
        } else {
            MAX_SCALE
        };
        let scale = if elastic > 0.0 {
            ((avail - fixed) / elastic).clamp(1.0, cap)
        } else {
            1.0
        };
        SystemBreak {
            first,
            end,
            start_width,
            scale,
            width: fixed + elastic * scale,
        }
    }

    pub(super) fn update_offsets(&mut self) {
        let Some(page) = &mut self.page else {
            return;
        };
        let mut offsets = Vec::with_capacity(self.columns.len() + 1);
        for system in &page.systems {
            let mut x = system.start_width;
            for column in &self.columns[system.first..system.end] {
                offsets.push(x);
                let (width, fixed) = column.as_ref().map_or((0.0, 0.0), |c| (c.width, c.fixed));
                x += fixed + (width - fixed) * system.scale;
            }
        }
        offsets.push(page.systems.last().map_or(0.0, |s| s.width));
        page.offsets = offsets;
    }

    /// x of column `index`'s left edge in its system (page view), else from the start.
    pub fn column_offset(&self, index: usize) -> f32 {
        match &self.page {
            Some(page) => page.offsets[index],
            None => (0..index).map(|i| self.width_or_estimate(i)).sum(),
        }
    }

    /// The system that holds master bar `bar`.
    pub fn system_of(&self, bar: usize) -> Option<(usize, SystemBreak)> {
        let systems = &self.page.as_ref()?.systems;
        let k = systems.partition_point(|s| s.end <= bar);
        systems.get(k).map(|&s| (k, s))
    }

    /// Lays out the stretched columns `indices` (and for each system's first column what
    /// precedes it) that the page view draws and aren't laid out with the current scale.
    pub fn ensure_shown(&mut self, score: &Score, indices: &[usize]) {
        let Some(page) = &self.page else {
            return;
        };
        let wanted: Vec<(usize, f32)> = indices
            .iter()
            .filter_map(|&i| {
                let k = page.systems.partition_point(|s| s.end <= i);
                let scale = page.systems.get(k)?.scale;
                let stale = self.shown[i].as_ref().is_none_or(|(s, _)| *s != scale);
                stale.then_some((i, scale))
            })
            .collect();
        if wanted.is_empty() {
            return;
        }
        let laid_out: Vec<Column> = {
            let context = column::Context::new(score, self);
            wanted
                .iter()
                .map(|&(i, scale)| column::lay_out(&context, i, scale))
                .collect()
        };
        for (&(i, scale), column) in wanted.iter().zip(laid_out) {
            self.shown[i] = Some((scale, column));
        }
    }

    /// Lays out what the system starting with column `first` shows before it, if it isn't
    /// yet.
    pub fn ensure_start(&mut self, score: &Score, first: usize) {
        if first == 0 || first >= self.columns.len() || self.starts_cache[first].is_some() {
            return;
        }
        let column = column::lay_out_start(&column::Context::new(score, self), first);
        self.starts_cache[first] = Some(column);
    }

    /// What the system starting with column `first` shows before its first column.
    pub fn start_column(&self, first: usize) -> Option<&Column> {
        self.starts_cache.get(first).and_then(Option::as_ref)
    }

    /// The column as the view draws it: in the page view the stretched one (after
    /// [`Layout::ensure_shown`]), else the natural one.
    pub fn shown_column(&self, index: usize) -> Option<&Column> {
        if self.page.is_some() {
            self.shown.get(index)?.as_ref().map(|(_, c)| c)
        } else {
            self.column(index)
        }
    }
}
