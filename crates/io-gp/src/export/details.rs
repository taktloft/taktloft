// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a `.gp` file says exactly, also where our own import doesn't look, and what is noted as
//! changed or left out.
//!
//! The song below is compared as text with `tests/files/techniques.gpif`, the instruments of
//! Guitar Pro with `tests/files/instruments.txt`. To accept a change that is meant:
//! `TAKTLOFT_UPDATE_GOLDEN=1 cargo test -p io-gp details`.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

use model::{
    AutomationLane, AutomationPoint, AutomationTarget, Bar, Beat, BeatMarks, Bend, ChannelMix,
    Chord, ChordDiagram, Clef, CurveShape, DirectionJump, DirectionTarget, DrumPiece, Duration,
    Dynamic, ExportIssue, Fade, Finger, Golpe, Grace, Groove, GrooveTemplate, Hairpin, Harmonic,
    IdGen, InsertSpec, Instrument, InstrumentKind, KeySignature, MasterBar, Meta, Notation, Note,
    NoteEffects, NotePitch, NoteValue, OctaveSign, Pickup, Rasgueado, Score, Section, Slap,
    SoundSpec, Staff, Stroke, StrokeDirection, StrokeKind, SwingGrid, TempoChange, Track,
    TripletFeel, Tuplet, Vibrato, Voice, instruments,
};
use timing::{Rational, TimeSignature};

use super::fit::fit;
use super::{drums, instruments as sounds, issues};

/// Builds the song: every object gets an ID of its own.
#[derive(Default)]
pub(super) struct Song {
    ids: IdGen,
}

/// A bend from 0 through these cents to the last of them.
fn bend(middle: f32, end: f32) -> Bend {
    Bend {
        origin: (0.0, 0.0),
        middle1: (25.0, middle),
        middle2: (50.0, middle),
        destination: (100.0, end),
    }
}

impl Song {
    pub(super) fn note(&mut self, pitch: NotePitch, change: impl FnOnce(&mut NoteEffects)) -> Note {
        let mut effects = NoteEffects::default();
        change(&mut effects);
        Note {
            id: self.ids.next_id(),
            pitch,
            tied: false,
            effects,
        }
    }

    fn fretted(
        &mut self,
        string: u8,
        fret: u8,
        change: impl FnOnce(&mut NoteEffects),
    ) -> Vec<Note> {
        vec![self.note(NotePitch::Fretted { string, fret }, change)]
    }

    pub(super) fn beat(&mut self, value: NoteValue, notes: Vec<Note>) -> Beat {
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

    fn track(&mut self, name: &str, instrument: Instrument, bars: Vec<Bar>) -> Track {
        let tuning = match instrument.kind {
            InstrumentKind::Fretted => instruments::GUITAR.to_vec(),
            _ => Vec::new(),
        };
        Track {
            id: self.ids.next_id(),
            name: name.to_string(),
            short_name: name[..3].to_string(),
            color: [200, 100, 50],
            instrument,
            staves: vec![Staff {
                id: self.ids.next_id(),
                tuning,
                capo_fret: 0,
                bars,
                regions: Vec::new(),
                chords: Vec::new(),
            }],
            drum_lanes: None,
            notation: Notation::STANDARD_ONLY,
            humanize: Default::default(),
        }
    }
}

fn bar(clef: Clef, beats: Vec<Beat>) -> Bar {
    let voices = vec![Voice { slot: 0, beats }];
    Bar {
        simile: None,
        clef_octave: None,
        clef,
        voices,
    }
}

fn guitar(song: &mut Song) -> Track {
    use NoteValue::{Eighth, Half, Quarter, Sixteenth};
    let mut beats = Vec::new();
    let mut add = |mut beat: Beat, change: &dyn Fn(&mut Beat)| {
        change(&mut beat);
        beats.push(beat);
    };
    // Bar 1: the left hand.
    let notes = song.fretted(4, 5, |e| e.bend = Some(bend(200.0, 200.0)));
    add(song.beat(Quarter, notes), &|b| {
        b.dynamic = Dynamic::F;
        b.text = "let it \"sing\" & <ring>".to_string();
        b.lyrics = vec!["Techni-".to_string(), "other".to_string()];
    });
    let notes = song.fretted(4, 7, |e| {
        e.hammer_pull = true;
        e.vibrato = Some(Vibrato::Slight);
    });
    add(song.beat(Eighth, notes), &|b| {
        b.lyrics = vec!["ques".to_string()]
    });
    let notes = song.fretted(4, 5, |e| e.slide_flags = 2);
    add(song.beat(Eighth, notes), &|b| {
        b.duration.tuplet = None;
    });
    let notes = song.fretted(4, 9, |e| e.trill = Some(11));
    add(song.beat(Quarter, notes), &|b| {
        b.grace = None;
        b.marks.hairpin = Some(Hairpin::Crescendo);
        b.marks.legato = true;
    });
    let notes = song.fretted(4, 9, |e| {
        e.let_ring = true;
        e.accent_flags = 8;
        e.vibrato = Some(Vibrato::Wide);
    });
    add(song.beat(Quarter, notes), &|b| b.marks.slashed = true);
    let first = bar(Clef::Treble, std::mem::take(&mut beats));
    // Bar 2: the right hand.
    let mut add = |mut beat: Beat, change: &dyn Fn(&mut Beat)| {
        change(&mut beat);
        beats.push(beat);
    };
    let notes = song.fretted(0, 3, |_| {});
    add(song.beat(Sixteenth, notes), &|b| {
        b.grace = Some(Grace::BeforeBeat);
    });
    let notes = song.fretted(0, 0, |e| e.palm_mute = true);
    add(song.beat(Eighth, notes), &|b| {
        b.stroke = Some(Stroke {
            direction: StrokeDirection::Down,
            kind: StrokeKind::Pick,
        });
        b.duration.dots = 1;
        b.marks.golpe = Some(Golpe::Finger);
    });
    let notes = song.fretted(0, 0, |e| {
        e.dead = true;
        e.slide_flags = model::slide::SCRAPE_UP;
    });
    add(song.beat(Sixteenth, notes), &|b| {
        b.stroke = Some(Stroke {
            direction: StrokeDirection::Up,
            kind: StrokeKind::Pick,
        });
    });
    let notes = song.fretted(2, 12, |e| {
        e.harmonic = Some(Harmonic {
            kind: "Natural".to_string(),
            fret: 12.0,
        });
    });
    add(song.beat(Quarter, notes), &|b| {
        b.marks.whammy = Some(bend(-100.0, 0.0));
    });
    for fret in [5, 8, 12] {
        let notes = song.fretted(5, fret, |e| e.tapped = fret == 12);
        add(song.beat(Eighth, notes), &|b| {
            b.duration.tuplet = Some(Tuplet::new(3, 2));
        });
    }
    let notes = song.fretted(3, 2, |e| e.ghost = true);
    add(song.beat(Quarter, notes), &|b| {
        b.marks.tremolo_picking = 2;
        b.marks.fade = Some(Fade::In);
        b.marks.slap = Some(Slap::Pop);
    });
    let second = bar(Clef::Treble, std::mem::take(&mut beats));
    // Bar 3: a chord that is held.
    let strings = [0, 1, 2, 3, 4, 5].into_iter().zip([0, 2, 2, 1, 0, 0]);
    let open = |(string, fret)| NotePitch::Fretted { string, fret };
    let chord: Vec<Note> = strings
        .clone()
        .map(|at| song.note(open(at), |_| {}))
        .collect();
    let mut strummed = song.beat(Half, chord);
    strummed.stroke = Some(Stroke {
        direction: StrokeDirection::Down,
        kind: StrokeKind::Brush {
            length: Rational::new(1, 32),
            early: 50,
        },
    });
    let mut held: Vec<Note> = strings.map(|at| song.note(open(at), |_| {})).collect();
    held.iter_mut().for_each(|n| n.tied = true);
    let mut held = song.beat(Half, held);
    held.marks.octave = Some(OctaveSign::Down15);
    let mut third = bar(Clef::Treble, vec![strummed, held]);
    third.clef_octave = Some(OctaveSign::Up8);
    let low = song.fretted(0, 3, |_| {});
    let mut low = song.beat(NoteValue::Whole, low);
    low.marks.bar_vibrato = Some(Vibrato::Wide);
    low.marks.rasgueado = Some(Rasgueado::AmiTriplet);
    third.voices.push(Voice {
        slot: 1,
        beats: vec![low],
    });
    let e = Chord {
        id: song.ids.next_id(),
        name: "E".to_string(),
        diagram: ChordDiagram {
            first_fret: 1,
            frets: [0, 2, 2, 1, 0, 0].map(Some).to_vec(),
            fingers: vec![
                None,
                Some(Finger::Middle),
                Some(Finger::Ring),
                Some(Finger::Index),
                None,
                None,
            ],
            barres: Vec::new(),
        },
        show_diagram: true,
    };
    let named = Chord {
        id: song.ids.next_id(),
        name: "N.C.".to_string(),
        diagram: ChordDiagram::default(),
        show_diagram: false,
    };
    third.voices[0].beats[0].chord = Some(e.id);
    let instrument = instruments::find("overdriven-guitar").unwrap().instrument();
    let mut track = song.track("Guitar", instrument, vec![first, second, third]);
    track.staves[0].capo_fret = 2;
    track.staves[0].chords = vec![e, named];
    track.notation = Notation {
        standard: true,
        tab: true,
        slash: true,
    };
    track
}

fn piano(song: &mut Song) -> Track {
    let chord = |song: &mut Song, tones: &[u8]| {
        let note = |&midi| song.note(NotePitch::Pitched { midi }, |_| {});
        let notes = tones.iter().map(note).collect();
        song.beat(NoteValue::Whole, notes)
    };
    let bars = [&[40, 59, 64, 68], &[45, 61, 64, 69], &[40, 56, 64, 71]];
    let mut bars = bars.map(|tones| bar(Clef::Bass, vec![chord(song, tones)]));
    bars[1].clef_octave = Some(OctaveSign::Down8);
    bars[2].clef = Clef::Tenor;
    let instrument = instruments::find("acoustic-grand-piano").unwrap();
    song.track("Piano", instrument.instrument(), bars.into())
}

fn drum_kit(song: &mut Song) -> Track {
    let instrument = instruments::Entry::drum_kit().instrument();
    let mut instrument = Instrument { ..instrument };
    let piece = |name: &str, staff_line, midi_note| DrumPiece {
        name: name.to_string(),
        staff_line,
        midi_note,
    };
    instrument.drum_pieces = vec![
        piece("Kick", 7, 36),
        piece("Snare", 3, 38),
        piece("Closed hi-hat", -1, 42),
        piece("Cowbell of my own", 1, 56),
    ];
    let bars = (0..3).map(|_| {
        let beats = [[0, 2], [1, 2], [0, 3], [1, 2]].map(|pieces| {
            let note = |piece| song.note(NotePitch::Drum { piece }, |_| {});
            let notes = pieces.map(note).to_vec();
            song.beat(NoteValue::Quarter, notes)
        });
        bar(Clef::Neutral, beats.into())
    });
    let bars = bars.collect();
    song.track("Drums", instrument, bars)
}

/// Three bars with about everything in them.
pub(super) fn techniques() -> Score {
    let mut song = Song::default();
    let master = |song: &mut Song| MasterBar {
        id: song.ids.next_id(),
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        key_signature: KeySignature {
            accidentals: 4,
            minor: false,
        },
        repeat_start: false,
        repeat_end: None,
        alternate_endings: 0,
        targets: Vec::new(),
        jumps: Vec::new(),
        triplet_feel: TripletFeel::None,
        double_bar: false,
        free_time: false,
        fermatas: Vec::new(),
        pickup: false,
    };
    let mut master_bars = vec![master(&mut song), master(&mut song), master(&mut song)];
    master_bars[0].repeat_start = true;
    master_bars[0].targets = vec![DirectionTarget::Segno];
    master_bars[1].repeat_end = Some(3);
    master_bars[1].alternate_endings = 0b101;
    master_bars[2].double_bar = true;
    master_bars[2].jumps = vec![DirectionJump::DalSegno];
    let mut score = Score {
        meta: Meta {
            title: "Techniques".to_string(),
            artist: "Taktloft".to_string(),
            instructions: "One of each & <more>".to_string(),
            ..Meta::default()
        },
        master_bars,
        ..Score::default()
    };
    score.sections = [(0, "A", "Left hand"), (1, "B", "Right hand")]
        .map(|(first_bar, letter, name)| Section {
            id: song.ids.next_id(),
            first_bar,
            letter: letter.to_string(),
            name: name.to_string(),
            groove: None,
        })
        .into();
    let mut tempo = |bar, offset, bpm: f64, beat_unit: Rational, ramp_to_next| TempoChange {
        id: song.ids.next_id(),
        bar,
        offset,
        quarters_per_minute: bpm * beat_unit.to_f64() * 4.0,
        beats_per_minute: bpm,
        beat_unit,
        ramp_to_next,
        text: if ramp_to_next { "rit." } else { "" }.to_string(),
    };
    score.tempo_changes = vec![
        tempo(0, Rational::ZERO, 96.0, Rational::new(1, 4), false),
        tempo(1, Rational::new(1, 2), 40.0, Rational::new(3, 8), true),
        tempo(2, Rational::ZERO, 80.5, Rational::new(1, 4), false),
    ];
    score.tracks = vec![guitar(&mut song), piano(&mut song), drum_kit(&mut song)];
    let mut point = |bar, value, shape| AutomationPoint {
        id: song.ids.next_id(),
        bar,
        offset: Rational::ZERO,
        value,
        shape,
    };
    let fades = vec![
        point(0, 0.0, CurveShape::Step),
        point(1, 0.0, CurveShape::Linear),
        point(2, -12.0, CurveShape::Step),
    ];
    score.automation = vec![AutomationLane {
        id: song.ids.next_id(),
        target: AutomationTarget::TrackVolume(score.tracks[1].id),
        points: fades,
    }];
    let mix = |volume_db, pan, mute, solo| ChannelMix {
        volume_db,
        pan,
        mute,
        solo,
    };
    score.mixer.channels = vec![
        (Some(score.tracks[0].id), mix(-3.0, -0.5, false, true)),
        (Some(score.tracks[2].id), mix(0.0, 0.25, true, false)),
    ];
    score
}

fn compare(file: &str, text: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/files")
        .join(file);
    if std::env::var_os("TAKTLOFT_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap();
    let mut lines = expected.lines().zip(text.lines()).enumerate();
    if let Some((line, (old, new))) = lines.find(|(_, (old, new))| old != new) {
        panic!("{file}, line {}:\n{old}\n{new}", line + 1);
    }
    assert_eq!(expected.lines().count(), text.lines().count(), "{file}");
}

#[test]
fn a_song_with_everything_as_text() {
    let score = techniques();
    assert_eq!(issues(&score, None), BTreeSet::new());
    let xml = super::song::write(&fit(score, None), &mut |_| true).unwrap();
    compare("techniques.gpif", &xml);
}

#[test]
fn instruments_drums_and_effects() {
    let mut text = String::new();
    for midi_program in 0..=127 {
        let mut instrument = instruments::find("violin").unwrap().instrument();
        instrument.midi_program = midi_program;
        instrument.gp_type = sounds::gp_type(&instrument);
        let (set, icon) = sounds::set_and_icon(&instrument);
        writeln!(
            text,
            "program {midi_program}: {}, {set}, {icon}",
            instrument.gp_type
        )
        .unwrap();
    }
    for piece in model::drums::import_kit() {
        let (element, articulation) = drums::find(&piece);
        let (
            DrumPiece {
                name, midi_note, ..
            },
            a,
        ) = (piece, articulation.0);
        writeln!(text, "drum {name:?} ({midi_note}): {}, {a:?}", element.name).unwrap();
    }
    for (element, articulation) in drums::all() {
        let symbol = articulation.symbol();
        writeln!(text, "{} {symbol:?}: {:?}", element.name, articulation.0).unwrap();
    }
    for effect in ["A01", "A05", "A10", "E03", "E30", "I01", "M01", "M03"] {
        let id = format!("{effect}_Name");
        writeln!(text, "effect {id}: {}", sounds::effect_settings(&id)).unwrap();
    }
    for effect in ["M04", "M05", "M06", "M07", "M08", "Z99", ""] {
        writeln!(text, "effect {effect}: {}", sounds::effect_settings(effect)).unwrap();
    }
    compare("instruments.txt", &text);
}

#[test]
fn an_instrument_keeps_the_kind_it_came_with() {
    let mut instrument = instruments::find("violin").unwrap().instrument();
    let mut of = |own: &str| {
        instrument.gp_type = own.to_string();
        let kind = sounds::gp_type(&instrument);
        instrument.gp_type.clone_from(&kind);
        (kind, sounds::set_and_icon(&instrument))
    };
    let named = |kind: &str, set: &str, icon| (kind.to_string(), (set.to_string(), icon));
    assert_eq!(of("strings"), named("violin", "Violin", 11));
    assert_eq!(of(""), named("violin", "Violin", 11));
    assert_eq!(of("drumKit"), named("violin", "Violin", 11));
    assert_eq!(of("no word"), named("violin", "Violin", 11));
    assert_eq!(of("banjo"), named("banjo", "Banjo", 8));
    assert_eq!(of("kazoo"), named("kazoo", "kazoo", 11));
}

#[test]
fn what_is_shown_of_each_track() {
    let mut score = techniques();
    let parts = |score: &Score| super::part_configuration(score);
    // All tracks: notes, tab and slashes, notes, notes; then each on its own; the first view is open.
    let views: [&[u8]; 5] = [
        &[0, 0, 0, 4, 0, 0, 0, 0, 3, 7, 1, 1],
        &[0, 0, 0, 0, 1, 7],
        &[0, 0, 0, 0, 1, 1],
        &[0, 0, 0, 0, 1, 1],
        &[0, 0, 0, 0],
    ];
    assert_eq!(parts(&score), views.concat());
    let layout = super::layout_configuration(&score);
    assert_eq!(layout, [0, 0, 0, 4, 0, 255, 255, 255, 255, 255, 255, 255]);
    score.tracks.remove(0);
    let layout = super::layout_configuration(&score);
    assert_eq!(layout, [0, 0, 0, 4, 0, 0, 255, 255, 255, 255]);
    score.tracks.remove(0);
    let one = [0, 0, 0, 2, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1];
    assert_eq!(parts(&score), one);
}

/// The first beat of the guitar.
pub(super) fn first(score: &mut Score) -> &mut Beat {
    &mut score.tracks[0].staves[0].bars[0].voices[0].beats[0]
}

#[test]
fn what_the_format_cannot_hold_is_noted() {
    type Change = fn(&mut Score);
    let lane = |score: &mut Score, shape, value| {
        score.automation[0].points[0].shape = shape;
        score.automation[0].points[1].value = value;
    };
    let cases: [(ExportIssue, &[Change]); 12] = [
        (
            ExportIssue::NoteDynamics,
            &[|s| {
                let mut other = first(s).notes[0].clone();
                other.pitch = NotePitch::Fretted { string: 5, fret: 5 };
                other.effects.dynamic = Some(Dynamic::P);
                first(s).notes.push(other);
            }],
        ),
        (
            ExportIssue::BendCurves,
            &[
                |s| {
                    let bend = first(s).notes[0].effects.bend.as_mut().unwrap();
                    bend.middle2.1 = 50.0;
                },
                |s| {
                    let mut whammy = bend(100.0, 0.0);
                    whammy.middle1.1 = -150.0;
                    first(s).marks.whammy = Some(whammy);
                },
            ],
        ),
        (
            ExportIssue::ChordDiagrams,
            &[
                |s| s.tracks[0].staves[0].chords[0].diagram.first_fret = 3,
                |s| s.tracks[0].staves[0].chords[0].diagram.barres = vec![1],
            ],
        ),
        (
            ExportIssue::Curves,
            &[|s| {
                s.automation[0].points[1].shape = CurveShape::ALL[3].1;
            }],
        ),
        (
            ExportIssue::Volumes,
            &[|s| s.mixer.channels[0].1.volume_db = 3.9],
        ),
        (
            ExportIssue::MasterVolume,
            &[
                |s| {
                    let mut mix = s.mixer.channels[0].1;
                    mix.volume_db = -1.0;
                    s.mixer.channels.insert(0, (None, mix));
                },
                |s| {
                    let mut lane = s.automation[0].clone();
                    lane.target = AutomationTarget::MasterVolume;
                    s.automation.push(lane);
                },
            ],
        ),
        (
            ExportIssue::Sounds,
            &[
                |s| {
                    let insert = InsertSpec {
                        id: 0,
                        plugin_key: "x".to_string(),
                        name: "x".to_string(),
                        bypass: false,
                        state: None,
                        amp: None,
                    };
                    s.mixer.chains.push((None, vec![insert]));
                },
                |s| {
                    let sound = SoundSpec {
                        kind: "x".to_string(),
                        plugin_key: String::new(),
                        name: String::new(),
                        state: None,
                    };
                    s.mixer.sounds.push((s.tracks[0].id, sound));
                },
                |s| {
                    // A bass by its General MIDI program has no place for a pickup.
                    let instrument = &mut s.tracks[0].instrument;
                    instrument.midi_program = 33;
                    instrument.pickup = Some(Pickup::BridgeSingleCoil);
                },
                |s| {
                    let instrument = &mut s.tracks[0].instrument;
                    instrument.gp_sound.soundbank = "Somebody's".to_string();
                    instrument.midi_bank = 8;
                },
            ],
        ),
        (
            ExportIssue::UnplayableNotes,
            &[
                |s| {
                    let note = &mut first(s).notes[0];
                    note.pitch = NotePitch::Fretted { string: 6, fret: 1 };
                },
                |s| {
                    let beat = &mut s.tracks[2].staves[0].bars[0].voices[0].beats[0];
                    beat.notes[0].pitch = NotePitch::Drum { piece: 4 };
                },
            ],
        ),
        (
            ExportIssue::RingBreaks,
            &[|s| first(s).marks.ring_break = true],
        ),
        (
            ExportIssue::Pedal,
            &[|s| first(s).marks.pedal = Some(model::Pedal::Up)],
        ),
        (
            ExportIssue::Fingering,
            &[|s| first(s).notes[0].effects.finger = Some(1)],
        ),
        (
            ExportIssue::Grooves,
            &[
                |s| {
                    s.sections[0].groove = Some(Groove {
                        grid: SwingGrid::Eighth,
                        swing: Rational::new(7, 12),
                        template: None,
                        amount: 0,
                    });
                },
                |s| {
                    s.sections[0].groove = Some(Groove {
                        grid: SwingGrid::Eighth,
                        swing: Groove::straight(),
                        template: Some(GrooveTemplate::ALL[0]),
                        amount: 1,
                    });
                },
            ],
        ),
    ];
    for (issue, changes) in cases {
        for (index, change) in changes.iter().enumerate() {
            let mut score = techniques();
            change(&mut score);
            let found = issues(&score, None);
            assert_eq!(found, BTreeSet::from([issue]), "{issue:?} {index}");
        }
    }
    // Just below the top and with a straight line nothing changes.
    let mut score = techniques();
    lane(&mut score, CurveShape::Linear, 3.0);
    score.mixer.channels[0].1.volume_db = 3.8;
    assert_eq!(issues(&score, None), BTreeSet::new());
}
