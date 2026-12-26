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
    ABOVE_PERCUSSION, ABOVE_STANDARD, ABOVE_TAB, BELOW_STANDARD, BELOW_TAB, BELOW_TAB_PLAIN,
    BETWEEN_TRACKS, TOP_MARGIN,
};
use crate::new::tab_rhythm;
use crate::placement::{
    EDGE, EDGE_STAFF, Piece, Placement, STAFF_GAP, Skyline, TRACK_GAP, outline, track_of,
};
use crate::rows::{self, ABOVE, BELOW, ROWS, Row};
use crate::{Layout, StaffKind, StaffLayout};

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
}

/// A bar of the line that has been stacked.
#[derive(Clone, Debug, Default)]
struct LineBar {
    width: f32,
    outline: Vec<Piece>,
    /// Per staff: from where to where its items reach.
    spans: Vec<(f32, f32)>,
    /// Per row of each staff ([`rows::index`]): how far down it is from where the song-wide
    /// layout has it, its staff's own move not counted.
    shifts: Vec<f32>,
    /// The shift each row needs for the items of this bar alone; NaN without items.
    needs: Vec<f32>,
    /// Per staff the rows, as bits, whose items go on into the next bar.
    joins: Vec<u32>,
}

impl LineBar {
    /// The pieces of the rows `rows`.
    fn pieces(&self, rows: Range<usize>) -> &[Piece] {
        let at = |row: usize| self.outline.partition_point(|p| (p.row as usize) < row);
        &self.outline[at(rows.start)..at(rows.end)]
    }

    fn row(&self, row: usize) -> &[Piece] {
        self.pieces(row..row + 1)
    }

    fn staff(&self, staff: usize) -> &[Piece] {
        self.pieces(staff * ROWS..rows::index(staff, Row::JoinedBarLine))
    }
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
}

impl Cell {
    /// Takes in the row `row` ([`rows::index`]) where it is now.
    fn merge(&mut self, line: &Line, row: usize) {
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
        }
    }

    /// Whether the items of `row` before the bar line at the start of bar `index` go on after
    /// it.
    fn joined(&self, row: usize, index: usize) -> bool {
        let (Some(before), Some(Some(bar))) = (&self.bars[index - 1], self.bars.get(index)) else {
            return false;
        };
        let (left, right) = (before.row(row), bar.row(row));
        if left.is_empty() || right.is_empty() {
            return false;
        }
        // The lines of a verse are read on over the bar lines.
        row % ROWS == Row::Lyrics as usize
            || (left.iter().any(|p| p.x.1 > before.width - JOIN)
                && right.iter().any(|p| p.x.0 < JOIN))
    }

    /// Whether nothing of staff `staff` crosses the bar line at the start of bar `index`.
    fn is_clean(&self, staff: usize, index: usize) -> bool {
        if index == 0 || index >= self.bars.len() {
            return true;
        }
        if self.bars[index - 1].is_none() || self.bars[index].is_none() {
            return true;
        }
        let mut x = 0.0;
        for bar in self.bars[index.saturating_sub(FAR)..index].iter().rev() {
            let Some(bar) = bar else { break };
            x -= bar.width;
            if x + bar.spans[staff].1 > OVER {
                return false;
            }
        }
        let mut x = 0.0;
        for bar in self.bars[index..].iter().take(FAR) {
            let Some(bar) = bar else { break };
            if x + bar.spans[staff].0 < -OVER {
                return false;
            }
            x += bar.width;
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
        let goes_on = |index: usize| {
            let bar = self.bars.get(index).and_then(Option::as_ref);
            bar.is_some_and(|b| b.joins[staff] & (1 << row as u32) != 0)
        };
        let (mut start, mut end) = (index, index + 1);
        while start > 0 && goes_on(start - 1) {
            start -= 1;
        }
        while goes_on(end - 1) {
            end += 1;
        }
        start..end
    }

    /// Finds again which rows of staff `staff` go on from bar `index` into the next.
    fn join(&mut self, staff: usize, index: usize) {
        let joins = ABOVE
            .into_iter()
            .chain(BELOW)
            .filter(|&row| self.joined(rows::index(staff, row), index + 1))
            .fold(0, |bits, row| bits | (1 << row as u32));
        if let Some(Some(bar)) = self.bars.get_mut(index) {
            bar.joins[staff] = joins;
        }
    }

    /// The left edges of the bars `window`, and the right one of the last.
    fn lefts(&self, window: Range<usize>) -> Vec<f32> {
        let mut x = 0.0;
        let mut lefts = vec![x];
        for bar in &self.bars[window] {
            x += bar.as_ref().map_or(0.0, |b| b.width);
            lefts.push(x);
        }
        lefts
    }

    /// The skyline of the rows `done` of staff `k` in the bars around `index`.
    fn start_cell(&self, k: usize, staff: &StaffLayout, index: usize, done: &[Row]) -> Cell {
        let bars = self.cell(k, index);
        let lefts = self.lefts(bars.clone());
        let mut near = Skyline::default();
        near.clear(lefts[bars.len()] as usize + 2);
        near.up.fill(staff.top);
        near.down.fill(staff.bottom());
        let mut cell = Cell { bars, lefts, near };
        cell.merge(self, rows::index(k, Row::Notes));
        for &row in done {
            cell.merge(self, rows::index(k, row));
        }
        cell
    }

    /// Stacks the rows of staff `k` in the bars `stale` and wherever that moves something.
    /// Adds the bars where a row moved to `moved`; returns the bars stacked.
    fn stack(
        &mut self,
        k: usize,
        staff: &StaffLayout,
        stale: &[usize],
        moved: &mut Vec<usize>,
    ) -> Vec<Range<usize>> {
        let mut cells: Vec<Cell> = Vec::new();
        let mut in_cell = vec![false; self.bars.len()];
        let mut start = |line: &Line, cells: &mut Vec<Cell>, index: usize, done: &[Row]| {
            if in_cell[index] || line.bars[index].is_none() {
                return;
            }
            let cell = line.start_cell(k, staff, index, done);
            in_cell[cell.bars.clone()].fill(true);
            cells.push(cell);
        };
        for &index in stale {
            start(self, &mut cells, index, &[]);
        }
        let order: Vec<Row> = ABOVE.into_iter().chain(BELOW).collect();
        for (n, &row) in order.iter().enumerate() {
            let above = n < ABOVE.len();
            let index = rows::index(k, row);
            let outer = |a: f32, b: f32| if above { a.min(b) } else { a.max(b) };
            for cell in &cells {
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
            for cell in &cells {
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
                cell.merge(self, index);
            }
            for i in others {
                start(self, &mut cells, i, &order[..=n]);
            }
        }
        cells.into_iter().map(|cell| cell.bars).collect()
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
        // Per staff the bars to stack: where it looks different, and what they shared
        // something with before.
        let mut stale: Vec<Vec<usize>> = vec![Vec::new(); self.staves.len()];
        let mut bars: Vec<(usize, LineBar)> = Vec::with_capacity(asked.len());
        for &index in &asked {
            let Some(column) = self.column(index) else {
                continue;
            };
            let old = line.bars[index].as_ref();
            let mut bar = LineBar {
                width: column.width,
                outline: outline(column),
                spans: Vec::with_capacity(self.staves.len()),
                shifts: old
                    .map_or_else(|| vec![0.0; self.staves.len() * ROWS], |b| b.shifts.clone()),
                needs: old.map_or_else(
                    || vec![f32::NAN; self.staves.len() * ROWS],
                    |b| b.needs.clone(),
                ),
                joins: old.map_or_else(|| vec![0; self.staves.len()], |b| b.joins.clone()),
            };
            for (k, stale) in stale.iter_mut().enumerate() {
                let pieces = bar.staff(k);
                let span = pieces.iter().fold((0.0f32, bar.width), |(a, b), p| {
                    (a.min(p.x.0), b.max(p.x.1))
                });
                let same = |o: &LineBar| o.width == bar.width && o.staff(k) == pieces;
                if !old.is_some_and(same) {
                    let before = old.map_or(index..index + 1, |_| line.cell(k, index));
                    stale.extend(before.start.saturating_sub(1)..before.end + 1);
                }
                bar.spans.push(span);
            }
            bars.push((index, bar));
        }
        for (index, bar) in bars {
            line.bars[index] = Some(bar);
        }
        let mut fitted = Fitted::default();
        let mut stacked: Vec<(usize, Range<usize>)> = Vec::new();
        for (k, mut bars) in stale.into_iter().enumerate() {
            bars.retain(|&i| i < line.bars.len());
            bars.sort_unstable();
            bars.dedup();
            for &index in &bars {
                line.join(k, index);
            }
            let cells = line.stack(k, &self.staves[k], &bars, &mut fitted.columns);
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
        let mut above: Option<Skyline> = None;
        for k in staves {
            let staff = &self.staves[k];
            let here = line.silhouette(k, staff, window.clone());
            if k == 0 {
                widen(&mut line.gaps[0], staff.top - here.top() + EDGE);
            } else if let Some(touching) = above.as_ref().and_then(|a| a.below(&here)) {
                let before = &self.staves[k - 1];
                let gap = if track_of(self, before) == track_of(self, staff) {
                    STAFF_GAP
                } else {
                    TRACK_GAP
                };
                widen(&mut line.gaps[k], staff.top - before.top + touching + gap);
            }
            if k + 1 == self.staves.len() {
                widen(&mut line.gaps[k + 1], here.bottom() - staff.top + EDGE);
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
