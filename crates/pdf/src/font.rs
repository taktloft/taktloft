// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A font in the file: which of its glyphs the pages use, and the objects that embed them.

use std::collections::BTreeMap;

use layout::glyphs::{FONT_FILES, GlyphId};
use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Filter, Finish, Name, Pdf, Rect, Ref, Str};
use subsetter::GlyphRemapper;

use crate::{Error, deflate};

const SYSTEM: SystemInfo = SystemInfo {
    registry: Str(b"Adobe"),
    ordering: Str(b"Identity"),
    supplement: 0,
};

/// What a PDF says about a font besides its glyphs, in thousandths of an em, from the font
/// files' `head`, `hhea` and `OS/2` tables.
struct Facts {
    name: &'static str,
    /// The name a page calls it by.
    resource: &'static [u8],
    bbox: [f32; 4],
    ascent: f32,
    descent: f32,
    cap_height: f32,
    /// How thick an upright stem is. Only used to pick a similar font, which never happens
    /// with an embedded one, but the entry is required.
    stem: f32,
    flags: FontFlags,
}

const FACTS: [Facts; 3] = [
    Facts {
        name: "Bravura",
        resource: b"M",
        bbox: [-434.0, -1992.0, 2319.0, 1951.0],
        ascent: 2012.0,
        descent: -2012.0,
        cap_height: 475.0,
        stem: 80.0,
        flags: FontFlags::SYMBOLIC,
    },
    Facts {
        name: "NotoSans-SemiBold",
        resource: b"T",
        bbox: [-628.0, -389.0, 2801.0, 1067.0],
        ascent: 1069.0,
        descent: -293.0,
        cap_height: 714.0,
        stem: 130.0,
        flags: FontFlags::SYMBOLIC,
    },
    Facts {
        name: "NotoSerif-SemiBold",
        resource: b"S",
        bbox: [-706.0, -389.0, 2797.0, 1055.0],
        ascent: 1069.0,
        descent: -293.0,
        cap_height: 714.0,
        stem: 130.0,
        flags: FontFlags::SYMBOLIC.union(FontFlags::SERIF),
    },
];

/// One of the fonts of `layout::glyphs`, with the glyphs used so far.
#[derive(Default)]
pub(crate) struct Font {
    number: usize,
    glyphs: GlyphRemapper,
    /// What each code stands for.
    codes: BTreeMap<u16, GlyphId>,
}

impl Font {
    pub(crate) fn new(number: usize) -> Font {
        Font {
            number,
            ..Font::default()
        }
    }

    pub(crate) fn is_used(&self) -> bool {
        !self.codes.is_empty()
    }

    pub(crate) fn resource(&self) -> Name<'static> {
        Name(FACTS[self.number].resource)
    }

    /// The code of a glyph in the page's texts: its number in the embedded part of the font.
    pub(crate) fn code(&mut self, glyph: GlyphId) -> u16 {
        let code = self.glyphs.remap(glyph.in_font().1);
        self.codes.entry(code).or_insert(glyph);
        code
    }

    /// Writes the font as five objects; the pages refer to the first.
    pub(crate) fn write(&self, pdf: &mut Pdf, refs: [Ref; 5]) -> Result<(), Error> {
        let [type0, cid, descriptor, cmap, file] = refs;
        let facts = &FACTS[self.number];
        let fail = |detail: String| Error(facts.name, detail);
        let part = subsetter::subset(FONT_FILES[self.number], 0, &self.glyphs)
            .map_err(|e| fail(e.to_string()))?;
        // Bravura has PostScript outlines, of which a PDF wants the bare table.
        let postscript = table(&part, b"CFF ").map(<[u8]>::to_vec);
        let name = format!("{}+{}", self.tag(), facts.name);
        let name = Name(name.as_bytes());

        pdf.type0_font(type0)
            .base_font(name)
            .encoding_predefined(Name(b"Identity-H"))
            .descendant_font(cid)
            .to_unicode(cmap);
        let mut font = pdf.cid_font(cid);
        font.subtype(if postscript.is_some() {
            CidFontType::Type0
        } else {
            CidFontType::Type2
        });
        font.base_font(name)
            .system_info(SYSTEM)
            .font_descriptor(descriptor)
            .default_width(0.0);
        if postscript.is_none() {
            font.cid_to_gid_map_predefined(Name(b"Identity"));
        }
        let mut widths = font.widths();
        for (&code, glyph) in &self.codes {
            widths.consecutive(code, [(glyph.metrics().advance * 1000.0).round()]);
        }
        widths.finish();
        font.finish();

        let [left, bottom, right, top] = facts.bbox;
        let mut about = pdf.font_descriptor(descriptor);
        about
            .name(name)
            .flags(facts.flags)
            .bbox(Rect::new(left, bottom, right, top))
            .italic_angle(0.0)
            .ascent(facts.ascent)
            .descent(facts.descent)
            .cap_height(facts.cap_height)
            .stem_v(facts.stem);
        if postscript.is_some() {
            about.font_file3(file);
        } else {
            about.font_file2(file);
        }
        about.finish();

        let mut map = UnicodeCmap::new(Name(b"Taktloft"), SYSTEM);
        for (&code, glyph) in &self.codes {
            map.pair(code, glyph.character());
        }
        pdf.cmap(cmap, &deflate(&map.finish()))
            .filter(Filter::FlateDecode);

        let bytes = postscript.as_deref().unwrap_or(&part);
        let packed = deflate(bytes);
        let mut stream = pdf.stream(file, &packed);
        stream.filter(Filter::FlateDecode);
        if postscript.is_some() {
            stream.pair(Name(b"Subtype"), Name(b"CIDFontType0C"));
        } else {
            stream.pair(Name(b"Length1"), bytes.len() as i32);
        }
        Ok(())
    }

    /// Six letters that stand for the set of glyphs, as a PDF names a part of a font.
    fn tag(&self) -> String {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for glyph in self.codes.values() {
            hash = (hash ^ u64::from(glyph.0)).wrapping_mul(0x0100_0000_01b3);
        }
        (0..6)
            .map(|k| char::from(b'A' + (hash >> (8 * k + 8)) as u8 % 26))
            .collect()
    }
}

/// A table of a font file.
fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let count = u16::from_be_bytes(font.get(4..6)?.try_into().ok()?);
    (0..usize::from(count)).find_map(|k| {
        let record = font.get(12 + 16 * k..28 + 16 * k)?;
        let number =
            |at: usize| Some(u32::from_be_bytes(record.get(at..at + 4)?.try_into().ok()?) as usize);
        let (start, length) = (number(8)?, number(12)?);
        (record.get(..4)? == tag)
            .then(|| font.get(start..start + length))
            .flatten()
    })
}
