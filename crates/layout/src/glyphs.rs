// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Glyphs: their numbers, their metrics and the atlas the UI draws them from.
//!
//! The atlas and the metrics are made by `build.rs` from the fonts in `fonts/`. Lengths here
//! are in em, y upwards, as in the fonts. Bravura's em is four staff spaces (SMuFL), so a
//! music glyph drawn at its standard size has `size` 4.0 in a [`crate::display::GlyphItem`].

include!("glyph_list.rs");

/// Metrics of one glyph, in em, y upwards.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GlyphMetrics {
    /// How far the pen moves after the glyph (text).
    pub advance: f32,
    /// Outline bounds: left, bottom, right, top. All zero for a glyph without an outline.
    pub bbox: [f32; 4],
    /// The rectangle the glyph's atlas cell covers, around the origin: left, bottom, right,
    /// top. Larger than `bbox` by the cell's padding.
    pub plane: [f32; 4],
    /// The cell in the atlas, in pixels: x, y (top row first), width, height.
    pub atlas: [u32; 4],
}

/// One step of a glyph's outline. Points are font units ([`OUTLINE_UNITS_PER_EM`]), y
/// upwards. An outline is filled with the non-zero winding rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathCommand {
    Move([i16; 2]),
    Line([i16; 2]),
    /// Control point, end point.
    Quad([i16; 2], [i16; 2]),
    /// Two control points, end point.
    Cubic([i16; 2], [i16; 2], [i16; 2]),
    Close,
}

/// Font units per em in both fonts (`build.rs` checks it).
pub const OUTLINE_UNITS_PER_EM: u16 = 1000;

include!(concat!(env!("OUT_DIR"), "/glyph_table.rs"));

/// The atlas: [`ATLAS_WIDTH`] × [`ATLAS_HEIGHT`] RGB pixels, top row first. Each glyph's
/// cell holds a multi-channel signed distance field with a range of [`DISTANCE_RANGE`]
/// pixels.
pub static ATLAS_RGB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/atlas.rgb"));

/// A glyph's number in the atlas.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GlyphId(pub u16);

impl From<Smufl> for GlyphId {
    fn from(glyph: Smufl) -> GlyphId {
        GlyphId(glyph as u16)
    }
}

impl GlyphId {
    pub fn metrics(self) -> &'static GlyphMetrics {
        &GLYPH_METRICS[usize::from(self.0)]
    }

    /// The glyph's shape; empty for a space.
    pub fn outline(self) -> &'static [PathCommand] {
        GLYPH_OUTLINES[usize::from(self.0)]
    }

    /// A name for the glyph that is a valid XML ID: a music symbol's SMuFL name, or `u` and
    /// the code point of a character.
    pub fn name(self) -> String {
        if let Some((_, name, _)) = SMUFL_GLYPHS.get(usize::from(self.0)) {
            return (*name).to_string();
        }
        let mut index = u32::from(self.0) - SMUFL_GLYPHS.len() as u32;
        for &(first, last) in TEXT_RANGES {
            if index <= last - first {
                return format!("u{:04x}", first + index);
            }
            index -= last - first + 1;
        }
        format!("glyph{}", self.0)
    }

    /// Width of the outline in em.
    pub fn width(self) -> f32 {
        let bbox = self.metrics().bbox;
        bbox[2] - bbox[0]
    }
}

/// The glyph of a text character. Characters outside the atlas are drawn as `?`.
pub fn text_glyph(character: char) -> GlyphId {
    let code = u32::from(character);
    let mut index = SMUFL_GLYPHS.len() as u32;
    for &(first, last) in TEXT_RANGES {
        if (first..=last).contains(&code) {
            return GlyphId((index + code - first) as u16);
        }
        index += last - first + 1;
    }
    text_glyph('?')
}

/// Width of a line of text in em, from the advances (no kerning).
pub fn text_width(text: &str) -> f32 {
    text.chars().map(|c| text_glyph(c).metrics().advance).sum()
}

/// The glyph of a time signature digit.
pub fn time_signature_digit(digit: u32) -> GlyphId {
    GlyphId(Smufl::TimeSig0 as u16 + digit.min(9) as u16)
}

/// The glyph of a tuplet digit.
pub fn tuplet_digit(digit: u32) -> GlyphId {
    GlyphId(Smufl::Tuplet0 as u16 + digit.min(9) as u16)
}

/// Everything the UI needs to draw glyphs, in one message: a header, the cell and plane of
/// every glyph, and the atlas pixels. Format (little-endian):
///
/// ```text
/// "TKLA"  u32 version (1)  u32 width  u32 height  f32 distance range  u32 glyph count
/// glyph count × [f32 atlas x, y, width, height (pixels); f32 plane left, bottom, right, top (em)]
/// width × height × 3 bytes RGB, top row first
/// ```
pub fn atlas_package() -> Vec<u8> {
    let mut out = Vec::with_capacity(24 + GLYPH_METRICS.len() * 32 + ATLAS_RGB.len());
    out.extend_from_slice(b"TKLA");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&ATLAS_WIDTH.to_le_bytes());
    out.extend_from_slice(&ATLAS_HEIGHT.to_le_bytes());
    out.extend_from_slice(&DISTANCE_RANGE.to_le_bytes());
    out.extend_from_slice(&(GLYPH_METRICS.len() as u32).to_le_bytes());
    for glyph in &GLYPH_METRICS {
        for value in glyph.atlas {
            out.extend_from_slice(&(value as f32).to_le_bytes());
        }
        for value in glyph.plane {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out.extend_from_slice(ATLAS_RGB);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smufl_glyphs_are_numbered_in_order() {
        for (index, (glyph, name, _)) in SMUFL_GLYPHS.iter().enumerate() {
            assert_eq!(*glyph as usize, index, "{name}");
        }
    }

    #[test]
    fn metrics_match_the_smufl_metadata() {
        // Bounding boxes from Bravura's metadata (bravura_metadata.json 1.482), in staff
        // spaces; the em is four of them.
        let black = GlyphId::from(Smufl::NoteheadBlack).metrics().bbox;
        assert!((black[2] * 4.0 - 1.18).abs() < 0.01, "{black:?}");
        assert!((black[3] * 4.0 - 0.5).abs() < 0.01, "{black:?}");
        let clef = GlyphId::from(Smufl::GClef).metrics().bbox;
        assert!((clef[1] * 4.0 + 2.632).abs() < 0.01, "{clef:?}");
        assert!((clef[3] * 4.0 - 4.392).abs() < 0.01, "{clef:?}");
    }

    #[test]
    fn metronome_marks_are_in_the_font() {
        // A code point Bravura doesn't have would give an empty outline.
        for glyph in [
            Smufl::MetNoteWhole,
            Smufl::MetNoteHalfUp,
            Smufl::MetNoteQuarterUp,
            Smufl::MetNote8thUp,
            Smufl::MetNote16thUp,
            Smufl::MetAugmentationDot,
        ] {
            assert!(GlyphId::from(glyph).width() > 0.0, "{glyph:?}");
        }
        // Notes with a stem are taller than wide; the dot is small.
        let quarter = GlyphId::from(Smufl::MetNoteQuarterUp).metrics().bbox;
        assert!(quarter[3] - quarter[1] > 2.0 * (quarter[2] - quarter[0]));
        assert!(GlyphId::from(Smufl::MetAugmentationDot).width() < 0.2);
    }

    #[test]
    fn text_glyphs() {
        assert_eq!(text_glyph(' '), GlyphId(SMUFL_GLYPHS.len() as u16));
        assert!(text_glyph('7').metrics().advance > 0.4);
        assert_eq!(
            text_glyph('ä').metrics().advance,
            text_glyph('a').metrics().advance
        );
        assert_eq!(text_glyph('♩'), text_glyph('?'));
        assert!(text_width("12") > text_width("1"));
    }

    #[test]
    fn every_glyph_with_an_outline_has_a_cell_inside_the_atlas() {
        for (index, glyph) in GLYPH_METRICS.iter().enumerate() {
            let [x, y, width, height] = glyph.atlas;
            if glyph.bbox == [0.0; 4] {
                continue;
            }
            assert!(width > 0 && height > 0, "glyph {index}");
            assert!(
                x + width <= ATLAS_WIDTH && y + height <= ATLAS_HEIGHT,
                "glyph {index}"
            );
        }
        assert_eq!(ATLAS_RGB.len(), (ATLAS_WIDTH * ATLAS_HEIGHT * 3) as usize);
    }
}
