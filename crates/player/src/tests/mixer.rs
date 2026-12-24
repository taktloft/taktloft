// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mixer: it starts from the file and changes are heard while playing.

use super::*;

#[test]
fn the_mixer_starts_from_the_file() {
    // Guitar Pro 7: the bar 0 automation of the channel strip is 0.72, i.e. about -1.8 dB.
    let mix = initial_mix(&score("gp/chords.gp"));
    assert!(!mix.tracks.is_empty());
    for track in &mix.tracks {
        assert!((track.volume_db + 1.83).abs() < 0.02, "{}", track.volume_db);
        assert_eq!((track.pan, track.mute, track.solo), (0.0, false, false));
    }
    // Guitar Pro 5: 13 of 16 is just above unity.
    let mix = initial_mix(&score("gp5/notes.gp5"));
    assert!(
        (mix.tracks[0].volume_db - 0.27).abs() < 0.01,
        "{}",
        mix.tracks[0].volume_db
    );
}

#[test]
fn mixer_changes_are_heard_without_allocating() {
    use audio::{Cue, Graph};
    use std::sync::Arc;

    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &di()).unwrap();
    let Sound::Guitar(setup) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
    let rate = 48_000;
    let track = Track {
        name: "guitar".into(),
        instrument: Box::new(guitar::GuitarInstrument::new(setup, rate)),
        inserts: Vec::new(),
        sequence: Sequence::default(),
        gain: guitar::GUITAR_GAIN,
    };
    let mixer = mixer_for(&MixState::default(), 1);
    let mut graph = Graph::with_mixer(vec![track], Vec::new(), 0, Arc::clone(&mixer));
    let mut sequences = plan.sequences(&score, f64::from(rate), &[0]);
    sequences.truncate(1);
    graph.cue(&mut Cue {
        sequences,
        automation: Default::default(),
        position: 0,
        at: None,
        keep_notes: false,
        instruments: Vec::new(),
    });
    graph.set_playing(true);
    let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    let render = |graph: &mut Graph, frames: usize| {
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        audio::set_audio_thread(true);
        let before = audio::audio_thread_allocations();
        for (l, r) in l.chunks_mut(128).zip(r.chunks_mut(128)) {
            graph.render(l, r);
        }
        let allocations = audio::audio_thread_allocations() - before;
        audio::set_audio_thread(false);
        assert_eq!(allocations, 0);
        (l, r)
    };
    let (open, _) = render(&mut graph, 48_000);
    assert!(rms(&open) > 0.005);
    // Change every control while the graph keeps rendering.
    let mix = MixState {
        tracks: vec![TrackMix {
            volume_db: -6.0,
            pan: 1.0,
            mute: false,
            solo: false,
        }],
        master_db: 0.0,
        metronome_db: 0.0,
    };
    mix.apply_to(&mixer);
    let _ = render(&mut graph, 4_800);
    let (l, r) = render(&mut graph, 48_000);
    assert!(rms(&l) < 1e-6, "the left channel is panned away");
    assert!(rms(&r) > 0.0);
    mixer.set_mute(0, true);
    let _ = render(&mut graph, 2_400);
    let (l, r) = render(&mut graph, 9_600);
    assert!(rms(&l) == 0.0 && rms(&r) == 0.0, "muted");
    mixer.set_solo(0, true);
    let _ = render(&mut graph, 2_400);
    let (_, r) = render(&mut graph, 9_600);
    assert!(rms(&r) > 0.0, "solo wins over mute");
}

#[test]
fn a_rebuilt_graph_gets_the_players_mixer() {
    // The player keeps its MixState and builds each graph's mixer from it.
    let mix = MixState {
        tracks: vec![
            TrackMix {
                volume_db: -12.0,
                pan: -0.5,
                mute: true,
                solo: false,
            },
            TrackMix {
                solo: true,
                ..TrackMix::default()
            },
        ],
        master_db: -3.0,
        metronome_db: 0.0,
    };
    let mixer = mixer_for(&mix, 2);
    assert_eq!(mixer.len(), 3);
    assert!((mixer.volume(0) - audio::db_to_gain(-12.0)).abs() < 1e-6);
    assert_eq!(mixer.pan(0), -0.5);
    assert!(mixer.mute(0) && mixer.solo(1));
    assert!((mixer.master() - audio::db_to_gain(-3.0)).abs() < 1e-6);
    // The metronome (the last channel) ignores solo: it is heard although track 1 is soloed.
    assert!(mixer.audible(2, mixer.any_solo()));
    assert!(!mixer.audible(0, mixer.any_solo()));
}
