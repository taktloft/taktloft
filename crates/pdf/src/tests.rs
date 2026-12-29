// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::Read as _;

use layout::display::{DisplayList, color};
use layout::glyphs::{Smufl, with_typeface};
use layout::svg::PAPER;

use super::*;

/// A file with one page of 100 × 200 staff spaces, two millimetres each.
fn file(list: &DisplayList) -> Vec<u8> {
    let info = Info {
        title: "Größe".into(),
        author: " ".into(),
    };
    let mut pdf = PdfFile::new(&PAPER, info);
    pdf.page([100.0, 200.0], 2.0, |canvas| {
        list.quads.iter().for_each(|quad| canvas.quad(quad));
        list.glyphs.iter().for_each(|glyph| canvas.glyph(glyph));
    });
    assert_eq!(pdf.page_count(), 1);
    pdf.finish().unwrap()
}

fn find(bytes: &[u8], text: &str) -> Option<usize> {
    bytes.windows(text.len()).position(|w| w == text.as_bytes())
}

fn count(bytes: &[u8], text: &str) -> usize {
    bytes
        .windows(text.len())
        .filter(|w| *w == text.as_bytes())
        .count()
}

/// Every stream of the file, unpacked: the page first, then each font's character map and
/// file.
fn streams(mut bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut found = Vec::new();
    while let Some(at) = find(bytes, "\nstream\n") {
        bytes = &bytes[at + 8..];
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(bytes)
            .read_to_end(&mut out)
            .unwrap();
        found.push(out);
    }
    found
}

fn page(list: &DisplayList) -> String {
    String::from_utf8_lossy(&streams(&file(list))[0]).into_owned()
}

#[test]
fn a_page_has_its_size_on_paper() {
    let bytes = file(&DisplayList::default());
    assert!(bytes.starts_with(b"%PDF-1."));
    // 200 × 400 mm in points.
    assert!(find(&bytes, "/MediaBox [0 0 566.929").is_some());
    assert!(find(&bytes, " 1133.858").is_some());
    assert!(find(&bytes, "/Count 1").is_some());
    // No glyphs: no fonts. An empty author isn't written, the title is (as UTF-16).
    assert!(find(&bytes, "/FontDescriptor").is_none());
    assert!(find(&bytes, "/Title").is_some());
    assert!(find(&bytes, "/Author").is_none());
    assert_eq!(bytes, file(&DisplayList::default()));
}

#[test]
fn lines_are_stroked_and_shapes_filled_each_kind_in_one_go() {
    let mut list = DisplayList::default();
    list.line(0.0, 1.0, 10.0, 1.0, 0.13, color::INK);
    list.line(0.0, 2.00004, 10.0, 2.0, 0.13, color::INK);
    list.line(5.0, 0.0, 5.0, 4.0, 0.2, color::INK);
    list.rect(1.0, 2.0, 3.0, 4.0, color::SECTION);
    list.beam(0.0, 0.0, 4.0, 2.0, 1.0, color::SECTION);
    let page = page(&list);
    let lines: Vec<&str> = page.lines().skip(1).collect();
    assert_eq!(
        lines,
        [
            "0 0 0 RG",
            "0.13 w",
            "0 1 m",
            "10 1 l",
            "0 2 m",
            "10 2 l",
            "S",
            "0 0 0 RG",
            "0.2 w",
            "5 0 m",
            "5 4 l",
            "S",
            "0.122 0.373 0.682 rg",
            "1 2 m",
            "3 2 l",
            "3 4 l",
            "1 4 l",
            "h",
            "0 -0.5 m",
            "4 1.5 l",
            "4 2.5 l",
            "0 0.5 l",
            "h",
            "f",
        ]
    );
}

#[test]
fn a_line_of_text_stays_together() {
    let mut list = DisplayList::default();
    list.text("Up the stairs", 1.0, 5.0, 2.0, color::INK);
    list.text("next", 1.0, 8.0, 2.0, color::INK);
    list.text("far", 40.0, 8.0, 2.0, color::INK);
    let text = page(&list);
    assert_eq!(count(text.as_bytes(), "Tj"), 3, "{text}");
    assert!(text.contains("2 0 0 -2 1 5 Tm"));
    // Nothing but text: no part without a text of its own.
    assert!(!text.contains("ActualText"));
    let bytes = file(&list);
    assert!(find(&bytes, "+NotoSans-SemiBold").is_some());
    assert!(find(&bytes, "Bravura").is_none());
    assert!(find(&bytes, "NotoSerif").is_none());
    // The character map gives every letter back: U is U+0055.
    let map = String::from_utf8_lossy(&streams(&bytes)[1]).into_owned();
    for letter in "Up the stairsnxf".chars() {
        let code = format!("<{:04X}>", u32::from(letter));
        assert!(map.contains(&code), "{letter} is not in {map}");
    }
}

#[test]
fn music_is_drawn_with_bravura_and_has_no_text() {
    let mut list = DisplayList::default();
    list.text("4", 1.0, 5.0, 2.0, color::BAR_NUMBER);
    list.glyph(Smufl::GClef, 1.0, 9.0, 4.0, color::INK);
    with_typeface(true, || list.text("4", 1.0, 5.0, 2.0, color::INK));
    let bytes = file(&list);
    for font in ["Bravura", "NotoSans-SemiBold", "NotoSerif-SemiBold"] {
        assert!(find(&bytes, &format!("+{font}")).is_some(), "{font}");
    }
    let text = page(&list);
    let [start, music, end, words] = ["/Span <<", "/M 1 Tf", "EMC", "/T 1 Tf"]
        .map(|part| text.find(part).unwrap_or_else(|| panic!("{part}: {text}")));
    assert!(start < music && music < end && end < words, "{text}");
    assert!(text.contains("/ActualText ()"));
    assert!(text.contains("/S 1 Tf"));
    // Only what is used is embedded, Bravura as the bare table a PDF wants.
    let streams = streams(&bytes);
    assert_eq!(streams.len(), 7);
    let bravura = &streams[2];
    assert_eq!(bravura[..2], [1, 0]);
    assert!(bravura.len() < 10_000, "{} bytes", bravura.len());
    assert!(streams[4].len() < 10_000, "{} bytes", streams[4].len());
}
