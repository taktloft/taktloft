// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A short song in which what is written above, below and between the staves is in each
//! other's way (#167): high notes under chord names, low notes over dynamics and lyrics, a
//! coda sign beside a tempo mark, voices that cross ties, slurs and tuplets. Its last bars are
//! calm, to show that they need less room.

use model::*;

/// The strings of a guitar, lowest first.
const LOW: u8 = 0;
const HIGH: u8 = 5;

struct Notes {
    ids: IdGen,
    chord: Id,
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

    fn quarters(&mut self, notes: [(u8, u8); 4]) -> Vec<Beat> {
        notes
            .iter()
            .map(|&note| self.beat(NoteValue::Quarter, &[note]))
            .collect()
    }

    /// High notes under a chord with a diagram and one without, a coda sign and the tempo.
    fn high(&mut self) -> Vec<Beat> {
        let mut beats = self.quarters([(HIGH, 19), (HIGH, 22), (HIGH, 24), (HIGH, 17)]);
        beats[1].chord = Some(self.chord);
        beats[3].notes[0].effects.accent_flags = 4;
        beats
    }

    /// Low notes over a crescendo, dynamics and two lines of words.
    fn low(&mut self) -> Vec<Beat> {
        let mut beats = self.quarters([(LOW, 0), (LOW, 1), (LOW, 0), (LOW, 3)]);
        let words = [
            ["Low", "first"],
            ["notes", "line"],
            ["push", "and"],
            ["words", "next"],
        ];
        for (beat, words) in beats.iter_mut().zip(words) {
            beat.marks.hairpin = Some(Hairpin::Crescendo);
            beat.lyrics = words.map(String::from).to_vec();
        }
        for beat in &mut beats[..3] {
            beat.dynamic = Dynamic::P;
        }
        beats[3].dynamic = Dynamic::FF;
        beats[3].marks.hairpin = None;
        beats
    }

    /// Two voices: the first holds a tied note, the second has a higher one meanwhile.
    fn crossing(&mut self) -> Vec<Voice> {
        let mut first = vec![
            self.beat(NoteValue::Half, &[(2, 2)]),
            self.beat(NoteValue::Half, &[(2, 2)]),
        ];
        first[1].notes[0].tied = true;
        let second = [(1, 0), (3, 2), (1, 2), (1, 0)];
        let second = self.quarters(second);
        voices(first, second)
    }

    /// Two voices: a tuplet with a bracket under the other voice's high notes, and slurs.
    fn tuplet(&mut self) -> Vec<Voice> {
        let mut first: Vec<Beat> = [(3, 0), (3, 2), (3, 4)]
            .iter()
            .map(|&note| self.beat(NoteValue::Half, &[note]))
            .collect();
        for beat in &mut first {
            beat.duration.tuplet = Some(Tuplet {
                actual: 3,
                normal: 2,
            });
        }
        first[0].notes[0].effects.hammer_pull = true;
        first[1].notes[0].effects.hammer_pull = true;
        let second = self.quarters([(1, 3), (HIGH, 12), (1, 2), (1, 0)]);
        voices(first, second)
    }

    /// Everything the tab writes above itself: palm mute, let ring, vibrato, a harmonic, a tap
    /// and a bend.
    fn techniques(&mut self) -> Vec<Beat> {
        let mut beats = self.quarters([(1, 3), (2, 5), (HIGH, 12), (4, 15)]);
        beats[0].notes[0].effects.palm_mute = true;
        beats[0].notes[0].effects.vibrato = true;
        beats[1].notes[0].effects.palm_mute = true;
        beats[1].notes[0].effects.let_ring = true;
        beats[2].notes[0].effects.let_ring = true;
        beats[2].marks.slap = Some(Slap::Tap);
        beats[3].notes[0].effects.bend = Some(Bend {
            origin: (0.0, 0.0),
            middle1: (25.0, 50.0),
            middle2: (25.0, 50.0),
            destination: (50.0, 100.0),
        });
        beats
    }
}

fn voices(first: Vec<Beat>, second: Vec<Beat>) -> Vec<Voice> {
    vec![
        Voice {
            slot: 0,
            beats: first,
        },
        Voice {
            slot: 1,
            beats: second,
        },
    ]
}

/// The song: five crowded bars and seven calm ones.
pub fn score() -> Score {
    let mut score = engine::demo::blank("Guitar");
    let mut ids = IdGen::default();
    // IDs the blank song doesn't have.
    for _ in 0..1000 {
        ids.next_id();
    }
    score.meta.title = "Close together".into();
    score.master_bars.truncate(12);
    let staff = &mut score.tracks[0].staves[0];
    staff.bars.truncate(12);
    let (name, diagram) = chord_from_notes(&staff.tuning, 0, &[(1, 3), (2, 2), (3, 0), (4, 1)]);
    let chord = ids.next_id();
    staff.chords.push(Chord {
        id: chord,
        name,
        diagram,
        show_diagram: true,
    });
    let mut notes = Notes { ids, chord };
    let one = |beats| vec![Voice { slot: 0, beats }];
    staff.bars[0].voices = one(notes.high());
    staff.bars[1].voices = one(notes.low());
    staff.bars[2].voices = notes.crossing();
    staff.bars[3].voices = notes.tuplet();
    staff.bars[4].voices = one(notes.techniques());
    for bar in &mut staff.bars[5..] {
        bar.voices = one(notes.quarters([(3, 0), (3, 2), (4, 0), (4, 1)]));
    }
    score.master_bars[0].targets.push(DirectionTarget::Coda);
    score.master_bars[3].alternate_endings = 1;
    score.master_bars[3].repeat_end = Some(2);
    score.master_bars[4].alternate_endings = 2;
    score.tempo_changes[0].text = "Moderate".into();
    for (first_bar, letter, text) in [(0, "A", "Crowded"), (5, "B", "Calm")] {
        score.sections.push(Section {
            id: notes.ids.next_id(),
            first_bar,
            letter: letter.into(),
            name: text.into(),
            groove: None,
        });
    }
    score
}
