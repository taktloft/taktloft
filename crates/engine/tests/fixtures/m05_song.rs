// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The main song of the test checklist (`docs/testing/m05/README.md`): 52 bars, made up here,
//! with everything the checklist looks at. The bar numbers in the comments and in the checklist
//! start at 1.

use std::ops::RangeInclusive;

use model::*;
use timing::{Rational, TimeSignature};

const BARS: usize = 52;

// The tracks, top to bottom.
const GUITAR: usize = 0;
const TAB_GUITAR: usize = 1;
const STRINGS: usize = 2;
const BASS: usize = 3;
const DRUMS: usize = 4;

const EIGHTH: NoteValue = NoteValue::Eighth;
const QUARTER: NoteValue = NoteValue::Quarter;
const HALF: NoteValue = NoteValue::Half;
const WHOLE: NoteValue = NoteValue::Whole;

const NATURAL: Rational = Rational::ZERO;

/// A string (0 is the lowest) and a fret.
type Place = (u8, u8);

/// The chords: name, fret and finger per string (`-` for neither), lowest string first.
const CHORDS: [(&str, &str, &str); 6] = [
    ("Em", "022000", "-23---"),
    ("C", "-32010", "-32-1-"),
    ("D", "--0232", "---132"),
    ("G", "320003", "21---3"),
    ("Am", "-02210", "--231-"),
    ("Bm", "-24432", "-13421"),
];

/// The chord of every bar, for the tracks that accompany.
const HARMONY: [&str; BARS] = [
    "Em", "Em", "C", "D", "Em", "C", "Em", "Em", // A
    "G", "Em", "C", "D", "D", "C", "Bm", "Em", // B
    "Em", "Em", "G", "D", // C
    "Am", "C", "G", "D", // D
    "Em", "Em", "Em", "D", // E
    "Em", "C", "Am", "Em", "G", "G", "C", "Em", "D", "Em", // E, held notes
    "Em", "C", "G", "D", // F
    "Em", "Em", "G", "D", "Em", "C", "G", "D", // G
    "Em", "Em", // H
];

struct Writer {
    score: Score,
    ids: IdGen,
}

fn digit(c: char) -> Option<u8> {
    c.to_digit(10).map(|d| d as u8)
}

/// The notes of a chord, lowest string first.
fn shape(name: &str) -> Vec<Place> {
    let (_, frets, _) = CHORDS.iter().find(|c| c.0 == name).unwrap();
    let frets = frets.chars().map(digit).enumerate();
    frets
        .filter_map(|(string, fret)| Some((string as u8, fret?)))
        .collect()
}

/// The lowest note of a chord on the bass: its strings are the guitar's lowest four.
fn root(name: &str) -> Place {
    match name {
        "D" => (2, 0),
        "G" => (0, 3),
        _ => shape(name)[0],
    }
}

/// Root, fifth and octave.
fn power_chord(name: &str) -> [Place; 3] {
    let (string, fret) = match name {
        "D" => (1, 5),
        _ => root(name),
    };
    [
        (string, fret),
        (string + 1, fret + 2),
        (string + 2, fret + 2),
    ]
}

impl Writer {
    fn pitches(&mut self, value: NoteValue, pitches: Vec<NotePitch>) -> Beat {
        let ids = &mut self.ids;
        let notes = pitches.into_iter().map(|pitch| Note {
            id: ids.next_id(),
            pitch,
            tied: false,
            effects: NoteEffects::default(),
        });
        let notes = notes.collect();
        Beat {
            id: ids.next_id(),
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

    fn beat(&mut self, value: NoteValue, notes: &[Place]) -> Beat {
        let fretted = |&(string, fret): &Place| NotePitch::Fretted { string, fret };
        self.pitches(value, notes.iter().map(fretted).collect())
    }

    /// One note per beat.
    fn line(&mut self, value: NoteValue, notes: &[Place]) -> Vec<Beat> {
        notes.iter().map(|&n| self.beat(value, &[n])).collect()
    }

    fn strum(&mut self, value: NoteValue, chord: &str, direction: StrokeDirection) -> Beat {
        self.long_strum(value, chord, direction, NATURAL, 0)
    }

    fn long_strum(
        &mut self,
        value: NoteValue,
        chord: &str,
        direction: StrokeDirection,
        length: Rational,
        early: u16,
    ) -> Beat {
        Beat {
            stroke: Some(Stroke {
                direction,
                kind: StrokeKind::Brush { length, early },
            }),
            ..self.beat(value, &shape(chord))
        }
    }

    /// Writes a bar's voices.
    fn put(&mut self, track: usize, bar: usize, voices: Vec<Vec<Beat>>) {
        let voices = voices.into_iter().enumerate();
        self.score.tracks[track].staves[0].bars[bar - 1].voices = voices
            .map(|(slot, beats)| Voice {
                slot: slot as u8,
                beats,
            })
            .collect();
    }

    /// The beats of a bar's first voice, to add to.
    fn beats(&mut self, track: usize, bar: usize) -> &mut Vec<Beat> {
        &mut self.score.tracks[track].staves[0].bars[bar - 1].voices[0].beats
    }

    fn effects(&mut self, track: usize, bar: usize, beat: usize) -> &mut NoteEffects {
        &mut self.beats(track, bar)[beat].notes[0].effects
    }

    /// Writes the name of the bar's chord above its first beat.
    fn name_chord(&mut self, bar: usize) {
        let at = CHORDS.iter().position(|c| c.0 == HARMONY[bar - 1]).unwrap();
        let id = self.score.tracks[GUITAR].staves[0].chords[at].id;
        self.beats(GUITAR, bar)[0].chord = Some(id);
    }

    fn write(&mut self, bar: usize, beat: usize, text: &str) {
        self.beats(GUITAR, bar)[beat].text = text.into();
    }

    fn dynamic(&mut self, track: usize, bars: RangeInclusive<usize>, dynamic: Dynamic) {
        for bar in bars {
            for beat in self.beats(track, bar) {
                beat.dynamic = dynamic;
            }
        }
    }

    fn hairpin(&mut self, track: usize, bars: RangeInclusive<usize>, hairpin: Hairpin) {
        for bar in bars {
            for beat in self.beats(track, bar) {
                beat.marks.hairpin = Some(hairpin);
            }
        }
    }

    fn tempo(&mut self, bar: usize, quarters: f64, text: &str) {
        let change = TempoChange {
            id: self.ids.next_id(),
            bar: bar - 1,
            offset: Rational::ZERO,
            quarters_per_minute: quarters,
            beats_per_minute: quarters,
            beat_unit: Rational::new(1, 4),
            ramp_to_next: false,
            text: text.into(),
        };
        self.score.tempo_changes.push(change);
    }

    /// Bars 1–8: strummed chords, texts, a bar in free time, strums of different lengths.
    fn intro(&mut self) {
        use StrokeDirection::{Down, Up};
        for bar in 1..=4 {
            let chord = HARMONY[bar - 1];
            let strums = vec![
                self.strum(HALF, chord, Down),
                self.strum(QUARTER, chord, Down),
                self.strum(QUARTER, chord, Up),
            ];
            self.put(GUITAR, bar, vec![strums]);
            self.name_chord(bar);
        }
        let mut arpeggio = self.line(
            EIGHTH,
            &[
                (0, 0),
                (1, 2),
                (2, 2),
                (3, 0),
                (4, 0),
                (3, 0),
                (2, 2),
                (5, 0),
            ],
        );
        for beat in &mut arpeggio {
            beat.notes[0].effects.let_ring = true;
        }
        self.put(GUITAR, 5, vec![arpeggio]);
        let texts = [(0, "clean"), (1, "let ring"), (2, "near the bridge")];
        for (beat, text) in texts {
            self.write(5, beat, text);
        }
        self.write(5, 7, "hold the last note");
        let free = self.line(QUARTER, &[(1, 3), (3, 0), (4, 1), (5, 3)]);
        self.put(GUITAR, 6, vec![free]);
        self.write(6, 0, "rubato");
        self.score.master_bars[5].free_time = true;

        let quarter = Rational::new(1, 4);
        let strums = vec![
            self.strum(HALF, "Em", Down),
            self.long_strum(HALF, "Em", Up, Rational::new(1, 8), 0),
        ];
        self.put(GUITAR, 7, vec![strums]);
        let strums = vec![
            self.long_strum(HALF, "Em", Down, quarter, 0),
            self.long_strum(HALF, "Em", Down, quarter, MAX_STRUM_EARLY),
        ];
        self.put(GUITAR, 8, vec![strums]);
    }

    /// Bars 9–16: words in two lines, a repeat with two endings, and bars in which many marks
    /// are in each other's way.
    fn verse(&mut self) {
        // High notes under the chord, the coda sign, the tempo and the section.
        let high = self.line(QUARTER, &[(5, 15), (5, 19), (5, 22), (5, 17)]);
        self.put(GUITAR, 9, vec![high]);
        self.score.master_bars[8].targets = vec![DirectionTarget::Coda];
        // Low notes over a crescendo, dynamics and the words.
        let low = self.line(QUARTER, &[(0, 0), (0, 3), (0, 1), (0, 0)]);
        self.put(GUITAR, 10, vec![low]);
        self.dynamic(GUITAR, 10..=10, Dynamic::P);
        self.hairpin(GUITAR, 10..=10, Hairpin::Crescendo);
        let last = &mut self.beats(GUITAR, 10)[3];
        last.dynamic = Dynamic::FF;
        last.marks.hairpin = None;
        // A tie of the first voice over a higher note of the second.
        let mut tied = self.line(HALF, &[(2, 2), (2, 2)]);
        tied[1].notes[0].tied = true;
        let second = self.line(QUARTER, &[(1, 3), (3, 0), (1, 3), (1, 2)]);
        self.put(GUITAR, 11, vec![tied, second]);
        // The first ending: a bracket of a triplet under a high note.
        let mut triplet = self.line(HALF, &[(3, 2), (3, 4), (3, 2)]);
        for beat in &mut triplet {
            beat.duration.tuplet = Some(Tuplet {
                actual: 3,
                normal: 2,
            });
        }
        let second = self.line(QUARTER, &[(2, 0), (5, 14), (2, 0), (2, 4)]);
        self.put(GUITAR, 12, vec![triplet, second]);
        // The second ending, and on.
        let halves = self.line(HALF, &[(4, 3), (3, 2)]);
        self.put(GUITAR, 13, vec![halves]);
        let melody = self.line(QUARTER, &[(4, 1), (3, 0), (4, 1), (5, 0)]);
        self.put(GUITAR, 14, vec![melody]);
        let melody = self.line(QUARTER, &[(5, 2), (4, 3), (4, 0), (3, 4)]);
        self.put(GUITAR, 15, vec![melody]);
        let end = self.beat(WHOLE, &shape("Em"));
        self.put(GUITAR, 16, vec![vec![end]]);
        for bar in 9..=16 {
            self.name_chord(bar);
        }

        let bars = &mut self.score.master_bars;
        bars[8].repeat_start = true;
        bars[11].alternate_endings = 1;
        bars[11].repeat_end = Some(2);
        bars[12].alternate_endings = 2;
        let staff = &mut self.score.tracks[GUITAR].staves[0];
        let first = "Rain on the tin roof and the low tide com-ing in";
        // The spaces in the middle leave the three notes of the first ending without words.
        let second = "Light on the wet road and the low moon    \
                      go-ing home with the last train and a slow song";
        apply_lyrics_text(staff, 0, 8, first);
        apply_lyrics_text(staff, 1, 8, second);
    }

    /// Bars 17–24: the same riff with a triplet feel, then with the groove of its section.
    fn feels(&mut self) {
        for bar in 17..=24 {
            let (string, fret) = root(HARMONY[bar - 1]);
            let (low, high) = ((string, fret), (string + 2, fret + 2));
            let riff = [low, low, high, low, (string + 1, fret + 2), low, high, low];
            let riff = self.line(EIGHTH, &riff);
            self.put(GUITAR, bar, vec![riff]);
        }
        for bar in 17..=20 {
            self.score.master_bars[bar - 1].triplet_feel = TripletFeel::Triplet8th;
        }
    }

    /// Bars 25–38: a dynamic that must be repeated after rests, and notes that get louder and
    /// softer while they are held.
    fn dynamics(&mut self) {
        for bar in [25, 28] {
            let notes = [(4, 0), (4, 3), (5, 0), (5, 3)];
            let notes = self.line(QUARTER, &notes);
            self.put(GUITAR, bar, vec![notes]);
            self.dynamic(GUITAR, bar..=bar, Dynamic::F);
        }
        use Dynamic::{F, FF, P};
        let swells = [
            (29, P, Some(Hairpin::Crescendo)),
            (30, F, None),
            (31, F, Some(Hairpin::Decrescendo)),
            (32, P, None),
            (33, P, Some(Hairpin::Crescendo)),
            (34, P, Some(Hairpin::Crescendo)),
            (35, FF, None),
        ];
        for (bar, dynamic, hairpin) in swells {
            let mut chord = self.beat(WHOLE, &shape(HARMONY[bar - 1])[..]);
            chord.notes = chord.notes.split_off(chord.notes.len() - 3);
            chord.dynamic = dynamic;
            chord.marks.hairpin = hairpin;
            for note in &mut chord.notes {
                note.tied = bar == 34;
            }
            self.put(STRINGS, bar, vec![vec![chord]]);
        }
        // The guitar alone: a held chord, then eighths, both getting louder.
        let held = self.beat(WHOLE, &shape("Em"));
        self.put(GUITAR, 36, vec![vec![held]]);
        let eighths = [
            (3, 2),
            (3, 4),
            (3, 2),
            (4, 3),
            (3, 2),
            (4, 3),
            (5, 2),
            (4, 3),
        ];
        let eighths = self.line(EIGHTH, &eighths);
        self.put(GUITAR, 37, vec![eighths]);
        self.dynamic(GUITAR, 36..=37, P);
        self.hairpin(GUITAR, 36..=37, Hairpin::Crescendo);
        let loud = self.beat(WHOLE, &shape("Em"));
        self.put(GUITAR, 38, vec![vec![loud]]);
        self.dynamic(GUITAR, 38..=38, FF);
    }

    /// Bars 39–42: 2/2, which can be written as a cut C.
    fn alla_breve(&mut self) {
        for bar in 39..=42 {
            self.score.master_bars[bar - 1].time_signature = TimeSignature {
                numerator: 2,
                denominator: 2,
            };
            let notes = shape(HARMONY[bar - 1]);
            let top = &notes[notes.len() - 4..];
            let up_and_down = [0, 1, 2, 3, 2, 1, 2, 1].map(|k| top[k]);
            let eighths = self.line(EIGHTH, &up_and_down);
            self.put(GUITAR, bar, vec![eighths]);
        }
    }

    /// Bars 43–50: techniques of the guitar.
    fn solo(&mut self) {
        let bend = |value| Bend {
            origin: (0.0, 0.0),
            middle1: (25.0, value / 2.0),
            middle2: (25.0, value / 2.0),
            destination: (50.0, value),
        };
        // A bend, vibrato, a slide.
        let notes = self.line(QUARTER, &[(4, 15), (5, 12), (4, 12), (4, 15)]);
        self.put(GUITAR, 43, vec![notes]);
        self.effects(GUITAR, 43, 0).bend = Some(bend(100.0));
        self.effects(GUITAR, 43, 1).vibrato = true;
        self.effects(GUITAR, 43, 2).slide_flags = slide::SHIFT;
        // Palm mutes, then dead notes.
        let notes = [
            (0, 0),
            (0, 0),
            (0, 3),
            (0, 0),
            (0, 0),
            (0, 5),
            (1, 0),
            (1, 0),
        ];
        let notes = self.line(EIGHTH, &notes);
        self.put(GUITAR, 44, vec![notes]);
        for k in 0..6 {
            self.effects(GUITAR, 44, k).palm_mute = true;
        }
        for k in 6..8 {
            self.effects(GUITAR, 44, k).dead = true;
        }
        // Hammer-on and pull-off in a triplet, then let ring.
        let mut notes = self.line(EIGHTH, &[(3, 7), (3, 9), (3, 7)]);
        for beat in &mut notes {
            beat.duration.tuplet = Some(Tuplet {
                actual: 3,
                normal: 2,
            });
        }
        notes.extend(self.line(QUARTER, &[(3, 7), (4, 8), (5, 7)]));
        self.put(GUITAR, 45, vec![notes]);
        for k in 0..2 {
            self.effects(GUITAR, 45, k).hammer_pull = true;
        }
        for k in 3..6 {
            self.effects(GUITAR, 45, k).let_ring = true;
        }
        // A trill, tremolo picking.
        let notes = self.line(HALF, &[(5, 10), (4, 10)]);
        self.put(GUITAR, 46, vec![notes]);
        self.effects(GUITAR, 46, 0).trill = Some(12);
        self.beats(GUITAR, 46)[1].marks.tremolo_picking = 3;
        // Natural harmonics, a grace note, a dip with the whammy bar.
        let mut notes = self.line(QUARTER, &[(3, 12), (4, 12), (4, 7), (4, 8)]);
        notes[2].grace = Some(Grace::BeforeBeat);
        notes[2].duration.value = EIGHTH;
        for beat in &mut notes[..2] {
            beat.notes[0].effects.harmonic = Some(Harmonic {
                kind: "Natural".into(),
                fret: 12.0,
            });
        }
        let mut dip = self.beat(QUARTER, &[(3, 9)]);
        dip.marks.whammy = Some(Bend {
            origin: (0.0, 0.0),
            middle1: (50.0, -100.0),
            middle2: (50.0, -100.0),
            destination: (100.0, 0.0),
        });
        notes.push(dip);
        self.put(GUITAR, 47, vec![notes]);
        // Staccato, two accents, tenuto.
        let notes = self.line(QUARTER, &[(2, 5), (3, 5), (4, 5), (5, 5)]);
        self.put(GUITAR, 48, vec![notes]);
        let marks = [
            articulation::STACCATO,
            articulation::ACCENT,
            articulation::HEAVY_ACCENT,
            articulation::TENUTO,
        ];
        for (k, mark) in marks.into_iter().enumerate() {
            self.effects(GUITAR, 48, k).accent_flags = mark;
        }
        // Slap, pop, a tapped note, a ghost note.
        let notes = self.line(QUARTER, &[(0, 3), (3, 0), (4, 12), (4, 3)]);
        self.put(GUITAR, 49, vec![notes]);
        for (k, slap) in [Slap::Slap, Slap::Pop, Slap::Tap].into_iter().enumerate() {
            self.beats(GUITAR, 49)[k].marks.slap = Some(slap);
        }
        self.effects(GUITAR, 49, 3).ghost = true;
        // Slides into a note and out of one, and a chord that fades in.
        let notes = self.line(QUARTER, &[(3, 7), (3, 11)]);
        self.put(GUITAR, 50, vec![notes]);
        self.effects(GUITAR, 50, 0).slide_flags = slide::IN_FROM_BELOW;
        self.effects(GUITAR, 50, 1).slide_flags = slide::OUT_DOWN;
        let mut fade = self.beat(HALF, &shape("D"));
        fade.marks.fade = Some(Fade::In);
        self.beats(GUITAR, 50).push(fade);
    }

    /// Bars 51 and 52: slower, and a last long strum.
    fn end(&mut self) {
        use StrokeDirection::Down;
        let strums = vec![self.strum(HALF, "Em", Down), self.strum(HALF, "D", Down)];
        self.put(GUITAR, 51, vec![strums]);
        let last = self.long_strum(WHOLE, "Em", Down, Rational::new(1, 4), 0);
        self.put(GUITAR, 52, vec![vec![last]]);
        self.name_chord(51);
        self.name_chord(52);
    }

    /// What the other tracks play. They leave bars 5–8 and the quiet part to the guitar and the
    /// strings.
    fn band(&mut self) {
        for bar in (1..=BARS).filter(|bar| !(5..=8).contains(bar) && !(26..=38).contains(bar)) {
            let chord = HARMONY[bar - 1];
            if bar == 25 || bar >= 51 {
                let held = self.beat(WHOLE, &[root(chord)]);
                self.put(BASS, bar, vec![vec![held]]);
            } else {
                let line = self.line(EIGHTH, &[root(chord); 8]);
                self.put(BASS, bar, vec![line]);
            }
            if bar >= 9 && bar != 25 {
                let mut chords: Vec<Beat> = if bar >= 51 {
                    vec![self.beat(WHOLE, &power_chord(chord))]
                } else {
                    let eighths = 0..8;
                    eighths
                        .map(|_| self.beat(EIGHTH, &power_chord(chord)))
                        .collect()
                };
                if bar < 51 {
                    for note in chords.iter_mut().flat_map(|beat| &mut beat.notes) {
                        note.effects.palm_mute = true;
                    }
                }
                self.put(TAB_GUITAR, bar, vec![chords]);
                self.beat_of_drums(bar);
            }
            if (9..=16).contains(&bar) || bar >= 39 {
                let shape = shape(chord);
                let held = self.beat(WHOLE, &shape[shape.len() - 3..]);
                self.put(STRINGS, bar, vec![vec![held]]);
                self.dynamic(STRINGS, bar..=bar, Dynamic::MP);
            }
        }
    }

    fn beat_of_drums(&mut self, bar: usize) {
        let piece = |midi| NotePitch::Drum {
            piece: drums::gm_piece_for(midi).unwrap() as u16,
        };
        let (kick, snare, hat, crash) = (piece(36), piece(38), piece(42), piece(49));
        let starts = [9, 17, 21, 39, 43, 51].contains(&bar);
        if bar >= 51 {
            let hit = self.pitches(WHOLE, vec![if starts { crash } else { kick }]);
            self.put(DRUMS, bar, vec![vec![hit]]);
            return;
        }
        let hands = (0..8)
            .map(|k| {
                let mut hit = vec![if k == 0 && starts { crash } else { hat }];
                if k == 2 || k == 6 {
                    hit.push(snare);
                }
                self.pitches(EIGHTH, hit)
            })
            .collect();
        let feet = [vec![kick], vec![], vec![kick], vec![]];
        let feet = feet.map(|hit| self.pitches(QUARTER, hit)).to_vec();
        self.put(DRUMS, bar, vec![hands, feet]);
    }

    fn sections(&mut self) {
        let laid_back = Groove {
            swing: Rational::new(62, 100),
            template: Some(GrooveTemplate::LaidBack),
            amount: 80,
            ..Groove::default()
        };
        let sections = [
            (1, "A", "Intro", None),
            (9, "B", "Verse", None),
            (17, "C", "Shuffle", None),
            (21, "D", "Laid back", Some(laid_back)),
            (25, "E", "Quiet", None),
            (39, "F", "Two in a bar", None),
            (43, "G", "Solo", None),
            (51, "H", "End", None),
        ];
        for (bar, letter, name, groove) in sections {
            self.score.sections.push(Section {
                id: self.ids.next_id(),
                first_bar: bar - 1,
                letter: letter.into(),
                name: name.into(),
                groove,
            });
        }
    }
}

fn track(ids: &mut IdGen, at: usize, name: &str, short: &str, instrument: &str) -> Track {
    let entry = instruments::find(instrument).unwrap();
    let setup = &entry.staves()[0];
    let bar = Bar {
        simile: None,
        clef: setup.clef,
        voices: Vec::new(),
    };
    Track {
        id: ids.next_id(),
        name: name.into(),
        short_name: short.into(),
        color: instruments::TRACK_COLORS[at],
        instrument: entry.instrument(),
        staves: vec![Staff {
            id: ids.next_id(),
            tuning: setup.tuning.to_vec(),
            capo_fret: 0,
            bars: vec![bar; BARS],
            regions: Vec::new(),
            chords: Vec::new(),
        }],
        drum_lanes: None,
        notation: match at {
            TAB_GUITAR => Notation::TAB_ONLY,
            STRINGS | BASS => Notation::STANDARD_ONLY,
            _ => Notation::default(),
        },
        humanize: Humanize::default(),
    }
}

fn chords(ids: &mut IdGen) -> Vec<Chord> {
    let finger = |c: char| match digit(c)? {
        1 => Some(Finger::Index),
        2 => Some(Finger::Middle),
        3 => Some(Finger::Ring),
        _ => Some(Finger::Pinky),
    };
    CHORDS
        .iter()
        .map(|&(name, frets, fingers)| Chord {
            id: ids.next_id(),
            name: name.into(),
            diagram: ChordDiagram {
                first_fret: 1,
                frets: frets.chars().map(digit).collect(),
                fingers: fingers.chars().map(finger).collect(),
                barres: if name == "Bm" { vec![2] } else { Vec::new() },
            },
            show_diagram: true,
        })
        .collect()
}

pub fn score() -> Score {
    let mut score = engine::demo::blank("");
    let mut ids = IdGen::new(5);
    let bar = score.master_bars[0].clone();
    score.master_bars = (0..BARS)
        .map(|_| MasterBar {
            id: ids.next_id(),
            key_signature: KeySignature {
                accidentals: 1,
                minor: true,
            },
            ..bar.clone()
        })
        .collect();
    score.meta = Meta {
        title: "Low Tide, Tin Roof".into(),
        subtitle: "A song to test Taktloft with".into(),
        artist: "The Loft Mice".into(),
        words: "Pip Loftmouse".into(),
        music: "Tilda Loftmouse".into(),
        copyright: "© 2026 Taktloft contributors, CC BY 4.0".into(),
        ..Meta::default()
    };
    score.tempo_changes.clear();
    score.tracks = [
        ("Guitar", "Gtr.", "clean-guitar"),
        ("Tab guitar", "Tab", "overdriven-guitar"),
        ("Strings", "Str.", "string-ensemble-1"),
        ("Bass", "Bass", "finger-bass"),
        ("Drums", "Dr.", instruments::DRUM_KIT),
    ]
    .iter()
    .enumerate()
    .map(|(at, (name, short, instrument))| track(&mut ids, at, name, short, instrument))
    .collect();
    score.tracks[GUITAR].staves[0].chords = chords(&mut ids);

    let mut writer = Writer { score, ids };
    writer.intro();
    writer.verse();
    writer.feels();
    writer.dynamics();
    writer.alla_breve();
    writer.solo();
    writer.end();
    writer.band();
    writer.sections();
    writer.tempo(1, 96.0, "Relaxed");
    writer.tempo(9, 108.0, "Moderate");
    writer.tempo(51, 84.0, "Slower");
    writer.score
}
