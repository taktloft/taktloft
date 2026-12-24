// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A drawn score as SVG: a [`Canvas`] for [`crate::drawing`]. The golden rendering tests (#169,
//! `crates/engine/tests/golden.rs`) compare its output with committed files.
//!
//! The text depends on the drawing alone (no dates, no random IDs), has one shape per line
//! and rounds to hundredths of a staff space, so that a diff shows what moved. Glyphs are
//! outlines, each defined once, so a viewer needs no fonts. The unit is a staff space.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::display::{GlyphItem, QuadItem, color};
use crate::drawing::Canvas;
use crate::glyphs::{GlyphId, OUTLINE_UNITS_PER_EM, PathCommand};

/// The colour of every role ([`color`]), by its number.
pub type Palette = [&'static str; 11];

/// The UI's light theme (`LIGHT` in `ui/src/renderer.ts`).
pub const LIGHT: Palette = [
    "#1b1b1f", "#9a9aa2", "#55555c", "#1b1b1f", "#45454c", "#b4472f", "#1f5fae", "#ffffff",
    "#8a8a92", "#d0312d", "#7a5ab8",
];

/// Black on paper, for print, PDF and their preview: the music as printed music has it, with
/// the colours only where they mean something (sections, bar numbers, overfull bars).
pub const PAPER: Palette = [
    "#000000", "#000000", "#000000", "#000000", "#000000", "#b4472f", "#1f5fae", "#ffffff",
    "#6e6e76", "#d0312d", "#7a5ab8",
];

/// Collects the shapes; [`Svg::finish`] makes the file.
pub struct Svg {
    palette: Palette,
    shapes: String,
    glyphs: BTreeSet<u16>,
}

impl Svg {
    pub fn new(palette: Palette) -> Svg {
        Svg {
            palette,
            shapes: String::new(),
            glyphs: BTreeSet::new(),
        }
    }

    /// The whole file, `width` × `height` staff spaces.
    pub fn finish(self, width: f32, height: f32) -> String {
        let (w, h) = (number(width), number(height));
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" \
             width=\"{}\" height=\"{}\">\n<style>",
            // 10 pixels per staff space: easy to read on a screen.
            number(width * 10.0),
            number(height * 10.0)
        );
        for (role, value) in self.palette.iter().enumerate() {
            let _ = write!(out, ".c{role}{{fill:{value}}}");
        }
        out.push_str("</style>\n<defs>\n");
        for &glyph in &self.glyphs {
            let glyph = GlyphId(glyph);
            let _ = writeln!(
                out,
                "<path id=\"{}\" d=\"{}\"/>",
                glyph.name(),
                path(glyph.outline())
            );
        }
        let _ = writeln!(
            out,
            "</defs>\n<path class=\"c{}\" d=\"M0 0H{w}V{h}H0Z\"/>",
            color::BACKGROUND
        );
        out.push_str(&self.shapes);
        out.push_str("</svg>\n");
        out
    }
}

impl Canvas for Svg {
    fn quad(&mut self, quad: &QuadItem) {
        let [a, b, c, d] = quad.corners().map(|p| p.map(number));
        // Upright shapes, nearly all of them, are shorter with H and V.
        let shape = if a[1] == b[1] && b[0] == c[0] && c[1] == d[1] && d[0] == a[0] {
            format!("M{} {}H{}V{}H{}Z", a[0], a[1], c[0], c[1], a[0])
        } else {
            format!(
                "M{} {}L{} {}L{} {}L{} {}Z",
                a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1]
            )
        };
        let _ = writeln!(
            self.shapes,
            "<path class=\"c{}\" d=\"{shape}\"/>",
            quad.color
        );
    }

    fn glyph(&mut self, glyph: &GlyphItem) {
        // A space.
        if glyph.glyph.outline().is_empty() {
            return;
        }
        self.glyphs.insert(glyph.glyph.0);
        let scale = glyph.size / f32::from(OUTLINE_UNITS_PER_EM);
        let _ = writeln!(
            self.shapes,
            "<use class=\"c{}\" href=\"#{}\" transform=\"matrix({scale:.5} 0 0 -{scale:.5} {} {})\"/>",
            glyph.color,
            glyph.glyph.name(),
            number(glyph.x),
            number(glyph.y)
        );
    }
}

fn path(outline: &[PathCommand]) -> String {
    let mut out = String::new();
    for command in outline {
        let _ = match command {
            PathCommand::Move([x, y]) => write!(out, "M{x} {y}"),
            PathCommand::Line([x, y]) => write!(out, "L{x} {y}"),
            PathCommand::Quad([a, b], [x, y]) => write!(out, "Q{a} {b} {x} {y}"),
            PathCommand::Cubic([a, b], [c, d], [x, y]) => {
                write!(out, "C{a} {b} {c} {d} {x} {y}")
            }
            PathCommand::Close => write!(out, "Z"),
        };
    }
    out
}

/// Hundredths, without trailing zeros and without "-0".
fn number(value: f32) -> String {
    let hundredths = (f64::from(value) * 100.0).round() as i64;
    let (sign, size) = (if hundredths < 0 { "-" } else { "" }, hundredths.abs());
    let (whole, part) = (size / 100, size % 100);
    match part {
        0 => format!("{sign}{whole}"),
        _ if part % 10 == 0 => format!("{sign}{whole}.{}", part / 10),
        _ => format!("{sign}{whole}.{part:02}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::DisplayList;
    use crate::glyphs::{Smufl, text_glyph};

    #[test]
    fn numbers_are_short() {
        for (value, text) in [
            (0.0, "0"),
            (-0.001, "0"),
            (1.5, "1.5"),
            (-2.25, "-2.25"),
            (3.049, "3.05"),
            (100.0, "100"),
        ] {
            assert_eq!(number(value), text);
        }
    }

    #[test]
    fn corners_follow_the_kind_of_the_quad() {
        let mut list = DisplayList::default();
        list.line(0.0, 0.0, 0.0, 4.0, 1.0, color::INK);
        list.beam(0.0, 0.0, 4.0, 2.0, 1.0, color::INK);
        list.rect(1.0, 2.0, 3.0, 4.0, color::INK);
        let corners: Vec<_> = list.quads.iter().map(QuadItem::corners).collect();
        assert_eq!(
            corners[0],
            [[0.5, 0.0], [0.5, 4.0], [-0.5, 4.0], [-0.5, 0.0]]
        );
        assert_eq!(
            corners[1],
            [[0.0, -0.5], [4.0, 1.5], [4.0, 2.5], [0.0, 0.5]]
        );
        assert_eq!(corners[2], [[1.0, 2.0], [3.0, 2.0], [3.0, 4.0], [1.0, 4.0]]);
    }

    #[test]
    fn a_glyph_is_defined_once_and_a_space_is_not_drawn() {
        let mut list = DisplayList::default();
        list.glyph(Smufl::NoteheadBlack, 1.0, 2.0, 4.0, color::INK);
        list.glyph(Smufl::NoteheadBlack, 3.0, 2.0, 4.0, color::INK);
        list.text("a b", 0.0, 9.0, 2.0, color::SECTION);
        let mut svg = Svg::new(LIGHT);
        list.glyphs.iter().for_each(|g| svg.glyph(g));
        let text = svg.finish(10.0, 10.0);
        assert_eq!(text.matches("id=\"noteheadBlack\"").count(), 1);
        assert_eq!(text.matches("href=\"#noteheadBlack\"").count(), 2);
        assert_eq!(text.matches("<use").count(), 4);
        assert!(text.contains("matrix(0.00400 0 0 -0.00400 3 2)"));
        assert_eq!(text_glyph('a').name(), "u0061");
    }
}
