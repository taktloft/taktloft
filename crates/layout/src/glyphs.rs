// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Glyphs: their numbers, their metrics and the atlas the UI draws them from.
//!
//! The atlas and the metrics are made by `build.rs` from the fonts in `fonts/`. Lengths here
//! are in em, y upwards, as in the fonts. Bravura's em is four staff spaces (SMuFL), so a
//! music glyph drawn at its standard size has `size` 4.0 in a [`crate::display::GlyphItem`].

use std::cell::Cell;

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

/// Font units per em in every font (`build.rs` checks it).
pub const OUTLINE_UNITS_PER_EM: u16 = 1000;

include!(concat!(env!("OUT_DIR"), "/glyph_table.rs"));

/// The atlas: [`ATLAS_WIDTH`] × [`ATLAS_HEIGHT`] RGB pixels, top row first. Each glyph's
/// cell holds a multi-channel signed distance field with a range of [`DISTANCE_RANGE`]
/// pixels.
pub static ATLAS_RGB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/atlas.rgb"));

/// The font files the glyphs come from, to embed in a file that is drawn with them: Bravura,
/// then the text fonts. All three are under the SIL Open Font License, which allows that.
pub static FONT_FILES: [&[u8]; 1 + TEXT_FACES as usize] = [
    include_bytes!("../fonts/Bravura.otf"),
    include_bytes!("../fonts/NotoSans-SemiBold.ttf"),
    include_bytes!("../fonts/NotoSerif-SemiBold.ttf"),
];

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

    /// The font the glyph is from (its place in [`FONT_FILES`]) and its number in there.
    pub fn in_font(self) -> (usize, u16) {
        let font = match usize::from(self.0).checked_sub(SMUFL_GLYPHS.len()) {
            None => 0,
            Some(index) => 1 + index / face_glyphs() as usize,
        };
        (font, FONT_GLYPHS[usize::from(self.0)])
    }

    /// The character the glyph is drawn for: a text character (also for ♯, ♭ and ♮), or the
    /// code point SMuFL gives the music symbol.
    pub fn character(self) -> char {
        if let Some((sign, _)) = TEXT_SMUFL.iter().find(|(_, g)| GlyphId::from(*g) == self) {
            return *sign;
        }
        if let Some((_, _, code)) = SMUFL_GLYPHS.get(usize::from(self.0)) {
            return char::from_u32(*code).unwrap_or('?');
        }
        let mut index = (u32::from(self.0) - SMUFL_GLYPHS.len() as u32) % face_glyphs();
        for &(first, last) in TEXT_RANGES {
            if index <= last - first {
                return char::from_u32(first + index).unwrap_or('?');
            }
            index -= last - first + 1;
        }
        '?'
    }

    /// A name for the glyph that is a valid XML ID: a music symbol's SMuFL name, or `u` and
    /// the code point of a character (`serif` and the code point in Noto Serif).
    pub fn name(self) -> String {
        if let Some((_, name, _)) = SMUFL_GLYPHS.get(usize::from(self.0)) {
            return (*name).to_string();
        }
        let index = u32::from(self.0) - SMUFL_GLYPHS.len() as u32;
        let face = if index < face_glyphs() { "u" } else { "serif" };
        format!("{face}{:04x}", u32::from(self.character()))
    }

    /// Width of the outline in em.
    pub fn width(self) -> f32 {
        let bbox = self.metrics().bbox;
        bbox[2] - bbox[0]
    }
}

/// How many glyphs each text font has in the atlas.
const fn face_glyphs() -> u32 {
    let mut count = 0;
    let mut k = 0;
    while k < TEXT_RANGES.len() {
        count += TEXT_RANGES[k].1 - TEXT_RANGES[k].0 + 1;
        k += 1;
    }
    count
}

thread_local! {
    /// The number of the text font [`text_glyph`] takes on this thread.
    static FACE: Cell<u32> = const { Cell::new(0) };
}

/// Runs `f` with its texts in Noto Serif if `serif`, else in Noto Sans: [`text_glyph`] and
/// with it every width and every text drawn. The typeface is one setting for the whole score,
/// so it is set where a column or a page is laid out instead of being handed to every text.
pub fn with_typeface<T>(serif: bool, f: impl FnOnce() -> T) -> T {
    /// Puts the font back, also when `f` panics.
    struct Back(u32);
    impl Drop for Back {
        fn drop(&mut self) {
            FACE.set(self.0);
        }
    }
    let _back = Back(FACE.replace(u32::from(serif)));
    f()
}

/// The glyph of a text character in the font at hand ([`with_typeface`]); `None` if there is
/// none.
fn drawable(character: char) -> Option<GlyphId> {
    let code = u32::from(character);
    let mut index = SMUFL_GLYPHS.len() as u32 + FACE.get() * face_glyphs();
    for &(first, last) in TEXT_RANGES {
        if (first..=last).contains(&code) {
            index += code - first;
            return (FONT_GLYPHS[index as usize] != 0).then_some(GlyphId(index as u16));
        }
        index += last - first + 1;
    }
    let sign = TEXT_SMUFL.iter().find(|(c, _)| *c == character);
    sign.map(|(_, sign)| (*sign).into())
}

/// The glyph of a text character in the font at hand ([`with_typeface`]). Characters without
/// one are drawn as `?`.
pub fn text_glyph(character: char) -> GlyphId {
    drawable(character).unwrap_or_else(|| text_glyph('?'))
}

/// Accidentals in a text are this much larger than on a staff that is one em high: beside
/// the bold letters they would look small and thin. Then they are as high as a `b`.
const SIGN_SIZE: f32 = 1.25;
/// Room at both sides of an accidental in a text, in em: as a music symbol it has none.
const SIGN_ROOM: f32 = 0.04;

/// How a character stands in a line of text. Lengths in em.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TextGlyph {
    pub glyph: GlyphId,
    /// The glyph's size, as a share of the text's.
    pub size: f32,
    /// From the pen to the glyph's origin.
    pub left: f32,
    /// From the baseline up to the glyph's origin.
    pub up: f32,
    /// How far the pen moves.
    pub advance: f32,
    /// Whether the character is drawn as itself, not as `?`.
    pub known: bool,
}

/// A character of a line of text. An accidental comes from the music font, where it is centred
/// on its note: here a ♭ stands on the baseline, ♯ and ♮ are centred on the capital letters.
pub fn in_text(character: char) -> TextGlyph {
    let found = drawable(character);
    let glyph = found.unwrap_or_else(|| text_glyph('?'));
    let metrics = glyph.metrics();
    let known = found.is_some();
    if usize::from(glyph.0) >= SMUFL_GLYPHS.len() {
        return TextGlyph {
            glyph,
            size: 1.0,
            left: 0.0,
            up: 0.0,
            advance: metrics.advance,
            known,
        };
    }
    let [_, bottom, _, top] = metrics.bbox.map(|v| v * SIGN_SIZE);
    TextGlyph {
        glyph,
        size: SIGN_SIZE,
        left: SIGN_ROOM,
        up: if character == '♭' {
            -bottom
        } else {
            (text_glyph('H').metrics().bbox[3] - top - bottom) / 2.0
        },
        advance: metrics.advance * SIGN_SIZE + 2.0 * SIGN_ROOM,
        known,
    }
}

/// Width of a line of text in em, from the advances (no kerning).
pub fn text_width(text: &str) -> f32 {
    text.chars().map(|c| in_text(c).advance).sum()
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
        assert_eq!(text_glyph('語'), text_glyph('?'));
        // In a range, but not in the fonts.
        assert_eq!(text_glyph('\u{378}'), text_glyph('?'));
        assert!(!in_text('\u{378}').known && in_text('?').known);
        assert!(text_width("12") > text_width("1"));
    }

    #[test]
    fn a_glyph_knows_its_font_and_character() {
        let clef = GlyphId::from(Smufl::GClef);
        assert_eq!(clef.character(), '\u{E050}');
        assert_eq!(clef.in_font().0, 0);
        assert_ne!(clef.in_font().1, 0);
        for character in [
            ' ', 'a', '\u{17F}', 'ș', 'Ω', 'ж', 'ế', '€', '™', '\u{2026}',
        ] {
            assert_eq!(text_glyph(character).character(), character);
            assert_eq!(text_glyph(character).in_font().0, 1);
            let serif = with_typeface(true, || text_glyph(character));
            assert_eq!(serif.character(), character);
            assert_eq!(serif.in_font().0, 2);
            assert_ne!(serif.in_font().1, 0, "{character:?}");
        }
    }

    /// Everything somebody writes in Greek or Cyrillic.
    #[test]
    fn whole_alphabets_are_there() {
        for serif in [false, true] {
            with_typeface(serif, || {
                let letters = ('Α'..='Ρ')
                    .chain('Σ'..='ώ')
                    .chain('Ѐ'..='џ')
                    .chain('Ạ'..='ỹ');
                for c in letters.chain("€£¥₴₽™№²⁴½′″−‰".chars()) {
                    let drawn = in_text(c);
                    assert!(drawn.known && drawn.glyph.character() == c, "{c}");
                    assert!(!drawn.glyph.outline().is_empty(), "{c}");
                }
            });
        }
    }

    #[test]
    fn accidentals_in_a_text_are_as_high_as_letters() {
        let (capital, b) = (text_glyph('F'), text_glyph('b'));
        let [capital, b] = [capital, b].map(|g| g.metrics().bbox[3]);
        for (c, sign) in [
            ('♭', Smufl::AccidentalFlat),
            ('♮', Smufl::AccidentalNatural),
            ('♯', Smufl::AccidentalSharp),
        ] {
            let drawn = in_text(c);
            assert!(drawn.known);
            assert_eq!(drawn.glyph, sign.into());
            assert_eq!(drawn.glyph.character(), c);
            let [left, bottom, right, top] = drawn.glyph.metrics().bbox.map(|v| v * drawn.size);
            let (below, above) = (-drawn.up - bottom, drawn.up + top - capital);
            if c == '♭' {
                assert_eq!(below, 0.0);
            } else {
                assert!((below - above).abs() < 1e-6, "{c}: {below}, {above}");
            }
            assert!((drawn.up + top - b).abs() < 0.05, "{c}");
            assert!(drawn.left + left > 0.0 && drawn.left + right < drawn.advance);
        }
        assert_eq!(text_width("F♯"), text_width("F") + in_text('♯').advance);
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

    #[test]
    fn a_typeface_holds_for_one_call() {
        let sans = text_glyph('a');
        let serif = with_typeface(true, || text_glyph('a'));
        assert_eq!(u32::from(serif.0 - sans.0), face_glyphs());
        assert_eq!(
            (sans.name(), serif.name()),
            ("u0061".into(), "serif0061".into())
        );
        assert_eq!(text_glyph('a'), sans);
        assert_eq!(
            with_typeface(true, || with_typeface(false, || text_glyph('a'))),
            sans
        );
        assert_ne!(
            with_typeface(true, || text_width("Will")),
            text_width("Will")
        );
        // The last glyph of the atlas is the last character of the last font.
        let last = with_typeface(true, || text_glyph('\u{2212}'));
        assert_eq!(usize::from(last.0) + 1, GLYPH_METRICS.len());
    }
}
