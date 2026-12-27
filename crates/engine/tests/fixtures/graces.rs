// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Grace notes as Taktloft makes them (#797): of any value, with effects, on other strings,
//! before the beat and on it, and before the bar line; for a guitar and drums in 4/4.

use model::articulation::{ACCENT, STACCATO};
use model::slide::{LEGATO, SHIFT};
use model::*;

use NoteValue::{Eighth, Half, Quarter, Sixteenth, ThirtySecond, Whole};

const BEFORE: Option<Grace> = Some(Grace::BeforeBeat);
const ON: Option<Grace> = Some(Grace::OnBeat);

struct Write {
    ids: IdGen,
}

impl Write {
    fn beat(&mut self, value: NoteValue, notes: &[(u8, u8)]) -> Beat {
        let notes = notes
            .iter()
            .map(|&(string, fret)| self.note(NotePitch::Fretted { string, fret }))
            .collect();
        self.beat_of(value, notes)
    }

    fn note(&mut self, pitch: NotePitch) -> Note {
        Note {
            id: self.ids.next_id(),
            pitch,
            tied: false,
            effects: NoteEffects::default(),
        }
    }

    fn beat_of(&mut self, value: NoteValue, notes: Vec<Note>) -> Beat {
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

    fn grace(&mut self, grace: Option<Grace>, value: NoteValue, notes: &[(u8, u8)]) -> Beat {
        let beat = self.beat(value, notes);
        graced(beat, grace)
    }
}

fn graced(mut beat: Beat, grace: Option<Grace>) -> Beat {
    beat.grace = grace;
    beat.marks.grace_by_value = true;
    beat
}

/// The beat with an effect on each note.
fn with(mut beat: Beat, effect: impl Fn(&mut NoteEffects)) -> Beat {
    for note in &mut beat.notes {
        effect(&mut note.effects);
    }
    beat
}

fn hammer(e: &mut NoteEffects) {
    e.hammer_pull = true;
}

fn bars(w: &mut Write) -> Vec<Vec<Beat>> {
    let mut dotted = w.grace(BEFORE, Sixteenth, &[(4, 5)]);
    dotted.duration.dots = 1;
    vec![
        // A hammer-on, a pull-off, a ghost note on another string, a chord.
        vec![
            w.beat(Quarter, &[(4, 3)]),
            with(w.grace(BEFORE, Sixteenth, &[(4, 5)]), hammer),
            w.beat(Quarter, &[(4, 8)]),
            with(w.grace(BEFORE, Sixteenth, &[(4, 10)]), hammer),
            w.beat(Quarter, &[(4, 8)]),
            with(w.grace(BEFORE, Sixteenth, &[(3, 7)]), |e| e.ghost = true),
            w.beat(Quarter, &[(4, 8)]),
        ],
        // Every note value.
        vec![
            w.grace(BEFORE, ThirtySecond, &[(4, 6)]),
            w.beat(Quarter, &[(4, 5)]),
            w.grace(BEFORE, Eighth, &[(4, 6)]),
            w.beat(Quarter, &[(4, 5)]),
            dotted,
            w.beat(Quarter, &[(4, 6)]),
            w.grace(BEFORE, Quarter, &[(4, 6)]),
            w.beat(Quarter, &[(4, 5)]),
        ],
        // On the beat; several in a row; slides.
        vec![
            w.grace(ON, Sixteenth, &[(3, 7)]),
            w.beat(Quarter, &[(3, 5)]),
            with(w.grace(ON, Eighth, &[(3, 7)]), hammer),
            w.beat(Quarter, &[(3, 5)]),
            with(w.grace(BEFORE, Sixteenth, &[(3, 4)]), hammer),
            with(w.grace(BEFORE, Sixteenth, &[(3, 5)]), hammer),
            w.beat(Quarter, &[(3, 7)]),
            with(w.grace(BEFORE, Sixteenth, &[(3, 5)]), |e| {
                e.slide_flags = SHIFT;
            }),
            w.beat(Quarter, &[(3, 7)]),
        ],
        // From the note before; and one before the bar line.
        vec![
            with(w.beat(Quarter, &[(4, 5)]), hammer),
            w.grace(BEFORE, Sixteenth, &[(4, 7)]),
            w.beat(Quarter, &[(5, 5)]),
            w.grace(BEFORE, Sixteenth, &[(3, 5), (4, 5)]),
            w.beat(Half, &[(3, 7), (4, 7)]),
            with(w.grace(BEFORE, Sixteenth, &[(3, 9)]), |e| {
                e.slide_flags = LEGATO;
            }),
        ],
        // The slide goes on; an empty one; articulations; a dead note.
        vec![
            w.beat(Quarter, &[(3, 7)]),
            w.grace(BEFORE, Sixteenth, &[]),
            w.beat(Quarter, &[(3, 7)]),
            with(w.grace(BEFORE, Sixteenth, &[(0, 1)]), |e| {
                e.accent_flags = STACCATO | ACCENT;
            }),
            w.beat(Quarter, &[(0, 3)]),
            with(w.grace(BEFORE, Sixteenth, &[(5, 12)]), |e| e.dead = true),
            w.beat(Quarter, &[(5, 13)]),
        ],
        // What is shown above the staff: a palm mute that goes on, vibrato, a bend, a harmonic.
        vec![
            with(w.beat(Quarter, &[(1, 5)]), |e| e.palm_mute = true),
            with(w.grace(BEFORE, Sixteenth, &[(1, 7)]), |e| {
                e.palm_mute = true;
                e.hammer_pull = true;
            }),
            with(w.beat(Quarter, &[(1, 5)]), |e| e.palm_mute = true),
            with(w.grace(BEFORE, Eighth, &[(3, 7)]), |e| {
                e.bend = Some(full_bend())
            }),
            w.beat(Quarter, &[(3, 9)]),
            with(w.grace(BEFORE, Sixteenth, &[(4, 12)]), |e| {
                e.harmonic = Some(Harmonic {
                    kind: "Natural".into(),
                    fret: 12.0,
                });
            }),
            w.beat(Quarter, &[(4, 10)]),
        ],
    ]
}

fn full_bend() -> Bend {
    Bend {
        origin: (0.0, 0.0),
        middle1: (30.0, 100.0),
        middle2: (30.0, 100.0),
        destination: (60.0, 100.0),
    }
}

pub fn score() -> Score {
    let mut score = engine::demo::blank("Guitar");
    let mut w = Write {
        ids: IdGen::new(797),
    };
    score.meta.title = "Grace notes".into();
    let guitar = bars(&mut w);
    let count = guitar.len();
    score.master_bars.truncate(count);
    score.tracks.truncate(1);
    let mut kit = engine::demo::score()
        .tracks
        .into_iter()
        .find(|t| t.instrument.kind == InstrumentKind::Drums)
        .unwrap();
    let snare = kit.instrument.drum_pieces.iter();
    let snare = snare.clone().position(|p| p.midi_note == 38).unwrap() as u16;
    let staff = &mut kit.staves[0];
    staff.regions.clear();
    staff.bars.truncate(count);
    for (k, bar) in staff.bars.iter_mut().enumerate() {
        let hit = |w: &mut Write, value| {
            let note = w.note(NotePitch::Drum { piece: snare });
            w.beat_of(value, vec![note])
        };
        // Flams and a drag, in the first bar.
        let mut beats = Vec::new();
        if k == 0 {
            for value in [Sixteenth, ThirtySecond] {
                beats.push(graced(hit(&mut w, value), BEFORE));
                beats.push(hit(&mut w, Quarter));
            }
            beats.push(graced(hit(&mut w, ThirtySecond), BEFORE));
            beats.push(graced(hit(&mut w, ThirtySecond), BEFORE));
            beats.push(hit(&mut w, Half));
        } else {
            beats.push(w.beat(Whole, &[]));
        }
        bar.voices = vec![Voice { slot: 0, beats }];
    }
    let staff = &mut score.tracks[0].staves[0];
    staff.bars.truncate(count);
    for (bar, beats) in staff.bars.iter_mut().zip(guitar) {
        bar.voices = vec![Voice { slot: 0, beats }];
    }
    score.tracks.push(kit);
    score
}
