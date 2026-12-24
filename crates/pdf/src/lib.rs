// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Score pages as a PDF file (#152): a [`Canvas`] for the pages of the paper view
//! (`Layout::draw_page`), and the file around them.
//!
//! Everything is vector drawing. The fonts are embedded, each cut down to the glyphs the file
//! uses: Bravura for the music, Noto Sans or Noto Serif for text. The canvas gets text one
//! character at a time; [`PageCanvas`] joins the characters of a line again, so that a viewer
//! can search, select and copy it. The music symbols are in the file without a text of their
//! own, or a page copied as text would be full of characters no other font has.
//!
//! The file depends on the drawing alone: no dates, no random IDs.

mod font;

use std::io::Write as _;

use flate2::{Compression, write::ZlibEncoder};
use layout::display::{GlyphItem, QuadItem, quad_kind};
use layout::drawing::Canvas;
use layout::svg::Palette;
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

use font::Font;

#[derive(Debug, thiserror::Error)]
#[error("the font {0} can't be embedded: {1}")]
pub struct Error(pub &'static str, pub String);

/// Points per millimetre.
const POINTS: f32 = 72.0 / 25.4;
/// How far a character may be from where the one before it ends to go on with its line, in em.
const SAME_LINE: f32 = 0.01;

/// What the file says about itself.
#[derive(Clone, Debug, Default)]
pub struct Info {
    pub title: String,
    pub author: String,
}

/// A PDF file in the making: [`PdfFile::page`] gives the canvas for a page, and
/// [`PdfFile::finish`] the file.
pub struct PdfFile {
    pdf: Pdf,
    palette: [[f32; 3]; 11],
    info: Info,
    fonts: [Font; 3],
    pages: Vec<Ref>,
    next: i32,
}

/// The objects every file has.
const CATALOG: Ref = Ref::new(1);
const PAGES: Ref = Ref::new(2);
const INFO: Ref = Ref::new(3);
const RESOURCES: Ref = Ref::new(4);
const FIRST_FREE: i32 = 5;

impl PdfFile {
    pub fn new(palette: &Palette, info: Info) -> PdfFile {
        PdfFile {
            pdf: Pdf::new(),
            palette: palette.map(rgb),
            info,
            fonts: [0, 1, 2].map(Font::new),
            pages: Vec::new(),
            next: FIRST_FREE,
        }
    }

    fn new_ref(&mut self) -> Ref {
        self.next += 1;
        Ref::new(self.next - 1)
    }

    /// Adds a page of `size` staff spaces, `space_mm` millimetres each, and draws it with
    /// `draw`.
    pub fn page(&mut self, size: [f32; 2], space_mm: f32, draw: impl FnOnce(&mut dyn Canvas)) {
        let scale = space_mm * POINTS;
        let [width, height] = size.map(|spaces| spaces * scale);
        let mut content = Content::new();
        // From here on, as everywhere in the layout: staff spaces, y downwards.
        content.transform([scale, 0.0, 0.0, -scale, 0.0, height]);
        let mut canvas = PageCanvas {
            palette: &self.palette,
            fonts: &mut self.fonts,
            content,
            path: None,
            music: Vec::new(),
            lines: Vec::new(),
        };
        draw(&mut canvas);
        let content = deflate(&canvas.finish());
        let (page, stream) = (self.new_ref(), self.new_ref());
        self.pdf
            .stream(stream, &content)
            .filter(Filter::FlateDecode);
        self.pdf
            .page(page)
            .parent(PAGES)
            .media_box(Rect::new(0.0, 0.0, width, height))
            .contents(stream)
            .pair(Name(b"Resources"), RESOURCES);
        self.pages.push(page);
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The file's bytes.
    pub fn finish(mut self) -> Result<Vec<u8>, Error> {
        self.pdf.catalog(CATALOG).pages(PAGES);
        self.pdf
            .pages(PAGES)
            .kids(self.pages.iter().copied())
            .count(self.pages.len() as i32);
        let mut info = self.pdf.document_info(INFO);
        for (text, key) in [(&self.info.title, "Title"), (&self.info.author, "Author")] {
            if !text.trim().is_empty() {
                info.pair(Name(key.as_bytes()), TextStr(text.trim()));
            }
        }
        info.producer(TextStr("Taktloft"));
        info.finish();
        let mut used = Vec::new();
        for font in std::mem::take(&mut self.fonts)
            .into_iter()
            .filter(Font::is_used)
        {
            let refs = [(); 5].map(|()| self.new_ref());
            font.write(&mut self.pdf, refs)?;
            used.push((font.resource(), refs[0]));
        }
        let mut resources = self
            .pdf
            .indirect(RESOURCES)
            .start::<pdf_writer::writers::Resources>();
        let mut fonts = resources.fonts();
        for (name, reference) in used {
            fonts.pair(name, reference);
        }
        fonts.finish();
        resources.finish();
        Ok(self.pdf.finish())
    }
}

fn deflate(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    // Writing to memory can't fail.
    let _ = encoder.write_all(bytes);
    encoder.finish().unwrap_or_default()
}

/// `#rrggbb` as parts of one.
fn rgb(color: &str) -> [f32; 3] {
    [1, 3, 5].map(|at| {
        let part = color.get(at..at + 2).unwrap_or("00");
        let value = u8::from_str_radix(part, 16).unwrap_or(0);
        (f32::from(value) / 255.0 * 1000.0).round() / 1000.0
    })
}

/// Thousandths of a staff space, about 2 µm: the numbers stay short.
fn short(value: f32) -> f32 {
    // Adding zero makes a negative zero positive.
    ((f64::from(value) * 1000.0).round() / 1000.0) as f32 + 0.0
}

/// How the path being collected is painted.
#[derive(Clone, Copy, PartialEq)]
struct Paint {
    color: u8,
    /// The width of the lines to stroke, or `None` for shapes to fill.
    stroke: Option<f32>,
}

/// Characters that follow each other on one line, in one font, size and colour.
struct TextLine {
    font: usize,
    size: f32,
    color: u8,
    at: [f32; 2],
    /// Where the next character of the line has to be.
    pen: f32,
    codes: Vec<u8>,
}

/// One page while it is drawn. Lines and shapes go into the page as they come; the glyphs
/// are written after them, as nothing is drawn over a glyph: first the music, then the text.
struct PageCanvas<'a> {
    palette: &'a [[f32; 3]; 11],
    fonts: &'a mut [Font; 3],
    content: Content,
    /// What the path collected so far will be painted with.
    path: Option<Paint>,
    music: Vec<TextLine>,
    lines: Vec<TextLine>,
}

impl PageCanvas<'_> {
    fn color(&self, role: u8) -> [f32; 3] {
        self.palette
            .get(usize::from(role))
            .copied()
            .unwrap_or_default()
    }

    /// Paints what was collected, unless `next` goes on with it.
    fn paint(&mut self, next: Option<Paint>) {
        if self.path == next {
            return;
        }
        match self.path {
            Some(Paint { stroke: None, .. }) => drop(self.content.fill_nonzero()),
            Some(_) => drop(self.content.stroke()),
            None => {}
        }
        if let Some(Paint { color, stroke }) = next {
            let [r, g, b] = self.color(color);
            match stroke {
                Some(width) => {
                    self.content.set_stroke_rgb(r, g, b).set_line_width(width);
                }
                None => drop(self.content.set_fill_rgb(r, g, b)),
            }
        }
        self.path = next;
    }

    fn write(&mut self, lines: &[TextLine]) {
        let mut state = (None, None);
        self.content.begin_text();
        for line in lines {
            let next = (Some(line.font), Some(line.color));
            if state.0 != next.0 {
                self.content.set_font(self.fonts[line.font].resource(), 1.0);
            }
            if state.1 != next.1 {
                let [r, g, b] = self.color(line.color);
                self.content.set_fill_rgb(r, g, b);
            }
            state = next;
            let (size, [x, y]) = (short(line.size), line.at.map(short));
            // The page's y goes downwards, a font's upwards.
            self.content.set_text_matrix([size, 0.0, 0.0, -size, x, y]);
            self.content.show(Str(&line.codes));
        }
        self.content.end_text();
    }

    fn finish(mut self) -> Vec<u8> {
        self.paint(None);
        let (music, lines) = (
            std::mem::take(&mut self.music),
            std::mem::take(&mut self.lines),
        );
        if !music.is_empty() {
            let mut mark = self
                .content
                .begin_marked_content_with_properties(Name(b"Span"));
            mark.properties().actual_text(TextStr(""));
            mark.finish();
            self.write(&music);
            self.content.end_marked_content();
        }
        if !lines.is_empty() {
            self.write(&lines);
        }
        self.content.finish().into_vec()
    }
}

impl Canvas for PageCanvas<'_> {
    fn quad(&mut self, quad: &QuadItem) {
        let color = quad.color;
        // Lines as lines, not as thin shapes: viewers then draw all of them equally thick.
        if quad.kind == quad_kind::LINE {
            let stroke = Some(short(quad.thickness));
            self.paint(Some(Paint { color, stroke }));
            self.content.move_to(short(quad.x1), short(quad.y1));
            self.content.line_to(short(quad.x2), short(quad.y2));
            return;
        }
        // Overlapping shapes of one colour are one shape: all go around the same way.
        self.paint(Some(Paint {
            color,
            stroke: None,
        }));
        let [a, b, c, d] = quad.corners().map(|p| p.map(short));
        self.content.move_to(a[0], a[1]);
        for [x, y] in [b, c, d] {
            self.content.line_to(x, y);
        }
        self.content.close_path();
    }

    fn glyph(&mut self, glyph: &GlyphItem) {
        let (font, _) = glyph.glyph.in_font();
        let code = self.fonts[font].code(glyph.glyph).to_be_bytes();
        let pen = glyph.x + glyph.glyph.metrics().advance * glyph.size;
        let lines = if font == 0 {
            &mut self.music
        } else {
            &mut self.lines
        };
        if let Some(line) = lines.last_mut()
            && (line.font, line.size, line.color) == (font, glyph.size, glyph.color)
            && line.at[1] == glyph.y
            && (line.pen - glyph.x).abs() < SAME_LINE * glyph.size
        {
            line.codes.extend(code);
            line.pen = pen;
            return;
        }
        lines.push(TextLine {
            font,
            size: glyph.size,
            color: glyph.color,
            at: [glyph.x, glyph.y],
            pen,
            codes: code.to_vec(),
        });
    }
}

#[cfg(test)]
mod tests;
