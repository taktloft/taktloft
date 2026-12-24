// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Damaged and hostile MusicXML files give a song or an error, never a panic, and never more
//! than the size of the file explains.

use std::io::{Cursor, Write};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use io_musicxml::{Error, Staves, compress, import, import_text};
use proptest::prelude::*;
use proptest::sample::Index;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;

fn check(file: &[u8]) -> bool {
    let started = Instant::now();
    let result = import(file);
    if let Ok(import) = &result {
        for staff in import.score.tracks.iter().flat_map(|t| &t.staves) {
            assert_eq!(staff.bars.len(), import.score.master_bars.len());
        }
    }
    assert!(started.elapsed() < Duration::from_secs(30));
    result.is_ok()
}

/// Songs with a bit of everything, as text.
fn samples() -> &'static [String] {
    static SAMPLES: OnceLock<Vec<String>> = OnceLock::new();
    SAMPLES.get_or_init(|| {
        let mut runner = TestRunner::deterministic();
        let mut song = || {
            let score = testgen::score().new_tree(&mut runner).unwrap().current();
            io_musicxml::export(score, None, Staves::Shown, &mut |_| true).unwrap()
        };
        (0..40).map(|_| song()).collect()
    })
}

/// What a value is replaced with.
const VALUES: [&str; 12] = [
    "",
    "0",
    "-1",
    "1",
    "7",
    "255",
    "65536",
    "2147483648",
    "-9223372036854775808",
    "9223372036854775807",
    "1e308",
    "NaN",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    /// The XML stays whole and says something else: values, and lines that are missing, twice
    /// or in another place.
    #[test]
    fn damaged_songs_never_panic(
        sample in any::<Index>(),
        changes in prop::collection::vec((any::<Index>(), any::<Index>(), 0..5u8), 1..8),
    ) {
        let text = sample.get(samples());
        let mut lines: Vec<String> = text.lines().map(String::from).collect();
        for (at, other, kind) in changes {
            let (at, to) = (at.index(lines.len()), other.index(lines.len()));
            // A line with a whole element, so that the tree stays one.
            let whole = |line: &str| line.contains("</") && !line.trim_start().starts_with("</")
                || line.contains("/>");
            if !whole(&lines[at]) {
                continue;
            }
            match kind {
                0 => { lines.remove(at); }
                1 => { let line = lines[at].clone(); lines.insert(at, line); }
                2 if whole(&lines[to]) => lines.swap(at, to),
                _ => {
                    let line = lines[at].clone();
                    if let (Some(from), Some(end)) = (line.find('>'), line.rfind("</")) {
                        let value = other.get(&VALUES);
                        lines[at] = format!("{}{value}{}", &line[..=from], &line[end..]);
                    }
                }
            }
        }
        check(lines.join("\n").as_bytes());
    }

    #[test]
    fn damaged_bytes_never_panic(
        sample in any::<Index>(),
        packed in any::<bool>(),
        changes in prop::collection::vec((any::<Index>(), any::<u8>()), 1..4),
    ) {
        let text = sample.get(samples());
        let mut file = if packed { compress(text).unwrap() } else { text.clone().into_bytes() };
        for (at, byte) in changes {
            let at = at.index(file.len());
            file[at] = byte;
        }
        check(&file);
    }
}

#[test]
fn files_that_end_early_give_errors() {
    let text = &samples()[0];
    let packed = compress(text).unwrap();
    assert!(import(&packed).is_ok());
    for end in (0..packed.len()).step_by(7) {
        assert!(import(&packed[..end]).is_err(), "up to {end}");
    }
    for end in (0..text.trim_end().len())
        .filter(|&end| text.is_char_boundary(end))
        .step_by(97)
    {
        assert!(import_text(&text[..end]).is_err(), "up to {end}");
    }
}

/// A song of one part with these measures.
fn song(measures: &str) -> String {
    format!(
        "<score-partwise><part-list><score-part id=\"P1\"><part-name>A</part-name></score-part>\
         </part-list><part id=\"P1\">{measures}</part></score-partwise>"
    )
}

/// An archive that unpacks to far more than a song.
#[test]
fn an_archive_that_unpacks_to_gigabytes_is_refused() {
    let options = zip::write::SimpleFileOptions::default();
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    archive
        .start_file("META-INF/container.xml", options)
        .unwrap();
    archive
        .write_all(b"<container><rootfiles><rootfile full-path=\"a.xml\"/></rootfiles></container>")
        .unwrap();
    archive.start_file("a.xml", options).unwrap();
    archive.write_all(b"<score-partwise>").unwrap();
    let spaces = vec![b' '; 1 << 20];
    for _ in 0..200 {
        archive.write_all(&spaces).unwrap();
    }
    let file = archive.finish().unwrap().into_inner();
    assert!(file.len() < 1 << 20);
    assert!(matches!(import(&file), Err(Error::Damaged(_))));
}

/// The container names itself, or a file that isn't there.
#[test]
fn an_archive_without_its_score_is_an_error() {
    for path in ["META-INF/container.xml", "../../etc/passwd", ""] {
        let options = zip::write::SimpleFileOptions::default();
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive
            .start_file("META-INF/container.xml", options)
            .unwrap();
        write!(
            archive,
            "<container><rootfile full-path=\"{path}\"/></container>"
        )
        .unwrap();
        assert!(import(&archive.finish().unwrap().into_inner()).is_err());
    }
}

#[test]
fn deep_and_wide_files_end() {
    let deep = 1_000_000;
    let text = song(&format!(
        "<measure>{}{}</measure>",
        "<a>".repeat(deep),
        "</a>".repeat(deep)
    ));
    check(text.as_bytes());
    check("<score-partwise>".repeat(deep).as_bytes());
    // Parts by measures: every part has all the bars.
    let one = "<part id=\"a\"><measure/></part>".repeat(255);
    let long = "<measure/>".repeat(19_000);
    let text = format!("<score-partwise>{one}<part id=\"b\">{long}</part></score-partwise>");
    assert!(!check(text.as_bytes()));
}

#[test]
fn lengths_that_no_measure_has_end() {
    let note = |duration: &str| {
        format!(
            "<note><pitch><step>C</step><octave>4</octave></pitch><duration>{duration}</duration></note>"
        )
    };
    for divisions in [
        "1",
        "0",
        "-4",
        "0.000001",
        "2147483647",
        "999999999999999999999",
    ] {
        for duration in [
            "1",
            "0",
            "2147483647",
            "9223372036854775807",
            "1e300",
            "-5",
            "0.3",
        ] {
            let measure = format!(
                "<measure><attributes><divisions>{divisions}</divisions></attributes>{0}\
                 <backup><duration>{duration}</duration></backup>\
                 <forward><duration>{duration}</duration></forward>{0}{1}</measure>",
                note(duration),
                note("1"),
            );
            check(song(&measure.repeat(3)).as_bytes());
        }
    }
    // Lengths that have nothing in common, over and over.
    let odd: String = (0..2000)
        .map(|k| {
            format!(
                "<attributes><divisions>{}</divisions></attributes>{}",
                10_007 + 2 * k,
                note("3")
            )
        })
        .collect();
    check(song(&format!("<measure>{odd}</measure>")).as_bytes());
    for time in [
        "<beats>999999999</beats><beat-type>1</beat-type>",
        "<beats>1</beats><beat-type>0</beat-type>",
        "<beats>0</beats><beat-type>4</beat-type>",
        "<beats>3+3+</beats><beat-type>8</beat-type>",
    ] {
        check(
            song(&format!(
                "<measure><attributes><time>{time}</time></attributes>{}</measure>",
                note("1")
            ))
            .as_bytes(),
        );
    }
}

/// Thousands of notes at once, and marks that never end.
#[test]
fn many_notes_at_once_end() {
    let note = "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>\
                <notations><slur type=\"start\"/><tied type=\"start\"/></notations></note>\
                <backup><duration>1</duration></backup>";
    let marks = "<direction><direction-type><wedge type=\"crescendo\"/></direction-type></direction>\
                 <direction><direction-type><words>a</words></direction-type></direction>";
    for part in [note, marks] {
        check(song(&format!("<measure>{}{note}</measure>", part.repeat(20_000))).as_bytes());
    }
}
