// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Golden rendering tests (#169): draws the demo song and some of alphaTab's test files
//! (`crates/io-gp/tests/alphatab/`) as SVG and compares the drawings with the files in
//! `golden/`, so that a change of the layout or the engraving shows in the review.
//!
//! A drawing that changed fails; the new one is in `target/golden/`. If the change is meant:
//!
//! ```text
//! TAKTLOFT_UPDATE_GOLDEN=1 cargo test -p engine --test golden
//! ```
//!
//! Never a song of the private corpus.

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;

use layout::svg::{LIGHT, Svg};
use layout::{Layout, Options};
use model::Score;

/// How far a coordinate may be off, in staff spaces: rounding to hundredths can go the other
/// way on another system.
const TOLERANCE: f64 = 0.015;
/// Empty space around the drawing, and between systems.
const MARGIN: f32 = 2.0;

#[path = "fixtures/collisions.rs"]
mod collisions;
#[path = "fixtures/notation.rs"]
mod notation;

/// One drawing: a few systems of a song in the page view.
struct Case {
    /// Name of the file in `golden/`.
    name: &'static str,
    song: Song,
    /// Width of a system in staff spaces.
    width: f32,
    /// The systems drawn, one below the other.
    systems: Range<usize>,
}

enum Song {
    /// A file in alphaTab's folder.
    File(&'static str),
    Demo,
    /// `fixtures/collisions.rs`.
    Collisions,
    /// `fixtures/notation.rs`.
    Notation,
}

/// The first system of a test file, 90 staff spaces wide: two to eight bars.
const fn file(name: &'static str, file: &'static str) -> Case {
    Case {
        name,
        song: Song::File(file),
        width: 90.0,
        systems: 0..1,
    }
}

const fn demo(name: &'static str, systems: Range<usize>) -> Case {
    Case {
        name,
        song: Song::Demo,
        width: 110.0,
        systems,
    }
}

/// Typical notation, one subject each. A new kind of notation gets a drawing here, of a few
/// bars.
const CASES: &[Case] = &[
    // Four tracks: guitars, bass, drums; chords, lyrics, a section.
    demo("demo", 0..1),
    // A staff with its own meter, and what a later system starts with.
    demo("demo-polymeter", 5..6),
    // What is in each other's way above, below and between the staves, and a calm system.
    Case {
        name: "collisions",
        song: Song::Collisions,
        width: 130.0,
        systems: 0..2,
    },
    // Free text, feels, free time and strums.
    Case {
        name: "texts-and-feels",
        song: Song::Notation,
        width: 110.0,
        systems: 0..4,
    },
    file("accents", "gp/accentuations.gp"),
    file("beams", "gp/beaming-mode.gp"),
    file("bends", "gp/bends.gp"),
    file("chords", "gp/chords.gp"),
    file("directions", "gp5/directions.gp5"),
    file("dead-notes", "gp/dead.gp"),
    file("drums", "gp5/percussion-all.gp5"),
    file("fermatas", "gp/fermata.gp"),
    file("grace-notes", "gp/grace.gp"),
    file("harmonics", "gp/harmonics.gp"),
    file("key-signatures", "gp/key-signatures.gp"),
    file("lyrics", "gp/beat-lyrics.gp"),
    file("octaves", "gp/ottavia.gp"),
    file("repeats", "gp/repeat-close-alternate-endings.gp"),
    file("slides", "gp/slides.gp"),
    file("strokes", "gp/strokes.gp"),
    file("time-signatures", "gp/time-signatures.gp"),
    file("tremolo", "gp/tremolo.gp"),
    file("trills", "gp/trills.gp"),
    file("tuplets", "gp/tuplets.gp"),
    file("whammy", "gp/whammy-advanced.gp"),
];

fn score(case: &Case) -> Score {
    let file = match case.song {
        Song::File(file) => file,
        Song::Demo => return engine::demo::score(),
        Song::Collisions => return collisions::score(),
        Song::Notation => return notation::score(),
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../io-gp/tests/alphatab")
        .join(file);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    io_gp::import(&bytes).unwrap().score
}

fn draw(case: &Case) -> String {
    let score = score(case);
    let mut layout = Layout::new(&score, Options::default());
    layout.set_page(&score, case.width);
    let systems = case.systems.start..case.systems.end.min(layout.systems().len());
    assert!(!systems.is_empty(), "{}: no such system", case.name);
    let mut svg = Svg::new(LIGHT);
    let mut y = MARGIN;
    for index in systems.clone() {
        layout.draw_system(&score, index, [MARGIN, y], &mut svg);
        y += layout.placement(index).unwrap().height() + MARGIN;
    }
    let width = layout.systems()[systems]
        .iter()
        .map(|s| s.width)
        .fold(0.0, f32::max);
    svg.finish(width + 2.0 * MARGIN, y)
}

#[test]
fn drawings_match_the_references() {
    let references = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let drawn = Path::new(env!("CARGO_TARGET_TMPDIR")).with_file_name("golden");
    let update = std::env::var_os("TAKTLOFT_UPDATE_GOLDEN").is_some();
    let mut failures = Vec::new();
    for case in CASES {
        let actual = draw(case);
        let name = format!("{}.svg", case.name);
        let path = references.join(&name);
        // Git may check the files out with Windows' line endings.
        let expected = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        let Some(difference) = difference(&expected, &actual) else {
            continue;
        };
        if update {
            std::fs::write(&path, &actual).unwrap();
            println!("updated {}", path.display());
            continue;
        }
        std::fs::create_dir_all(&drawn).unwrap();
        std::fs::write(drawn.join(&name), &actual).unwrap();
        failures.push(format!("{name}: {difference}"));
    }
    assert!(
        failures.is_empty(),
        "{} drawing(s) differ from crates/engine/tests/golden/; the new ones are in {}. If the \
         change is meant: TAKTLOFT_UPDATE_GOLDEN=1 cargo test -p engine --test golden\n{}",
        failures.len(),
        drawn.display(),
        failures.join("\n")
    );
}

/// The files without a drawing of their own (most show a subject another one shows) are drawn
/// too: whole, in both views.
#[test]
fn every_test_file_can_be_drawn() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab");
    let mut count = 0;
    for format in ["gp", "gpx", "gp5", "gp4", "gp3"] {
        for entry in std::fs::read_dir(folder.join(format)).unwrap() {
            let path = entry.unwrap().path();
            let score = io_gp::import(&std::fs::read(&path).unwrap()).unwrap().score;
            let mut layout = Layout::new(&score, Options::default());
            let (mut row, mut page) = (Svg::new(LIGHT), Svg::new(LIGHT));
            let bars = 0..score.master_bars.len();
            let width = layout.draw_bars(&score, bars, [0.0, 0.0], &mut row);
            layout.set_page(&score, 90.0);
            for index in 0..layout.systems().len() {
                layout.draw_system(&score, index, [0.0, 0.0], &mut page);
            }
            for svg in [row, page] {
                let text = svg.finish(width, layout.height());
                assert!(text.contains("<use"), "{}: no glyphs", path.display());
                assert!(!text.contains("NaN"), "{}", path.display());
            }
            count += 1;
        }
    }
    assert!(count > 100, "only {count} files");
}

#[test]
fn every_reference_belongs_to_a_drawing() {
    let names: BTreeSet<String> = CASES.iter().map(|c| format!("{}.svg", c.name)).collect();
    assert_eq!(names.len(), CASES.len(), "two drawings have the same name");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    for entry in std::fs::read_dir(folder).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        assert!(names.contains(&name), "no drawing makes {name}: delete it");
    }
}

/// The first difference beyond the tolerance, in words; `None` if there is none.
fn difference(expected: &str, actual: &str) -> Option<String> {
    if expected.is_empty() {
        return Some("there is no reference".to_string());
    }
    let (expected, actual): (Vec<&str>, Vec<&str>) =
        (expected.lines().collect(), actual.lines().collect());
    let changed = expected
        .iter()
        .zip(&actual)
        .filter(|(e, a)| !same(e, a))
        .count();
    if changed == 0 && expected.len() == actual.len() {
        return None;
    }
    let line = expected
        .iter()
        .zip(&actual)
        .position(|(e, a)| !same(e, a))
        .unwrap_or(expected.len().min(actual.len()));
    let shorten = |lines: &[&str]| -> String {
        let text = lines.get(line).copied().unwrap_or("(the end)");
        text.chars().take(160).collect()
    };
    Some(format!(
        "{changed} lines differ, {} lines instead of {}; first at line {}:\n  expected {}\n  drawn    {}",
        actual.len(),
        expected.len(),
        line + 1,
        shorten(&expected),
        shorten(&actual),
    ))
}

/// Whether two lines are the same but for numbers that are off by at most the tolerance.
fn same(expected: &str, actual: &str) -> bool {
    let (mut e, mut a) = (tokens(expected), tokens(actual));
    loop {
        match (e.next(), a.next()) {
            (None, None) => return true,
            (Some(Token::Number(e)), Some(Token::Number(a))) if (e - a).abs() <= TOLERANCE => {}
            (Some(e), Some(a)) if e == a => {}
            _ => return false,
        }
    }
}

#[derive(PartialEq, Debug)]
enum Token<'a> {
    Number(f64),
    Other(&'a str),
}

/// A line cut into numbers and the text between them. Digits right after a small letter, a
/// digit of such a name or `#` belong to a name (`timeSig4`, `c10`, `#1b1b1f`).
fn tokens(line: &str) -> impl Iterator<Item = Token<'_>> {
    let mut rest = line;
    let mut in_name = false;
    std::iter::from_fn(move || {
        let first = rest.chars().next()?;
        let numeric = |c: char| c.is_ascii_digit() || c == '.' || c == '-';
        if numeric(first) && !in_name {
            // A minus sign only starts a number.
            let end = rest[1..]
                .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                .map_or(rest.len(), |at| at + 1);
            let (number, after) = rest.split_at(end);
            rest = after;
            return Some(number.parse().map_or(Token::Other(number), Token::Number));
        }
        let (token, after) = rest.split_at(first.len_utf8());
        rest = after;
        in_name = first == '#' || first.is_ascii_lowercase() || (in_name && numeric(first));
        Some(Token::Other(token))
    })
}

#[test]
fn the_comparison_forgives_rounding_only() {
    assert!(same("M1.5 -2H3Z", "M1.51 -2H3Z"));
    assert!(same("M0 1", "M-0.01 1"));
    assert!(!same("M1.5 -2H3Z", "M1.53 -2H3Z"));
    assert!(!same("M1.5 2", "M1.5 -2"));
    assert!(!same("M1 2", "M1 2 3"));
    // Names are names: another digit is another symbol.
    assert!(!same("href=\"#timeSig4\"", "href=\"#timeSig5\""));
    assert!(!same("class=\"c1\"", "class=\"c1.01\""));
    let one = "<svg>\n<path d=\"M0 0\"/>\n</svg>\n";
    assert_eq!(difference(one, one), None);
    assert!(difference("", one).unwrap().contains("no reference"));
    assert!(
        difference(one, "<svg>\n</svg>\n")
            .unwrap()
            .contains("line 2")
    );
}
