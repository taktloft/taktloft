// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Songs written as MIDI files and read again.

use model::{
    Bar, Beat, BeatMarks, Clef, Duration, Dynamic, GpSound, IdGen, Instrument, InstrumentKind,
    KeySignature, MasterBar, Notation, Note, NoteEffects, NotePitch, NoteValue, Pedal, Score,
    Section, Staff, TempoChange, Track, TripletFeel, Tuplet, Voice,
};
use proptest::prelude::*;
use proptest::sample::select;
use timing::{Rational, TimeSignature};

fn write(score: &Score) -> Vec<u8> {
    io_midi::export(score.clone(), None, &mut |_| true).unwrap()
}

fn read(file: &[u8]) -> Score {
    io_midi::import(file).unwrap().score
}

/// Every voice fills its bar, and ties continue a note that is there.
fn check(score: &Score) {
    for track in &score.tracks {
        for staff in &track.staves {
            assert_eq!(staff.bars.len(), score.master_bars.len());
            for (bar, length) in staff.bars.iter().zip(score.bar_lengths()) {
                for voice in &bar.voices {
                    let fill: Rational = voice.beats.iter().map(Beat::bar_fill).sum();
                    let beats: Vec<_> = voice
                        .beats
                        .iter()
                        .map(|b| (b.duration, b.notes.len()))
                        .collect();
                    assert_eq!(fill, length, "{beats:?}");
                }
            }
        }
    }
}

/// One way to fill a quarter: note values and tuplets.
fn quarter() -> impl Strategy<Value = Vec<Duration>> {
    use NoteValue::*;
    let of = |values: &[(NoteValue, u8)], tuplet: Option<(u8, u8)>| -> Vec<Duration> {
        let tuplet = tuplet.map(|(actual, normal)| Tuplet::new(actual, normal));
        let of = |&(value, dots): &(NoteValue, u8)| Duration {
            value,
            dots,
            tuplet,
        };
        values.iter().map(of).collect()
    };
    let (e, s, t) = ((Eighth, 0), (Sixteenth, 0), (ThirtySecond, 0));
    select(vec![
        of(&[(Quarter, 0)], None),
        of(&[e, e], None),
        of(&[(Eighth, 1), s], None),
        of(&[s, e, s], None),
        of(&[s, s, s, s], None),
        of(&[t, t, s, e], None),
        of(&[e, e, e], Some((3, 2))),
        of(&[(Quarter, 0), e], Some((3, 2))),
        of(&[s, s, s, s, s, s], Some((3, 2))),
        of(&[s, s, s, s, s], Some((5, 4))),
    ])
}

fn template(duration: Duration) -> Beat {
    let id = IdGen::default().next_id();
    Beat {
        id,
        duration,
        grace: None,
        dynamic: Dynamic::MF,
        stroke: None,
        marks: BeatMarks::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes: Vec::new(),
    }
}

/// A bar of a voice: per beat its notes' keys (none: a rest) and dynamic.
fn bar(quarters: usize) -> impl Strategy<Value = Vec<Beat>> {
    use Dynamic::*;
    let content = (
        prop::collection::btree_set(48u8..76, 0..3),
        select(vec![PPP, PP, P, MP, MF, F, FF, FFF]),
    );
    let beats = prop::collection::vec(quarter(), quarters).prop_map(|q| q.concat());
    beats.prop_flat_map(move |durations| {
        let contents = prop::collection::vec(content.clone(), durations.len());
        contents.prop_map(move |contents| {
            let beat = |(duration, (keys, dynamic)): (&Duration, (_, Dynamic))| {
                let keys: std::collections::BTreeSet<u8> = keys;
                let notes = keys.iter().map(|&midi| Note {
                    id: IdGen::default().next_id(),
                    pitch: NotePitch::Pitched { midi },
                    tied: false,
                    effects: NoteEffects::default(),
                });
                Beat {
                    dynamic: if keys.is_empty() { MF } else { dynamic },
                    notes: notes.collect(),
                    ..template(*duration)
                }
            };
            durations.iter().zip(contents).map(beat).collect()
        })
    })
}

/// A song of one flute on a grid MIDI can say, with new IDs.
fn song() -> impl Strategy<Value = Score> {
    let bars = prop::collection::vec((1usize..=5).prop_flat_map(bar), 1..5);
    (bars, 40u32..240, -7i8..=7, 5u8..=127, 0u8..=127).prop_map(
        |(bars, tempo, key, volume, pan)| {
            let mut ids = IdGen::new(7);
            let mut score = Score {
                meta: model::Meta {
                    title: "Song".into(),
                    copyright: "© nobody".into(),
                    ..Default::default()
                },
                ..Score::default()
            };
            score.sections.push(Section {
                id: ids.next_id(),
                first_bar: bars.len() - 1,
                letter: String::new(),
                name: "Verse 1".into(),
                groove: None,
            });
            score.tempo_changes.push(TempoChange {
                id: ids.next_id(),
                bar: 0,
                offset: Rational::ZERO,
                quarters_per_minute: f64::from(tempo),
                beats_per_minute: f64::from(tempo),
                beat_unit: Rational::new(1, 4),
                ramp_to_next: false,
                text: String::new(),
            });
            let mut staff = Staff {
                id: ids.next_id(),
                tuning: Vec::new(),
                capo_fret: 0,
                bars: Vec::new(),
                regions: Vec::new(),
                chords: Vec::new(),
            };
            for mut beats in bars {
                let length: Rational = beats.iter().map(Beat::bar_fill).sum();
                let quarters = length * Rational::integer(4);
                for beat in &mut beats {
                    beat.id = ids.next_id();
                    for note in &mut beat.notes {
                        note.id = ids.next_id();
                    }
                }
                score.master_bars.push(MasterBar {
                    id: ids.next_id(),
                    time_signature: TimeSignature {
                        numerator: quarters.num() as u8,
                        denominator: 4,
                    },
                    key_signature: KeySignature {
                        accidentals: key,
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
                });
                staff.bars.push(Bar {
                    simile: None,
                    clef_octave: None,
                    clef: Clef::Treble,
                    voices: vec![Voice { slot: 0, beats }],
                });
            }
            // A short first bar with notes is read as a pickup.
            let sounds = staff.bars[0].beats().any(|b| !b.is_rest());
            if let [first, second, ..] = score.master_bars.as_mut_slice()
                && first.time_signature.numerator < second.time_signature.numerator
                && sounds
            {
                (first.time_signature, first.pickup) = (second.time_signature, true);
            }
            score.tracks.push(Track {
                id: ids.next_id(),
                name: "Flute".into(),
                short_name: String::new(),
                color: [0; 3],
                instrument: Instrument {
                    kind: InstrumentKind::Pitched,
                    gp_type: String::new(),
                    midi_program: 73,
                    midi_bank: 0,
                    drum_pieces: Vec::new(),
                    pickup: None,
                    gp_sound: GpSound {
                        mixer_volume: Some(f32::from(volume) / 127.0),
                        mixer_pan: Some((f32::from(pan) - 64.0).max(-63.0) / 63.0),
                        ..GpSound::default()
                    },
                },
                staves: vec![staff],
                drum_lanes: None,
                notation: Notation::default(),
                humanize: Default::default(),
            });
            score
        },
    )
}

/// Onset, length and dynamic of every sounding key.
type Sounds = Vec<(Rational, Rational, u8, Dynamic)>;

/// What sounds, with ties joined.
fn sounds(score: &Score) -> Sounds {
    let mut found: Sounds = Vec::new();
    for staff in &score.tracks[0].staves {
        for placed in score.staff_timeline(staff) {
            for voice in &placed.bar.voices {
                let mut at = placed.start;
                for beat in &voice.beats {
                    for note in &beat.notes {
                        let NotePitch::Pitched { midi } = note.pitch else {
                            panic!("not a pitch");
                        };
                        let dynamic = note.effects.dynamic.unwrap_or(beat.dynamic);
                        let length = beat.duration.length();
                        let before = found
                            .iter_mut()
                            .rev()
                            .find(|f| note.tied && f.2 == midi && f.0 + f.1 == at);
                        match before {
                            Some(before) => before.1 += length,
                            None => {
                                assert!(!note.tied);
                                found.push((at, length, midi, dynamic));
                            }
                        }
                    }
                    at += beat.duration.length();
                }
            }
        }
    }
    found.sort_by_key(|f| (f.0, f.2));
    found
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn a_song_on_the_grid_comes_back(song in song()) {
        let import = io_midi::import(&write(&song)).unwrap();
        prop_assert!(import.report.is_empty(), "{:?}", import.report);
        let back = import.score;
        check(&back);
        prop_assert_eq!(sounds(&back), sounds(&song));
        prop_assert_eq!(&back.meta, &song.meta);
        let played = song.sections[0].first_bar.min(back.master_bars.len());
        // Without a second bar in the file, nothing tells a pickup from a short bar.
        let mut bars = song.master_bars.clone();
        if back.master_bars.len() == 1 && bars[0].pickup {
            let quarters = song.bar_length(0) * Rational::integer(4);
            bars[0].time_signature.numerator = quarters.num() as u8;
            bars[0].pickup = false;
        }
        for (a, b) in back.master_bars.iter().zip(&bars) {
            prop_assert_eq!(a.time_signature, b.time_signature);
            prop_assert_eq!(a.pickup, b.pickup);
            prop_assert_eq!(a.key_signature, b.key_signature);
        }
        // Silence at the end isn't in the file.
        if played < back.master_bars.len() {
            prop_assert_eq!(&back.sections[0].name, "Verse 1");
            prop_assert_eq!(back.sections[0].first_bar, song.sections[0].first_bar);
        }
        prop_assert_eq!(back.tempo_changes[0].quarters_per_minute, song.tempo_changes[0].quarters_per_minute);
        let (a, b) = (&back.tracks[0], &song.tracks[0]);
        prop_assert_eq!(&a.name, &b.name);
        prop_assert_eq!(a.instrument.midi_program, 73);
        let (a, b) = (&a.instrument.gp_sound, &b.instrument.gp_sound);
        prop_assert!((a.mixer_volume.unwrap() - b.mixer_volume.unwrap()).abs() < 0.005);
        prop_assert!((a.mixer_pan.unwrap() - b.mixer_pan.unwrap()).abs() < 0.01);
        // The second time nothing changes at all.
        prop_assert_eq!(read(&write(&back)), back);
    }
}

/// What the pedal does in each of the first bars, and when.
fn pedals(score: &Score, bars: usize) -> Vec<(usize, Rational, Pedal)> {
    let mut down = false;
    let mut found = Vec::new();
    for bar in 0..bars {
        for (at, mark) in score.pedals_in(&score.tracks[0], bar) {
            found.extend(mark.from(down).map(|mark| (bar, at, mark)));
            down = mark.is_down();
        }
    }
    found
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// The sustain pedal is there again (#238), pressed, renewed or lifted where a bar starts.
    #[test]
    fn a_pedal_comes_back(
        mut song in song(),
        marks in prop::collection::vec(prop::option::of(select(Pedal::ALL.to_vec())), 5),
    ) {
        // A bar of rests has no beats in a MIDI file, so nothing a mark could be on.
        for (bar, mark) in song.tracks[0].staves[0].bars.iter_mut().zip(marks) {
            let beats = &mut bar.voices[0].beats;
            let sounds = beats.iter().any(|beat| !beat.notes.is_empty());
            beats[0].marks.pedal = mark.filter(|_| sounds);
        }
        let back = read(&write(&song));
        // Silence at the end isn't in the file.
        let bars = back.master_bars.len();
        prop_assert_eq!(pedals(&back, bars), pedals(&song, bars));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Whatever a song holds, its file can be read and has a song's bars.
    #[test]
    fn any_song_is_written_and_read(score in testgen::score()) {
        let back = read(&write(&score));
        check(&back);
        prop_assert!(back.tracks.len() <= score.tracks.len() * 3);
        let again = read(&write(&back));
        check(&again);
    }
}

#[test]
fn an_export_can_be_stopped() {
    let score = read(&{
        let mut file = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x0c".to_vec();
        file.extend([0, 0x90, 60, 100, 0x60, 60, 0, 0, 0xFF, 0x2F, 0, 0]);
        file
    });
    let mut heard = Vec::new();
    let mut progress = |done| {
        heard.push(done);
        heard.len() < 2
    };
    assert!(io_midi::export(score.clone(), None, &mut progress).is_none());
    assert_eq!(heard, [0.0, 1.0]);
    let empty = io_midi::export(score, Some(&[]), &mut |_| true).unwrap();
    assert!(read(&empty).tracks.is_empty());
}
