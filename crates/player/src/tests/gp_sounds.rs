// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Taktloft DI is for guitars and basses only (#512). Guitar Pro gives most tracks a string
//! tuning, pianos, violins and synths too, so the importer marks them fretted: their sound must
//! still be the SoundFont. Acoustic guitars play the DI through a body (#344); the acoustic bass
//! starts on the SoundFont.

use super::*;

/// A song like a Guitar Pro file: the demo's guitar and bass, and tracks that carry a tuning
/// but aren't guitars or basses, or are acoustic ones. The tracks by name, and the score.
fn from_guitar_pro() -> (Score, Vec<(&'static str, usize)>) {
    let mut score = engine::demo::score();
    let guitar = score
        .tracks
        .iter()
        .position(|t| t.name == "Guitar 1")
        .unwrap();
    let bass = score.tracks.iter().position(|t| t.name == "Bass").unwrap();
    let mut named = vec![("electric guitar", guitar), ("electric bass", bass)];
    for (counter, (name, program)) in [
        ("piano", 0),
        ("lead synth", 81),
        ("violin", 40),
        ("contrabass", 43),
        ("voice", 52),
        ("steel guitar", 25),
        ("nylon guitar", 24),
        ("acoustic bass", 32),
    ]
    .into_iter()
    .enumerate()
    {
        let mut track = score.tracks[guitar].clone();
        track.id = model::Id {
            origin: u64::MAX,
            counter: counter as u32 + 1,
        };
        track.name = name.into();
        track.instrument.midi_program = program;
        // The program alone says what it is (no Guitar Pro sound bank).
        track.instrument.gp_sound = Default::default();
        // What the Guitar Pro importer makes of a track with a tuning.
        assert_eq!(track.instrument.kind, model::InstrumentKind::Fretted);
        assert!(!track.staves[0].tuning.is_empty());
        score.tracks.push(track);
        named.push((name, score.tracks.len() - 1));
    }
    (score, named)
}

/// What `sounds_json` says of each track: its JSON from `"choice"` on.
fn sound_entries(json: &str) -> Vec<&str> {
    json.split(r#"{"choice":"#).skip(1).collect()
}

#[test]
fn guitars_and_electric_basses_default_to_the_di() {
    let (score, named) = from_guitar_pro();
    let plan = Plan::with(&score, 0, &Settings::default(), &Available::default()).unwrap();
    for &(name, track) in &named {
        let electric = name.starts_with("electric");
        let on_di = electric || name.ends_with("guitar");
        let expected = if on_di {
            SoundChoice::Guitar
        } else {
            SoundChoice::SoundFont
        };
        assert_eq!(
            sounds::default_choice(&score.tracks[track], None),
            expected,
            "{name}"
        );
        assert_eq!(
            matches!(plan.instruments[track], Sound::Guitar(_)),
            on_di,
            "{name}"
        );
        // Acoustic guitars have a body, electric ones a pickup.
        if let Sound::Guitar(setup) = &plan.instruments[track] {
            assert_eq!(setup.body.is_some(), !electric, "{name}");
        }
        if !electric {
            assert_eq!(sounds::default_amp(&score.tracks[track]), None, "{name}");
        }
    }
}

#[test]
fn only_guitars_and_basses_offer_taktlofts_own_sound() {
    let (score, named) = from_guitar_pro();
    let mut session = Session::new(None, Default::default());
    let json = session.sounds_json(&score);
    let entries = sound_entries(&json);
    for &(name, track) in &named {
        let entry = entries[track];
        // The UI names and explains the option by the model (#344).
        let guitar = |model: &str| {
            format!(
                r#""guitar","plays":"guitar","options":["guitar","soundfont","plugin"],"model":"{model}""#
            )
        };
        let expected = match name {
            "electric guitar" => guitar("electric"),
            "electric bass" => guitar("bass"),
            "steel guitar" => guitar("steel"),
            "nylon guitar" => guitar("nylon"),
            // The acoustic bass: the DI can play it, but it starts on the SoundFont.
            "acoustic bass" => {
                r#""soundfont","plays":"soundfont","options":["guitar","soundfont","plugin"],"model":"bass""#.into()
            }
            _ => r#""soundfont","plays":"soundfont","options":["soundfont","plugin"],"model":null"#.into(),
        };
        assert!(entry.starts_with(&expected), "{name}: {entry}");
    }
    // The acoustic bass can be put on the DI by hand; a piano can't.
    let find = |wanted: &str| named.iter().find(|(n, _)| *n == wanted).unwrap().1;
    let (bass, piano) = (find("acoustic bass"), find("piano"));
    session
        .set_track_sound(&score, bass, SoundChoice::Guitar)
        .unwrap();
    let json = session.sounds_json(&score);
    assert!(
        sound_entries(&json)[bass].starts_with(r#""guitar","plays":"guitar""#),
        "{json}"
    );
    assert!(
        session
            .set_track_sound(&score, piano, SoundChoice::Guitar)
            .is_err()
    );
}

/// A song saved while a piano could still be put on the DI: it shows and plays the SoundFont.
#[test]
fn a_stored_di_on_a_piano_plays_the_soundfont() {
    let (mut score, named) = from_guitar_pro();
    let piano = named.iter().find(|(n, _)| *n == "piano").unwrap().1;
    score.mixer.sounds = vec![(
        score.tracks[piano].id,
        model::SoundSpec {
            kind: "guitar".into(),
            plugin_key: String::new(),
            name: String::new(),
            state: None,
        },
    )];
    let song = saved::from_mixer(&score, &|_| None).expect("a saved song");
    let mut session = Session::new(None, Default::default());
    session.open_song(&score, Some(song));
    let json = session.sounds_json(&score);
    let entry = sound_entries(&json)[piano];
    assert!(
        entry.starts_with(r#""soundfont","plays":"soundfont","options":["soundfont","plugin"]"#),
        "{entry}"
    );
}
