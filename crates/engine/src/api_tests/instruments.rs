// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding a track of an entry of the General MIDI instrument catalogue (#483).

use std::collections::HashSet;

use model::Track;
use model::instruments::{self, Family};

use super::*;

/// Adds a track of `instrument` to the demo song and returns it.
fn added(instrument: &str) -> Track {
    let mut engine = Engine::demo();
    let tracks = engine.document().score().tracks.len();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target,
        json!({"addTrack": {"instrument": instrument, "name": "New"}}),
    )
    .unwrap();
    let score = score(&engine);
    assert_eq!(score.tracks.len(), tracks + 1);
    score.tracks.into_iter().last().unwrap()
}

fn clefs(track: &Track) -> Vec<Clef> {
    track.staves.iter().map(|s| s.bars[0].clef).collect()
}

#[test]
fn a_track_of_every_family_has_its_kind_staves_clef_and_program() {
    use InstrumentKind::{Drums, Fretted};
    let (treble, bass, grand) = (
        vec![Clef::Treble],
        vec![Clef::Bass],
        vec![Clef::Treble, Clef::Bass],
    );
    // (instrument, family, program, kind, clefs, strings of each staff): every instrument but
    // the drums has strings (#553).
    type Case<'a> = (
        &'a str,
        Family,
        u8,
        InstrumentKind,
        &'a Vec<Clef>,
        &'a [usize],
    );
    let cases: [Case; 17] = [
        (
            "acoustic-grand-piano",
            Family::Piano,
            0,
            Fretted,
            &grand,
            &[6, 4],
        ),
        (
            "vibraphone",
            Family::ChromaticPercussion,
            11,
            Fretted,
            &treble,
            &[6],
        ),
        ("church-organ", Family::Organ, 19, Fretted, &grand, &[6, 4]),
        (
            "overdriven-guitar",
            Family::Guitar,
            29,
            Fretted,
            &treble,
            &[6],
        ),
        ("fretless-bass", Family::Bass, 35, Fretted, &bass, &[4]),
        ("cello", Family::Strings, 42, Fretted, &bass, &[4]),
        ("choir-aahs", Family::Ensemble, 52, Fretted, &treble, &[6]),
        ("trombone", Family::Brass, 57, Fretted, &bass, &[4]),
        ("alto-sax", Family::Reed, 65, Fretted, &treble, &[6]),
        ("flute", Family::Pipe, 73, Fretted, &treble, &[6]),
        (
            "lead-1-square",
            Family::SynthLead,
            80,
            Fretted,
            &treble,
            &[6],
        ),
        ("pad-2-warm", Family::SynthPad, 89, Fretted, &treble, &[6]),
        (
            "fx-3-crystal",
            Family::SynthEffects,
            98,
            Fretted,
            &treble,
            &[6],
        ),
        ("banjo", Family::Ethnic, 105, Fretted, &treble, &[5]),
        (
            "steel-drums",
            Family::Percussive,
            114,
            Fretted,
            &treble,
            &[6],
        ),
        ("gunshot", Family::SoundEffects, 127, Fretted, &treble, &[6]),
        (
            "drum-kit",
            Family::Drums,
            0,
            Drums,
            &vec![Clef::Neutral],
            &[0],
        ),
    ];
    let families: HashSet<Family> = cases.iter().map(|c| c.1).collect();
    assert_eq!(families.len(), Family::ALL.len(), "one case per family");
    for (id, family, program, kind, expected, strings) in cases {
        assert_eq!(instruments::find(id).unwrap().family, family, "{id}");
        let track = added(id);
        assert_eq!(track.instrument.kind, kind, "{id}");
        assert_eq!(track.instrument.midi_program, program, "{id}");
        assert_eq!(&clefs(&track), expected, "{id}");
        let counts: Vec<usize> = track.staves.iter().map(|s| s.tuning.len()).collect();
        assert_eq!(counts, strings, "{id}");
        assert_eq!(
            track.instrument.drum_pieces.is_empty(),
            kind != Drums,
            "{id}"
        );
        // Tab is shown, with standard notation above it.
        assert_eq!(track.notation, model::Notation::default(), "{id}");
    }
}

#[test]
fn guitars_and_basses_get_standard_tuning() {
    assert_eq!(
        added("steel-guitar").staves[0].tuning,
        [40, 45, 50, 55, 59, 64]
    );
    assert_eq!(added("finger-bass").staves[0].tuning, [28, 33, 38, 43]);
}

#[test]
fn string_instruments_get_their_own_tuning_and_the_others_guitar_or_bass_strings() {
    let tuning =
        |id: &str| -> Vec<Vec<u8>> { added(id).staves.iter().map(|s| s.tuning.clone()).collect() };
    let guitar = vec![40, 45, 50, 55, 59, 64];
    let bass = vec![28, 33, 38, 43];
    assert_eq!(tuning("violin"), [vec![55, 62, 69, 76]]);
    assert_eq!(tuning("fiddle"), [vec![55, 62, 69, 76]]);
    assert_eq!(tuning("viola"), [vec![48, 55, 62, 69]]);
    assert_eq!(tuning("cello"), [vec![36, 43, 50, 57]]);
    assert_eq!(tuning("contrabass"), std::slice::from_ref(&bass));
    assert_eq!(tuning("banjo"), [vec![67, 50, 55, 59, 62]]);
    for id in ["sitar", "shamisen", "koto", "trumpet", "flute"] {
        assert_eq!(tuning(id), std::slice::from_ref(&guitar), "{id}");
    }
    for id in ["tuba", "bassoon", "timpani"] {
        assert_eq!(tuning(id), std::slice::from_ref(&bass), "{id}");
    }
    assert_eq!(tuning("acoustic-grand-piano"), [guitar, bass]);
    assert!(tuning("drum-kit")[0].is_empty());
}

#[test]
fn every_entry_of_the_catalogue_can_be_added() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let before = engine.document().score().tracks.len();
    for entry in instruments::entries() {
        set(
            &mut engine,
            target.clone(),
            json!({"addTrack": {"instrument": entry.id, "name": entry.id}}),
        )
        .unwrap();
        let score = engine.document().score();
        let track = score.tracks.last().unwrap();
        assert_eq!(track.instrument.midi_program, entry.program, "{}", entry.id);
        assert_eq!(track.staves.len(), entry.staves().len(), "{}", entry.id);
    }
    assert_eq!(engine.document().score().tracks.len(), before + 129);
}

#[test]
fn the_old_preset_words_and_the_old_field_name_still_work() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    for (word, program, kind) in [
        ("electricGuitar", 27, InstrumentKind::Fretted),
        ("acousticGuitar", 25, InstrumentKind::Fretted),
        ("bass", 33, InstrumentKind::Fretted),
        ("drums", 0, InstrumentKind::Drums),
        ("piano", 0, InstrumentKind::Fretted),
    ] {
        // As `instrument` and as `preset`.
        for field in ["instrument", "preset"] {
            set(
                &mut engine,
                target.clone(),
                json!({"addTrack": {field: word, "name": "Old"}}),
            )
            .unwrap();
            let score = engine.document().score();
            let track = score.tracks.last().unwrap();
            assert_eq!(track.instrument.midi_program, program, "{word}");
            assert_eq!(track.instrument.kind, kind, "{word}");
        }
    }
}

#[test]
fn an_instrument_that_is_not_in_the_catalogue_is_refused() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let before = score(&engine);
    let result = set(
        &mut engine,
        target,
        json!({"addTrack": {"instrument": "theremin", "name": "Eerie"}}),
    );
    assert!(matches!(result, Err(Error::Request(_))));
    assert_eq!(score(&engine), before);
}

/// The Add Track dialog's variation or kit (#484): the new track starts on that bank, in the
/// same undo step as the track itself.
#[test]
fn a_new_track_can_start_on_a_variation_or_a_kit() {
    let mut engine = Engine::demo();
    let before = score(&engine);
    let target = cursor_on(&engine, 0);
    for (instrument, bank) in [("violin", 20), ("drum-kit", 32)] {
        set(
            &mut engine,
            target.clone(),
            json!({"addTrack": {"instrument": instrument, "name": "New", "bank": bank}}),
        )
        .unwrap();
        let track = score(&engine).tracks.into_iter().last().unwrap();
        assert_eq!(track.instrument.midi_bank, bank, "{instrument}");
    }
    // Without a bank it is the SoundFont's bank 0 (Standard kit).
    assert_eq!(added("violin").instrument.midi_bank, 0);
    // One undo takes back the last track, with its bank: the track list is as after the first.
    undo(&mut engine);
    assert_eq!(score(&engine).tracks.len(), before.tracks.len() + 1);
    undo(&mut engine);
    assert_eq!(score(&engine), before);
}

#[test]
fn a_bank_beyond_127_is_refused() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    let before = score(&engine);
    let result = set(
        &mut engine,
        target,
        json!({"addTrack": {"instrument": "violin", "name": "New", "bank": 200}}),
    );
    assert!(result.is_err());
    assert_eq!(score(&engine), before);
}

/// The dialog sends the abbreviation of the instrument as the track's short name (#573); a
/// caller that sends none gets the first four characters of the name.
#[test]
fn a_new_track_takes_the_short_name_it_is_given() {
    let mut engine = Engine::demo();
    let target = cursor_on(&engine, 0);
    set(
        &mut engine,
        target.clone(),
        json!({"addTrack": {"instrument": "cello", "name": "Cello", "shortName": "Vc."}}),
    )
    .unwrap();
    set(
        &mut engine,
        target,
        json!({"addTrack": {"instrument": "cello", "name": "Cello solo"}}),
    )
    .unwrap();
    let tracks = score(&engine).tracks;
    let [.., given, fallback] = tracks.as_slice() else {
        panic!("two new tracks")
    };
    assert_eq!(given.short_name, "Vc.");
    assert_eq!(fallback.short_name, "Cell");
}

/// The UI words every entry and family from its message catalog: its keys can't drift from the
/// catalogue, and no `gm…` key is left over for an entry that is gone.
#[test]
fn the_message_catalog_names_every_instrument_and_family() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/messages/gm.en.json");
    let text = std::fs::read_to_string(path).unwrap();
    let catalog: serde_json::Map<String, Value> = serde_json::from_str(&text).unwrap();
    let mut expected: Vec<String> = instruments::entries().map(|e| e.message_key()).collect();
    expected.extend(Family::ALL.iter().map(|f| f.message_key()));
    // …and abbreviates every entry for the track's short name (#573).
    expected.extend(instruments::entries().map(|e| e.short_message_key()));
    for key in &expected {
        let name = catalog.get(key).and_then(Value::as_str);
        assert!(
            name.is_some_and(|n| !n.is_empty()),
            "ui/messages/gm.en.json has no {key}"
        );
    }
    let known: HashSet<&String> = expected.iter().collect();
    let extra: Vec<&String> = catalog
        .keys()
        .filter(|k| k.starts_with("gm") && !known.contains(k))
        .collect();
    assert!(
        extra.is_empty(),
        "keys of no instrument or family: {extra:?}"
    );
}
