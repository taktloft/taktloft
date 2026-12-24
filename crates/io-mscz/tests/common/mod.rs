// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Small MuseScore songs for the tests.

#![allow(dead_code)]

use std::io::{Cursor, Write};

use io_mscz::{Import, import};
use model::{Beat, ImportIssue, Note, Score};

pub const GUITAR: &str = "<Staff id=\"1\"><StaffType group=\"tablature\"><lines>6</lines>\
    </StaffType></Staff><trackName>Guitar</trackName><Instrument><StringData>\
    <string>40</string><string>45</string><string>50</string><string>55</string>\
    <string>59</string><string>64</string></StringData>\
    <Channel><program value=\"25\"/></Channel></Instrument>";
pub const PIANO: &str = "<Staff id=\"1\"><StaffType group=\"pitched\"/></Staff>\
    <Instrument><longName>Piano</longName></Instrument>";

/// A file of a version with a part (its content) and the content of its staff.
pub fn file(version: &str, part: &str, staff: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><museScore version=\"{version}\"><Score><Part>{part}</Part>\
         <Staff id=\"1\">{staff}</Staff></Score></museScore>"
    )
}

/// A guitar's song; every string is the content of a measure's first voice.
pub fn guitar(version: &str, measures: &[&str]) -> Import {
    let voice = |m: &&str| format!("<Measure><voice>{m}</voice></Measure>");
    let staff: String = measures.iter().map(voice).collect();
    import(file(version, GUITAR, &staff).as_bytes()).unwrap()
}

/// A note at a string (0 is the highest) and fret, with more elements.
pub fn note(string: usize, fret: i32, more: &str) -> String {
    let pitch = [64, 59, 55, 50, 45, 40][string] + fret;
    format!("<Note>{more}<pitch>{pitch}</pitch><fret>{fret}</fret><string>{string}</string></Note>")
}

pub fn chord(value: &str, content: &str) -> String {
    format!("<Chord><durationType>{value}</durationType>{content}</Chord>")
}

/// The start of a line, this many measures and this fraction long.
pub fn start(kind: &str, content: &str, measures: i32, fraction: &str) -> String {
    format!(
        "<Spanner type=\"{kind}\"><{kind}>{content}</{kind}><next><location>\
         <measures>{measures}</measures><fractions>{fraction}</fractions></location></next>\
         </Spanner>"
    )
}

pub fn end(kind: &str) -> String {
    format!("<Spanner type=\"{kind}\"><prev><location/></prev></Spanner>")
}

pub fn beats(score: &Score, bar: usize) -> &[Beat] {
    &score.tracks[0].staves[0].bars[bar].voices[0].beats
}

pub fn first(import: &Import) -> &Note {
    &beats(&import.score, 0)[0].notes[0]
}

pub fn issues(import: &Import) -> Vec<(ImportIssue, usize)> {
    import.report.iter().collect()
}

pub fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let options = zip::write::SimpleFileOptions::default();
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in entries {
        archive.start_file(*name, options).unwrap();
        archive.write_all(content).unwrap();
    }
    archive.finish().unwrap().into_inner()
}
