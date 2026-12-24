// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes the glyph atlas the score is drawn with (spike S2, ADR 0004).
//!
//! Every glyph of `src/glyph_list.rs` becomes a multi-channel signed distance field (MSDF):
//! a small RGB image from which the UI's shader draws the glyph sharp at any size. The
//! fields are packed into one image (`atlas.rgb` in `OUT_DIR`), and their metrics into a
//! Rust table (`glyph_table.rs`) that `src/glyphs.rs` includes. The table also has every
//! glyph's outline and its number in its font, for drawing in vector formats (`src/svg.rs`,
//! `crates/pdf`).
//!
//! Generating takes about a second on one core, far too slow for starting the app, so it
//! happens here, once per build. Threads speed it up.

use std::fmt::Write as _;
use std::path::Path;

use fdsm::bezier::scanline::FillRule;
use fdsm::correct_error::{ErrorCorrectionConfig, correct_error_msdf};
use fdsm::generate::generate_msdf;
use fdsm::render::correct_sign_msdf;
use fdsm::shape::Shape;
use fdsm::transform::Transform;
use image::Rgb32FImage;
use nalgebra::{Affine2, Similarity2, Vector2};
use ttf_parser::Face;

include!("src/glyph_list.rs");

/// Atlas pixels per em. Bravura's em is four staff spaces, so music glyphs get 16 pixels
/// per staff space; text is drawn smaller and needs fewer.
const MUSIC_PX_PER_EM: f64 = 64.0;
const TEXT_PX_PER_EM: f64 = 48.0;
/// The characters outside [`COMMON`] are many and seldom: smaller cells keep the atlas, which
/// the UI loads at every start, small.
const RARE_PX_PER_EM: f64 = 32.0;
/// Western and Central European letters, Greek and Cyrillic as they are written today.
const COMMON: [std::ops::RangeInclusive<u32>; 3] = [0x20..=0x17F, 0x370..=0x3FF, 0x400..=0x45F];
/// Width of the distance range in atlas pixels: the field covers ±2 pixels around an edge.
/// The shader needs the same number (`DISTANCE_RANGE`).
const RANGE: f64 = 4.0;
/// Pixels around each glyph inside its cell, so the field reaches beyond the outline.
const PADDING: u32 = 3;
/// Empty pixels between cells, so that sampling one glyph never picks up its neighbour.
const GAP: u32 = 1;
/// Every GPU that can do WebGL 2 takes textures of 2048 pixels, and in practice of 4096.
const ATLAS_WIDTH: u32 = 2048;

const BRAVURA: &str = "fonts/Bravura.otf";
/// The text fonts, as many as `TEXT_FACES`.
const TEXT_FONTS: [&str; 2] = [
    "fonts/NotoSans-SemiBold.ttf",
    "fonts/NotoSerif-SemiBold.ttf",
];

/// One glyph's distance field and metrics. Lengths in em, y upwards (font convention).
struct Generated {
    advance: f32,
    /// Outline bounds: left, bottom, right, top. Zero for glyphs without an outline.
    bbox: [f32; 4],
    /// What the cell covers: left, bottom, right, top.
    plane: [f32; 4],
    width: u32,
    height: u32,
    /// RGB, top row first.
    pixels: Vec<u8>,
}

fn main() {
    println!("cargo::rerun-if-changed=src/glyph_list.rs");
    println!("cargo::rerun-if-changed={BRAVURA}");
    for font in TEXT_FONTS {
        println!("cargo::rerun-if-changed={font}");
    }

    let bravura = std::fs::read(BRAVURA).expect("Bravura is in fonts/");
    let text = TEXT_FONTS.map(|font| std::fs::read(font).expect("the text fonts are in fonts/"));
    let mut faces = vec![Face::parse(&bravura, 0).expect("Bravura parses")];
    faces.extend(
        text.iter()
            .map(|font| Face::parse(font, 0).expect("a text font parses")),
    );
    assert_eq!(faces.len(), 1 + TEXT_FACES as usize);

    // (face, character, pixels per em) for every glyph, in glyph-number order.
    let mut sources: Vec<(usize, char, f64)> = Vec::new();
    for (index, (glyph, name, code)) in SMUFL_GLYPHS.iter().enumerate() {
        assert_eq!(*glyph as usize, index, "{name} is out of order");
        sources.push((0, char::from_u32(*code).unwrap(), MUSIC_PX_PER_EM));
    }
    for face in 1..faces.len() {
        for &(first, last) in TEXT_RANGES {
            for code in first..=last {
                let common = COMMON.iter().any(|range| range.contains(&code));
                let px_per_em = if common {
                    TEXT_PX_PER_EM
                } else {
                    RARE_PX_PER_EM
                };
                sources.push((face, char::from_u32(code).unwrap(), px_per_em));
            }
        }
    }

    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut generated: Vec<Option<Generated>> = (0..sources.len()).map(|_| None).collect();
    std::thread::scope(|scope| {
        let chunks = generated.chunks_mut(sources.len().div_ceil(threads));
        for (chunk_index, chunk) in chunks.enumerate() {
            let sources = &sources;
            let faces = &faces;
            let start = chunk_index * sources.len().div_ceil(threads);
            scope.spawn(move || {
                for (offset, slot) in chunk.iter_mut().enumerate() {
                    let (face, character, px_per_em) = sources[start + offset];
                    *slot = Some(generate(&faces[face], character, px_per_em));
                }
            });
        }
    });
    let generated: Vec<Generated> = generated.into_iter().map(Option::unwrap).collect();

    // Shelf packing, tallest glyphs first.
    let mut order: Vec<usize> = (0..generated.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(generated[i].height));
    let mut positions = vec![(0u32, 0u32); generated.len()];
    let (mut x, mut y, mut shelf_height) = (GAP, GAP, 0);
    for &i in &order {
        let glyph = &generated[i];
        if glyph.width == 0 {
            continue;
        }
        if x + glyph.width + GAP > ATLAS_WIDTH {
            x = GAP;
            y += shelf_height + GAP;
            shelf_height = 0;
        }
        positions[i] = (x, y);
        x += glyph.width + GAP;
        shelf_height = shelf_height.max(glyph.height);
    }
    let atlas_height = (y + shelf_height + GAP).next_multiple_of(64);

    let mut atlas = vec![0u8; (ATLAS_WIDTH * atlas_height * 3) as usize];
    for (glyph, &(gx, gy)) in generated.iter().zip(&positions) {
        for row in 0..glyph.height {
            let source = (row * glyph.width * 3) as usize;
            let target = (((gy + row) * ATLAS_WIDTH + gx) * 3) as usize;
            let length = (glyph.width * 3) as usize;
            atlas[target..target + length].copy_from_slice(&glyph.pixels[source..source + length]);
        }
    }

    let mut table = String::new();
    writeln!(
        table,
        "// Generated by build.rs from src/glyph_list.rs. Do not edit."
    )
    .unwrap();
    writeln!(table, "pub const ATLAS_WIDTH: u32 = {ATLAS_WIDTH};").unwrap();
    writeln!(table, "pub const ATLAS_HEIGHT: u32 = {atlas_height};").unwrap();
    writeln!(table, "pub const DISTANCE_RANGE: f32 = {RANGE:?};").unwrap();
    // Font metrics, not mathematical constants, even where one comes close to 1/π.
    writeln!(table, "#[allow(clippy::approx_constant)]").unwrap();
    writeln!(
        table,
        "pub static GLYPH_METRICS: [GlyphMetrics; {}] = [",
        generated.len()
    )
    .unwrap();
    for (glyph, &(gx, gy)) in generated.iter().zip(&positions) {
        writeln!(
            table,
            "    GlyphMetrics {{ advance: {:?}, bbox: {:?}, plane: {:?}, atlas: [{gx}, {gy}, {}, {}] }},",
            glyph.advance, glyph.bbox, glyph.plane, glyph.width, glyph.height
        )
        .unwrap();
    }
    writeln!(table, "];").unwrap();

    // The outlines, for drawing outside the UI (src/svg.rs).
    writeln!(
        table,
        "pub static GLYPH_OUTLINES: [&[PathCommand]; {}] = [",
        sources.len()
    )
    .unwrap();
    for &(face, character, _) in &sources {
        writeln!(table, "    &[{}],", outline(&faces[face], character)).unwrap();
    }
    writeln!(table, "];").unwrap();
    let ids: Vec<u16> = sources
        .iter()
        .map(|&(face, character, _)| faces[face].glyph_index(character).map_or(0, |id| id.0))
        .collect();
    writeln!(
        table,
        "pub static FONT_GLYPHS: [u16; {}] = {ids:?};",
        ids.len()
    )
    .unwrap();

    let out = std::env::var("OUT_DIR").unwrap();
    std::fs::write(Path::new(&out).join("atlas.rgb"), atlas).unwrap();
    std::fs::write(Path::new(&out).join("glyph_table.rs"), table).unwrap();
}

/// A glyph's outline as Rust source: `PathCommand`s in font units.
fn outline(face: &Face, character: char) -> String {
    // `glyphs::OUTLINE_UNITS_PER_EM`.
    assert_eq!(face.units_per_em(), 1000, "every font has 1,000 units");
    let mut out = Outline(String::new());
    if let Some(id) = face.glyph_index(character) {
        face.outline_glyph(id, &mut out);
    }
    out.0
}

struct Outline(String);

impl Outline {
    fn push(&mut self, name: &str, points: &[(f32, f32)]) {
        let points: Vec<String> = points
            .iter()
            .map(|(x, y)| format!("[{}, {}]", x.round() as i16, y.round() as i16))
            .collect();
        write!(self.0, "PathCommand::{name}({}), ", points.join(", ")).unwrap();
    }
}

impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.push("Move", &[(x, y)]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.push("Line", &[(x, y)]);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.push("Quad", &[(x1, y1), (x, y)]);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.push("Cubic", &[(x1, y1), (x2, y2), (x, y)]);
    }
    fn close(&mut self) {
        self.0.push_str("PathCommand::Close, ");
    }
}

fn generate(face: &Face, character: char, px_per_em: f64) -> Generated {
    let units_per_em = f64::from(face.units_per_em());
    let units_per_px = units_per_em / px_per_em;
    let empty = |advance: f32| Generated {
        advance,
        bbox: [0.0; 4],
        plane: [0.0; 4],
        width: 0,
        height: 0,
        pixels: Vec::new(),
    };
    let Some(id) = face.glyph_index(character) else {
        // A text character the font lacks: drawn as nothing. Music glyphs must all exist.
        assert!(
            px_per_em != MUSIC_PX_PER_EM,
            "Bravura has no glyph for {character:?}"
        );
        return empty(0.0);
    };
    let advance = (f64::from(face.glyph_hor_advance(id).unwrap_or(0)) / units_per_em) as f32;
    let (Some(bounds), Some(mut shape)) = (
        face.glyph_bounding_box(id),
        fdsm_ttf_parser::load_shape_from_face(face, id),
    ) else {
        return empty(advance); // a space
    };

    let padding = f64::from(PADDING);
    let (x_min, y_min) = (f64::from(bounds.x_min), f64::from(bounds.y_min));
    let width = ((f64::from(bounds.x_max) - x_min) / units_per_px + 2.0 * padding).ceil() as u32;
    let height = ((f64::from(bounds.y_max) - y_min) / units_per_px + 2.0 * padding).ceil() as u32;
    // Font units → field pixels, with the outline's lower left corner at (padding, padding).
    let transformation = nalgebra::convert::<_, Affine2<f64>>(Similarity2::new(
        Vector2::new(
            padding - x_min / units_per_px,
            padding - y_min / units_per_px,
        ),
        0.0,
        1.0 / units_per_px,
    ));
    shape.transform(&transformation);
    let colored = Shape::edge_coloring_simple(shape, 0.03, 69441337420);
    let prepared = colored.prepare();
    let mut field = Rgb32FImage::new(width, height);
    generate_msdf(&prepared, RANGE, &mut field);
    correct_error_msdf(
        &mut field,
        &colored,
        &prepared,
        RANGE,
        &ErrorCorrectionConfig::default(),
    );
    correct_sign_msdf(&mut field, &prepared, FillRule::Nonzero);

    // The field's row 0 is the bottom (y up); the atlas wants the top row first.
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for row in (0..height).rev() {
        for column in 0..width {
            for channel in field.get_pixel(column, row).0 {
                pixels.push((channel.clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
    }

    let em = |units: f64| (units / units_per_em) as f32;
    let left = x_min - padding * units_per_px;
    let bottom = y_min - padding * units_per_px;
    Generated {
        advance,
        bbox: [
            em(x_min),
            em(y_min),
            em(f64::from(bounds.x_max)),
            em(f64::from(bounds.y_max)),
        ],
        plane: [
            em(left),
            em(bottom),
            em(left + f64::from(width) * units_per_px),
            em(bottom + f64::from(height) * units_per_px),
        ],
        width,
        height,
        pixels,
    }
}
