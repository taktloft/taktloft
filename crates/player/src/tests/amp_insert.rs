// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The amp insert: the preset the file names, the latency compensation and the song's amp settings.

use super::*;

/// The amp preset every guitar and bass track of a fixture gets by default (as the amp
/// insert of an offline render, or of a song opened without chains).
fn presets(score: &Score, settings: &Settings) -> Vec<Option<amp::Preset>> {
    let plan = Plan::new(score, 0, settings).unwrap();
    plan.instruments
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match s {
            Sound::Guitar(_) => Some(if settings.no_amp_tracks.contains(&i) {
                None
            } else {
                crate::sounds::default_amp(&score.tracks[i])
            }),
            _ => None,
        })
        .collect()
}

#[test]
fn the_amp_follows_the_sound_the_file_names() {
    use amp::Preset;
    let none = Settings::default();
    // Overdrive pedal and British stack, program "overdriven guitar".
    assert_eq!(
        presets(&score("gp/pick-slide.gp"), &none),
        [Some(Preset::Crunch)]
    );
    // A clean combo, a bass stack.
    assert_eq!(
        presets(&score("gp/anacrusis.gp"), &none),
        [Some(Preset::Clean)]
    );
    assert_eq!(
        presets(&score("gp/lyrics-null.gp"), &none),
        [Some(Preset::Bass)]
    );
    // A steel-string guitar plays the DI through its body, unamped (#344).
    assert_eq!(presets(&score("gp/notes.gp"), &none), [None]);
    assert_eq!(presets(&score("gp/notes.gp"), &di()), [None]);
    // The distortion program without a sound or effects in the file: high gain.
    let mut distorted = score("gp/notes.gp");
    distorted.tracks[0].instrument.midi_program = 30;
    distorted.tracks[0].instrument.gp_sound = Default::default();
    assert_eq!(presets(&distorted, &none), [Some(Preset::HighGain)]);
    // The override turns the amp off for one track.
    let off = Settings {
        no_amp_tracks: vec![0],
        ..Settings::default()
    };
    assert_eq!(presets(&distorted, &off), [None]);
    assert_eq!(presets(&score("gp/pick-slide.gp"), &off), [None]);
    // Tracks on the SoundFont have no amp to report.
    assert!(presets(&score("gp/pick-slide.gp"), &soundfont()).is_empty());
}

/// The graph of the fixture's first track: the guitar engine with `preset`'s amp, its
/// sequence compensated for the amp's latency (unless `compensate` is off).
fn amped_graph(
    score: &Score,
    preset: Option<amp::Preset>,
    rate: u32,
    compensate: bool,
) -> (audio::Graph, usize) {
    let plan = Plan::new(score, 0, &Settings::default()).unwrap();
    let Sound::Guitar(setup) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
    let instrument = guitar::GuitarInstrument::new(setup, rate);
    // The amp is the track's insert (#382).
    let mut inserts = Vec::new();
    let mut latency = 0;
    if let Some(p) = preset {
        let (handle, processor) =
            crate::ampinsert::AmpHandle::new(crate::AmpSettings::preset(p), rate, false).unwrap();
        latency = handle.latency();
        inserts.push(audio::Insert::new(1, Box::new(processor)));
        // The handle can go: the processor keeps its amp.
        drop(handle);
    }
    let track = Track {
        name: "guitar".into(),
        instrument: Box::new(instrument),
        inserts,
        sequence: Sequence::default(),
        gain: guitar::GUITAR_GAIN,
    };
    let mut graph = audio::Graph::with_workers(vec![track], Vec::new(), 0);
    let lead = if compensate { latency } else { 0 };
    let mut sequences = plan.sequences(score, f64::from(rate), &[lead]);
    sequences.truncate(1);
    graph.cue(&mut audio::Cue {
        sequences,
        automation: Default::default(),
        position: 0,
        at: None,
        keep_notes: false,
        instruments: Vec::new(),
    });
    graph.set_playing(true);
    (graph, latency)
}

fn render_mono(graph: &mut audio::Graph, seconds: usize, rate: u32, block: usize) -> Vec<f32> {
    let mut left = vec![0.0; seconds * rate as usize];
    let mut right = left.clone();
    for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        graph.render(l, r);
    }
    left
}

#[test]
fn amped_guitar_sounds_without_allocating_and_without_clipping() {
    let score = score("gp/pick-slide.gp");
    let rate = 48_000;
    let (mut graph, latency) = amped_graph(&score, Some(amp::Preset::HighGain), rate, true);
    assert!(latency >= 128, "{latency}");
    let mut out = vec![0.0; 4 * rate as usize];
    let mut right = out.clone();
    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    for (l, r) in out.chunks_mut(128).zip(right.chunks_mut(128)) {
        graph.render(l, r);
    }
    let allocations = audio::audio_thread_allocations() - before;
    audio::set_audio_thread(false);
    assert_eq!(allocations, 0);
    let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(peak > 0.02 && peak < 1.0, "peak {peak}");
}

/// Lag (frames) at which the envelope of `b` best matches that of `a`: positive when `b` is
/// later.
fn envelope_lag(a: &[f32], b: &[f32], max: i64) -> i64 {
    let envelope = |x: &[f32]| -> Vec<f32> {
        let mut y = 0.0f32;
        x.iter()
            .map(|v| {
                y += (v.abs() - y) * 0.05;
                y
            })
            .collect()
    };
    let (a, b) = (envelope(a), envelope(b));
    let score = |lag: i64| -> f64 {
        (0..a.len() as i64)
            .filter(|&i| i + lag >= 0 && ((i + lag) as usize) < b.len())
            .map(|i| f64::from(a[i as usize]) * f64::from(b[(i + lag) as usize]))
            .sum()
    };
    (-max..=max)
        .max_by(|&x, &y| score(x).total_cmp(&score(y)))
        .unwrap()
}

#[test]
fn amped_and_clean_guitar_are_aligned_after_compensation() {
    let score = score("gp/pick-slide.gp");
    let rate = 48_000;
    let (mut clean, _) = amped_graph(&score, None, rate, true);
    let (mut amped, latency) = amped_graph(&score, Some(amp::Preset::Crunch), rate, true);
    let (mut late, _) = amped_graph(&score, Some(amp::Preset::Crunch), rate, false);
    let clean = render_mono(&mut clean, 3, rate, 256);
    let compensated = render_mono(&mut amped, 3, rate, 256);
    let uncompensated = render_mono(&mut late, 3, rate, 256);
    let lag = envelope_lag(&clean, &compensated, 400);
    eprintln!("LAG compensated {lag}, latency {latency}");
    // What remains is the filters' group delay (the amp is not a pure delay): about a
    // millisecond, below what a player notices between instruments.
    assert!(lag.abs() <= 64, "lag {lag} frames");
    // Without the compensation the amp would be late by its latency.
    let lag = envelope_lag(&clean, &uncompensated, 400);
    eprintln!("LAG uncompensated {lag}");
    assert!(
        (lag - latency as i64).abs() <= 64 && lag > 64,
        "lag {lag}, latency {latency}"
    );
}

#[test]
fn compensated_guitar_loops_keep_the_first_events_of_every_pass() {
    let score = score("gp5/repeat-close.gp5");
    let settings = Settings {
        looping: Some(2..3),
        ..di()
    };
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let t = &plan.timeline;
    let (start, end) = t.looping.unwrap();
    let lead = 128u64;
    let plain = plan.sequences(&score, GUITAR_RATE, &[0]);
    let early = plan.sequences(&score, GUITAR_RATE, &[lead as usize]);
    assert_eq!(plain[0].length(), early[0].length());
    let intro = (t.at(start) * GUITAR_RATE).round() as u64;
    let span = ((end - start) / t.speed * GUITAR_RATE).round() as u64;
    let plain_onsets = guitar_onsets(&plain[0], intro + 3 * span);
    let early_onsets = guitar_onsets(&early[0], intro + 3 * span);
    // In each pass the compensated onsets are the plain ones, `lead` earlier (the loop's first
    // events of the next pass arrive at the end of the previous one).
    for pass in 0..3u64 {
        let from = intro + pass * span;
        let a: Vec<_> = plain_onsets
            .iter()
            .filter(|o| o.0 >= from && o.0 < from + span)
            .map(|o| (o.0.saturating_sub(lead), o.1))
            .collect();
        let b: Vec<_> = early_onsets
            .iter()
            .filter(|o| o.0 + lead >= from && o.0 + lead < from + span)
            .copied()
            .collect();
        assert!(!a.is_empty());
        // Events within `lead` of the loop's start play at its start instead (late by less
        // than `lead`); the others exactly `lead` early.
        assert_eq!(b.len(), a.len(), "pass {pass}: {b:?} {a:?}");
        for (b, a) in b.iter().zip(&a) {
            assert_eq!(b.1, a.1);
            assert!(b.0.abs_diff(a.0) <= lead, "pass {pass}: {b:?} {a:?}");
        }
    }
}

/// The amp insert (#382) plays the demo's guitar exactly as loud as the amp did when it was
/// part of the guitar instrument: the old way was the DI through the amp, at the track gain
/// `amp_gain`; the new way is the DI at `GUITAR_GAIN` through the amp insert and its trim.
#[test]
fn the_amp_insert_plays_the_guitar_as_loud_as_before() {
    let score = engine::demo::score();
    let rate = 48_000;
    let preset = crate::sounds::default_amp(&score.tracks[0]).expect("the demo guitar has an amp");
    assert_eq!(preset, amp::Preset::Crunch);
    let (mut di, _) = amped_graph(&score, None, rate, false);
    let (mut amped, _) = amped_graph(&score, Some(preset), rate, false);
    let di = render_mono(&mut di, 6, rate, 128);
    let new = render_mono(&mut amped, 6, rate, 128);
    // The old way, from the same DI.
    let mut old: Vec<f32> = di.iter().map(|x| x / guitar::GUITAR_GAIN).collect();
    let mut amp = amp::BuiltinAmp::new(preset, rate).unwrap();
    for block in old.chunks_mut(128) {
        amp.process(block);
    }
    for x in &mut old {
        *x *= guitar::amp_gain(preset);
    }
    let db = |x: &[f32]| {
        10.0 * (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).log10()
    };
    let (old_db, new_db) = (db(&old), db(&new));
    eprintln!("LEVEL old {old_db:.3} dB, new {new_db:.3} dB");
    assert!(old_db > -60.0, "the guitar plays");
    assert!((old_db - new_db).abs() < 0.01, "{old_db} vs {new_db}");
    let worst = old
        .iter()
        .zip(&new)
        .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    let peak = old.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    eprintln!("LEVEL largest difference {worst} at a peak of {peak}");
    assert!(worst < peak * 1e-3, "{worst} of {peak}");
}

/// Songs from before the amp was an insert keep their sound (#382): `guitar` and automatic
/// become the guitar with the amp as the first insert, `guitar-clean` the guitar without it;
/// a chain the song holds in the current version is left as it is.
#[test]
fn old_sound_choices_become_the_amp_insert() {
    let score = engine::demo::score();
    let (guitar, bass) = (
        0,
        score.tracks.iter().position(|t| t.name == "Bass").unwrap(),
    );
    let reverb = |track| SavedInsert {
        id: 0,
        track,
        name: "Reverb".into(),
        key: "clap:reverb:1".into(),
        bypass: false,
        state: None,
        amp: None,
    };
    let sound = |track, choice| SavedSound {
        track,
        choice,
        name: String::new(),
        state: None,
    };
    let amps = |song: &SavedSong, track| -> Vec<Option<amp::Preset>> {
        song.inserts
            .iter()
            .filter(|i| i.track == track)
            .map(|i| i.amp.map(|a| a.preset))
            .collect()
    };
    // `guitar` (with a plugin after it) and automatic.
    let mut song = SavedSong {
        inserts: vec![reverb(guitar)],
        sounds: vec![sound(guitar, SoundChoice::Guitar)],
        ..SavedSong::default()
    };
    saved::migrate_amps(&score, &mut song);
    assert_eq!(amps(&song, guitar), [Some(amp::Preset::Crunch), None]);
    assert_eq!(amps(&song, bass), [Some(amp::Preset::Bass)]);
    assert_eq!(song.sounds[0].choice, SoundChoice::Guitar);
    assert!(song.amp_chains.contains(&guitar) && song.amp_chains.contains(&audio::MASTER));
    // Once is enough.
    let again = song.clone();
    saved::migrate_amps(&score, &mut song);
    assert_eq!(song, again);
    // `guitar-clean`: the guitar, without the amp. The SoundFont: no amp either.
    let mut song = SavedSong {
        sounds: vec![
            sound(guitar, SoundChoice::GuitarClean),
            sound(bass, SoundChoice::SoundFont),
        ],
        ..SavedSong::default()
    };
    saved::migrate_amps(&score, &mut song);
    assert!(amps(&song, guitar).is_empty() && amps(&song, bass).is_empty());
    assert_eq!(song.sounds[0].choice, SoundChoice::Guitar);
    // Through the document: a version 1 chain is migrated, the current one (here: empty,
    // the amp removed) stays.
    let id = |t: usize| score.tracks[t].id;
    let mut old = score.clone();
    old.mixer = model::Mixer {
        chains: vec![(
            Some(id(guitar)),
            vec![model::InsertSpec {
                id: 0,
                plugin_key: "clap:reverb:1".into(),
                name: "Reverb".into(),
                bypass: false,
                state: None,
                amp: None,
            }],
        )],
        legacy_chains: vec![Some(id(guitar))],
        ..model::Mixer::default()
    };
    old.mixer.chains.push((Some(id(bass)), Vec::new()));
    let mut song = saved::from_mixer(&old, &|_| None).unwrap();
    assert_eq!(song.amp_chains, [bass]);
    saved::migrate_amps(&old, &mut song);
    assert_eq!(amps(&song, guitar), [Some(amp::Preset::Crunch), None]);
    assert!(
        amps(&song, bass).is_empty(),
        "the bass's amp was removed: it stays so"
    );
}

/// The amp's settings go into the song as structured values and come back the same.
#[test]
fn amp_settings_round_trip_through_the_song() {
    let score = engine::demo::score();
    let settings = crate::AmpSettings {
        preset: amp::Preset::HighGain,
        controls: amp::Controls {
            gain: 9.0,
            volume_db: -6.5,
            bass: 3.0,
            middle: 8.0,
            treble: 4.5,
        },
    };
    let song = SavedSong {
        inserts: vec![SavedInsert {
            id: 0,
            track: 1,
            name: crate::AMP_NAME.into(),
            key: crate::AMP_KEY.into(),
            bypass: true,
            state: None,
            amp: Some(settings),
        }],
        amp_chains: (0..score.tracks.len()).chain([audio::MASTER]).collect(),
        ..SavedSong::default()
    };
    let (mixer, blobs) = saved::to_mixer(&score, &song);
    assert!(blobs.is_empty(), "no blob: the settings are values");
    let spec = mixer.chain(Some(score.tracks[1].id))[0]
        .amp
        .clone()
        .unwrap();
    assert_eq!(spec.gain, 9.0);
    assert_eq!(spec.preset, "high-gain");
    // Every channel has its chain, the empty ones too.
    assert_eq!(mixer.chains.len(), score.tracks.len() + 1);
    let mut with = score.clone();
    with.mixer = mixer;
    assert_eq!(
        saved::from_mixer(&with, &|_| None).unwrap().inserts,
        song.inserts
    );
}
