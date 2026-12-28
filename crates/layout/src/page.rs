// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The page view: cutting the columns into systems and stretching them to fill the width.

use std::borrow::Cow;

use super::*;
use crate::breaking::Part;
use crate::columns::in_parallel;
use crate::placement::{self, Stacker, outline};
use crate::rows::{self, Row};

/// The row of the bar numbers, those of the first staff.
const NUMBERS: usize = Row::BarNumber as usize;

/// From how many systems, and columns, on stacking them, and outlining them, is worth starting
/// threads.
const STACK_PARALLEL_MIN: usize = 8;
const OUTLINE_PARALLEL_MIN: usize = 32;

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

    /// Where a system must or must not start, one rule per column (missing ones are
    /// [`BreakRule::Free`]): manual breaks and "N bars per system" (#147). Takes effect with
    /// the next [`Layout::set_page`].
    pub fn set_break_rules(&mut self, rules: Vec<BreakRule>) {
        self.break_rules = rules;
    }

    /// Cuts the song into systems of `width` staff spaces (the page view). Lays out every
    /// column first: breaking needs their natural widths.
    pub fn set_page(&mut self, score: &Score, width: f32) {
        self.indents = [0.0; 2];
        self.cut(score, width);
    }

    pub(crate) fn cut(&mut self, score: &Score, width: f32) {
        let count = self.columns.len();
        self.lay_out(score, 0..count);
        self.shown.iter_mut().for_each(|c| *c = None);
        let parts = (0..count).map(|i| self.part(score, i)).collect();
        let stretch_last = self.style.switch(Switch::StretchLast);
        let breaker = Breaker::new(parts, width, stretch_last);
        let systems = self.systems_of(&breaker);
        self.page = Some(Page {
            breaker,
            outlines: vec![None; count],
            placements: Vec::new(),
            systems,
            offsets: Vec::new(),
            paper: None,
        });
        self.update_offsets();
        let all = 0..self.systems().len();
        let placements = self.stack_systems(score, all);
        if let Some(page) = &mut self.page {
            page.placements = placements;
        }
    }

    /// Breaks again after the natural columns in `changed` were laid out again, and stacks the
    /// systems that changed. The breaker stops when the breaks after the changed columns agree
    /// with the old ones; the systems *before* them can change too, when that makes the whole
    /// better. Returns the systems (indices in the new table) whose columns all look different
    /// now: other breaks, another stretch or other heights.
    pub fn rebreak(&mut self, score: &Score, changed: Range<usize>) -> Vec<usize> {
        let count = self.columns.len();
        self.lay_out(score, 0..count);
        let Some(mut page) = self.page.take() else {
            return Vec::new();
        };
        page.outlines[changed.clone()].fill(None);
        page.breaker
            .update(changed.clone(), |i| self.part(score, i));
        let systems = self.systems_of(&page.breaker);
        let old = std::mem::replace(&mut page.systems, systems);
        let mut old_placements = std::mem::take(&mut page.placements);
        let new = &page.systems;
        // The first and the last systems that are as they were, away from the edit (the bar
        // after it can start with another key).
        let first = new
            .iter()
            .zip(&old)
            .take_while(|(a, b)| a == b && a.end <= changed.start)
            .count();
        let last = new
            .iter()
            .rev()
            .zip(old.iter().rev())
            .take_while(|(a, b)| a == b && a.first > changed.end)
            .count();
        let updated = first..new.len().saturating_sub(last).max(first);
        self.page = Some(page);
        self.update_offsets();
        let fresh = self.stack_systems(score, updated.clone());
        let different = updated
            .clone()
            .zip(&fresh)
            .filter(|&(k, placement)| {
                let system = self.systems()[k];
                !old.binary_search_by_key(&system.first, |s| s.first)
                    .is_ok_and(|o| old[o] == system && old_placements[o] == *placement)
            })
            .map(|(k, _)| k)
            .collect();
        let tail = old_placements.len() - last;
        old_placements.splice(first..tail, fresh);
        if let Some(page) = &mut self.page {
            page.placements = old_placements;
        }
        if self.update_sheets(score) {
            return (0..self.systems().len()).collect();
        }
        different
    }

    /// Outlines the columns of the systems `systems` that aren't yet.
    fn ensure_outlines(&mut self, systems: Range<usize>) {
        let Some(page) = &mut self.page else {
            return;
        };
        let missing: Vec<usize> = page.systems[systems]
            .iter()
            .flat_map(|s| s.first..s.end)
            .filter(|&i| page.outlines[i].is_none())
            .collect();
        let columns = &self.columns;
        let outlines = in_parallel(&missing, OUTLINE_PARALLEL_MIN, |indices| {
            let of = |&i: &usize| columns[i].as_ref().map(outline);
            indices.iter().map(of).collect()
        });
        for (index, outline) in missing.into_iter().zip(outlines) {
            page.outlines[index] = outline;
        }
    }

    /// Where the staves and rows of the systems `systems` go.
    fn stack_systems(&mut self, score: &Score, systems: Range<usize>) -> Vec<Placement> {
        let firsts: Vec<usize> = self.systems()[systems.clone()]
            .iter()
            .map(|s| s.first)
            .collect();
        self.ensure_starts(score, &firsts);
        self.ensure_outlines(systems.clone());
        let Some(page) = &self.page else {
            return Vec::new();
        };
        let list = &page.systems[systems];
        let stack = |systems: &[SystemBreak]| -> Vec<Placement> {
            let mut stacker = Stacker::default();
            systems
                .iter()
                .map(|system| {
                    stacker.clear();
                    if let Some(start) = self.start_column(system.first) {
                        stacker.add(start, outline(start).into(), system.indent, 1.0);
                    }
                    for index in system.first..system.end {
                        if let (Some(column), Some(outline)) =
                            (&self.columns[index], &page.outlines[index])
                        {
                            let left = self.natural_offset(index);
                            let hidden = self.hidden_rows(index, system.first);
                            let outline = if hidden.is_empty() {
                                outline.into()
                            } else {
                                placement::without_rows(outline, &hidden).into()
                            };
                            stacker.add(column, outline, left, system.scale);
                        }
                    }
                    stacker.stack(self)
                })
                .collect()
        };
        in_parallel(list, STACK_PARALLEL_MIN, stack)
    }

    /// What the breaker has to know of column `index`.
    fn part(&self, score: &Score, index: usize) -> Part {
        let (width, fixed) = self.columns[index]
            .as_ref()
            .map_or((0.0, 0.0), |c| (c.width, c.fixed));
        Part {
            fixed,
            elastic: width - fixed,
            start: if index == 0 {
                self.indents[0]
            } else {
                // What the column has less where it begins a system.
                let clef = self.clef_room(index);
                self.indents[1] + column::start_width_of(score, index) - clef
            },
            rule: self.break_rules.get(index).copied().unwrap_or_default(),
        }
    }

    pub(super) fn update_offsets(&mut self) {
        let Some(page) = &self.page else {
            return;
        };
        let mut offsets = Vec::with_capacity(self.columns.len() + 1);
        for system in &page.systems {
            let mut x = system.start_width;
            for (index, column) in (system.first..).zip(&self.columns[system.first..system.end]) {
                offsets.push(x);
                if index == system.first {
                    x -= self.clef_room(index);
                }
                let (width, fixed) = column.as_ref().map_or((0.0, 0.0), |c| (c.width, c.fixed));
                x += fixed + (width - fixed) * system.scale;
            }
        }
        offsets.push(page.systems.last().map_or(0.0, |s| s.width));
        if let Some(page) = &mut self.page {
            page.offsets = offsets;
        }
    }

    /// x of column `index`'s left edge in its system (page view), else from the start.
    pub fn column_offset(&self, index: usize) -> f32 {
        match &self.page {
            Some(page) => page.offsets[index],
            None => (0..index).map(|i| self.width_or_estimate(i)).sum(),
        }
    }

    /// The room of the small clef after the left bar line of column `index`, or 0.
    fn clef_room(&self, index: usize) -> f32 {
        let column = self.columns[index].as_ref();
        column.map_or(0.0, |c| c.clef_room)
    }

    /// Where the natural column `index` ([`Layout::column`]) would begin for its content to be
    /// where the view has it: at a system's start the view's has no small clef.
    pub fn natural_offset(&self, index: usize) -> f32 {
        let begins = self.system_of(index).is_some_and(|(_, s)| s.first == index);
        let clef = if begins { self.clef_room(index) } else { 0.0 };
        self.column_offset(index) - clef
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
        let wanted: Vec<(usize, f32, bool)> = indices
            .iter()
            .filter_map(|&i| {
                let k = page.systems.partition_point(|s| s.end <= i);
                let system = page.systems.get(k)?;
                let scale = system.scale;
                let stale = self.shown[i].as_ref().is_none_or(|(s, _)| *s != scale);
                stale.then_some((i, scale, system.first == i))
            })
            .collect();
        if wanted.is_empty() {
            return;
        }
        let laid_out: Vec<Column> = {
            let context = column::Context::new(score, self);
            in_parallel(&wanted, self.parallel_min(), |some| {
                some.iter()
                    .map(|&(i, scale, begins)| column::lay_out(&context, i, scale, begins))
                    .collect()
            })
        };
        for (&(i, scale, _), column) in wanted.iter().zip(laid_out) {
            self.shown[i] = Some((scale, column));
        }
    }

    /// Lays out what the systems starting with the columns `firsts` show before them, where it
    /// isn't yet.
    fn ensure_starts(&mut self, score: &Score, firsts: &[usize]) {
        let missing: Vec<usize> = firsts
            .iter()
            .copied()
            .filter(|&first| first > 0 && self.starts_cache[first].is_none())
            .collect();
        if missing.is_empty() {
            return;
        }
        let laid_out: Vec<Column> = {
            let context = column::Context::new(score, self);
            in_parallel(&missing, self.parallel_min(), |some| {
                some.iter()
                    .map(|&first| column::lay_out_start(&context, first))
                    .collect()
            })
        };
        for (first, column) in missing.into_iter().zip(laid_out) {
            self.starts_cache[first] = Some(column);
        }
    }

    /// What the system starting with column `first` shows before its first column.
    pub fn start_column(&self, first: usize) -> Option<&Column> {
        self.starts_cache.get(first).and_then(Option::as_ref)
    }

    /// The column as the view stretches it: in the page view after [`Layout::ensure_shown`],
    /// else the natural one. Its rows are where the song-wide layout has them;
    /// [`Layout::placed_column`] moves them.
    pub fn shown_column(&self, index: usize) -> Option<&Column> {
        if self.page.is_some() {
            self.shown.get(index)?.as_ref().map(|(_, c)| c)
        } else {
            self.column(index)
        }
    }
}

impl Layout {
    /// Where the staves and rows of system `index` are: in the horizontal view there is one
    /// system, 0.
    pub fn placement(&self, index: usize) -> Option<&Placement> {
        match &self.page {
            Some(page) => page.placements.get(index),
            None => (index == 0).then_some(&self.line.placement),
        }
    }

    /// Where the staves of the system that holds column `index` are, and its rows there.
    fn placement_of(&self, index: usize) -> Option<Cow<'_, Placement>> {
        match self.system_of(index) {
            Some((k, _)) => self.placement(k).map(Cow::Borrowed),
            None => Some(Cow::Owned(self.line_placement(index))),
        }
    }

    /// The column as the view draws it: [`Layout::shown_column`] with its rows where its
    /// system has them.
    pub fn placed_column(&self, index: usize) -> Option<Column> {
        let mut placed = self.place(self.shown_column(index)?, &*self.placement_of(index)?);
        let inside = self.system_of(index).is_some_and(|(_, s)| s.first < index);
        if inside && self.numbers_systems() {
            placed.remove_row(NUMBERS);
        }
        Some(placed)
    }

    /// The rows of the natural column `index` that aren't drawn in the system starting with column
    /// `first`: bar numbers inside it, and at its start the small clef.
    fn hidden_rows(&self, index: usize, first: usize) -> Vec<usize> {
        if index > first {
            return Vec::from_iter(self.numbers_systems().then_some(NUMBERS));
        }
        let changed = self.clef_room(index) > 0.0;
        let staves = 0..if changed { self.staves.len() } else { 0 };
        staves.map(|k| rows::index(k, Row::ClefChange)).collect()
    }

    /// What the system starting with column `first` shows before it, as the view draws it;
    /// `None` if no system starts there, or for the first one.
    pub fn placed_start(&self, first: usize) -> Option<Column> {
        let (k, system) = self.system_of(first)?;
        let start = self.start_column(first).filter(|_| system.first == first)?;
        Some(self.place(start, self.placement(k)?))
    }

    /// The systems a breaker found, justified.
    fn systems_of(&self, breaker: &Breaker) -> Vec<SystemBreak> {
        let system = |line: Range<usize>| {
            let (start_width, scale, width) = breaker.measure(&line);
            SystemBreak {
                first: line.start,
                end: line.end,
                start_width: start_width + self.clef_room(line.start),
                indent: self.indents[usize::from(line.start > 0)],
                scale,
                width,
            }
        };
        breaker.lines().into_iter().map(system).collect()
    }
}
