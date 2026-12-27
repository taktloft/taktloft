// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hit-testing and cursor data of a column.

use super::graces::GraceShape;
use super::*;

impl<'a> Builder<'a, '_> {
    /// Where a bar's content starts, which is where the cursor of an empty bar sits (#560):
    /// the x of the bar's first beat if any voice has one; else, for a bar that opens the
    /// column, where a first beat would go (after the clef, key and time signature); else,
    /// for a local bar inside the column, after its bar line and time signature.
    fn bar_content_x(&self, index: usize, bar: &ColumnBar, x: &[f32]) -> f32 {
        if let Some(slot) = self.slots.iter().find(|s| s.bar == index && s.first_in_bar) {
            return x[slot.event];
        }
        match self.events.binary_search(&(bar.start, EVENT_BAR_LINE)) {
            Ok(event) if bar.start > self.t0 => {
                x[event] + local_bar_reach(self.style(), bar) + GAP + EMPTY_BAR_HALF_WIDTH
            }
            _ => x[0],
        }
    }

    /// Hit-testing and cursor data: bars, beats and notes of the column.
    pub(super) fn targets(&self, x: &[f32]) -> (Vec<BarTarget>, Vec<BeatTarget>, Vec<NoteTarget>) {
        let layout = self.cx.layout;
        let bars = self
            .bars
            .iter()
            .enumerate()
            .map(|(index, bar)| BarTarget {
                staff: bar.model as u16,
                bar: bar.id,
                local: bar.local,
                full: bar_full(bar),
                start: self.bar_content_x(index, bar, x),
            })
            .collect();
        let mut beats = Vec::with_capacity(self.slots.len());
        let mut notes = Vec::new();
        // Shapes of each slot (one or two drawn staves).
        let mut shapes_of: Vec<Vec<usize>> = vec![Vec::new(); self.slots.len()];
        for (s, shape) in self.shapes.iter().enumerate() {
            shapes_of[shape.slot].push(s);
        }
        for (slot_index, slot) in self.slots.iter().enumerate() {
            let center = x[slot.event];
            let mut x0 = center;
            let mut x1 = center;
            let mut standard_heads = 0..0;
            let mut standard_top = 0.0;
            let mut tab_staff = None;
            for &s in &shapes_of[slot_index] {
                let shape = &self.shapes[s];
                x0 = x0.min(center + shape.left);
                x1 = x1.max(center + shape.right);
                let staff = layout.staves[shape.staff];
                match staff.kind {
                    StaffKind::Tab => tab_staff = Some(staff),
                    // The slashes count when they stand alone.
                    StaffKind::Slash
                        if layout.model_staves[slot.model].on_lines() != Some(shape.staff) => {}
                    _ => {
                        standard_heads = shape.heads.clone();
                        standard_top = staff.top;
                    }
                }
            }
            let first_note = notes.len() as u32;
            for (n, note) in slot.beat.notes.iter().enumerate() {
                let heads = &self.heads[standard_heads.clone()];
                let y_standard = heads
                    .iter()
                    // A slash is all notes of its beat.
                    .find(|h| usize::from(h.note) == n || slash::is_slash(h))
                    .map_or(f32::NAN, |h| standard_top + h.position as f32 * 0.5);
                let (string, fret, y_tab) = match (note.pitch, tab_staff) {
                    (NotePitch::Fretted { string, fret }, Some(staff)) => {
                        let lines = i32::from(staff.lines);
                        let line = lines - 1 - i32::from(string).min(lines - 1);
                        (string, fret, staff.top + line as f32 * staff.line_spacing)
                    }
                    (NotePitch::Fretted { string, fret }, None) => (string, fret, f32::NAN),
                    _ => (255, 255, f32::NAN),
                };
                notes.push(NoteTarget {
                    note: note.id,
                    string,
                    fret,
                    y_standard,
                    y_tab,
                });
            }
            beats.push(BeatTarget {
                beat: slot.beat.id,
                staff: slot.model as u16,
                voice: slot.voice,
                rest: slot.beat.is_rest(),
                bar: slot.bar as u16,
                x: center,
                x0,
                x1,
                first_note,
                note_count: slot.beat.notes.len() as u16,
            });
        }
        self.grace_targets(x, &mut beats, &mut notes);
        (bars, beats, notes)
    }

    /// The grace beats, which are clicked and edited as any beat (#797).
    fn grace_targets(&self, x: &[f32], beats: &mut Vec<BeatTarget>, notes: &mut Vec<NoteTarget>) {
        let staves = &self.cx.layout.staves;
        // The shapes of one beat, on one or two drawn staves, are next to each other.
        let same = |a: &GraceShape, b: &GraceShape| std::ptr::eq(a.beat, b.beat);
        for shapes in self.grace_shapes.chunk_by(same) {
            let shape = &shapes[0];
            let center = x[shape.event] + shape.x;
            let reach = |of: fn(&GraceShape) -> f32| shapes.iter().map(of).fold(0.0, f32::max);
            let first_note = notes.len() as u32;
            for (n, note) in shape.beat.notes.iter().enumerate() {
                let y = |tab: bool| {
                    let on = |s: &&GraceShape| (staves[s.staff].kind == StaffKind::Tab) == tab;
                    let drawn = shapes.iter().find(on)?;
                    let note = drawn.notes.iter().find(|g| usize::from(g.note) == n)?;
                    Some(note.y)
                };
                let (string, fret) = match note.pitch {
                    NotePitch::Fretted { string, fret } => (string, fret),
                    _ => (255, 255),
                };
                notes.push(NoteTarget {
                    note: note.id,
                    string,
                    fret,
                    y_standard: y(false).unwrap_or(f32::NAN),
                    y_tab: y(true).unwrap_or(f32::NAN),
                });
            }
            beats.push(BeatTarget {
                beat: shape.beat.id,
                staff: shape.model as u16,
                voice: shape.voice,
                rest: shape.beat.is_rest(),
                bar: shape.bar as u16,
                x: center,
                x0: center - reach(|s| s.left),
                x1: center + reach(|s| s.right),
                first_note,
                note_count: shape.beat.notes.len() as u16,
            });
        }
    }
}
