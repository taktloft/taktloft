// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Slash notation (#176) and guitar techniques (#185): a guitar with a staff of slashes above its
//! notes and tab, a guitar with slashes alone, and drums.

use NoteValue::{Eighth, Half, Quarter, Whole};
use model::*;

const E_MINOR: &[(u8, u8)] = &[(0, 0), (1, 2), (2, 2), (3, 0), (4, 0), (5, 0)];
const A_MINOR: &[(u8, u8)] = &[(1, 0), (2, 2), (3, 2), (4, 1), (5, 0)];
pub const BARS: usize = 8;

struct Notes {
    ids: IdGen,
}

impl Notes {
    fn beat(&mut self, value: NoteValue, notes: &[(u8, u8)]) -> Beat {
        let note = |&(string, fret): &(u8, u8)| Note {
            id: self.ids.next_id(),
            pitch: NotePitch::Fretted { string, fret },
            tied: false,
            effects: NoteEffects::default(),
        };
        let notes = notes.iter().map(note).collect();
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

    fn bar(&mut self, beats: &[(NoteValue, &[(u8, u8)])]) -> Vec<Beat> {
        beats.iter().map(|&(v, n)| self.beat(v, n)).collect()
    }

    /// A strummed bar, with a rest and a tie.
    fn strummed(&mut self, chord: &[(u8, u8)]) -> Vec<Beat> {
        let mut beats = self.bar(&[
            (Quarter, chord),
            (Eighth, chord),
            (Eighth, chord),
            (Eighth, &[]),
            (Eighth, chord),
            (Quarter, chord),
        ]);
        for note in &mut beats[5].notes {
            note.tied = true;
        }
        beats
    }

    fn guitar(&mut self) -> [Vec<Beat>; BARS] {
        let strummed = self.strummed(E_MINOR);
        // Slashes in the staff and the tab themselves.
        let mut slashes = self.bar(&[
            (Half, A_MINOR),
            (Quarter, A_MINOR),
            (Eighth, &[]),
            (Eighth, A_MINOR),
        ]);
        for beat in &mut slashes {
            beat.marks.slashed = true;
        }
        let four = [(4, 8), (4, 10), (3, 9), (3, 7)].map(|n| [n]);
        let [a, b, c, d] = &four;
        let quarters: [(NoteValue, &[(u8, u8)]); 4] =
            [(Quarter, a), (Quarter, b), (Quarter, c), (Quarter, d)];
        let mut vibratos = self.bar(&quarters);
        vibratos[0].notes[0].effects.vibrato = Some(Vibrato::Slight);
        vibratos[1].notes[0].effects.vibrato = Some(Vibrato::Wide);
        vibratos[2].marks.bar_vibrato = Some(Vibrato::Slight);
        vibratos[3].marks.bar_vibrato = Some(Vibrato::Wide);
        let mut golpes = self.bar(&[
            (Quarter, E_MINOR),
            (Quarter, &[]),
            (Quarter, A_MINOR),
            (Quarter, &[]),
        ]);
        for (beat, golpe) in
            golpes
                .iter_mut()
                .zip([Golpe::Finger, Golpe::Finger, Golpe::Thumb, Golpe::Thumb])
        {
            beat.marks.golpe = Some(golpe);
        }
        let mut strokes = self.bar(&[(Half, E_MINOR), (Quarter, A_MINOR), (Quarter, A_MINOR)]);
        strokes[0].marks.rasgueado = Some(Rasgueado::AmiTriplet);
        strokes[1].marks.rasgueado = Some(Rasgueado::Eamii);
        strokes[2].marks.rasgueado = Some(Rasgueado::Eamii);
        let mut scrapes = self.bar(&[(Half, &[(0, 12)]), (Half, &[(0, 3), (1, 5)])]);
        scrapes[0].notes[0].effects.slide_flags = slide::SCRAPE_DOWN;
        for note in &mut scrapes[1].notes {
            note.effects.slide_flags = slide::SCRAPE_UP;
        }
        // Over the bar line; two of its notes are the same.
        let mut slurred = self.bar(&[
            (Quarter, &[(3, 5)]),
            (Quarter, &[(3, 7)]),
            (Quarter, &[(4, 5)]),
            (Quarter, &[(4, 5)]),
        ]);
        for beat in &mut slurred {
            beat.marks.legato = true;
        }
        let mut bent = self.bar(&[
            (Quarter, &[(3, 7)]),
            (Quarter, &[(3, 5)]),
            (Half, &[(3, 5)]),
        ]);
        bent[2].marks.whammy = Some(Bend {
            origin: (0.0, 0.0),
            middle1: (50.0, -25.0),
            middle2: (50.0, -25.0),
            destination: (100.0, 0.0),
        });
        [
            strummed, slashes, vibratos, golpes, strokes, scrapes, slurred, bent,
        ]
    }

    /// Slashes alone: every note value, and a second voice.
    fn rhythm(&mut self) -> Vec<Vec<Voice>> {
        let one = |beats| vec![Voice { slot: 0, beats }];
        let mut bars = vec![
            one(self.bar(&[(Whole, E_MINOR)])),
            one(self.bar(&[(Half, A_MINOR), (Quarter, A_MINOR), (Quarter, &[])])),
        ];
        let first = self.bar(&[(Half, &[(5, 0)]), (Half, &[(5, 3)])]);
        let low: &[(u8, u8)] = &[(0, 0)];
        let second = self.bar(&[(Quarter, low); 4]);
        bars.push(vec![
            Voice {
                slot: 0,
                beats: first,
            },
            Voice {
                slot: 1,
                beats: second,
            },
        ]);
        while bars.len() < BARS {
            bars.push(one(self.strummed(E_MINOR)));
        }
        bars
    }
}

pub fn score() -> Score {
    let demo = engine::demo::score();
    let drums = |t: &&Track| t.instrument.kind == InstrumentKind::Drums;
    let mut drums = demo.tracks.iter().find(drums).unwrap().clone();
    let mut score = engine::demo::blank("Guitar");
    score.meta.title = "Slashes and guitar techniques".into();
    score.master_bars.truncate(BARS);
    let mut notes = Notes {
        ids: IdGen::new(185),
    };
    let mut rhythm = score.tracks[0].clone();

    let guitar = &mut score.tracks[0];
    guitar.notation = Notation {
        standard: true,
        tab: true,
        slash: true,
    };
    guitar.staves[0].bars.truncate(BARS);
    let bars = guitar.staves[0].bars.iter_mut();
    for (bar, beats) in bars.zip(notes.guitar()) {
        bar.voices = vec![Voice { slot: 0, beats }];
    }

    rhythm.id = notes.ids.next_id();
    rhythm.name = "Rhythm guitar".into();
    rhythm.notation = Notation {
        standard: false,
        tab: false,
        slash: true,
    };
    rhythm.staves[0].id = notes.ids.next_id();
    rhythm.staves[0].bars.truncate(BARS);
    for (bar, voices) in rhythm.staves[0].bars.iter_mut().zip(notes.rhythm()) {
        bar.voices = voices;
    }

    drums.id = notes.ids.next_id();
    drums.staves[0].id = notes.ids.next_id();
    drums.staves[0].bars.truncate(BARS);
    for (index, bar) in drums.staves[0].bars.iter_mut().enumerate() {
        for beat in bar.voices.iter_mut().flat_map(|v| &mut v.beats) {
            beat.id = notes.ids.next_id();
            beat.marks.slashed = index % 2 == 1;
            for note in &mut beat.notes {
                note.id = notes.ids.next_id();
            }
        }
    }
    score.tracks.extend([rhythm, drums]);
    score
}
