// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Display lists: what the UI draws, and what it needs to find the element under the mouse
//! or the cursor (plan §11, step 6).
//!
//! Two kinds of items, each one GPU instance: a **glyph** (a music symbol or a text
//! character from the atlas) and a **quad** (a line, a beam or a rectangle). Coordinates are
//! staff spaces, y downwards; x is relative to the column's left edge, y to the top of the
//! system. Colours are roles ([`color`]): the UI maps them to the light or dark theme, so
//! switching themes needs no new layout.
//!
//! The binary form (`encode_*`) is what the UI copies into GPU buffers as it is, without
//! touching single items: little-endian, every item a fixed number of bytes.

use std::collections::BTreeSet;
use std::ops::Range;

use model::Id;

use crate::glyphs::{GlyphId, in_text};

/// Colour roles. The UI owns the colours.
pub mod color {
    /// Notes, stems, beams, clefs, rests: the music itself.
    pub const INK: u8 = 0;
    pub const STAFF_LINE: u8 = 1;
    pub const BAR_LINE: u8 = 2;
    pub const TAB_NUMBER: u8 = 3;
    /// Rhythm stems and beams under a tab staff.
    pub const TAB_RHYTHM: u8 = 4;
    pub const BAR_NUMBER: u8 = 5;
    pub const SECTION: u8 = 6;
    /// The page colour: drawn behind tab numbers to cut the string lines.
    pub const BACKGROUND: u8 = 7;
    /// Ghost notes and tied notes in tab.
    pub const SECONDARY: u8 = 8;
    /// Overfull bars (plan §9, rule 4).
    pub const ERROR: u8 = 9;
    /// Bar lines of a meter region (polymeter), which don't coincide with master bar lines.
    pub const REGION_BAR_LINE: u8 = 10;
}

/// How a quad's corners follow from its two points.
pub mod quad_kind {
    /// A line from (x1, y1) to (x2, y2); `thickness` across it.
    pub const LINE: u8 = 0;
    /// A beam: the centre line from (x1, y1) to (x2, y2), `thickness` measured vertically,
    /// so the ends are vertical like the stems they meet.
    pub const BEAM: u8 = 1;
    /// A rectangle with corners (x1, y1) and (x2, y2).
    pub const RECT: u8 = 2;
}

/// One glyph. `x`, `y` is the glyph's origin (on the baseline); `size` is the em in staff
/// spaces: 4.0 for music symbols at their standard size.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GlyphItem {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub glyph: GlyphId,
    pub color: u8,
    /// The voice it belongs to, from 1 on (0: to none). The UI greys the voices that aren't
    /// being written (#792); print and PDF ignore it.
    pub voice: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct QuadItem {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub thickness: f32,
    pub color: u8,
    pub kind: u8,
    /// As for [`GlyphItem::voice`].
    pub voice: u8,
}

/// Bytes per encoded item.
pub const GLYPH_ITEM_BYTES: usize = 16;
pub const QUAD_ITEM_BYTES: usize = 24;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayList {
    pub glyphs: Vec<GlyphItem>,
    /// Drawn before the glyphs, in this order.
    pub quads: Vec<QuadItem>,
    /// The characters of its texts that no font has: `?` is drawn for them.
    pub missing: BTreeSet<char>,
    /// The voice of what is added next ([`GlyphItem::voice`]).
    pub voice: u8,
}

impl DisplayList {
    pub fn glyph(&mut self, glyph: impl Into<GlyphId>, x: f32, y: f32, size: f32, color: u8) {
        self.glyphs.push(GlyphItem {
            x,
            y,
            size,
            glyph: glyph.into(),
            color,
            voice: self.voice,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn quad(&mut self, kind: u8, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, color: u8) {
        self.quads.push(QuadItem {
            x1,
            y1,
            x2,
            y2,
            thickness,
            color,
            kind,
            voice: self.voice,
        });
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, color: u8) {
        self.quad(quad_kind::LINE, x1, y1, x2, y2, thickness, color);
    }

    pub fn beam(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, color: u8) {
        self.quad(quad_kind::BEAM, x1, y1, x2, y2, thickness, color);
    }

    pub fn rect(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: u8) {
        self.quad(quad_kind::RECT, x1, y1, x2, y2, 0.0, color);
    }

    /// A line of text starting at `x` on the baseline `y`; returns its width.
    pub fn text(&mut self, text: &str, x: f32, y: f32, size: f32, color: u8) -> f32 {
        let mut pen = x;
        for character in text.chars() {
            let drawn = in_text(character);
            let (left, up) = (drawn.left * size, drawn.up * size);
            self.glyph(drawn.glyph, pen + left, y - up, size * drawn.size, color);
            pen += drawn.advance * size;
            if !drawn.known {
                self.missing.insert(character);
            }
        }
        pen - x
    }

    /// Moves the glyphs and quads in these index ranges right by `dx`.
    pub fn shift(&mut self, glyphs: Range<usize>, quads: Range<usize>, dx: f32) {
        for item in &mut self.glyphs[glyphs] {
            item.x += dx;
        }
        for item in &mut self.quads[quads] {
            item.x1 += dx;
            item.x2 += dx;
        }
    }

    /// Adds the items of `other`, moved by `at`.
    pub fn append_at(&mut self, other: &DisplayList, at: [f32; 2]) {
        self.missing.extend(&other.missing);
        let glyphs = other.glyphs.iter().map(|item| GlyphItem {
            x: item.x + at[0],
            y: item.y + at[1],
            ..*item
        });
        self.glyphs.extend(glyphs);
        let quads = other.quads.iter().map(|item| QuadItem {
            x1: item.x1 + at[0],
            y1: item.y1 + at[1],
            x2: item.x2 + at[0],
            y2: item.y2 + at[1],
            ..*item
        });
        self.quads.extend(quads);
    }

    /// Makes the glyphs and quads from these indices on `factor` times as large, seen from
    /// the point `at`, which stays where it is.
    pub fn scale_from(&mut self, glyphs: usize, quads: usize, at: [f32; 2], factor: f32) {
        let x = |v: f32| at[0] + (v - at[0]) * factor;
        let y = |v: f32| at[1] + (v - at[1]) * factor;
        for item in &mut self.glyphs[glyphs..] {
            (item.x, item.y, item.size) = (x(item.x), y(item.y), item.size * factor);
        }
        for item in &mut self.quads[quads..] {
            (item.x1, item.x2) = (x(item.x1), x(item.x2));
            (item.y1, item.y2) = (y(item.y1), y(item.y2));
            item.thickness *= factor;
        }
    }

    /// `f32 x, y, size; u16 glyph; u8 color; u8 voice` per glyph.
    pub fn encode_glyphs(&self, out: &mut Vec<u8>) {
        out.reserve(self.glyphs.len() * GLYPH_ITEM_BYTES);
        for item in &self.glyphs {
            out.extend_from_slice(&item.x.to_le_bytes());
            out.extend_from_slice(&item.y.to_le_bytes());
            out.extend_from_slice(&item.size.to_le_bytes());
            out.extend_from_slice(&item.glyph.0.to_le_bytes());
            out.push(item.color);
            out.push(item.voice);
        }
    }

    /// `f32 x1, y1, x2, y2, thickness; u8 color; u8 kind; u8 voice; u8 0` per quad.
    pub fn encode_quads(&self, out: &mut Vec<u8>) {
        out.reserve(self.quads.len() * QUAD_ITEM_BYTES);
        for item in &self.quads {
            for value in [item.x1, item.y1, item.x2, item.y2, item.thickness] {
                out.extend_from_slice(&value.to_le_bytes());
            }
            out.push(item.color);
            out.push(item.kind);
            out.extend_from_slice(&[item.voice, 0]);
        }
    }
}

/// A bar of one staff that appears in a column: a master bar, or a local bar of a meter
/// region. Edits name the bar by `id`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BarTarget {
    /// Index of the staff in [`crate::Layout::staves`]' model staff numbering (see
    /// [`crate::ModelStaff`]).
    pub staff: u16,
    pub bar: Id,
    /// The bar is a local bar of a meter region.
    pub local: bool,
    /// Bit `k` is set when voice `k` fills the bar: its beats add up to the bar's length or
    /// more. Moving to the next beat past the last one of a full bar leaves the bar.
    pub full: u8,
    /// Where the bar's content starts, in the column: after the clef, key and time signature
    /// of a column that has them. An empty bar's cursor sits here.
    pub start: f32,
}

/// A beat of one staff, for hit-testing and the cursor. A beat shown on two staves (standard
/// notation and tab) is one target.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BeatTarget {
    pub beat: Id,
    pub staff: u16,
    pub voice: u8,
    pub rest: bool,
    /// Index into the column's bars.
    pub bar: u16,
    /// Where the beat is: its centre and the extent of what is drawn for it.
    pub x: f32,
    pub x0: f32,
    pub x1: f32,
    /// The beat's notes: `first_note .. first_note + note_count` in the column's notes.
    pub first_note: u32,
    pub note_count: u16,
}

/// A free text above a staff, for a click on it and the field that edits it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TextTarget {
    pub beat: Id,
    pub staff: u16,
    /// Left and right edge, and the baseline.
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct NoteTarget {
    pub note: Id,
    /// String (0 = lowest) and fret, for fretted instruments; 255 otherwise.
    pub string: u8,
    pub fret: u8,
    /// Where the note is drawn in standard notation and in tab; NaN where it isn't.
    pub y_standard: f32,
    pub y_tab: f32,
}

/// Equal places are equal, also where the note isn't drawn (NaN): or no column with drums would
/// ever count as unchanged.
impl PartialEq for NoteTarget {
    fn eq(&self, other: &NoteTarget) -> bool {
        let key = |n: &NoteTarget| {
            (
                n.note,
                n.string,
                n.fret,
                n.y_standard.to_bits(),
                n.y_tab.to_bits(),
            )
        };
        key(self) == key(other)
    }
}

pub const BAR_TARGET_BYTES: usize = 20;
pub const BEAT_TARGET_BYTES: usize = 36;
pub const NOTE_TARGET_BYTES: usize = 24;

fn encode_id(id: Id, out: &mut Vec<u8>) {
    out.extend_from_slice(&(id.origin as u32).to_le_bytes());
    out.extend_from_slice(&((id.origin >> 32) as u32).to_le_bytes());
    out.extend_from_slice(&id.counter.to_le_bytes());
}

/// `u16 staff; u16 flags (bit 0 = local bar, bits 1–4 = voice 0–3 is full); id; f32 start` per
/// bar. An ID is `u32 origin low, u32 origin high, u32 counter`.
pub fn encode_bars(bars: &[BarTarget], out: &mut Vec<u8>) {
    for bar in bars {
        out.extend_from_slice(&bar.staff.to_le_bytes());
        let flags = u16::from(bar.local) | u16::from(bar.full & 15) << 1;
        out.extend_from_slice(&flags.to_le_bytes());
        encode_id(bar.bar, out);
        out.extend_from_slice(&bar.start.to_le_bytes());
    }
}

/// `id; u16 staff; u8 voice; u8 flags (1 = rest); u16 bar; u16 note count; u32 first note;
/// f32 x, x0, x1` per beat.
pub fn encode_beats(beats: &[BeatTarget], out: &mut Vec<u8>) {
    for beat in beats {
        encode_id(beat.beat, out);
        out.extend_from_slice(&beat.staff.to_le_bytes());
        out.push(beat.voice);
        out.push(u8::from(beat.rest));
        out.extend_from_slice(&beat.bar.to_le_bytes());
        out.extend_from_slice(&beat.note_count.to_le_bytes());
        out.extend_from_slice(&beat.first_note.to_le_bytes());
        for value in [beat.x, beat.x0, beat.x1] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// `id; u8 string; u8 fret; u16 0; f32 y standard, y tab` per note.
pub fn encode_notes(notes: &[NoteTarget], out: &mut Vec<u8>) {
    for note in notes {
        encode_id(note.note, out);
        out.push(note.string);
        out.push(note.fret);
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&note.y_standard.to_le_bytes());
        out.extend_from_slice(&note.y_tab.to_le_bytes());
    }
}

/// `id; u16 staff; u16 0; f32 x0, x1, y` per text.
pub fn encode_texts(texts: &[TextTarget], out: &mut Vec<u8>) {
    for text in texts {
        encode_id(text.beat, out);
        out.extend_from_slice(&text.staff.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        for value in [text.x0, text.x1, text.y] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoded_sizes_match_the_constants() {
        let mut list = DisplayList::default();
        list.glyph(GlyphId(3), 1.0, 2.0, 4.0, color::INK);
        list.line(0.0, 0.0, 1.0, 1.0, 0.1, color::INK);
        let mut out = Vec::new();
        list.encode_glyphs(&mut out);
        assert_eq!(out.len(), GLYPH_ITEM_BYTES);
        out.clear();
        list.encode_quads(&mut out);
        assert_eq!(out.len(), QUAD_ITEM_BYTES);

        let id = Id {
            origin: 0x1234_5678_9abc_def0,
            counter: 7,
        };
        out.clear();
        encode_bars(
            &[BarTarget {
                staff: 1,
                bar: id,
                local: true,
                full: 0b101,
                start: 2.5,
            }],
            &mut out,
        );
        assert_eq!(out.len(), BAR_TARGET_BYTES);
        assert_eq!(&out[2..4], &(1u16 | 0b101 << 1).to_le_bytes());
        assert_eq!(&out[4..8], &0x9abc_def0u32.to_le_bytes());
        assert_eq!(&out[8..12], &0x1234_5678u32.to_le_bytes());
        assert_eq!(&out[16..20], &2.5f32.to_le_bytes());
        out.clear();
        encode_beats(
            &[BeatTarget {
                beat: id,
                staff: 0,
                voice: 0,
                rest: false,
                bar: 0,
                x: 0.0,
                x0: 0.0,
                x1: 0.0,
                first_note: 0,
                note_count: 0,
            }],
            &mut out,
        );
        assert_eq!(out.len(), BEAT_TARGET_BYTES);
        out.clear();
        encode_notes(
            &[NoteTarget {
                note: id,
                string: 1,
                fret: 2,
                y_standard: f32::NAN,
                y_tab: 3.0,
            }],
            &mut out,
        );
        assert_eq!(out.len(), NOTE_TARGET_BYTES);
    }

    #[test]
    fn text_advances_the_pen() {
        let mut list = DisplayList::default();
        let width = list.text("12", 0.0, 0.0, 2.0, color::TAB_NUMBER);
        assert_eq!(list.glyphs.len(), 2);
        assert!(width > 0.0);
        assert!(list.glyphs[1].x > list.glyphs[0].x);
    }
}
