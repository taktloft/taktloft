// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal under the lowest staff of a track (#238): a line from where it goes down
//! to where it comes up, with a notch where it is renewed; or, if the song's style says so, the
//! classic *Ped.* and ✱.
//!
//! The pedal belongs to the track, so the marks of all its staves count. A line that goes on
//! over a bar line runs to the column's edge and on from the next one's.

use model::{Choice, Pedal, add_pedal};
use timing::Rational;

use super::{Builder, EVENT_BEATS, MUSIC};
use crate::display::color;
use crate::glyphs::{GlyphId, Smufl};
use crate::rows::Row;

const LINE: f32 = 0.13;
/// How high the ends and the notch of the line go.
const HOOK: f32 = 1.0;
/// Half the width of the notch.
const NOTCH: f32 = 0.55;
/// The line starts and ends under the left edge of the notes.
const EDGE: f32 = 0.6;
const SIZE: f32 = MUSIC * 0.8;
/// Between two of the classic signs.
const SIGN_GAP: f32 = 0.2;

impl Builder<'_, '_> {
    /// The marks of a track in this column, in order of time.
    fn pedal_marks(&self, track: usize) -> Vec<(Rational, Pedal)> {
        let mut marks = Vec::new();
        for slot in &self.slots {
            if self.cx.layout.model_staves[slot.model].track != track {
                continue;
            }
            let graces = slot.graces.iter().map(|grace| grace.marks.pedal);
            for mark in graces.chain([slot.beat.marks.pedal]).flatten() {
                add_pedal(&mut marks, slot.onset, mark);
            }
        }
        marks
    }

    /// The tracks that show a pedal: whether it is down where the column begins, for
    /// [`crate::Column::pedals`].
    pub(super) fn pedals(&self) -> Vec<(usize, bool)> {
        let layout = self.cx.layout;
        let shown = layout.pedal_lanes();
        shown
            .map(|(_, track, _)| (track, layout.pedal_before(self.cx.score, track, self.index)))
            .collect()
    }

    pub(super) fn draw_pedals(&mut self, x: &[f32], width: f32) {
        let layout = self.cx.layout;
        let classic = self.style().choice(Choice::PedalMarks) == "classic";
        for (staff, track, y) in layout.pedal_lanes() {
            let marks: Vec<(f32, Pedal)> = self
                .pedal_marks(track)
                .into_iter()
                .filter_map(|(at, mark)| {
                    let event = self.events.binary_search(&(at, EVENT_BEATS)).ok()?;
                    Some((x[event], mark))
                })
                .collect();
            self.row(staff, Row::Pedal);
            if classic {
                self.pedal_signs(&marks, y, self.pedal_down(track));
            } else {
                self.pedal_line(&marks, y, self.pedal_down(track), width);
            }
        }
    }

    fn pedal_down(&self, track: usize) -> bool {
        self.cx
            .layout
            .pedal_before(self.cx.score, track, self.index)
    }

    fn pedal_line(&mut self, marks: &[(f32, Pedal)], y: f32, down: bool, width: f32) {
        // Where the part of the line that is being drawn starts.
        let mut from = down.then_some(0.0);
        let mut line = |x1: f32, y1: f32, x2: f32, y2: f32| {
            self.display.line(x1, y1, x2, y2, LINE, color::INK);
        };
        for &(at, mark) in marks {
            match (mark.from(from.is_some()), from) {
                (Some(Pedal::Change), Some(start)) => {
                    line(start, y, at - NOTCH, y);
                    line(at - NOTCH, y, at, y - HOOK);
                    line(at, y - HOOK, at + NOTCH, y);
                    from = Some(at + NOTCH);
                }
                (Some(Pedal::Up), Some(start)) => {
                    let end = (at - EDGE).max(start);
                    line(start, y, end, y);
                    line(end, y + LINE / 2.0, end, y - HOOK);
                    from = None;
                }
                (Some(_), _) => {
                    let start = at - EDGE;
                    line(start, y + LINE / 2.0, start, y - HOOK);
                    from = Some(start);
                }
                (None, _) => {}
            }
        }
        let Some(start) = from else {
            return;
        };
        // A pedal that is never lifted comes up at the end of the song.
        let last = self.index + 1 == self.cx.score.master_bars.len();
        let end = if last { width - EDGE } else { width };
        line(start, y, end, y);
        if last {
            line(end, y + LINE / 2.0, end, y - HOOK);
        }
    }

    fn pedal_signs(&mut self, marks: &[(f32, Pedal)], y: f32, mut down: bool) {
        let sign = GlyphId::from(Smufl::KeyboardPedalPed);
        let star = GlyphId::from(Smufl::KeyboardPedalUp);
        // How far right the signs reach already.
        let mut taken = f32::NEG_INFINITY;
        for &(at, mark) in marks {
            let Some(mark) = mark.from(down) else {
                continue;
            };
            down = mark.is_down();
            let room = taken;
            let mut put = |glyph: GlyphId, x: f32| {
                let left = x - glyph.metrics().bbox[0] * SIZE;
                self.display.glyph(glyph, left, y, SIZE, color::INK);
                taken = x + glyph.width() * SIZE + SIGN_GAP;
            };
            // Marks closer together than the signs are wide move to the right.
            let start = (at - EDGE).max(room);
            match mark {
                Pedal::Down => put(sign, start),
                Pedal::Up => put(star, start),
                Pedal::Change => {
                    // In a quick change the new *Ped.* says enough.
                    let before = start - star.width() * SIZE - SIGN_GAP;
                    if before >= room {
                        put(star, before);
                    }
                    put(sign, start);
                }
            }
        }
    }
}
