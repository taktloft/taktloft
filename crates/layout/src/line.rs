// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The vertical layout of the horizontal view's one long line (#791).
//!
//! A page view moves each row of a staff as a whole ([`crate::placement`]). In a line as long
//! as the song that would push every "P.M." above the highest thing of the whole song, so here
//! a row is cut into **stretches**: neighbouring bars whose items belong together, such as a
//! dashed line that goes on over the bar line. Each stretch is as close to the staff as it gets
//! without touching what is nearer. The staves keep one distance through the song, the one its
//! fullest bar needs.
//!
//! An edit stacks only the bars that look different again, on the staves that changed, with
//! those that something reaches into over the bar line; a stretch that moves takes its other
//! bars along ([`Layout::fit_line`]). Each bar remembers how far out it needs each row, so the
//! height of a long stretch is quickly found. The staves only ever move apart, by whole staff spaces, so that
//! typing moves them as rarely as possible; a new view starts from the closest distance.

use std::ops::Range;

use model::Amount;

use crate::lanes::{
    ABOVE_PERCUSSION, ABOVE_SLASH, ABOVE_STANDARD, ABOVE_TAB, BELOW_SLASH, BELOW_STANDARD,
    BELOW_TAB, BELOW_TAB_PLAIN, BETWEEN_TRACKS, TOP_MARGIN,
};
use crate::new::tab_rhythm;
use crate::placement::{
    EDGE, EDGE_STAFF, Piece, Placement, STAFF_GAP, Skyline, TRACK_GAP, outline_of, track_of,
};
use crate::rows::{self, ABOVE, BELOW, ROWS, Row};
use crate::{Column, Layout, StaffKind, StaffLayout};

/// Stretches are this many staff spaces, or a multiple, further out than the song-wide layout
/// has them: neighbours that need almost the same height get the same.
const STEP: f32 = 1.0;
/// Items of a row that end and begin this close to a bar line go on over it: a dash and a gap.
const JOIN: f32 = 1.0;
/// How far an item may reach over a bar line without counting as crossing it.
const OVER: f32 = 0.3;
/// How many bars further on an item may reach.
const FAR: usize = 8;

#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub(crate) placement: Placement,
    /// The first staff's top, each other staff's distance from the one above it (top to top),
    /// and from the last one's top to the bottom.
    gaps: Vec<f32>,
    bars: Vec<Option<LineBar>>,
    /// How wide each bar is; NaN before it is stacked.
    widths: Vec<f32>,
    /// Staff by staff each bar's [`Extent`]: side by side in memory, because an edit looks at
    /// many neighbours.
    extents: Vec<Extent>,
}

/// How far the items of a staff in a bar go, and which rows they are in (as bits).
#[derive(Clone, Copy, Debug, Default)]
struct Extent {
    /// From where to where.
    from: f32,
    to: f32,
    /// How far up and down with all its rows, the staff where the song-wide layout has it.
    up: f32,
    down: f32,
    filled: u32,
    /// The stacked rows that go on over the bar line if the bar before, or after, does too.
    starts: u32,
    ends: u32,
}

impl Extent {
    fn new(pieces: &[Piece], width: f32) -> Extent {
        let mut out = Extent {
            to: width,
            ..Extent::default()
        };
        for p in pieces {
            let row = 1 << (p.row as usize % ROWS);
            out.from = out.from.min(p.x.0);
            out.to = out.to.max(p.x.1);
            out.filled |= row;
            // The lines of a verse are read on over the bar lines.
            if row == bit(Row::Lyrics) || p.x.0 < JOIN {
                out.starts |= row;
            }
            if row == bit(Row::Lyrics) || p.x.1 > width - JOIN {
                out.ends |= row;
            }
        }
        out
    }
}

/// A bar of the line that has been stacked.
#[derive(Clone, Debug, Default)]
struct LineBar {
    /// The outlines of the staves' rows, one after the other, and where each staff's ends: in
    /// one piece, because a new width replaces all of them.
    outline: Vec<Piece>,
    ends: Vec<u32>,
    /// Per staff the [`fingerprint`] of what draws its rows.
    prints: Vec<u64>,
    /// Per row of each staff ([`rows::index`]): how far down it is from where the song-wide
    /// layout has it, its staff's own move not counted.
    shifts: Vec<f32>,
    /// The shift each row needs for the items of this bar alone; NaN without items.
    needs: Vec<f32>,
}

impl LineBar {
    fn new(staves: usize) -> LineBar {
        LineBar {
            outline: Vec::new(),
            ends: vec![0; staves],
            prints: vec![0; staves],
            shifts: vec![0.0; staves * ROWS],
            needs: vec![f32::NAN; staves * ROWS],
        }
    }

    /// The outline of staff `staff`.
    fn staff(&self, staff: usize) -> &[Piece] {
        let start = staff.checked_sub(1).map_or(0, |before| self.ends[before]);
        &self.outline[start as usize..self.ends[staff] as usize]
    }

    /// Takes over new outlines and fingerprints of some staves, in their order.
    fn replace(&mut self, fresh: Vec<Fresh>) {
        if fresh.iter().any(|(_, _, pieces)| pieces.is_some()) {
            let mut outline = Vec::with_capacity(self.outline.len() + 16);
            let mut ends = Vec::with_capacity(self.ends.len());
            let mut fresh = fresh.iter().peekable();
            for k in 0..self.ends.len() {
                match fresh.next_if(|(staff, ..)| *staff == k) {
                    Some((_, _, Some(pieces))) => outline.extend_from_slice(pieces),
                    _ => outline.extend_from_slice(self.staff(k)),
                }
                ends.push(outline.len() as u32);
            }
            (self.outline, self.ends) = (outline, ends);
        }
        for (k, print, _) in fresh {
            self.prints[k] = print;
        }
    }

    /// The pieces of row `row` ([`rows::index`]).
    fn row(&self, row: usize) -> &[Piece] {
        let pieces = self.staff(row / ROWS);
        let start = pieces.partition_point(|p| (p.row as usize) < row);
        let end = pieces.partition_point(|p| p.row as usize <= row);
        &pieces[start..end]
    }
}

/// A staff that is drawn in another way: its fingerprint, and its outline if that is new too.
type Fresh = (usize, u64, Option<Vec<Piece>>);

/// A number that is another one, for all practical purposes, when any item of the runs `runs`
/// is. Much quicker than an outline: an edit changes one staff, and the others are only read.
fn fingerprint(column: &Column, runs: Range<usize>) -> u64 {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut add = |a: u32, b: u32| {
        let word = (u64::from(a) << 32) | u64::from(b);
        let wide = u128::from(state ^ word) * 0xa076_1d64_78bd_642f;
        state = (wide as u64) ^ ((wide >> 64) as u64);
    };
    for k in runs {
        let (glyphs, quads) = rows::items(&column.runs, k, &column.display);
        add(column.runs[k].row, glyphs.len() as u32);
        for item in &column.display.glyphs[glyphs] {
            add(item.x.to_bits(), item.y.to_bits());
            add(item.size.to_bits(), u32::from(item.glyph.0));
        }
        for item in &column.display.quads[quads] {
            add(item.x1.to_bits(), item.y1.to_bits());
            add(item.x2.to_bits(), item.y2.to_bits());
            let look = u32::from(item.color) << 8 | u32::from(item.kind);
            add(item.thickness.to_bits(), look);
        }
    }
    state
}

fn bit(row: Row) -> u32 {
    1 << row as u32
}

/// Whether the bit of `row` is set in `rows`.
fn has(rows: u32, row: Row) -> bool {
    rows & bit(row) != 0
}

/// What [`Layout::fit_line`] moved.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Fitted {
    /// The columns, besides those asked for, whose rows moved.
    pub columns: Vec<usize>,
    /// Whether the staves moved: then every column looks different.
    pub staves: bool,
}

/// Bars being stacked together, and the skyline of what is stacked in them so far.
struct Cell {
    bars: Range<usize>,
    lefts: Vec<f32>,
    near: Skyline,
    /// The rows, as bits, that have items in any of the bars.
    filled: u32,
}

impl Cell {
    /// Takes in the row `row` of staff `staff` where it is now.
    fn merge(&mut self, line: &Line, staff: usize, row: Row) {
        if !has(self.filled, row) {
            return;
        }
        let row = rows::index(staff, row);
        for (bar, left) in line.bars[self.bars.clone()].iter().zip(&self.lefts) {
            let Some(bar) = bar else { continue };
            let dy = bar.shifts[row];
            for p in bar.row(row) {
                self.near
                    .add(left + p.x.0, left + p.x.1, p.up + dy, p.down + dy);
            }
        }
    }
}

impl Line {
    pub(crate) fn new(staves: &[StaffLayout], height: f32, bars: usize) -> Line {
        Line {
            placement: Placement::song_wide(staves, height),
            gaps: Vec::new(),
            bars: vec![None; bars],
            widths: vec![f32::NAN; bars],
            extents: vec![Extent::default(); staves.len() * bars],
        }
    }

    /// Staff `staff` in all bars.
    fn extents(&self, staff: usize) -> &[Extent] {
        let bars = self.bars.len();
        &self.extents[staff * bars..][..bars]
    }

    /// The rows of staff `staff`, as bits, whose items go on from bar `index` into the next.
    /// Of the rows that are stacked: the others don't move.
    fn joins(&self, staff: usize, index: usize) -> u32 {
        match self.extents(staff).get(index..index + 2) {
            Some([bar, next]) => bar.ends & next.starts,
            _ => 0,
        }
    }

    /// Whether nothing of staff `staff` crosses the bar line at the start of bar `index`.
    fn is_clean(&self, staff: usize, index: usize) -> bool {
        if index == 0 || index >= self.bars.len() {
            return true;
        }
        let extents = self.extents(staff);
        if self.widths[index - 1].is_nan() || self.widths[index].is_nan() {
            return true;
        }
        let near = index.saturating_sub(FAR)..index;
        let before = extents[near.clone()].iter().zip(&self.widths[near]);
        let mut x = 0.0;
        for (extent, width) in before.rev().take_while(|(_, width)| !width.is_nan()) {
            x -= width;
            if x + extent.to > OVER {
                return false;
            }
        }
        let after = extents[index..].iter().zip(&self.widths[index..]);
        let mut x = 0.0;
        for (extent, width) in after.take(FAR).take_while(|(_, width)| !width.is_nan()) {
            if x + extent.from < -OVER {
                return false;
            }
            x += width;
        }
        true
    }

    /// The bars around `index` that something reaches into over a bar line, from one to the
    /// next.
    fn cell(&self, staff: usize, index: usize) -> Range<usize> {
        let (mut start, mut end) = (index, index + 1);
        while !self.is_clean(staff, start) {
            start -= 1;
        }
        while !self.is_clean(staff, end) {
            end += 1;
        }
        start..end
    }

    /// The stretch of row `row` of staff `staff` that bar `index` is in.
    fn stretch(&self, staff: usize, row: Row, index: usize) -> Range<usize> {
        let goes_on = |index: usize| has(self.joins(staff, index), row);
        let (mut start, mut end) = (index, index + 1);
        while start > 0 && goes_on(start - 1) {
            start -= 1;
        }
        while goes_on(end - 1) {
            end += 1;
        }
        start..end
    }

    /// The left edges of the bars `window`, and the right one of the last.
    fn lefts(&self, window: Range<usize>) -> Vec<f32> {
        let mut x = 0.0;
        let mut lefts = vec![x];
        for width in &self.widths[window] {
            x += if width.is_nan() { 0.0 } else { *width };
            lefts.push(x);
        }
        lefts
    }

    /// The skyline of the rows `done` of staff `k` in the bars `bars`.
    fn start_cell(&self, k: usize, staff: &StaffLayout, bars: Range<usize>, done: &[Row]) -> Cell {
        let lefts = self.lefts(bars.clone());
        let mut near = Skyline::default();
        near.clear(lefts[bars.len()] as usize + 2);
        near.up.fill(staff.top);
        near.down.fill(staff.bottom());
        let filled = self.extents(k)[bars.clone()].iter();
        let mut cell = Cell {
            filled: filled.fold(0, |rows, bar| rows | bar.filled),
            bars,
            lefts,
            near,
        };
        cell.merge(self, k, Row::Notes);
        cell.merge(self, k, Row::ClefChange);
        for &row in done {
            cell.merge(self, k, row);
        }
        cell
    }

    /// Stacks the rows of staff `k` in the bars `stale` and wherever that moves something.
    /// Adds the bars where a row moved to `moved`; returns the bars stacked. `in_cell` is
    /// `false` for every bar, before and after.
    fn stack(
        &mut self,
        k: usize,
        staff: &StaffLayout,
        stale: &[usize],
        moved: &mut Vec<usize>,
        in_cell: &mut [bool],
    ) -> Vec<Range<usize>> {
        let order = ABOVE.into_iter().chain(BELOW);
        let stackable = order.clone().fold(0, |rows, row| rows | bit(row));
        let order: Vec<Row> = order.collect();
        let mut cells: Vec<Cell> = Vec::new();
        // Bars with notes alone: nothing to stack.
        let mut plain: Vec<Range<usize>> = Vec::new();
        let mut start = |line: &Line, cells: &mut Vec<Cell>, index: usize, done: &[Row]| {
            if in_cell[index] || line.bars[index].is_none() {
                return;
            }
            let bars = line.cell(k, index);
            in_cell[bars.clone()].fill(true);
            let extents = line.extents(k)[bars.clone()].iter();
            if extents.fold(0, |rows, bar| rows | bar.filled) & stackable == 0 {
                plain.push(bars);
            } else {
                cells.push(line.start_cell(k, staff, bars, done));
            }
        };
        for &index in stale {
            start(self, &mut cells, index, &[]);
        }
        for (n, &row) in order.iter().enumerate() {
            let above = n < ABOVE.len();
            let index = rows::index(k, row);
            let outer = |a: f32, b: f32| if above { a.min(b) } else { a.max(b) };
            for cell in &cells {
                if !has(cell.filled, row) {
                    // Items that were there are gone.
                    for bar in self.bars[cell.bars.clone()].iter_mut().flatten() {
                        bar.needs[index] = f32::NAN;
                    }
                    continue;
                }
                for (i, left) in cell.bars.clone().zip(&cell.lefts) {
                    if let Some(bar) = &mut self.bars[i] {
                        // The first item's need, or the furthest out: NaN gives way to both.
                        let needs = bar.row(index).iter().map(|p| {
                            let bins = cell.near.bins(left + p.x.0, left + p.x.1);
                            if above {
                                let up = &cell.near.up[bins];
                                let top = up.iter().copied().fold(f32::INFINITY, f32::min);
                                (top - row.gap()).min(staff.top - row.staff_gap()) - p.down
                            } else {
                                let down = &cell.near.down[bins];
                                let bottom = down.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                                (bottom + row.gap()).max(staff.bottom() + row.staff_gap()) - p.up
                            }
                        });
                        bar.needs[index] = needs.fold(f32::NAN, outer);
                    }
                }
            }
            // The stretches they are in, each at one height.
            let mut others = Vec::new();
            for cell in cells.iter().filter(|cell| has(cell.filled, row)) {
                let mut next = cell.bars.start;
                while next < cell.bars.end {
                    let stretch = self.stretch(k, row, next);
                    next = stretch.end;
                    let bars = self.bars[stretch.clone()].iter().flatten();
                    let need = bars.map(|b| b.needs[index]).fold(f32::NAN, outer);
                    if need.is_nan() {
                        continue;
                    }
                    let steps = need / STEP;
                    let shift = STEP * if above { steps.floor() } else { steps.ceil() };
                    for i in stretch {
                        if let Some(bar) = &mut self.bars[i]
                            && bar.shifts[index] != shift
                        {
                            bar.shifts[index] = shift;
                            moved.push(i);
                            others.push(i);
                        }
                    }
                }
            }
            for cell in &mut cells {
                cell.merge(self, k, row);
            }
            for i in others {
                start(self, &mut cells, i, &order[..=n]);
            }
        }
        let stacked: Vec<Range<usize>> = cells
            .into_iter()
            .map(|cell| cell.bars)
            .chain(plain)
            .collect();
        for i in stacked.iter().cloned().flatten() {
            in_cell[i] = false;
            let Some(bar) = &self.bars[i] else { continue };
            let start = (staff.top, staff.bottom());
            let (up, down) = bar.staff(k).iter().fold(start, |(up, down), p| {
                let dy = bar.shifts[p.row as usize];
                (up.min(p.up + dy), down.max(p.down + dy))
            });
            let extent = &mut self.extents[k * self.bars.len() + i];
            (extent.up, extent.down) = (up, down);
        }
        stacked
    }

    /// How far up and down staff `k` reaches in the bars `window`, like
    /// [`Line::silhouette`].
    fn reach(&self, k: usize, staff: &StaffLayout, window: Range<usize>) -> (f32, f32) {
        let start = (staff.top, staff.bottom());
        let widths = &self.widths[window.clone()];
        let bars = self.extents(k)[window].iter().zip(widths);
        bars.filter(|(_, width)| !width.is_nan())
            .fold(start, |(up, down), (bar, _)| {
                (up.min(bar.up), down.max(bar.down))
            })
    }

    /// The skyline of staff `k` and all its rows in the bars `window`, the staff where the
    /// song-wide layout has it.
    fn silhouette(&self, k: usize, staff: &StaffLayout, window: Range<usize>) -> Skyline {
        let lefts = self.lefts(window.clone());
        let mut out = Skyline::default();
        out.clear(lefts[window.len()] as usize + 2);
        out.up.fill(staff.top);
        out.down.fill(staff.bottom());
        for (bar, left) in self.bars[window].iter().zip(lefts) {
            let Some(bar) = bar else { continue };
            for p in bar.staff(k) {
                let dy = bar.shifts[p.row as usize];
                out.add(left + p.x.0, left + p.x.1, p.up + dy, p.down + dy);
            }
        }
        out
    }
}

impl Layout {
    /// The horizontal view: stacks the bars `indices`, laid out for the first time or again,
    /// and those around them that they share something with. With `spread` the staves move
    /// apart where the bars need it.
    pub fn fit_line(&mut self, indices: impl IntoIterator<Item = usize>, spread: bool) -> Fitted {
        let mut line = std::mem::replace(&mut self.line, Line::new(&[], 0.0, 0));
        if line.gaps.is_empty() {
            line.gaps = self.least_gaps();
        }
        let mut asked: Vec<usize> = indices.into_iter().collect();
        asked.sort_unstable();
        asked.dedup();
        // Per staff the bars where it looks different, with what went on over their bar lines
        // before, and those to stack: them, and what they shared something with before.
        let mut changed: Vec<Vec<(usize, u32, u32)>> = vec![Vec::new(); self.staves.len()];
        let mut stale: Vec<Vec<usize>> = vec![Vec::new(); self.staves.len()];
        let mut all_fresh: Vec<(usize, Vec<Fresh>)> = Vec::with_capacity(asked.len());
        for &index in &asked {
            let Some(column) = self.column(index) else {
                continue;
            };
            // With another width everything after it moves.
            let old = line.bars[index].as_ref();
            let old = old.filter(|_| line.widths[index] == column.width);
            let mut fresh: Vec<Fresh> = Vec::new();
            let mut start = 0;
            for (k, (changed, stale)) in changed.iter_mut().zip(&mut stale).enumerate() {
                // The rows from `JoinedBarLine` on belong to no staff.
                let end = rows::index(k, Row::JoinedBarLine);
                let until = |row: usize| column.runs.partition_point(|r| (r.row as usize) < row);
                let runs = start..until(end);
                start = until((k + 1) * ROWS);
                let print = fingerprint(column, runs.clone());
                if old.is_some_and(|o| o.prints[k] == print) {
                    continue;
                }
                let pieces = outline_of(column, runs);
                if old.is_some_and(|o| o.staff(k) == pieces) {
                    fresh.push((k, print, None));
                    continue;
                }
                let before = index.checked_sub(1).map_or(0, |i| line.joins(k, i));
                changed.push((index, before, line.joins(k, index)));
                let stacked = line.bars[index].is_some();
                stale.extend(if stacked {
                    line.cell(k, index)
                } else {
                    index..index + 1
                });
                fresh.push((k, print, Some(pieces)));
            }
            all_fresh.push((index, fresh));
        }
        for (index, fresh) in all_fresh {
            let Some(column) = self.column(index) else {
                continue;
            };
            line.widths[index] = column.width;
            for (k, _, pieces) in &fresh {
                if let Some(pieces) = pieces {
                    let extent = &mut line.extents[k * line.widths.len() + index];
                    *extent = Extent {
                        up: extent.up,
                        down: extent.down,
                        ..Extent::new(pieces, column.width)
                    };
                }
            }
            let bar = line.bars[index].get_or_insert_with(|| LineBar::new(self.staves.len()));
            bar.replace(fresh);
        }
        let mut fitted = Fitted::default();
        let mut stacked: Vec<(usize, Range<usize>)> = Vec::new();
        let mut in_cell = vec![false; line.bars.len()];
        for (k, (changed, mut bars)) in changed.into_iter().zip(stale).enumerate() {
            if changed.is_empty() {
                continue;
            }
            // A neighbour looks the same, but a stretch may begin or end at the bar line now.
            for (index, before, after) in changed {
                if index > 0 && line.joins(k, index - 1) != before {
                    bars.push(index - 1);
                }
                if line.joins(k, index) != after && index + 1 < line.bars.len() {
                    bars.push(index + 1);
                }
            }
            bars.sort_unstable();
            bars.dedup();
            let cells = line.stack(k, &self.staves[k], &bars, &mut fitted.columns, &mut in_cell);
            stacked.extend(cells.into_iter().map(|bars| (k, bars)));
        }
        fitted.columns.sort_unstable();
        fitted.columns.dedup();
        fitted.columns.retain(|i| asked.binary_search(i).is_err());
        if spread {
            for (k, bars) in stacked {
                let staves = k.saturating_sub(1)..(k + 2).min(self.staves.len());
                fitted.staves |= self.spread(&mut line, staves, bars);
            }
        }
        self.line = line;
        self.place_line();
        fitted
    }

    /// Moves the staves apart where any of the bars stacked so far needs it: once all of the
    /// song is there. Returns whether they moved.
    pub fn spread_line(&mut self) -> bool {
        let mut line = std::mem::replace(&mut self.line, Line::new(&[], 0.0, 0));
        if line.gaps.is_empty() {
            line.gaps = self.least_gaps();
        }
        let bars = 0..line.bars.len();
        let moved = self.spread(&mut line, 0..self.staves.len(), bars);
        self.line = line;
        self.place_line();
        moved
    }

    /// Forgets where the line's rows and staves were, for a new view.
    pub fn reset_line(&mut self) {
        self.line = Line::new(&self.staves, self.height, self.columns.len());
    }

    /// Takes over how far apart the staves of `old`, an earlier layout of the song, were, so
    /// that they stay where they are after a change to the song's structure. Not after a
    /// change of the stylesheet: it may have asked for another distance.
    pub fn keep_line(&mut self, old: &Layout) {
        if old.line.gaps.is_empty() || self.style != old.style {
            return;
        }
        let ids = |layout: &Layout| -> Vec<_> {
            let of = |s: &StaffLayout| (layout.model_staves[usize::from(s.model)].id, s.kind);
            layout.staves.iter().map(of).collect()
        };
        let (new_ids, old_ids) = (ids(self), ids(old));
        self.line.gaps = self.least_gaps();
        // The staves above and below a gap: `None` at the edges of the line.
        let around = |ids: &[_], k: usize| (k.checked_sub(1).map(|k| ids[k]), ids.get(k).copied());
        for (k, gap) in self.line.gaps.iter_mut().enumerate() {
            let kept = (0..=old_ids.len()).find(|&o| around(&old_ids, o) == around(&new_ids, k));
            if let Some(o) = kept {
                *gap = gap.max(old.line.gaps[o]);
            }
        }
        self.place_line();
    }

    /// Whether every column is laid out.
    pub fn is_complete(&self) -> bool {
        self.columns.iter().all(Option::is_some)
    }

    /// Where the staves and rows of column `index` of the line are.
    pub(crate) fn line_placement(&self, index: usize) -> Placement {
        let mut placement = self.line.placement.clone();
        if let Some(Some(bar)) = self.line.bars.get(index) {
            for (shift, own) in placement.shifts.iter_mut().zip(&bar.shifts) {
                *shift += own;
            }
        }
        placement
    }

    /// The gaps of [`Line`] at least: room for notes that don't reach far, so that the first
    /// ones typed don't move the staves, and what the stylesheet asks for.
    fn least_gaps(&self) -> Vec<f32> {
        let above = |staff: &StaffLayout| match staff.kind {
            StaffKind::Standard => ABOVE_STANDARD,
            StaffKind::Percussion => ABOVE_PERCUSSION,
            StaffKind::Tab => ABOVE_TAB,
            StaffKind::Slash => ABOVE_SLASH,
        };
        let below = |staff: &StaffLayout| match staff.kind {
            StaffKind::Tab => {
                let standard = self.model_staves[usize::from(staff.model)].standard;
                if tab_rhythm(&self.style, standard.is_some()) {
                    BELOW_TAB
                } else {
                    BELOW_TAB_PLAIN
                }
            }
            StaffKind::Slash => BELOW_SLASH,
            _ => BELOW_STANDARD,
        };
        let height = |staff: &StaffLayout| staff.bottom() - staff.top;
        let mut gaps = Vec::with_capacity(self.staves.len() + 1);
        for (k, staff) in self.staves.iter().enumerate() {
            gaps.push(match k.checked_sub(1) {
                None => (TOP_MARGIN + above(staff)).max(EDGE_STAFF),
                Some(before) => {
                    let before = &self.staves[before];
                    let (between, distance) = if track_of(self, before) == track_of(self, staff) {
                        (0.0, Amount::StaffDistance)
                    } else {
                        (BETWEEN_TRACKS, Amount::TrackDistance)
                    };
                    let room = below(before) + between + above(staff);
                    height(before) + room.max(self.style.amount(distance))
                }
            });
        }
        gaps.push(self.staves.last().map_or(0.0, |last| {
            height(last) + below(last).max(EDGE_STAFF) + BETWEEN_TRACKS
        }));
        gaps
    }

    /// Widens the gaps around the staves `staves` to what the bars `window` need.
    fn spread(&self, line: &mut Line, staves: Range<usize>, window: Range<usize>) -> bool {
        let mut moved = false;
        let mut widen = |gap: &mut f32, need: f32| {
            if need > *gap + 1e-3 {
                *gap += (need - *gap).ceil();
                moved = true;
            }
        };
        let mut above: Option<(f32, f32)> = None;
        for k in staves {
            let staff = &self.staves[k];
            let here = line.reach(k, staff, window.clone());
            if k == 0 {
                widen(&mut line.gaps[0], staff.top - here.0 + EDGE);
            } else if let Some(over) = above {
                let before = &self.staves[k - 1];
                let gap = if track_of(self, before) == track_of(self, staff) {
                    STAFF_GAP
                } else {
                    TRACK_GAP
                };
                let least = staff.top - before.top + gap;
                // Most bars are far from needing more room: only where the lowest thing above
                // and the highest one here would touch are the outlines compared.
                if least + over.1 - here.0 > line.gaps[k] {
                    let upper = line.silhouette(k - 1, before, window.clone());
                    let lower = line.silhouette(k, staff, window.clone());
                    if let Some(touching) = upper.below(&lower) {
                        widen(&mut line.gaps[k], least + touching);
                    }
                }
            }
            if k + 1 == self.staves.len() {
                widen(&mut line.gaps[k + 1], here.1 - staff.top + EDGE);
            }
            above = Some(here);
        }
        moved
    }

    /// Puts the staves where the gaps have them, with the room each track's header needs.
    fn place_line(&mut self) {
        let room = f32::from(self.options.track_room);
        let mut tops: Vec<f32> = Vec::with_capacity(self.staves.len());
        // Where the track at hand begins, as in `Stacker::stack`.
        let mut track_top = 0.0;
        for (k, staff) in self.staves.iter().enumerate() {
            let mut top = tops.last().copied().unwrap_or(0.0) + self.line.gaps[k];
            if let Some(before) = k.checked_sub(1) {
                let previous = &self.staves[before];
                if track_of(self, previous) != track_of(self, staff) {
                    let bottom = tops[before] + previous.bottom() - previous.top;
                    top = top.max(2.0 * (track_top + room) - bottom);
                    track_top = (bottom + top) / 2.0;
                }
            }
            tops.push(top);
        }
        let last = tops.last().copied().unwrap_or(0.0);
        let height = (last + self.line.gaps[self.staves.len()]).max(track_top + room);
        let shifts = self
            .staves
            .iter()
            .zip(&tops)
            .flat_map(|(staff, top)| [top - staff.top; ROWS])
            .collect();
        self.line.placement = Placement {
            height,
            tops,
            shifts,
        };
    }
}
