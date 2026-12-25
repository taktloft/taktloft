// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Legato slurs over several beats (#185): one curve from the first beat to the one the last
//! mark leads to, on every staff that shows the notes.

use super::Builder;
use crate::curves;
use crate::display::color;
use crate::rows::Row;
use crate::{StaffKind, StaffLayout};

/// Between a slur's end and the beat it starts or ends at.
const CLEAR: f32 = 0.3;

impl Builder<'_, '_> {
    /// `runs`: the shapes of each voice on each staff ([`Builder::voice_runs`]).
    pub(super) fn draw_legato_slurs(&mut self, x: &[f32], width: f32, runs: &[Vec<usize>]) {
        for run in runs {
            let staff = self.cx.layout.staves[self.shapes[run[0]].staff];
            if staff.kind == StaffKind::Slash && self.other_staves_show_notes(staff) {
                continue;
            }
            self.row(self.shapes[run[0]].staff, Row::Notes);
            let beat = |s: usize| self.slots[self.shapes[s].slot].beat;
            let mut slurs = Vec::new();
            let mut k = 0;
            while k < run.len() {
                let before = self.slots[self.shapes[run[k]].slot].previous;
                let from_edge = k == 0 && before.is_some_and(|b| b.marks.legato);
                if !from_edge && !beat(run[k]).marks.legato {
                    k += 1;
                    continue;
                }
                let first = k;
                while k + 1 < run.len() && beat(run[k]).marks.legato {
                    k += 1;
                }
                // The last beat's slur goes on if there is a beat for it to go to.
                let last = &self.slots[self.shapes[run[k]].slot];
                let to_edge = last.beat.marks.legato && last.next.is_some();
                slurs.push((first, k, from_edge, to_edge));
                k += 1;
            }
            for (first, last, from_edge, to_edge) in slurs {
                if first < last || from_edge || to_edge {
                    self.legato_slur(staff, x, width, &run[first..=last], (from_edge, to_edge));
                }
            }
        }
    }

    fn other_staves_show_notes(&self, staff: StaffLayout) -> bool {
        let model = &self.cx.layout.model_staves[usize::from(staff.model)];
        model.standard.is_some() || model.tab.is_some()
    }

    /// One slur over `shapes`, which goes on beyond the column's left and right edge if `beyond`
    /// says so.
    fn legato_slur(
        &mut self,
        staff: StaffLayout,
        x: &[f32],
        width: f32,
        shapes: &[usize],
        beyond: (bool, bool),
    ) {
        let tab = staff.kind == StaffKind::Tab;
        let first = &self.slots[self.shapes[shapes[0]].slot];
        // Above, except for a second voice.
        let up = tab || !self.bars[first.bar].multi_voice || first.voice_index == 0;
        let points: Vec<(f32, f32)> = shapes
            .iter()
            .map(|&s| {
                let shape = &self.shapes[s];
                let y = if tab {
                    let frets = self.frets[shape.frets.clone()].iter();
                    frets.map(|f| f.y - 0.6).fold(staff.bottom(), f32::min)
                } else if up {
                    shape.top
                } else {
                    shape.bottom
                };
                let clear = if up { -CLEAR } else { CLEAR };
                (x[self.slots[shape.slot].event], y + clear)
            })
            .collect();
        let role = if tab { color::TAB_NUMBER } else { color::INK };
        let (from, to) = (points[0], points[points.len() - 1]);
        let list = &mut self.display;
        match beyond {
            (false, false) => {
                let height = curves::height_over(from, to, up, points.iter().copied());
                curves::tie(list, from, to, height, up, role);
            }
            // Over the notes between, as far as a slur can be drawn that doesn't know the other
            // bar: its middle, where it is highest, is at the bar line.
            (false, true) => {
                let start = (from.0, outermost(&points, up));
                curves::tie_to_edge(list, start, width, up, role);
            }
            (true, false) => {
                let end = (to.0, outermost(&points, up));
                curves::tie_from_edge(list, end, up, role);
            }
            (true, true) => {
                let bulge = curves::CROSSING_HEIGHT * if up { -1.0 } else { 1.0 };
                let y = outermost(&points, up) + bulge;
                list.line(0.0, y, width, y, curves::TIE_MID, role);
            }
        }
    }
}

/// The highest of the points, or the lowest for a slur below.
fn outermost(points: &[(f32, f32)], up: bool) -> f32 {
    let ys = points.iter().map(|p| p.1);
    if up {
        ys.fold(f32::MAX, f32::min)
    } else {
        ys.fold(f32::MIN, f32::max)
    }
}
