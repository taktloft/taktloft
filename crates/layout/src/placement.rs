// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The vertical layout of a system: how far apart its staves are, and how close the rows
//! above and below each staff are to it (plan §11 step 4, #167).
//!
//! Everything a system draws is laid out in columns first, where the song-wide layout puts it
//! ([`crate::Layout::new`]). Here each row of each staff ([`crate::rows`]) gets a **skyline**:
//! per staff space of the system's width, how far its items reach up and down. The rows are
//! then stacked outwards from their staff, each as close as the skylines let it, and the
//! staves below each other the same way. The result ([`Placement`]) moves rows and staves; it
//! doesn't change what a column looks like, so a system whose heights change isn't laid out
//! again, only sent again.
//!
//! The skylines come from the natural columns ([`outline`]), widened with the system's stretch:
//! that takes an item for a little wider than it is, never for narrower.

use std::borrow::Cow;

use model::Amount;

use crate::display::{DisplayList, QuadItem, color, quad_kind};
use crate::rows::{self, ABOVE, BELOW, ROWS, Row};
use crate::{Column, Layout, StaffLayout};

/// Space between the lowest thing of a staff and the highest of the next: of one track, and
/// of two.
const STAFF_GAP: f32 = 1.2;
const TRACK_GAP: f32 = 2.2;
/// Space above the highest thing of a system and below the lowest, and above the first
/// staff's top line and below the last one's bottom line at least.
const EDGE: f32 = 0.6;
const EDGE_STAFF: f32 = 2.5;
/// How much wider an item counts than it is, on each side.
const SIDE: f32 = 0.25;

/// Where the rows and staves of one system are.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    height: f32,
    /// y of each drawn staff's top line.
    tops: Vec<f32>,
    /// Per row of each staff ([`rows::index`]): how far down it is from where the song-wide
    /// layout has it.
    shifts: Vec<f32>,
}

impl Placement {
    /// The placement of the song-wide layout: nothing moved.
    pub(crate) fn song_wide(staves: &[StaffLayout], height: f32) -> Placement {
        Placement {
            height,
            tops: staves.iter().map(|s| s.top).collect(),
            shifts: vec![0.0; staves.len() * ROWS],
        }
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    /// y of each drawn staff's top line, from the top of the system.
    pub fn staff_tops(&self) -> &[f32] {
        &self.tops
    }
}

/// A piece of a column's skyline: how far one row reaches up and down between two x, no more
/// than a staff space apart (in the natural column).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    row: u32,
    x: (f32, f32),
    up: f32,
    down: f32,
}

/// The skylines of a column's rows, in the order of its runs. A system reads these instead of
/// the items: they are a fraction of them, and stay the same as long as the column does.
pub(crate) fn outline(column: &Column) -> Vec<Piece> {
    let list = &column.display;
    let mut out: Vec<Piece> = Vec::new();
    let mut bins: Vec<Option<Piece>> = Vec::new();
    for (k, run) in column.runs.iter().enumerate() {
        let mut add = |x: (f32, f32), up: f32, down: f32| {
            // Left of the column (a brace, a wide glyph on its first beat) is the first bin.
            let bin = x.0.max(0.0) as usize;
            if bins.len() <= bin {
                bins.resize(bin + 1, None);
            }
            let piece = bins[bin].get_or_insert(Piece {
                row: run.row,
                x,
                up,
                down,
            });
            piece.x = (piece.x.0.min(x.0), piece.x.1.max(x.1));
            piece.up = piece.up.min(up);
            piece.down = piece.down.max(down);
        };
        let (glyphs, quads) = rows::items(&column.runs, k, list);
        for item in &list.glyphs[glyphs] {
            let [left, bottom, right, top] = item.glyph.metrics().bbox;
            if right > left {
                let x = (item.x + left * item.size, item.x + right * item.size);
                let (up, down) = (item.y - top * item.size, item.y - bottom * item.size);
                pieces(x, |x| add(x, up, down));
            }
        }
        for item in &list.quads[quads] {
            // The background's colour only hides a staff line.
            if item.color != color::BACKGROUND {
                quad(item, &mut add);
            }
        }
        out.extend(bins.drain(..).flatten());
    }
    out
}

/// An outline without the pieces of row `row`.
pub(crate) fn without_row(outline: &[Piece], row: usize) -> Vec<Piece> {
    let others = outline.iter().filter(|p| p.row as usize != row);
    others.copied().collect()
}

/// Cuts a stretch of x at the staff spaces.
fn pieces(x: (f32, f32), mut add: impl FnMut((f32, f32))) {
    let mut from = x.0;
    while from.floor() + 1.0 < x.1 {
        let to = from.floor() + 1.0;
        add((from, to));
        from = to;
    }
    add((from, x.1));
}

fn quad(item: &QuadItem, add: &mut impl FnMut((f32, f32), f32, f32)) {
    let half = item.thickness / 2.0;
    let (mut a, mut b) = ((item.x1, item.y1), (item.x2, item.y2));
    if a.0 > b.0 {
        std::mem::swap(&mut a, &mut b);
    }
    let width = b.0 - a.0;
    if item.kind == quad_kind::RECT || width <= 1.0 || a.1 == b.1 {
        // An upright line is as wide as it is thick.
        let side = if width < item.thickness { half } else { 0.0 };
        let (up, down) = (a.1.min(b.1) - half, a.1.max(b.1) + half);
        pieces((a.0 - side, b.0 + side), |x| add(x, up, down));
        return;
    }
    // A slanted line only reaches up as far as it is at each x.
    let y = |x: f32| a.1 + (x - a.0) * (b.1 - a.1) / width;
    pieces((a.0, b.0), |x| {
        let (y1, y2) = (y(x.0), y(x.1));
        add(x, y1.min(y2) - half, y1.max(y2) + half);
    });
}

/// How far items reach up and down in each staff space of a system's width.
#[derive(Default)]
struct Skyline {
    up: Vec<f32>,
    down: Vec<f32>,
}

const EMPTY_UP: f32 = f32::INFINITY;
const EMPTY_DOWN: f32 = f32::NEG_INFINITY;

impl Skyline {
    fn clear(&mut self, bins: usize) {
        self.up.clear();
        self.up.resize(bins, EMPTY_UP);
        self.down.clear();
        self.down.resize(bins, EMPTY_DOWN);
    }

    fn bins(&self, x1: f32, x2: f32) -> std::ops::Range<usize> {
        let last = self.up.len().saturating_sub(1);
        let bin = |x: f32| (x.max(0.0) as usize).min(last);
        bin(x1 - SIDE)..(bin(x2 + SIDE) + 1).min(self.up.len())
    }

    fn add(&mut self, x1: f32, x2: f32, up: f32, down: f32) {
        let bins = self.bins(x1, x2);
        for (u, d) in self.up[bins.clone()].iter_mut().zip(&mut self.down[bins]) {
            *u = u.min(up);
            *d = d.max(down);
        }
    }

    /// Takes in another skyline, moved down by `dy`.
    fn merge(&mut self, other: &Skyline, dy: f32) {
        for (a, b) in self.up.iter_mut().zip(&other.up) {
            *a = a.min(b + dy);
        }
        for (a, b) in self.down.iter_mut().zip(&other.down) {
            *a = a.max(b + dy);
        }
    }

    /// How far below `self` another skyline has to go so that nothing overlaps: by that much
    /// down, it touches. `None` if they have nothing above each other.
    fn below(&self, other: &Skyline) -> Option<f32> {
        let distance = self
            .down
            .iter()
            .zip(&other.up)
            .map(|(down, up)| down - up)
            .fold(f32::NEG_INFINITY, f32::max);
        distance.is_finite().then_some(distance)
    }

    fn top(&self) -> f32 {
        self.up.iter().copied().fold(EMPTY_UP, f32::min)
    }

    fn bottom(&self) -> f32 {
        self.down.iter().copied().fold(EMPTY_DOWN, f32::max)
    }
}

/// Where a column is in its system, and how much its elastic part is stretched.
#[derive(Clone, Copy)]
struct At {
    left: f32,
    fixed: f32,
    scale: f32,
}

impl At {
    fn x(&self, x: f32) -> f32 {
        self.left + x.min(self.fixed) + (x - self.fixed).max(0.0) * self.scale
    }
}

/// A column of the system being stacked.
struct Part<'a> {
    outline: Cow<'a, [Piece]>,
    at: At,
    /// The next piece of the outline: the rows are asked for in order.
    next: usize,
}

/// Stacks systems; keeps its buffers from one to the next.
#[derive(Default)]
pub(crate) struct Stacker<'a> {
    parts: Vec<Part<'a>>,
    width: f32,
    /// The row at hand, a staff with its rows, and the staves above it.
    row: Skyline,
    staff: Skyline,
    above: Skyline,
}

impl<'a> Stacker<'a> {
    pub(crate) fn clear(&mut self) {
        self.parts.clear();
        self.width = 0.0;
    }

    /// Adds a column and its [`outline`] with its left edge at `left`, its elastic part
    /// stretched by `scale`.
    pub(crate) fn add(
        &mut self,
        column: &Column,
        outline: Cow<'a, [Piece]>,
        left: f32,
        scale: f32,
    ) {
        let at = At {
            left,
            fixed: column.fixed,
            scale,
        };
        self.width = self.width.max(at.x(column.width));
        self.parts.push(Part {
            outline,
            at,
            next: 0,
        });
    }

    /// The skyline of row `index`, into `self.row`; whether it has any items. Rows are asked
    /// for in ascending order.
    fn read(&mut self, index: usize, bins: usize) -> bool {
        let mut any = false;
        for part in &mut self.parts {
            let rest = &part.outline[part.next..];
            let skipped = rest.partition_point(|p| (p.row as usize) < index);
            let rest = &rest[skipped..];
            let count = rest.iter().take_while(|p| p.row as usize == index).count();
            part.next += skipped + count;
            if count == 0 {
                continue;
            }
            if !any {
                self.row.clear(bins);
                any = true;
            }
            for piece in &rest[..count] {
                let (x1, x2) = (part.at.x(piece.x.0), part.at.x(piece.x.1));
                self.row.add(x1, x2, piece.up, piece.down);
            }
        }
        any
    }

    /// Stacks the columns added as one system.
    pub(crate) fn stack(&mut self, layout: &Layout) -> Placement {
        let staves = &layout.staves;
        let bins = self.width.max(0.0) as usize + 2;
        let room = f32::from(layout.options.track_room);
        let mut placement = Placement {
            height: 0.0,
            tops: Vec::with_capacity(staves.len()),
            shifts: vec![0.0; staves.len() * ROWS],
        };
        self.above.clear(bins);
        // Where the track at hand begins: halfway between its first staff and the one before
        // (the UI's track headers divide a system like this, `ui/src/view/bands.ts`).
        let mut track_top = 0.0;
        for (k, staff) in staves.iter().enumerate() {
            let shifts = &mut placement.shifts[k * ROWS..(k + 1) * ROWS];
            // The staff and what belongs to it, still where the song-wide layout has them.
            self.staff.clear(bins);
            self.staff.up.fill(staff.top);
            self.staff.down.fill(staff.bottom());
            if self.read(rows::index(k, Row::Notes), bins) {
                self.staff.merge(&self.row, 0.0);
            }
            for row in ABOVE {
                if self.read(rows::index(k, row), bins) {
                    // The gap to the nearest thing under it, and to the staff's top line.
                    let touching = self.row.below(&self.staff).unwrap_or(EMPTY_DOWN);
                    let to_staff = staff.top - row.staff_gap() - self.row.bottom();
                    let shift = (-touching - row.gap()).min(to_staff);
                    shifts[row as usize] = shift;
                    self.staff.merge(&self.row, shift);
                }
            }
            for row in BELOW {
                if self.read(rows::index(k, row), bins) {
                    let touching = self.staff.below(&self.row).unwrap_or(EMPTY_DOWN);
                    let to_staff = staff.bottom() + row.staff_gap() - self.row.top();
                    let shift = (touching + row.gap()).max(to_staff);
                    shifts[row as usize] = shift;
                    self.staff.merge(&self.row, shift);
                }
            }
            // The staff below the ones before it.
            let dy = match k.checked_sub(1) {
                None => (EDGE - self.staff.top()).max(EDGE_STAFF - staff.top),
                Some(before) => {
                    let previous = &staves[before];
                    let same_track = track_of(layout, previous) == track_of(layout, staff);
                    let (gap, distance) = if same_track {
                        (STAFF_GAP, layout.style.amount(Amount::StaffDistance))
                    } else {
                        (TRACK_GAP, layout.style.amount(Amount::TrackDistance))
                    };
                    let bottom = placement.tops[before] + previous.bottom() - previous.top;
                    let touching = self.above.below(&self.staff).unwrap_or(EMPTY_DOWN);
                    let mut top = (staff.top + touching + gap).max(bottom + distance);
                    if !same_track {
                        // The track above gets the room its controls need (#571).
                        top = top.max(2.0 * (track_top + room) - bottom);
                        track_top = (bottom + top) / 2.0;
                    }
                    top - staff.top
                }
            };
            for shift in shifts {
                *shift += dy;
            }
            placement.tops.push(staff.top + dy);
            self.above.merge(&self.staff, dy);
        }
        let last = staves
            .last()
            .zip(placement.tops.last())
            .map_or(0.0, |(staff, top)| top + staff.bottom() - staff.top);
        placement.height = (self.above.bottom() + EDGE)
            .max(last + EDGE_STAFF)
            .max(track_top + room);
        placement
    }
}

/// The horizontal view: how close to each other items may be before the line makes room for
/// them. Less than the rows' gaps, so that nothing moves for a song that is only a bit tight.
const TIGHT: f32 = 0.05;

impl Stacker<'_> {
    /// Makes room in `line`, the placement of the horizontal view's one long system, for the
    /// columns added, where they run into each other there. Rows and staves only ever move
    /// outwards, each with all that is beyond it, and by whole staff spaces: nothing that fits
    /// somewhere else in the song stops fitting, and typing moves the staves as rarely as
    /// possible. Returns whether anything moved.
    pub(crate) fn make_room(&mut self, layout: &Layout, line: &mut Placement) -> bool {
        let staves = &layout.staves;
        let bins = self.width.max(0.0) as usize + 2;
        self.above.clear(bins);
        // How far the staff at hand has moved down so far.
        let mut push = 0.0;
        let mut moved = false;
        let room = |tight: f32, gap: f32| (tight > 0.0).then(|| (tight + gap).ceil());
        for (k, staff) in staves.iter().enumerate() {
            let before = line.tops[k] - staff.top;
            self.staff.clear(bins);
            self.staff.up.fill(staff.top);
            self.staff.down.fill(staff.bottom());
            if self.read(rows::index(k, Row::Notes), bins) {
                self.staff.merge(&self.row, 0.0);
            }
            let mut outwards = [0.0, 0.0];
            for (side, row) in ABOVE
                .map(|row| (0, row))
                .into_iter()
                .chain(BELOW.map(|row| (1, row)))
            {
                let down = if side == 0 { -1.0 } else { 1.0 };
                let index = rows::index(k, row);
                let mut shift = line.shifts[index] - before + down * outwards[side];
                if self.read(index, bins) {
                    let touching = if side == 0 {
                        self.row.below(&self.staff).map(|d| d + shift)
                    } else {
                        self.staff.below(&self.row).map(|d| d - shift)
                    };
                    if let Some(more) = touching.and_then(|d| room(d + TIGHT, row.gap())) {
                        outwards[side] += more;
                        shift += down * more;
                        moved = true;
                    }
                    self.staff.merge(&self.row, shift);
                }
                line.shifts[index] = shift;
            }
            push += outwards[0];
            let mut dy = before + push;
            let touching = match k {
                0 => Some(TIGHT - self.staff.top() - dy),
                _ => self.above.below(&self.staff).map(|d| d - dy + TIGHT),
            };
            if let Some(more) = touching.and_then(|d| room(d, 0.0)) {
                push += more;
                dy += more;
                moved = true;
            }
            for shift in &mut line.shifts[k * ROWS..(k + 1) * ROWS] {
                *shift += dy;
            }
            // The staff itself, its bar lines and brace have no place of their own.
            for row in [Row::Notes, Row::JoinedBarLine, Row::Brace] {
                line.shifts[rows::index(k, row)] = dy;
            }
            line.tops[k] = staff.top + dy;
            self.above.merge(&self.staff, dy);
            push += outwards[1];
        }
        line.height += push;
        if let Some(more) = room(self.above.bottom() + TIGHT - line.height, 0.0) {
            line.height += more;
            moved = true;
        }
        moved
    }
}

impl Layout {
    /// The horizontal view: makes room for the columns `indices` where they need more than the
    /// line has ([`Stacker::make_room`]). Returns whether the staves or rows moved: then every
    /// column looks different.
    pub fn fit_line(&mut self, indices: impl IntoIterator<Item = usize>) -> bool {
        let mut line = self.line.clone();
        let mut stacker = Stacker::default();
        let mut moved = false;
        for index in indices {
            if let Some(column) = self.column(index) {
                stacker.clear();
                stacker.add(column, outline(column).into(), 0.0, 1.0);
                moved |= stacker.make_room(self, &mut line);
            }
        }
        if moved {
            self.line = line;
        }
        moved
    }

    /// Takes over the room the line of `old`, an earlier layout of the song, had made, so that
    /// the staves stay where they are after a change to the song's structure. Nothing if the
    /// staves are others.
    pub fn keep_line(&mut self, old: &Layout) {
        let ids = |layout: &Layout| -> Vec<_> {
            let of = |s: &StaffLayout| (layout.model_staves[usize::from(s.model)].id, s.kind);
            layout.staves.iter().map(of).collect()
        };
        if ids(self) != ids(old) {
            return;
        }
        let nominal =
            |layout: &Layout| -> Vec<f32> { layout.staves.iter().map(|s| s.top).collect() };
        for ((top, was), nominal) in self
            .line
            .tops
            .iter_mut()
            .zip(&old.line.tops)
            .zip(nominal(old))
        {
            *top += was - nominal;
        }
        self.line.shifts.clone_from(&old.line.shifts);
        self.line.height += old.line.height - old.height;
    }

    /// Whether every column is laid out.
    pub fn is_complete(&self) -> bool {
        self.columns.iter().all(Option::is_some)
    }
}

fn track_of(layout: &Layout, staff: &StaffLayout) -> usize {
    layout.model_staves[usize::from(staff.model)].track
}

impl Layout {
    /// `column` with its rows where `placement` has them.
    pub(crate) fn place(&self, column: &Column, placement: &Placement) -> Column {
        let mut placed = column.clone();
        let top = |k: usize| self.staves[k].top;
        for (k, run) in column.runs.iter().enumerate() {
            let (glyphs, quads) = rows::items(&column.runs, k, &column.display);
            let staff = run.row as usize / ROWS;
            // Bar lines through a grand staff and its brace stretch with the staves' distance.
            let join = |to: usize, y1: f32| {
                let dy = [
                    placement.tops[staff] - top(staff),
                    placement.tops[to] - top(to),
                ];
                (dy, top(staff), y1)
            };
            let row = run.row as usize % ROWS;
            let stretch = if row == Row::JoinedBarLine as usize {
                (staff + 1 < self.staves.len()).then(|| join(staff + 1, top(staff + 1)))
            } else if row == Row::Brace as usize {
                self.braces
                    .iter()
                    .find(|b| b.0 == staff)
                    .map(|&(_, last)| join(last, self.staves[last].bottom()))
            } else {
                None
            };
            let shift = placement.shifts[run.row as usize];
            let moved = |y: f32| match stretch {
                Some((dy, y0, y1)) => y + dy[0] + (dy[1] - dy[0]) * (y - y0) / (y1 - y0),
                None => y + shift,
            };
            move_items(&mut placed.display, glyphs, quads, moved);
        }
        for beat in &column.beats {
            let model = &self.model_staves[usize::from(beat.staff)];
            let dy = |k: Option<usize>| k.map_or(0.0, |k| placement.tops[k] - top(k));
            let notes = beat.first_note as usize..;
            for note in placed.notes[notes].iter_mut().take(beat.note_count.into()) {
                note.y_standard += dy(model.standard);
                note.y_tab += dy(model.tab);
            }
        }
        for text in &mut placed.texts {
            let model = &self.model_staves[usize::from(text.staff)];
            if let Some(drawn) = model.standard.or(model.tab) {
                text.y += placement.shifts[rows::index(drawn, Row::Text)];
            }
        }
        placed
    }
}

fn move_items(
    list: &mut DisplayList,
    glyphs: std::ops::Range<usize>,
    quads: std::ops::Range<usize>,
    moved: impl Fn(f32) -> f32,
) {
    for item in &mut list.glyphs[glyphs] {
        item.y = moved(item.y);
    }
    for item in &mut list.quads[quads] {
        item.y1 = moved(item.y1);
        item.y2 = moved(item.y2);
    }
}
