// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The main song of `docs/testing/m06/README.md` (#746): the signs of the milestone in one song.
//! Its bars come from the songs of the single checklists, and its tracks from the main song of
//! the milestone before.
//!
//! After a change, write the file again and check the steps:
//!
//! ```text
//! TAKTLOFT_UPDATE_SONG=1 cargo test -p engine --test checklist_m06
//! ```

use checklist::taktloft_file;
use engine::Engine;
use model::*;
use timing::Rational;

#[path = "fixtures/checklist.rs"]
#[expect(dead_code, reason = "this song has no files for other programs")]
mod checklist;
#[path = "fixtures/clefs.rs"]
mod clefs;
#[path = "fixtures/guitar_marks.rs"]
mod guitar_marks;
#[path = "fixtures/m05_song.rs"]
mod m05_song;
#[path = "fixtures/tuplets.rs"]
mod tuplets;

/// The pickup and 24 bars: an index is the bar's number in the score.
const BARS: usize = 25;
/// The chord of every bar for the rhythm guitar and the bass.
const HARMONY: [&str; BARS] = [
    "Em", "Em", "Em", "C", "G", "C", "G", "Am", "Em", // pickup, A
    "C", "Am", "G", "C", "Em", // B
    "Am", "C", "Em", "Em", "Em", "Am", "C", "G", // C
    "Am", "C", "Em", // D
];

use NoteValue::{Eighth, Half, Quarter, Whole};

struct Writer {
    ids: IdGen,
}

impl Writer {
    fn beat(&mut self, value: NoteValue, pitches: &[NotePitch]) -> Beat {
        let notes = pitches.iter().map(|&pitch| Note {
            id: self.ids.next_id(),
            pitch,
            tied: false,
            effects: NoteEffects::default(),
        });
        let notes = notes.collect();
        Beat {
            id: self.ids.next_id(),
            duration: Duration {
                value,
                dots: 0,
                tuplet: None,
            },
            grace: None,
            dynamic: Dynamic::MF,
            stroke: None,
            marks: BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
            notes,
        }
    }

    fn line(&mut self, value: NoteValue, notes: &[(u8, u8)]) -> Vec<Voice> {
        let fretted = |&(string, fret): &(u8, u8)| NotePitch::Fretted { string, fret };
        let beats = notes.iter().map(|n| self.beat(value, &[fretted(n)]));
        one(beats.collect())
    }

    /// The same beats as objects of their own.
    fn copy(&mut self, voices: &[Voice]) -> Vec<Voice> {
        let mut voices = voices.to_vec();
        for beat in voices.iter_mut().flat_map(|v| &mut v.beats) {
            beat.id = self.ids.next_id();
            for note in &mut beat.notes {
                note.id = self.ids.next_id();
            }
        }
        voices
    }

    fn guitar(&mut self, bars: &mut [Bar]) {
        bars[0].voices = self.line(Quarter, &[(1, 2)]);
        bars[1].voices = self.line(Quarter, &[(0, 0), (1, 2), (2, 2), (1, 2)]);
        for bar in [3, 5] {
            let up = [3, 5, 2, 3, 5, 3, 2, 0].map(|fret| (1, fret));
            bars[bar].voices = self.line(Eighth, &up);
        }
        for bar in [4, 6] {
            bars[bar].voices = self.line(Quarter, &[(2, 0), (2, 2), (2, 4), (2, 5)]);
        }
        let from = |song: &Score, bar: usize| song.tracks[0].staves[0].bars[bar].clone();
        let (tuplets, clefs, marks) = (tuplets::score(), clefs::score(), guitar_marks::score());
        bars[7] = from(&tuplets, 2);
        bars[7].voices[0].beats[2].notes.clear();
        bars[8] = from(&tuplets, 1);
        // Octave signs; the plain treble clef is for one bar.
        for (bar, there) in [(9, 1), (10, 2), (11, 6), (12, 3), (13, 0)] {
            bars[bar] = from(&clefs, there);
        }
        // Slashes, vibratos, golpes, rasgueados, pick scrapes, a slur over two bar lines, a dip.
        for (bar, there) in [
            (14, 1),
            (15, 2),
            (16, 3),
            (17, 4),
            (18, 5),
            (19, 6),
            (21, 7),
        ] {
            bars[bar] = from(&marks, there);
        }
        bars[20].voices = self.copy(&bars[19].voices);

        bars[22].voices = self.line(Quarter, &[(3, 5), (3, 7), (4, 5), (4, 8)]);
        let beats = &mut bars[22].voices[0].beats;
        beats[0].notes[0].effects.trill = Some(7);
        beats[1].marks.tremolo_picking = 3;
        for beat in &mut beats[..3] {
            beat.marks.hairpin = Some(Hairpin::Crescendo);
        }
        beats[3].dynamic = Dynamic::FF;
        bars[23].voices = self.copy(&bars[15].voices);
        bars[24].voices = self.copy(&marks.tracks[1].staves[0].bars[0].voices);
        bars[24].voices[0].beats[0].text = "let it ring".into();
    }

    /// Strums as a line of slashes, with the names of the chords.
    fn rhythm(&mut self, staff: &mut Staff) {
        for (bar, name) in HARMONY.iter().enumerate().skip(1) {
            let chord = staff.chords.iter().find(|c| c.name == *name).unwrap();
            let frets = chord.diagram.frets.iter().enumerate();
            let notes = frets.filter_map(|(string, fret)| {
                let (string, fret) = (string as u8, (*fret)?);
                Some(NotePitch::Fretted { string, fret })
            });
            let notes: Vec<_> = notes.collect();
            let id = chord.id;
            let values: &[NoteValue] = match bar {
                24 => &[Whole],
                _ => &[Quarter, Eighth, Eighth, Half],
            };
            let mut beats: Vec<_> = values.iter().map(|&v| self.beat(v, &notes)).collect();
            beats[0].chord = Some(id);
            staff.bars[bar].voices = one(beats);
        }
    }

    /// Held notes, with the clefs of the cello.
    fn cello(&mut self, bars: &mut [Bar]) {
        let clefs = clefs::score();
        for (bar, there) in (9..).zip(&clefs.tracks[1].staves[0].bars) {
            bars[bar] = there.clone();
        }
        for bar in (1..9).chain(18..BARS) {
            let midi = match HARMONY[bar] {
                "C" => 36,
                "G" => 43,
                "Am" => 45,
                _ => 40,
            };
            bars[bar].voices = one(vec![self.beat(Whole, &[NotePitch::Pitched { midi }])]);
        }
    }

    fn bass(&mut self, bars: &mut [Bar]) {
        for (bar, name) in HARMONY.iter().enumerate().skip(1) {
            let root = match *name {
                "C" => (1, 3),
                "G" => (0, 3),
                "Am" => (1, 0),
                _ => (0, 0),
            };
            bars[bar].voices = match bar {
                24 => self.line(Whole, &[root]),
                _ => self.line(Eighth, &[root; 8]),
            };
        }
    }

    /// The beat of the other song, written as slashes in bars 14 to 16.
    fn drums(&mut self, bars: &mut [Bar], beat: &[Voice], last: &[Voice]) {
        for (bar, there) in bars.iter_mut().enumerate().skip(1) {
            there.voices = self.copy(if bar == 24 { last } else { beat });
            for beat in there.voices.iter_mut().flat_map(|v| &mut v.beats) {
                beat.marks.slashed = (14..17).contains(&bar);
            }
        }
    }
}

fn one(beats: Vec<Beat>) -> Vec<Voice> {
    vec![Voice { slot: 0, beats }]
}

fn similes(bars: &mut [Bar]) {
    for (bar, sign) in [
        (2, Simile::Single),
        (5, Simile::DoubleFirst),
        (6, Simile::DoubleSecond),
    ] {
        bars[bar].voices.clear();
        bars[bar].simile = Some(sign);
    }
}

fn master_bars(score: &mut Score) {
    let plain = score.master_bars[0].properties();
    score.master_bars.truncate(BARS);
    for bar in &mut score.master_bars {
        bar.set_properties(plain.clone());
    }
    let bars = &mut score.master_bars;
    bars[0].pickup = true;
    let holds = [FermataKind::Short, FermataKind::Medium, FermataKind::Long];
    for (bar, kind) in [8, 13, 24].into_iter().zip(holds) {
        let at = if bar == 24 {
            Rational::ZERO
        } else {
            Rational::new(3, 4)
        };
        bars[bar].fermatas = vec![Fermata::new(at, kind)];
    }
    bars[9].repeat_start = true;
    bars[12].alternate_endings = 0b011;
    bars[12].repeat_end = Some(3);
    bars[13].alternate_endings = 0b100;
    bars[14].targets = vec![DirectionTarget::Segno];
    bars[17].jumps = vec![DirectionJump::DaCoda];
    bars[22].jumps = vec![DirectionJump::DalSegnoAlCoda];
    bars[23].targets = vec![DirectionTarget::Coda];
}

fn song() -> Score {
    let mut score = m05_song::score();
    let of = |bar: usize| score.tracks[4].staves[0].bars[bar - 1].voices.clone();
    let (beat, last) = (of(10), of(52));
    master_bars(&mut score);
    score.tempo_changes.truncate(1);
    score.sections.truncate(4);
    for (section, (bar, name)) in
        score
            .sections
            .iter_mut()
            .zip([(1, "Time"), (9, "Clefs"), (14, "Techniques"), (23, "Coda")])
    {
        section.first_bar = bar;
        section.name = name.into();
        section.groove = None;
    }
    score.meta = Meta {
        title: "High Tide, Tin Roof".into(),
        subtitle: "A song to test Taktloft with".into(),
        artist: "The Loft Mice".into(),
        ..Meta::default()
    };
    for bars in score.tracks.iter_mut().map(|t| &mut t.staves[0].bars) {
        bars.truncate(BARS);
        for bar in bars {
            bar.voices.clear();
        }
    }

    let mut writer = Writer {
        ids: IdGen::new(746),
    };
    let chords = score.tracks[0].staves[0].chords.clone();
    let [guitar, rhythm, cello, bass, drums] = &mut score.tracks[..] else {
        unreachable!()
    };
    guitar.staves[0].chords.clear();
    writer.guitar(&mut guitar.staves[0].bars);
    rhythm.name = "Rhythm guitar".into();
    rhythm.short_name = "Rh.".into();
    rhythm.notation = Notation {
        standard: false,
        tab: false,
        slash: true,
    };
    rhythm.staves[0].chords = chords;
    writer.rhythm(&mut rhythm.staves[0]);
    cello.name = "Cello".into();
    cello.short_name = "Vc.".into();
    cello.instrument = clefs::score().tracks[1].instrument.clone();
    for bar in &mut cello.staves[0].bars {
        bar.clef = Clef::Bass;
    }
    writer.cello(&mut cello.staves[0].bars);
    writer.bass(&mut bass.staves[0].bars);
    writer.drums(&mut drums.staves[0].bars, &beat, &last);
    for track in [guitar, bass, drums] {
        similes(&mut track.staves[0].bars);
    }
    score
}

#[test]
fn the_file_is_the_song() {
    taktloft_file("m06-test-song.tlft", song());
}

#[test]
fn the_bars_are_full_and_no_object_is_there_twice() {
    let song = song();
    let mut ids = std::collections::HashSet::new();
    for track in &song.tracks {
        assert_eq!(track.staves[0].bars.len(), BARS);
        for (n, bar) in track.staves[0].bars.iter().enumerate().skip(1) {
            for voice in &bar.voices {
                let fill: Rational = voice.beats.iter().map(|b| b.bar_fill()).sum();
                assert_eq!(fill, Rational::ONE, "{}, bar {n}", track.name);
            }
            for beat in bar.beats() {
                assert!(ids.insert(beat.id));
                assert!(beat.notes.iter().all(|n| ids.insert(n.id)));
            }
        }
    }
    assert_eq!(song.bar_length(0), Rational::new(1, 4));
    assert_eq!(song.bar_number(24), 24);
}

fn order(score: &Score) -> Vec<usize> {
    let order = playback::play_order(score);
    order.iter().map(|o| o.bar).collect()
}

/// The endings, then the jump back to the sign, on to the coda.
#[test]
fn the_song_is_played_in_this_order() {
    let order = order(&song());
    let expected = (0..=12)
        .chain(9..=12)
        .chain(9..=11)
        .chain(13..=22)
        .chain(14..=17)
        .chain(23..=24);
    assert_eq!(order, expected.collect::<Vec<_>>());
}

/// Saved for another program and opened again, the song has the same signs and is played in the
/// same order.
#[test]
fn the_exports_have_the_same_signs() {
    let song = song();
    let gp = io_gp::export(song.clone(), None, &mut |_| true);
    let staves = io_musicxml::Staves::Shown;
    let musicxml = io_musicxml::export(song.clone(), None, staves, &mut |_| true);
    for file in [gp.unwrap().unwrap(), musicxml.unwrap().into_bytes()] {
        let (opened, _) = Engine::from_bytes(&file).unwrap();
        let read = opened.document().score();
        assert_eq!(order(read), order(&song));
        for (read, written) in read.tracks.iter().zip(&song.tracks) {
            for (n, (a, b)) in read.staves[0]
                .bars
                .iter()
                .zip(&written.staves[0].bars)
                .enumerate()
                .skip(1)
            {
                assert_eq!(
                    (a.clef, a.simile),
                    (b.clef, b.simile),
                    "{}, {n}",
                    written.name
                );
                let of = |bar: &Bar| -> Vec<_> {
                    let beats = bar.beats().filter(|beat| !beat.is_rest());
                    let marks = beats.map(|beat| {
                        let marks = &beat.marks;
                        let techniques = (marks.bar_vibrato, marks.rasgueado, marks.golpe);
                        let signs = (marks.octave, marks.slashed, marks.legato, marks.hairpin);
                        (beat.duration, beat.notes.len(), techniques, signs)
                    });
                    marks.collect()
                };
                assert_eq!(of(a), of(b), "{}, bar {n}", written.name);
            }
        }
    }
}
