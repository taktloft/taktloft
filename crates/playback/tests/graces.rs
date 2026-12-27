// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! When grace notes sound (#797): before or on their beat, for their note value, in time that
//! they take from the note next to them.

#[allow(dead_code, reason = "these tests need a part of it")]
mod common;

use common::*;
use model::NoteValue::{Eighth, Half, Quarter, Sixteenth};
use model::{Beat, Grace, IdGen, NoteValue};

struct Song {
    ids: IdGen,
    bars: Vec<Vec<Beat>>,
    fret: u8,
}

impl Song {
    fn new() -> Song {
        Song {
            ids: IdGen::default(),
            bars: vec![Vec::new()],
            fret: 0,
        }
    }

    /// A note with the next fret.
    fn note(mut self, value: NoteValue) -> Song {
        let note = note(&mut self.ids, 0, self.fret, fx());
        let beat = beat(&mut self.ids, value, Default::default(), vec![note]);
        self.fret += 1;
        self.bars.last_mut().unwrap().push(beat);
        self
    }

    fn notes(self, count: usize, value: NoteValue) -> Song {
        (0..count).fold(self, |song, _| song.note(value))
    }

    /// A grace note as Taktloft makes it.
    fn grace(self, value: NoteValue, grace: Grace) -> Song {
        let mut song = self.imported(value, grace);
        song.last().marks.grace_by_value = true;
        song
    }

    /// A grace note as an import makes it.
    fn imported(self, value: NoteValue, grace: Grace) -> Song {
        let mut song = self.note(value);
        song.last().grace = Some(grace);
        song
    }

    fn bar(mut self) -> Song {
        self.bars.push(Vec::new());
        self
    }

    fn last(&mut self) -> &mut Beat {
        self.bars.last_mut().unwrap().last_mut().unwrap()
    }

    /// Where the notes start and end, in quarters, in the order they are written.
    fn played(self) -> Vec<(f64, f64)> {
        let order: Vec<_> = self.bars.iter().flatten().map(|b| b.notes[0].id).collect();
        let part = compile_bars(self.bars);
        let quarters = |t: f64| (t * 2.0 * 1e6).round() / 1e6;
        order
            .iter()
            .filter_map(|id| part.notes.iter().find(|n| n.id == *id))
            .map(|n| (quarters(n.start), quarters(n.start + n.length)))
            .collect()
    }
}

const BEFORE: Grace = Grace::BeforeBeat;
const ON: Grace = Grace::OnBeat;

#[test]
fn a_grace_note_before_the_beat_takes_its_note_value_from_the_note_before() {
    let song = Song::new().note(Quarter).grace(Sixteenth, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played, [(0.0, 0.75), (0.75, 1.0), (1.0, 2.0)]);
}

#[test]
fn it_takes_half_of_that_note_at_most() {
    let song = Song::new().note(Quarter).grace(Half, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played, [(0.0, 0.5), (0.5, 1.0), (1.0, 2.0)]);
}

#[test]
fn several_play_one_after_the_other_and_share_the_time() {
    let song = Song::new()
        .note(Quarter)
        .grace(Sixteenth, BEFORE)
        .grace(Sixteenth, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played, [(0.0, 0.5), (0.5, 0.75), (0.75, 1.0), (1.0, 2.0)]);
    // An eighth and a sixteenth in half a quarter: each two thirds of its value.
    let song = Song::new()
        .note(Quarter)
        .grace(Eighth, BEFORE)
        .grace(Sixteenth, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played[0], (0.0, 0.5));
    assert_eq!(played[1], (0.5, 0.833333));
    assert_eq!(played[2], (0.833333, 1.0));
}

#[test]
fn a_grace_note_on_the_beat_delays_its_note() {
    let song = Song::new().note(Quarter).grace(Sixteenth, ON);
    let played = song.note(Quarter).played();
    assert_eq!(played, [(0.0, 1.0), (1.0, 1.25), (1.25, 2.0)]);
    let song = Song::new().note(Quarter).grace(Quarter, ON);
    let played = song.note(Quarter).played();
    assert_eq!(played, [(0.0, 1.0), (1.0, 1.5), (1.5, 2.0)]);
}

#[test]
fn imported_grace_notes_are_32nds_and_the_note_before_rings_on() {
    let song = Song::new().note(Quarter).imported(Eighth, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played, [(0.0, 1.0), (0.875, 1.0), (1.0, 2.0)]);
    let song = Song::new().note(Quarter).imported(Eighth, ON);
    let played = song.note(Quarter).played();
    assert_eq!(played, [(0.0, 1.0), (1.0, 1.125), (1.125, 2.0)]);
}

/// Before the bar line and after it: the ones that open the next bar come last.
#[test]
fn grace_notes_reach_over_the_bar_line() {
    let song = Song::new()
        .notes(4, Quarter)
        .grace(Sixteenth, BEFORE)
        .bar()
        .notes(1, Quarter);
    let played = song.played();
    assert_eq!(played[3..], [(3.0, 3.75), (3.75, 4.0), (4.0, 5.0)]);

    let song = Song::new().notes(4, Quarter).bar().grace(Sixteenth, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played[3..], [(3.0, 3.75), (3.75, 4.0), (4.0, 5.0)]);

    let song = Song::new()
        .notes(4, Quarter)
        .grace(Sixteenth, BEFORE)
        .bar()
        .grace(Sixteenth, BEFORE);
    let played = song.note(Quarter).played();
    let expected = [(3.0, 3.5), (3.5, 3.75), (3.75, 4.0), (4.0, 5.0)];
    assert_eq!(played[3..], expected);

    // After a bar that isn't full, its silence gives the time.
    let song = Song::new().note(Quarter).bar().grace(Sixteenth, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played, [(0.0, 1.0), (3.75, 4.0), (4.0, 5.0)]);
}

/// Nothing is before the first beat of the song, so its grace notes are played on it.
#[test]
fn at_the_start_of_the_song_grace_notes_play_on_the_beat() {
    let song = Song::new().grace(Sixteenth, BEFORE);
    let played = song.notes(2, Quarter).played();
    assert_eq!(played, [(0.0, 0.25), (0.25, 1.0), (1.0, 2.0)]);
}

#[test]
fn a_note_held_over_a_grace_note_does_not_end() {
    let mut song = Song::new()
        .note(Quarter)
        .grace(Sixteenth, BEFORE)
        .note(Quarter);
    let held = song.bars[0][0].notes[0].pitch;
    let next = &mut song.last().notes[0];
    (next.pitch, next.tied) = (held, true);
    assert_eq!(song.played(), [(0.0, 2.0), (0.75, 1.0)]);
}

/// A grace note as long as a half note takes half of what is before it, and no more.
#[test]
fn half_of_the_note_before_is_the_most_wherever_that_note_is() {
    let song = Song::new().notes(2, Quarter).grace(Half, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played[1..], [(1.0, 1.5), (1.5, 2.0), (2.0, 3.0)]);
    // Over the bar line: of the last note, or of the silence after it.
    let song = Song::new().notes(4, Quarter).bar().grace(Half, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played[3..], [(3.0, 3.5), (3.5, 4.0), (4.0, 5.0)]);
    let song = Song::new().notes(3, Quarter).bar().grace(Half, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played[2..], [(2.0, 3.0), (3.5, 4.0), (4.0, 5.0)]);
}

#[test]
fn an_imported_grace_note_lets_the_note_before_the_bar_line_ring_on() {
    let song = Song::new().notes(4, Quarter).bar().imported(Eighth, BEFORE);
    let played = song.note(Quarter).played();
    assert_eq!(played[3..], [(3.0, 4.0), (3.875, 4.0), (4.0, 5.0)]);
}

/// A note between two grace notes keeps some of its time.
#[test]
fn a_note_between_grace_notes_is_still_heard() {
    let song = Song::new().notes(3, Quarter).grace(Quarter, ON);
    let song = song.note(Quarter).bar().grace(Half, BEFORE);
    let played = song.note(Quarter).played();
    let expected = [(3.0, 3.5), (3.5, 3.75), (3.5, 4.0), (4.0, 5.0)];
    assert_eq!(played[3..], expected);
}

/// With nothing before or after it, there is no time for it.
#[test]
fn a_grace_note_alone_is_silent() {
    let part = compile_bars(Song::new().grace(Sixteenth, BEFORE).bars);
    assert!(part.notes.is_empty(), "{:?}", part.notes);
}
