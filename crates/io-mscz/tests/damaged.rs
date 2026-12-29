// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Damaged and hostile files give a song or an error, never a panic, and never more than the
//! size of the file explains.

mod common;

use std::io::{Cursor, Write};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use common::{GUITAR, archive, chord, file, note};
use io_mscz::{Error, import};
use proptest::prelude::*;
use proptest::sample::Index;

const OLD: &[u8] = include_bytes!("files/musescore-3.mscz");
const NEW: &str = include_str!("files/musescore-4.mscx");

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

/// The songs with a line for every element.
fn samples() -> &'static [Vec<String>] {
    static SAMPLES: OnceLock<Vec<Vec<String>>> = OnceLock::new();
    SAMPLES.get_or_init(|| {
        let mut zip = zip::ZipArchive::new(Cursor::new(OLD)).unwrap();
        let name = zip
            .file_names()
            .flatten()
            .find(|n| n.ends_with(".mscx"))
            .unwrap()
            .to_string();
        let old = std::io::read_to_string(zip.by_name(&name).unwrap()).unwrap();
        [old.as_str(), NEW]
            .iter()
            .map(|text| {
                text.replace("><", ">\n<")
                    .lines()
                    .map(String::from)
                    .collect()
            })
            .collect()
    })
}

/// What a value is replaced with.
const VALUES: [&str; 16] = [
    "",
    "0",
    "-1",
    "1",
    "7",
    "127",
    "255",
    "65536",
    "2147483648",
    "-9223372036854775808",
    "9223372036854775807",
    "1e308",
    "NaN",
    "-64/1",
    "1/65535",
    "measure",
];

/// The first value in a line: the text of its element, or else of its first attribute.
fn replaced(line: &str, value: &str) -> Option<String> {
    if let (Some(from), Some(end)) = (line.find('>'), line.rfind("</"))
        && from < end
    {
        return Some(format!("{}{value}{}", &line[..=from], &line[end..]));
    }
    let from = line.find("=\"")? + 2;
    let end = from + line[from..].find('"')?;
    Some(format!("{}{value}{}", &line[..from], &line[end..]))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// The XML stays whole and says something else: values, and lines that are missing, twice
    /// or in another place.
    #[test]
    fn damaged_songs_never_panic(
        sample in any::<Index>(),
        changes in prop::collection::vec((any::<Index>(), any::<Index>(), 0..7u8), 1..10),
    ) {
        let mut lines = sample.get(samples()).clone();
        for (at, other, kind) in changes {
            let (at, to) = (at.index(lines.len()), other.index(lines.len()));
            // A line with a whole element, so that the tree stays one.
            let whole = |line: &str| line.contains("</") && !line.trim_start().starts_with("</")
                || line.contains("/>");
            match kind {
                0 if whole(&lines[at]) => { lines.remove(at); }
                1 if whole(&lines[at]) => { let line = lines[at].clone(); lines.insert(to, line); }
                2 if whole(&lines[to]) && whole(&lines[at]) => lines.swap(at, to),
                _ => if let Some(line) = replaced(&lines[at], other.get(&VALUES)) {
                    lines[at] = line;
                },
            }
        }
        check(lines.join("\n").as_bytes());
    }

    #[test]
    fn damaged_bytes_never_panic(
        packed in any::<bool>(),
        changes in prop::collection::vec((any::<Index>(), any::<u8>()), 1..4),
    ) {
        let mut file = if packed { OLD.to_vec() } else { NEW.as_bytes().to_vec() };
        for (at, byte) in changes {
            let at = at.index(file.len());
            file[at] = byte;
        }
        check(&file);
    }
}

#[test]
fn files_that_end_early_give_errors() {
    for end in (0..OLD.len()).step_by(41) {
        assert!(import(&OLD[..end]).is_err(), "up to {end}");
    }
    let text = NEW.trim_end();
    for end in (0..text.len()).step_by(97) {
        assert!(import(&text.as_bytes()[..end]).is_err(), "up to {end}");
    }
}

/// An archive that unpacks to far more than a song.
#[test]
fn an_archive_that_unpacks_to_gigabytes_is_refused() {
    let options = zip::write::SimpleFileOptions::default();
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    archive.start_file("a.mscx", options).unwrap();
    archive.write_all(b"<museScore version=\"4.40\">").unwrap();
    let spaces = vec![b' '; 1 << 20];
    for _ in 0..200 {
        archive.write_all(&spaces).unwrap();
    }
    let file = archive.finish().unwrap().into_inner();
    assert!(file.len() < 1 << 20);
    assert!(matches!(import(&file), Err(Error::Damaged(_))));
}

/// Entities that become a billion others are not read at all.
#[test]
fn entities_are_not_followed() {
    let text = NEW.replacen(
        "<museScore",
        "<!DOCTYPE a [<!ENTITY a \"aaaaaaaaaa\"><!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;\">\
         <!ENTITY c SYSTEM \"file:///etc/passwd\">]><museScore",
        1,
    );
    assert_ne!(text, NEW);
    let text = text.replacen("Harbour Lights", "&b;&c;", 1);
    assert!(import(text.as_bytes()).is_err());
    assert!(import(&archive(&[("a.mscx", text.as_bytes())])).is_err());
}

/// Signs that repeat measures double the song with each one.
#[test]
fn repeated_measures_do_not_grow_without_end() {
    let voice = |content: &str| format!("<Measure><voice>{content}</voice></Measure>");
    let full = voice(&chord("16th", &note(2, 1, "")).repeat(200));
    let same = voice("<MeasureRepeat><subtype>1</subtype></MeasureRepeat>");
    let song = |count: usize| file("4.40", GUITAR, &(full.clone() + &same.repeat(count)));
    assert!(check(song(20).as_bytes()));
    let error = import(song(2000).as_bytes()).unwrap_err();
    assert!(matches!(error, Error::Damaged(_)));
}

#[test]
fn songs_of_many_parts_or_measures_are_refused() {
    let parts = "<Part><Staff id=\"1\"/></Part>".repeat(300);
    let text = format!(
        "<museScore version=\"4.40\"><Score>{parts}<Staff id=\"1\"><Measure/></Staff></Score></museScore>"
    );
    assert!(matches!(import(text.as_bytes()), Err(Error::Damaged(_))));
    let text = file("4.40", GUITAR, &"<Measure/>".repeat(20_001));
    assert!(matches!(import(text.as_bytes()), Err(Error::Damaged(_))));
}
