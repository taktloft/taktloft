// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Another instrument for a track that exists, keeping its notes (#523).

use model::{Staff, Track};

use super::staves::{fill_voice, without_strings};
use super::*;

/// The pitch a note sounds on `staff`.
fn sounds(staff: &Staff, pitch: NotePitch) -> Option<i32> {
    match pitch {
        NotePitch::Fretted { string, fret } => Some(
            i32::from(staff.tuning[usize::from(string)])
                + i32::from(staff.capo_fret)
                + i32::from(fret),
        ),
        NotePitch::Pitched { midi } => Some(i32::from(midi)),
        NotePitch::Drum { .. } => None,
    }
}

/// The pitches of all notes of the track, lowest first.
fn pitches(track: &Track) -> Vec<i32> {
    let mut all: Vec<i32> = notes(track).into_iter().flat_map(|n| n.2).collect();
    all.sort_unstable();
    all
}

/// Every note of the track in order, by staff and bar: its beat's position and its pitch.
fn notes(track: &Track) -> Vec<(usize, usize, Vec<i32>)> {
    let mut out = Vec::new();
    for (s, staff) in track.staves.iter().enumerate() {
        for (b, bar) in staff.bars.iter().enumerate() {
            for beat in bar.beats() {
                let mut pitches: Vec<i32> = beat
                    .notes
                    .iter()
                    .filter_map(|n| sounds(staff, n.pitch))
                    .collect();
                pitches.sort_unstable();
                if !pitches.is_empty() {
                    out.push((s, b, pitches));
                }
            }
        }
    }
    out
}

fn change(engine: &mut Engine, track: usize, instrument: &str) -> Result<Vec<u8>, Error> {
    let id = engine.document().score().tracks[track].id.to_string();
    let target = cursor_on(engine, 0);
    set(
        engine,
        target,
        json!({"track": {"track": id, "instrument": instrument}}),
    )
}

/// The demo song plus a piano track without strings (the last one, as a file can bring it),
/// with quarter notes in bar 1: a C major chord on the treble staff and a low C on the bass
/// staff.
fn with_piano() -> (Engine, usize) {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target,
        json!({"addTrack": {"instrument": "acoustic-grand-piano", "name": "Keys"}}),
    )
    .unwrap();
    let track = engine.document().score().tracks.len() - 1;
    without_strings(&mut engine, track);
    fill_voice(
        &mut engine,
        track,
        0,
        0,
        0,
        &[Some(72), Some(76), None, Some(79)],
    );
    fill_voice(
        &mut engine,
        track,
        1,
        0,
        0,
        &[Some(48), None, Some(43), None],
    );
    (engine, track)
}

#[test]
fn a_guitar_becomes_a_piano_with_the_same_notes_and_one_undo_step() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    let sounding = notes(&before.tracks[0]);
    assert!(!sounding.is_empty());
    let update = change(&mut engine, 0, "acoustic-grand-piano").unwrap();
    assert_eq!(
        flags(&update) & crate::protocol::FLAG_PROBLEM,
        0,
        "nothing to tell"
    );
    let track = &score(&engine).tracks[0];
    assert_eq!(track.instrument.kind, InstrumentKind::Fretted);
    assert_eq!(track.instrument.midi_program, 0);
    assert_eq!(track.instrument.gp_type, "piano");
    // A grand staff now, with strings (#553): the guitar's own above (a piano and a guitar
    // have the same strings by default, so the notes keep their frets), bass strings below.
    assert_eq!(track.staves.len(), 2);
    assert_eq!(track.staves[0].tuning, before.tracks[0].staves[0].tuning);
    assert_eq!(track.staves[0].bars, before.tracks[0].staves[0].bars);
    assert_eq!(track.staves[1].tuning, vec![28, 33, 38, 43]);
    assert_eq!(track.staves[0].bars[0].clef, Clef::Treble);
    assert_eq!(track.staves[1].bars[0].clef, Clef::Bass);
    assert_eq!(notes(track), sounding);
    assert_eq!(track.notation, model::Notation::default());
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn a_guitar_that_becomes_another_guitar_keeps_its_tuning_and_notes() {
    let mut engine = Engine::demo();
    let staff = score(&engine).tracks[0].staves[0].clone();
    let lower: Vec<u8> = staff.tuning.iter().map(|t| t - 2).collect();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target,
        json!({"tuning": {"staff": staff.id.to_string(), "strings": lower, "keep": "pitches"}}),
    )
    .unwrap();
    let before = score(&engine);
    change(&mut engine, 0, "overdriven-guitar").unwrap();
    let after = score(&engine);
    let (old, new) = (&before.tracks[0], &after.tracks[0]);
    assert_eq!(new.instrument.midi_program, 29);
    assert_eq!(new.staves[0].tuning, lower);
    // Not even refingered.
    assert_eq!(new.staves[0].bars, old.staves[0].bars);
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn a_guitar_becomes_a_bass_and_its_notes_move_into_its_range_by_octaves() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    change(&mut engine, 0, "finger-bass").unwrap();
    let track = &score(&engine).tracks[0];
    let staff = &track.staves[0];
    assert_eq!(staff.tuning, vec![28, 33, 38, 43]);
    assert_eq!(staff.capo_fret, 0);
    assert_eq!(staff.bars[0].clef, Clef::Bass);
    assert_eq!(track.instrument.midi_program, 33);
    let (old, new) = (notes(&before.tracks[0]), notes(track));
    // Every note is still there, in the same octave or moved by whole octaves.
    assert_eq!(old.len(), new.len());
    for ((_, _, was), (_, _, is)) in old.iter().zip(&new) {
        assert_eq!(was.len(), is.len());
        for (a, b) in was.iter().zip(is) {
            assert_eq!((a - b) % 12, 0, "{was:?} -> {is:?}");
        }
    }
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn a_piano_becomes_a_violin_and_its_two_staves_one() {
    let (mut engine, track) = with_piano();
    let before = score(&engine);
    change(&mut engine, track, "violin").unwrap();
    let after = score(&engine);
    let violin = &after.tracks[track];
    assert_eq!(violin.staves.len(), 1);
    assert_eq!(violin.instrument.midi_program, 40);
    assert_eq!(violin.staves[0].bars[0].clef, Clef::Treble);
    // Violin strings, and the tab the track had not shown (#553).
    assert_eq!(violin.instrument.kind, InstrumentKind::Fretted);
    assert_eq!(violin.staves[0].tuning, vec![55, 62, 69, 76]);
    assert!(violin.notation.tab);
    // The notes of both hands are there, the low ones moved up by octaves onto the strings.
    let (was, is) = (pitches(&before.tracks[track]), pitches(violin));
    assert_eq!(was.len(), is.len());
    let mut moved: Vec<i32> = was
        .iter()
        .map(|&p| {
            if p < 55 {
                p + 12 * ((55 - p + 11) / 12)
            } else {
                p
            }
        })
        .collect();
    moved.sort_unstable();
    assert_eq!(is, moved);
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn a_piano_becomes_a_cello_with_a_bass_clef_and_nothing_changes_when_it_cant_merge() {
    let (mut engine, track) = with_piano();
    change(&mut engine, track, "cello").unwrap();
    let cello = &score(&engine).tracks[track];
    assert_eq!(cello.staves.len(), 1);
    assert_eq!(cello.staves[0].bars[0].clef, Clef::Bass);

    assert_eq!(cello.staves[0].tuning, vec![36, 43, 50, 57]);

    // Four voices on each hand don't fit into one staff: nothing changes, and the bar is
    // named (an instrument with strings has no use for a second staff without them).
    let (mut engine, track) = with_piano();
    for voice in 0..4 {
        fill_voice(
            &mut engine,
            track,
            0,
            1,
            voice,
            &[Some(60 + voice), Some(62)],
        );
        fill_voice(
            &mut engine,
            track,
            1,
            1,
            voice,
            // Another rhythm than the treble staff's, so the voices can't join.
            &[Some(40 + voice), Some(42), Some(44)],
        );
    }
    let before = score(&engine);
    let result = change(&mut engine, track, "violin");
    assert!(
        matches!(&result, Err(Error::Rejected(crate::edit::Problem::CannotMerge, bar)) if bar == "2"),
        "{result:?}"
    );
    assert_eq!(score(&engine), before);
}

#[test]
fn a_piano_becomes_a_guitar_with_chords_on_different_strings() {
    let (mut engine, track) = with_piano();
    fill_voice(&mut engine, track, 0, 2, 0, &[Some(52), None]);
    // One beat with a chord: E3 G#3 B3 as the notes of a quarter.
    let staff = score(&engine).tracks[track].staves[0].id;
    let bar = score(&engine).master_bars[2].id;
    let beat = score(&engine).tracks[track].staves[0].bars[2].voices[0].beats[0].id;
    for midi in [56, 59] {
        engine
            .document
            .apply(document::Op::AddNote {
                beat: document::BeatRef {
                    voice: document::VoiceRef {
                        staff,
                        bar,
                        voice: 0,
                    },
                    beat,
                },
                pitch: NotePitch::Pitched { midi },
            })
            .unwrap();
    }
    let before = score(&engine);
    change(&mut engine, track, "clean-guitar").unwrap();
    let after = score(&engine);
    let guitar = &after.tracks[track];
    assert_eq!(guitar.instrument.kind, InstrumentKind::Fretted);
    assert_eq!(guitar.staves.len(), 1);
    assert_eq!(guitar.staves[0].tuning, vec![40, 45, 50, 55, 59, 64]);
    assert_eq!(pitches(guitar), pitches(&before.tracks[track]));
    let chord = guitar.staves[0].bars[2].voices[0].beats[0].clone();
    assert_eq!(chord.notes.len(), 3);
    let mut strings: Vec<u8> = chord
        .notes
        .iter()
        .map(|n| match n.pitch {
            NotePitch::Fretted { string, .. } => string,
            other => panic!("not fretted: {other:?}"),
        })
        .collect();
    strings.sort_unstable();
    strings.dedup();
    assert_eq!(strings.len(), 3, "three strings");
    let mut was: Vec<i32> = vec![52, 56, 59];
    was.sort_unstable();
    assert_eq!(
        notes(guitar).iter().find(|n| n.1 == 2).unwrap().2,
        was,
        "the same pitches"
    );
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn notes_a_bass_cannot_reach_move_by_octaves_and_chords_that_dont_fit_lose_notes() {
    let (mut engine, track) = with_piano();
    // Far above a bass's twenty-fourth fret.
    fill_voice(&mut engine, track, 0, 3, 0, &[Some(100), Some(36)]);
    let update = change(&mut engine, track, "pick-bass").unwrap();
    // The user is told that notes moved.
    assert_ne!(flags(&update) & crate::protocol::FLAG_PROBLEM, 0);
    let bass = &score(&engine).tracks[track];
    for (_, _, pitches) in notes(bass) {
        for p in pitches {
            assert!(
                (28..=43 + i32::from(crate::MAX_FRET)).contains(&p),
                "{p} is out of the bass's range"
            );
        }
    }
}

#[test]
fn a_track_with_drum_notes_cannot_become_melodic_and_an_empty_one_can_be_anything() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target.clone(),
        json!({"addTrack": {"instrument": "drum-kit", "name": "Kit"}}),
    )
    .unwrap();
    let drums = engine.document().score().tracks.len() - 1;
    let staff = score(&engine).tracks[drums].staves[0].id;
    let bar = score(&engine).master_bars[0].id;
    // One drum hit.
    let beat = {
        fill_voice(&mut engine, drums, 0, 0, 0, &[None]);
        score(&engine).tracks[drums].staves[0].bars[0].voices[0].beats[0].id
    };
    engine
        .document
        .apply(document::Op::AddNote {
            beat: document::BeatRef {
                voice: document::VoiceRef {
                    staff,
                    bar,
                    voice: 0,
                },
                beat,
            },
            pitch: NotePitch::Drum { piece: 1 },
        })
        .unwrap();
    let before = score(&engine);
    let result = change(&mut engine, drums, "acoustic-grand-piano");
    assert!(matches!(
        result,
        Err(Error::Rejected(crate::edit::Problem::DrumsLocked, _))
    ));
    assert_eq!(score(&engine), before);
    // A melodic track with notes can't become drums either; the guitar of the demo song.
    let result = change(&mut engine, 0, "drum-kit");
    assert!(matches!(
        result,
        Err(Error::Rejected(crate::edit::Problem::DrumsLocked, _))
    ));

    // An empty melodic track becomes drums and back.
    set(
        &mut engine,
        target,
        json!({"addTrack": {"instrument": "flute", "name": "Flute"}}),
    )
    .unwrap();
    let flute = engine.document().score().tracks.len() - 1;
    let before = score(&engine);
    change(&mut engine, flute, "drum-kit").unwrap();
    let kit = &score(&engine).tracks[flute];
    assert_eq!(kit.instrument.kind, InstrumentKind::Drums);
    assert!(!kit.instrument.drum_pieces.is_empty());
    assert_eq!(kit.staves[0].bars[0].clef, Clef::Neutral);
    change(&mut engine, flute, "tuba").unwrap();
    let tuba = &score(&engine).tracks[flute];
    assert_eq!(tuba.instrument.kind, InstrumentKind::Fretted);
    assert_eq!(tuba.staves[0].tuning, vec![28, 33, 38, 43]);
    assert!(tuba.instrument.drum_pieces.is_empty());
    assert_eq!(tuba.staves[0].bars[0].clef, Clef::Bass);
    undo(&mut engine);
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn the_bank_goes_with_the_new_instrument_and_names_stay_the_uis_business() {
    let mut engine = Engine::demo();
    let id = score(&engine).tracks[0].id.to_string();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target,
        json!({"track": {"track": id, "instrument": "violin", "bank": 8, "name": "Strings"}}),
    )
    .unwrap();
    let track = &score(&engine).tracks[0];
    assert_eq!(track.instrument.midi_bank, 8);
    assert_eq!(track.name, "Strings");
    // Without a bank the new instrument starts on the General MIDI set.
    change(&mut engine, 0, "cello").unwrap();
    assert_eq!(score(&engine).tracks[0].instrument.midi_bank, 0);
    assert!(change(&mut engine, 0, "not-an-instrument").is_err());
}

/// The track's sound and amp, as the player writes them into the song.
fn mixer_of(track: model::Id, sound: Option<&str>, amp: bool) -> model::Mixer {
    let chain = if amp {
        vec![model::InsertSpec {
            id: 0,
            plugin_key: "builtin:amp".into(),
            name: "Taktloft Amp".into(),
            bypass: false,
            state: None,
            amp: Some(model::AmpSpec {
                preset: "clean".into(),
                gain: 3.0,
                volume_db: 0.0,
                bass: 5.0,
                middle: 5.0,
                treble: 5.0,
            }),
        }]
    } else {
        Vec::new()
    };
    model::Mixer {
        chains: vec![(Some(track), chain)],
        sounds: sound
            .map(|kind| {
                (
                    track,
                    model::SoundSpec {
                        kind: kind.into(),
                        plugin_key: String::new(),
                        name: String::new(),
                        state: None,
                    },
                )
            })
            .into_iter()
            .collect(),
        ..model::Mixer::default()
    }
}

/// With the mixer joined, the sound and the amp the player writes after the change go into
/// its undo step: one undo takes back the instrument, the sound and the amp; one redo brings
/// them back (#523).
#[test]
fn the_sound_and_the_amp_are_part_of_the_undo_step() {
    let mut engine = Engine::demo();
    let track = engine.document().score().tracks[0].id;
    // The guitar plays the DI through the amp.
    engine
        .set_song_state(&mixer_of(track, Some("guitar"), true), Vec::new(), false)
        .unwrap();
    let before = engine.document().score().clone();
    engine.join_mixer_to_next_step(true);
    change(&mut engine, 0, "acoustic-grand-piano").unwrap();
    // The player: the piano plays the SoundFont and has no amp.
    engine
        .set_song_state(
            &mixer_of(track, Some("soundfont"), false),
            Vec::new(),
            false,
        )
        .unwrap();
    engine.join_mixer_to_next_step(false);
    let after = engine.document().score().clone();
    assert!(after.mixer.chain(Some(track)).is_empty());
    assert_eq!(after.mixer.sound(track).unwrap().kind, "soundfont");

    undo(&mut engine);
    assert!(
        engine.take_mixer_changed().is_some(),
        "the host hands it to the player"
    );
    let undone = engine.document().score();
    assert_eq!(undone.mixer, before.mixer);
    assert_eq!(undone.tracks[0].instrument, before.tracks[0].instrument);
    assert_eq!(undone.mixer.chain(Some(track)).len(), 1);
    assert_eq!(undone.mixer.sound(track).unwrap().kind, "guitar");

    redo(&mut engine);
    assert!(engine.take_mixer_changed().is_some());
    assert_eq!(engine.document().score().mixer, after.mixer);
    assert_eq!(
        engine.document().score().tracks[0].instrument,
        after.tracks[0].instrument
    );
}

/// Without the join, the sound and the amp stay out of the step, as before: undo takes back
/// the instrument and leaves the mixer.
#[test]
fn without_the_join_undo_leaves_the_mixer() {
    let mut engine = Engine::demo();
    let track = engine.document().score().tracks[0].id;
    engine
        .set_song_state(&mixer_of(track, Some("guitar"), true), Vec::new(), false)
        .unwrap();
    change(&mut engine, 0, "acoustic-grand-piano").unwrap();
    engine
        .set_song_state(
            &mixer_of(track, Some("soundfont"), false),
            Vec::new(),
            false,
        )
        .unwrap();
    undo(&mut engine);
    assert_eq!(
        engine.document().score().mixer.sound(track).unwrap().kind,
        "soundfont"
    );
}

/// When another edit follows the one the join is for, the mixer is written outside any
/// step: the step it would join is no longer the latest.
#[test]
fn the_mixer_joins_only_the_step_right_after() {
    let mut engine = Engine::demo();
    let track = engine.document().score().tracks[0].id;
    engine
        .set_song_state(&mixer_of(track, Some("guitar"), true), Vec::new(), false)
        .unwrap();
    engine.join_mixer_to_next_step(true);
    change(&mut engine, 0, "acoustic-grand-piano").unwrap();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target,
        json!({"track": {"track": track.to_string(), "name": "Keys"}}),
    )
    .unwrap();
    engine
        .set_song_state(
            &mixer_of(track, Some("soundfont"), false),
            Vec::new(),
            false,
        )
        .unwrap();
    engine.join_mixer_to_next_step(false);
    undo(&mut engine);
    assert_eq!(
        engine.document().score().mixer.sound(track).unwrap().kind,
        "soundfont",
        "the sound was written outside any step"
    );
    assert_ne!(engine.document().score().tracks[0].name, "Keys");
}
