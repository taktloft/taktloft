// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal and the fingers of a piano (#238).

use std::collections::BTreeSet;

use io_musicxml::Staves;
use model::{ExportIssue, ImportIssue, InstrumentKind, Pedal, Score};
use timing::Rational;

/// Two bars of a part with two staves: a whole note in the right hand's first bar, four
/// quarters elsewhere, with `first` before the notes of bar 1 and `second` before those of
/// bar 2, and `technical` on the first note.
fn piano(program: u8, first: &str, second: &str, technical: &str) -> String {
    let note = |staff: u8, octave: u8, length: u8, kind: &str, marks: &str| {
        format!(
            "<note><pitch><step>C</step><octave>{octave}</octave></pitch>\
             <duration>{length}</duration><voice>{}</voice><type>{kind}</type>\
             <staff>{staff}</staff>{marks}</note>",
            staff * 4 - 3
        )
    };
    let quarters = |staff, octave| note(staff, octave, 1, "quarter", "").repeat(4);
    let marks = format!("<notations><technical>{technical}</technical></notations>");
    let back = "<backup><duration>4</duration></backup>";
    format!(
        "<score-partwise version=\"4.0\"><part-list><score-part id=\"P1\">\
         <part-name>Keys</part-name><midi-instrument id=\"P1-I1\"><midi-program>{}\
         </midi-program></midi-instrument></score-part></part-list><part id=\"P1\">\
         <measure number=\"1\"><attributes><divisions>1</divisions><time><beats>4</beats>\
         <beat-type>4</beat-type></time><staves>2</staves><clef number=\"1\"><sign>G</sign>\
         <line>2</line></clef><clef number=\"2\"><sign>F</sign><line>4</line></clef>\
         </attributes>{first}{}{back}{}</measure><measure number=\"2\">{second}{}{back}{}\
         </measure></part></score-partwise>",
        program + 1,
        note(1, 5, 4, "whole", &marks),
        quarters(2, 3),
        quarters(1, 5),
        quarters(2, 3),
    )
}

/// A written pedal mark `offset` quarters from where it stands.
fn pedal(kind: &str, offset: u8) -> String {
    format!(
        "<direction><direction-type><pedal type=\"{kind}\" line=\"yes\"/></direction-type>\
         <offset>{offset}</offset><staff>2</staff></direction>"
    )
}

/// What `<sound>` says without a written mark.
fn damper(value: &str, offset: u8) -> String {
    format!(
        "<direction><direction-type><words> </words></direction-type><offset>{offset}</offset>\
         <sound damper-pedal=\"{value}\"/></direction>"
    )
}

/// The marks of a song's first track: the bar, the quarter in it, and the mark.
fn marks(score: &Score) -> Vec<(usize, i64, Pedal)> {
    let track = &score.tracks[0];
    let bars = 0..score.master_bars.len();
    let marks = bars.flat_map(|bar| {
        let here = score.pedals_in(track, bar).into_iter();
        here.map(move |(at, mark)| (bar, (at * Rational::integer(4)).num(), mark))
    });
    marks.collect()
}

fn export(score: &Score) -> String {
    io_musicxml::export(score.clone(), None, Staves::Shown, &mut |_| true).unwrap()
}

#[test]
fn written_pedals_are_read_and_written() {
    use Pedal::{Change, Down, Up};
    let first = pedal("start", 1) + &pedal("continue", 2) + &pedal("change", 3);
    let second = pedal("stop", 2) + &pedal("start", 3);
    let import = io_musicxml::import_text(&piano(0, &first, &second, "")).unwrap();
    assert_eq!(import.report.count(ImportIssue::Pedal), 0);
    let expected = [(0, 1, Down), (0, 3, Change), (1, 2, Up), (1, 3, Down)];
    assert_eq!(marks(&import.score), expected);
    let issues = io_musicxml::issues(&import.score, None, Staves::Shown);
    assert_eq!(issues, BTreeSet::<ExportIssue>::new());
    // Below the lower staff; a pedal that is down at the end comes up there.
    let xml = export(&import.score);
    let kinds = |kind: &str| xml.matches(&format!("<pedal type=\"{kind}\"")).count();
    assert_eq!(["start", "change", "stop"].map(kinds), [2, 1, 2]);
    assert_eq!(xml.matches("<sound damper-pedal=\"yes\"").count(), 3);
    assert_eq!(xml.matches("<sound damper-pedal=\"no\"").count(), 2);
    let after = xml.split("<pedal ").skip(1);
    for direction in after {
        let direction = direction.split("</direction>").next().unwrap();
        assert!(direction.contains("<staff>2</staff>"), "{direction}");
    }
    let again = io_musicxml::import_text(&xml).unwrap();
    assert_eq!(marks(&again.score), expected);
}

#[test]
fn a_stop_and_a_start_together_are_a_change_and_their_sound_says_the_same() {
    let sound = "<sound damper-pedal=\"yes\"/></direction>";
    let with_sound = pedal("start", 2).replace("</direction>", sound);
    let first = pedal("start", 0) + &pedal("stop", 2) + &with_sound;
    let import = io_musicxml::import_text(&piano(0, &first, "", "")).unwrap();
    let expected = [(0, 0, Pedal::Down), (0, 2, Pedal::Change)];
    assert_eq!(marks(&import.score), expected);
}

#[test]
fn a_pedal_that_only_sounds_is_read_too() {
    let first = damper("yes", 0) + &damper("0", 1) + &damper("63.5", 3);
    let second = "<sound damper-pedal=\"no\"/>";
    let import = io_musicxml::import_text(&piano(0, &first, second, "")).unwrap();
    let up = (1, 0, Pedal::Up);
    let expected = [
        (0, 0, Pedal::Down),
        (0, 1, Pedal::Up),
        (0, 3, Pedal::Down),
        up,
    ];
    assert_eq!(marks(&import.score), expected);
}

#[test]
fn other_pedals_and_those_of_a_guitar_are_reported() {
    let import = io_musicxml::import_text(&piano(0, &pedal("sostenuto", 0), "", "")).unwrap();
    assert_eq!(import.report.count(ImportIssue::Pedal), 1);
    assert_eq!(marks(&import.score), []);
    let first = pedal("start", 0) + &pedal("stop", 2);
    let import = io_musicxml::import_text(&piano(25, &first, "", "<fingering>3</fingering>"));
    let import = import.unwrap();
    assert_eq!(import.report.count(ImportIssue::Pedal), 2);
    assert_eq!(import.report.count(ImportIssue::Fingering), 1);
    assert_eq!(marks(&import.score), []);
    assert_eq!(finger(&import.score), None);
}

fn finger(score: &Score) -> Option<u8> {
    let note = &score.tracks[0].staves[0].bars[0].voices[0].beats[0].notes[0];
    note.effects.finger
}

#[test]
fn fingers_are_read_and_written() {
    let read = |text: &str| {
        let technical = format!("<fingering>{text}</fingering>");
        let import = io_musicxml::import_text(&piano(0, "", "", &technical)).unwrap();
        assert_eq!(
            import.score.tracks[0].instrument.kind,
            InstrumentKind::Pitched
        );
        (import.report.count(ImportIssue::Fingering), import.score)
    };
    for (text, expected) in [("1", 1), ("5", 5)] {
        let (issues, score) = read(text);
        assert_eq!((issues, finger(&score)), (0, Some(expected)));
        let again = io_musicxml::import_text(&export(&score)).unwrap();
        assert_eq!(finger(&again.score), Some(expected));
    }
    for text in ["0", "6", "1-2"] {
        let (issues, score) = read(text);
        assert_eq!((issues, finger(&score)), (1, None), "{text}");
    }
}

#[test]
fn a_pedal_too_short_for_a_mark_is_reported() {
    // One whole note in both hands, so there is no beat where the pedal comes up again.
    let whole = piano(0, &(pedal("start", 0) + &pedal("stop", 1)), "", "");
    let quarters = "<note><pitch><step>C</step><octave>3</octave></pitch>\
                    <duration>1</duration><voice>5</voice><type>quarter</type>\
                    <staff>2</staff></note>";
    let whole = whole.replacen(&quarters.repeat(4), "", 1);
    let import = io_musicxml::import_text(&whole).unwrap();
    assert_eq!(marks(&import.score), []);
    assert_eq!(import.report.count(ImportIssue::Pedal), 1);
}
