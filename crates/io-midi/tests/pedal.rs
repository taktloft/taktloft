// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sustain pedal in MIDI files (#238): controller 64.

use model::{ImportIssue, Pedal};
use timing::Rational;

/// A file with one bar of quarters C4 of a program; `pedal`: at which tick (96 a quarter) the
/// controller gets which value.
fn file(program: u8, pedal: &[(u32, u8)]) -> Vec<u8> {
    let mut events: Vec<(u32, u8, Vec<u8>)> = vec![(0, 0, vec![0xC0, program])];
    for quarter in 0..4 {
        events.push((quarter * 96 + 96, 1, vec![0x80, 60, 0]));
        events.push((quarter * 96, 3, vec![0x90, 60, 100]));
    }
    events.extend(
        pedal
            .iter()
            .map(|&(at, value)| (at, 2, vec![0xB0, 64, value])),
    );
    events.sort_by_key(|(at, rank, _)| (*at, *rank));
    let mut track = Vec::new();
    let mut last = 0;
    for (at, _, data) in events {
        let wait = at - last;
        if wait >= 128 {
            track.push(0x80 | (wait >> 7) as u8);
        }
        track.push((wait & 0x7F) as u8);
        track.extend(data);
        last = at;
    }
    track.extend([0, 0xFF, 0x2F, 0]);
    let mut file = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
    file.extend((track.len() as u32).to_be_bytes());
    file.extend(track);
    file
}

/// The marks of the bar by quarter, and how often the import left a pedal out.
fn read(program: u8, pedal: &[(u32, u8)]) -> (Vec<(i64, Pedal)>, usize) {
    let import = io_midi::import(&file(program, pedal)).unwrap();
    let score = &import.score;
    let marks = score.pedals_in(&score.tracks[0], 0).into_iter();
    let marks = marks.map(|(at, mark)| ((at * Rational::integer(4)).num(), mark));
    (marks.collect(), import.report.count(ImportIssue::Pedal))
}

#[test]
fn the_pedal_is_down_from_the_middle_of_its_way() {
    let marks = vec![(0, Pedal::Down), (2, Pedal::Up)];
    // Half pedals on the way down and up are one move.
    let values = [(0, 30), (2, 64), (4, 127), (190, 90), (192, 63), (194, 0)];
    assert_eq!(read(0, &values), (marks, 0));
    assert_eq!(read(0, &[(0, 63), (96, 20)]), (vec![], 0));
}

#[test]
fn a_foot_that_comes_down_late_renews_the_pedal() {
    let change = vec![(0, Pedal::Down), (2, Pedal::Change)];
    // 23 ticks are a little less than a sixteenth.
    assert_eq!(read(0, &[(0, 127), (192, 0), (215, 127)]), (change, 0));
    let apart = vec![(0, Pedal::Down), (1, Pedal::Up), (2, Pedal::Down)];
    assert_eq!(read(0, &[(0, 127), (96, 0), (192, 127)]), (apart, 0));
}

#[test]
fn a_pedal_too_short_for_a_mark_is_reported() {
    let values = [(0, 127), (20, 0), (96, 127), (192, 0)];
    let marks = vec![(1, Pedal::Down), (2, Pedal::Up)];
    assert_eq!(read(0, &values), (marks, 1));
}

#[test]
fn a_guitar_has_no_pedal() {
    assert_eq!(read(25, &[(0, 127), (192, 0)]), (vec![], 1));
    assert_eq!(read(25, &[(0, 0), (192, 0)]), (vec![], 0));
}
