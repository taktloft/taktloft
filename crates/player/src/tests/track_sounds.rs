// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What plays a track (ADR 0006, steps 3 and 4).

use super::*;

/// What a loaded kit with every key of the Taktloft Rock Kit offers.
fn rock_kit_keys() -> [bool; 128] {
    let mut keys = [false; 128];
    for key in [
        29, 31, 35, 36, 37, 38, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 55, 57, 59,
        91, 92, 93, 94, 95, 96, 97, 98, 126, 127,
    ] {
        keys[key] = true;
    }
    keys
}

fn with_kit() -> Available {
    Available {
        kit_keys: Some(rock_kit_keys()),
        plugin_tracks: Vec::new(),
    }
}

fn plugin_on(tracks: &[usize]) -> Available {
    Available {
        kit_keys: Some(rock_kit_keys()),
        plugin_tracks: tracks.to_vec(),
    }
}

fn choosing(choices: &[SoundChoice]) -> Settings {
    Settings {
        sounds: choices.to_vec(),
        ..Settings::default()
    }
}

#[test]
fn drum_tracks_play_the_kit_when_it_has_their_sounds() {
    // The demo song's drums use kick, snare, hi-hat and crash: the kit has them all.
    let demo = engine::demo::score();
    let drums = drum_track(&demo);
    let plan = Plan::with(&demo, 0, &Settings::default(), &with_kit()).unwrap();
    assert_eq!(plan.instruments[drums], Sound::Kit);
    // No kit: the SoundFont.
    let plan = Plan::new(&demo, 0, &Settings::default()).unwrap();
    assert!(matches!(
        plan.instruments[drums],
        Sound::SoundFont { drums: true, .. }
    ));
    // The fixture with every percussion piece of Guitar Pro is only half covered.
    let tabs = score("gp/drum-tabs.gp");
    let plan = Plan::with(&tabs, 0, &Settings::default(), &with_kit()).unwrap();
    assert!(matches!(
        plan.instruments[drum_track(&tabs)],
        Sound::SoundFont { .. }
    ));
    // A kit with one key covers too little of the track.
    let tabs = demo;
    let mut keys = [false; 128];
    keys[36] = true;
    let poor = Available {
        kit_keys: Some(keys),
        plugin_tracks: Vec::new(),
    };
    let plan = Plan::with(&tabs, 0, &Settings::default(), &poor).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));
    // ... but a kit chosen by hand plays whatever it has.
    let by_hand = choosing(&vec![SoundChoice::Kit; tabs.tracks.len()]);
    let plan = Plan::with(&tabs, 0, &by_hand, &poor).unwrap();
    assert_eq!(plan.instruments[drums], Sound::Kit);
}

#[test]
fn percussion_the_kit_lacks_stays_on_the_soundfont() {
    let percussion = score_with_drums();
    let drums = drum_track(&percussion);
    let covered = sounds::drum_coverage(&percussion.tracks[drums], &rock_kit_keys()).unwrap();
    assert!(covered < KIT_COVERAGE, "coverage {covered}");
    let plan = Plan::with(&percussion, 0, &Settings::default(), &with_kit()).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));
}

#[test]
fn explicit_choices_override_and_impossible_ones_are_ignored() {
    let tabs = score("gp/drum-tabs.gp");
    let drums = drum_track(&tabs);
    let mut choices = vec![SoundChoice::Auto; tabs.tracks.len()];
    choices[drums] = SoundChoice::SoundFont;
    let plan = Plan::with(&tabs, 0, &choosing(&choices), &with_kit()).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));

    // A kit on an electric guitar is ignored: the guitar engine plays it.
    let riff = score("gp/pick-slide.gp");
    let plan = Plan::with(&riff, 0, &choosing(&[SoundChoice::Kit]), &with_kit()).unwrap();
    assert!(matches!(plan.instruments[0], Sound::Guitar(..)));
    // The old word for the clean guitar plays the guitar (its amp is an insert); a guitar
    // can be sent to the SoundFont.
    let plan = Plan::with(
        &riff,
        0,
        &choosing(&[SoundChoice::GuitarClean]),
        &with_kit(),
    )
    .unwrap();
    assert!(matches!(plan.instruments[0], Sound::Guitar(_)));
    let plan = Plan::with(&riff, 0, &choosing(&[SoundChoice::SoundFont]), &with_kit()).unwrap();
    assert!(matches!(plan.instruments[0], Sound::SoundFont { .. }));
    // A guitar sound on drums is ignored too.
    let mut choices = vec![SoundChoice::Kit; tabs.tracks.len()];
    choices[drums] = SoundChoice::Guitar;
    let plan = Plan::with(&tabs, 0, &choosing(&choices), &with_kit()).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));
    choices[drums] = SoundChoice::Kit;
    let plan = Plan::with(&tabs, 0, &choosing(&choices), &with_kit()).unwrap();
    assert_eq!(plan.instruments[drums], Sound::Kit);
}

/// The note-ons (key, channel) of a sequence.
fn keys_and_channels(sequence: &mut Sequence) -> Vec<(u8, u8)> {
    let mut out = Vec::with_capacity(8192);
    sequence.seek(0);
    sequence.collect(0, 10_000_000, &mut out);
    out.iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, channel, .. } => Some((key, channel)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_kit_gets_articulations_the_soundfont_gets_general_midi_without_chokes() {
    let tabs = score("gp/drum-tabs.gp");
    let drums = drum_track(&tabs);
    let by_hand = choosing(&vec![SoundChoice::Kit; tabs.tracks.len()]);
    let kit_plan = Plan::with(&tabs, 0, &by_hand, &with_kit()).unwrap();
    let font_plan = Plan::new(&tabs, 0, &Settings::default()).unwrap();
    let kit = keys_and_channels(&mut kit_plan.sequences(&tabs, RATE, &[])[drums]);
    let font = keys_and_channels(&mut font_plan.sequences(&tabs, RATE, &[])[drums]);
    assert!(kit.iter().all(|&(_, channel)| channel == 9));
    assert!(font.iter().all(|&(_, channel)| channel == 9));
    let keys: Vec<u8> = kit.iter().map(|&(k, _)| k).collect();
    for key in [29, 31, 91, 92, 93, 94, 95] {
        assert!(keys.contains(&key), "the fixture plays articulation {key}");
    }
    let chokes = keys
        .iter()
        .filter(|&&k| playback::drums::is_choke(k))
        .count();
    assert!(chokes > 0);
    // The SoundFont plays everything else, on the plain notes.
    assert_eq!(font.len() + chokes, kit.len());
    assert!(font.iter().all(|&(k, _)| k < 91));
    assert!(font.iter().any(|&(k, _)| k == 46) && font.iter().any(|&(k, _)| k == 38));
}

#[test]
fn a_plugin_is_the_sound_only_while_the_track_has_one() {
    let tabs = score("gp/drum-tabs.gp");
    let drums = drum_track(&tabs);
    let mut choices = vec![SoundChoice::Auto; tabs.tracks.len()];
    choices[drums] = SoundChoice::Plugin("clap:x:1".into());
    let settings = choosing(&choices);
    // Chosen but not loaded: the default.
    let plan = Plan::with(&tabs, 0, &settings, &with_kit()).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));
    // Loaded: it plays, drums on channel 10 with General MIDI keys and no chokes.
    let plan = Plan::with(&tabs, 0, &settings, &plugin_on(&[drums])).unwrap();
    assert_eq!(plan.instruments[drums], Sound::Plugin { track: drums });
    let font = Plan::new(&tabs, 0, &Settings::default()).unwrap();
    let theirs = keys_and_channels(&mut plan.sequences(&tabs, RATE, &[])[drums]);
    let general = keys_and_channels(&mut font.sequences(&tabs, RATE, &[])[drums]);
    assert_eq!(theirs, general);
    assert!(theirs.iter().all(|&(_, channel)| channel == 9));
    // A pitched track on a plugin plays on channel 1 (0).
    let riff = score("gp5/repeat-close.gp5");
    let settings = choosing(&[SoundChoice::Plugin("clap:x:1".into())]);
    let plan = Plan::with(&riff, 0, &settings, &plugin_on(&[0])).unwrap();
    assert_eq!(plan.instruments[0], Sound::Plugin { track: 0 });
    let played = keys_and_channels(&mut plan.sequences(&riff, RATE, &[])[0]);
    assert!(!played.is_empty() && played.iter().all(|&(_, channel)| channel == 0));
}

#[test]
fn instrument_plugins_are_parked_between_graphs() {
    let mut inserts = Inserts::new();
    assert!(inserts.instrument_tracks().is_empty());
    inserts.park_test_instrument(2, "Synth");
    assert_eq!(inserts.instrument_tracks(), [2]);
    let view = inserts.instrument(2, &[]).unwrap();
    assert_eq!(view.name, "Synth");
    // A graph takes it; while it is away nothing is parked, and it comes back.
    let processor = inserts.take_instrument(2).expect("parked");
    assert_eq!(processor.name(), "silence");
    assert!(inserts.take_instrument(2).is_none());
    inserts.park_instrument(2, processor);
    assert!(inserts.take_instrument(2).is_some());
    // Instruments of tracks beyond the song are dropped with the song's other plugins.
    inserts.park_instrument(2, Box::new(audio::Silence));
    inserts.drop_beyond(2);
    assert!(inserts.instrument_tracks().is_empty());
}

/// A session with the drum fixture opened as a song.
fn session_in(_dir: &Path) -> (Session, Score, ()) {
    let mut session = Session::new(None, Default::default());
    let score = score("gp/drum-tabs.gp");
    session.open_song(&score, None);
    (session, score, ())
}

#[test]
fn the_sound_of_a_track_is_saved_with_the_song() {
    let dir = temp_dir("sounds-saved");
    let (mut session, score, ()) = session_in(&dir);
    let drums = drum_track(&score);
    assert!(session.sound_choices().is_empty());
    // Nothing to play on: the choice is still taken, and the next play uses it.
    session
        .set_track_sound(&score, drums, SoundChoice::SoundFont)
        .unwrap();
    assert_eq!(session.sound_choices()[drums], SoundChoice::SoundFont);
    // Impossible choices are refused and change nothing.
    assert!(
        session
            .set_track_sound(&score, drums, SoundChoice::Guitar)
            .is_err()
    );
    assert!(
        session
            .set_track_sound(&score, 99, SoundChoice::SoundFont)
            .is_err()
    );
    assert!(
        session
            .set_track_sound(&score, drums, SoundChoice::Plugin("clap:nothing:0".into()))
            .is_err()
    );
    assert_eq!(session.sound_choices()[drums], SoundChoice::SoundFont);
    // The song holds it: another session finds it again when the song opens.
    let song = with_settings(&score, &session.take_changed().expect("changed"));
    let mut again = Session::new(None, Default::default());
    again.open_song(&song, saved::from_mixer(&song, &|_| None));
    assert_eq!(again.sound_choices()[drums], SoundChoice::SoundFont);
    // There is no "automatic" to go back to (#482).
    assert!(
        session
            .set_track_sound(&score, drums, SoundChoice::Auto)
            .is_err()
    );
    // The kit can be chosen while it isn't installed: the SoundFont plays meanwhile.
    session
        .set_track_sound(&score, drums, SoundChoice::Kit)
        .unwrap();
    let song = with_settings(&score, &session.take_changed().expect("changed"));
    let mut third = Session::new(None, Default::default());
    third.open_song(&song, saved::from_mixer(&song, &|_| None));
    assert_eq!(third.sound_choices()[drums], SoundChoice::Kit);
    let json = third.sounds_json(&song);
    let own = json.split(r#"{"choice":"#).nth(drums + 1).unwrap();
    assert!(own.starts_with(r#""kit","plays":"soundfont""#), "{own}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sounds_json_lists_what_each_track_can_play() {
    let dir = temp_dir("sounds-json");
    let (mut session, tabs, _) = session_in(&dir);
    let json = session.sounds_json(&tabs);
    assert!(json.contains(r#""kit":{"state":"missing"}"#), "{json}");
    assert!(json.contains(r#""scanning":"#));
    // Without a kit a drum track still has the kit as its choice and offers it, but plays
    // the SoundFont (#482).
    let drums = drum_track(&tabs);
    let tracks: Vec<&str> = json.split(r#"{"choice":"#).skip(1).collect();
    assert_eq!(tracks.len(), tabs.tracks.len());
    let own = tracks[drums];
    assert!(
        own.starts_with(r#""kit","plays":"soundfont","options":["kit","soundfont","plugin"]"#),
        "{own}"
    );
    assert!(own.contains(r#""coverage":null"#) && own.contains(r#""plugin":null"#));
    assert!(!json.contains(r#""auto""#), "{json}");
    // A guitar offers the guitar (its amp is an insert, #382) and plays it.
    let riff = score("gp/pick-slide.gp");
    let json = session.sounds_json(&riff);
    assert!(
        json.contains(
            r#"{"choice":"guitar","plays":"guitar","options":["guitar","soundfont","plugin"],"model":"electric","coverage""#
        ),
        "{json}"
    );
    // With a kit loaded, drums offer it, play it and report the coverage.
    let path = kit_zip_with_keys(&dir.join("sounds"), &[35, 36, 38, 42, 46, 49, 51]);
    session.load_kit(Some(path));
    session.wait_for_kit().unwrap();
    let json = session.sounds_json(&tabs);
    assert!(json.contains(r#""kit":{"state":"ready"}"#));
    let own = json.split(r#"{"choice":"#).nth(drums + 1).unwrap();
    assert!(
        own.contains(r#""options":["kit","soundfont","plugin"]"#),
        "{own}"
    );
    assert!(own.contains(r#""coverage":0."#), "{own}");
    // The fixture uses every percussion piece: this kit covers too little, so the default is
    // the SoundFont, shown as the choice.
    assert!(
        own.starts_with(r#""soundfont","plays":"soundfont""#),
        "{own}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A bass without a chosen sound plays Taktloft's own simulated bass, with the bass amp as its
/// default insert (owner, 2026-11-20; #382); a bass the user puts on an instrument plugin
/// plays the plugin, and the old word for DI plays the simulated bass.
#[test]
fn a_bass_plays_the_simulated_bass_unless_the_user_chooses_another_sound() {
    let score = engine::demo::score();
    let bass = score.tracks.iter().position(|t| t.name == "Bass").unwrap();
    let choose = |choice: SoundChoice| Settings {
        sounds: (0..score.tracks.len())
            .map(|t| {
                if t == bass {
                    choice.clone()
                } else {
                    SoundChoice::Auto
                }
            })
            .collect(),
        ..Settings::default()
    };
    let nothing_loaded = crate::sounds::Available::default();
    match crate::sounds::resolve(&score, bass, &Settings::default(), &nothing_loaded) {
        Sound::Guitar(setup) => {
            assert_eq!(setup.strings().len(), 4, "a four-string bass");
            assert_eq!(
                crate::sounds::default_amp(&score.tracks[bass]),
                Some(amp::Preset::Bass)
            );
        }
        other => panic!("the default plays {other:?}"),
    }
    // The user's plugin, once it is loaded on the track, is what plays.
    let plugin_loaded = crate::sounds::Available {
        kit_keys: None,
        plugin_tracks: vec![bass],
    };
    let plugin = choose(SoundChoice::Plugin("clap:some.synth:1".into()));
    assert!(matches!(
        crate::sounds::resolve(&score, bass, &plugin, &plugin_loaded),
        Sound::Plugin { track } if track == bass
    ));
    // DI: the same simulated bass without the amp.
    assert!(matches!(
        crate::sounds::resolve(
            &score,
            bass,
            &choose(SoundChoice::GuitarClean),
            &nothing_loaded
        ),
        Sound::Guitar(_)
    ));
}

#[test]
fn the_guitar_swaps_instruments_but_a_plugin_rebuilds_the_graph() {
    let setup = ::guitar::Setup::new(::guitar::Kind::Guitar, vec![64, 59, 55, 50, 45, 40]);
    let amp = Sound::Guitar(setup.clone());
    let di = Sound::Guitar(::guitar::Setup::new(
        ::guitar::Kind::Bass,
        vec![43, 38, 33, 28],
    ));
    let font = Sound::SoundFont {
        program: 0,
        bank: 0,
        drums: false,
    };
    let plugin = Sound::Plugin { track: 0 };
    let can = |old: &[&Sound], new: &[&Sound]| {
        let own = |list: &[&Sound]| list.iter().map(|&s| s.clone()).collect::<Vec<_>>();
        swappable(&own(old), &own(new))
    };
    assert!(can(&[&amp, &font], &[&di, &font]));
    assert!(can(&[&di], &[&font]));
    assert!(!can(&[&amp], &[&plugin]));
    assert!(!can(&[&plugin], &[&di]));
    assert!(can(&[&plugin, &amp], &[&plugin, &di]));
    assert!(!can(&[&amp], &[&di, &font]));
}

/// A song with every kind of track: the demo's guitar, bass and drums, and a piano.
fn every_kind() -> (Score, [usize; 4]) {
    let mut score = engine::demo::score();
    let find = |s: &Score, name: &str| s.tracks.iter().position(|t| t.name == name).unwrap();
    let (guitar, bass, drums) = (
        find(&score, "Guitar 1"),
        find(&score, "Bass"),
        drum_track(&score),
    );
    let mut piano = score.tracks[guitar].clone();
    piano.id = model::Id {
        origin: u64::MAX,
        counter: 1,
    };
    piano.name = "Piano".into();
    piano.instrument.kind = model::InstrumentKind::Pitched;
    piano.instrument.midi_program = 0;
    score.tracks.push(piano);
    let piano = score.tracks.len() - 1;
    (score, [guitar, bass, drums, piano])
}

/// The defaults that replace "automatic" (#482): what a track without a chosen sound shows
/// as its choice, and that it plays exactly what it played before.
#[test]
fn every_track_defaults_to_one_of_its_sounds() {
    let (score, [guitar, bass, drums, piano]) = every_kind();
    let full = rock_kit_keys();
    let mut one = [false; 128];
    one[36] = true;
    let default = |track: usize, keys: Option<&[bool; 128]>| {
        sounds::default_choice(&score.tracks[track], keys)
    };
    for keys in [None, Some(&full), Some(&one)] {
        assert_eq!(default(guitar, keys), SoundChoice::Guitar);
        assert_eq!(default(bass, keys), SoundChoice::Guitar);
        assert_eq!(default(piano, keys), SoundChoice::SoundFont);
    }
    // Drums: the kit while it is missing (nothing to judge) and when it covers the track,
    // the SoundFont when it covers too little.
    assert_eq!(default(drums, None), SoundChoice::Kit);
    assert_eq!(default(drums, Some(&full)), SoundChoice::Kit);
    assert_eq!(default(drums, Some(&one)), SoundChoice::SoundFont);
    let percussion = score_with_drums();
    let low = drum_track(&percussion);
    assert_eq!(
        sounds::default_choice(&percussion.tracks[low], Some(&full)),
        SoundChoice::SoundFont
    );

    // What plays: no choice, a stored `auto` and the default chosen by hand play alike.
    let thin = Available {
        kit_keys: Some(one),
        plugin_tracks: Vec::new(),
    };
    let auto = choosing(&vec![SoundChoice::Auto; score.tracks.len()]);
    for available in [Available::default(), with_kit(), thin] {
        for track in [guitar, bass, drums, piano] {
            let none = sounds::resolve(&score, track, &Settings::default(), &available);
            let stored = sounds::resolve(&score, track, &auto, &available);
            assert_eq!(none, stored, "track {track}");
            let mut chosen = vec![SoundChoice::Auto; score.tracks.len()];
            chosen[track] =
                sounds::default_choice(&score.tracks[track], available.kit_keys.as_ref());
            let by_hand = sounds::resolve(&score, track, &choosing(&chosen), &available);
            assert_eq!(none, by_hand, "track {track}");
        }
        // The old rules hold: the guitar engine for guitar and bass, the SoundFont for the
        // piano, the kit for drums only when it is loaded and covers them.
        let plan = Plan::with(&score, 0, &Settings::default(), &available).unwrap();
        assert!(matches!(plan.instruments[guitar], Sound::Guitar(_)));
        assert!(matches!(plan.instruments[bass], Sound::Guitar(_)));
        assert_eq!(
            plan.instruments[piano],
            Sound::SoundFont {
                program: 0,
                bank: 0,
                drums: false
            }
        );
        let covered = available.kit_keys.is_some_and(|k| k == full);
        assert_eq!(plan.instruments[drums] == Sound::Kit, covered);
    }
}

/// Songs saved before #482 hold no choice or the word `auto`: they open on the defaults, the
/// song isn't changed by it, and the Track tab names the default as the choice.
#[test]
fn old_songs_with_auto_or_without_a_choice_open_on_the_defaults() {
    let (mut score, [guitar, bass, drums, piano]) = every_kind();
    let auto = |id| {
        (
            id,
            model::SoundSpec {
                kind: "auto".into(),
                plugin_key: String::new(),
                name: String::new(),
                state: None,
            },
        )
    };
    score.mixer.sounds = vec![auto(score.tracks[guitar].id), auto(score.tracks[drums].id)];
    score.mixer.sounds.sort_by_key(|e| e.0);
    let song = saved::from_mixer(&score, &|_| None).expect("a saved song");
    assert_eq!(song.sounds.len(), 2);
    let mut session = Session::new(None, Default::default());
    session.open_song(&score, Some(song));
    assert!(
        session
            .sound_choices()
            .iter()
            .all(|c| *c == SoundChoice::Auto)
    );
    assert!(session.take_changed().is_none());
    let json = session.sounds_json(&score);
    let tracks: Vec<&str> = json.split(r#"{"choice":"#).skip(1).collect();
    assert!(tracks[guitar].starts_with(r#""guitar","plays":"guitar""#));
    assert!(tracks[bass].starts_with(r#""guitar","plays":"guitar""#));
    assert!(tracks[drums].starts_with(r#""kit","plays":"soundfont""#));
    assert!(
        tracks[piano]
            .starts_with(r#""soundfont","plays":"soundfont","options":["soundfont","plugin"]"#),
        "{}",
        tracks[piano]
    );
    assert!(!json.contains(r#""auto""#), "{json}");
}
