// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! SoundFont variations and drum kits (#487): the track's bank in playback and the audio
//! export, and switching it while the music plays.

use super::*;
use crate::plan::{preset, preset_switches};

/// The demo's drums alone, on kit `kit` of the SoundFont (no drum kit loaded).
fn demo_drums_on(kit: u8) -> Score {
    let mut demo = engine::demo::score();
    let drums = drum_track(&demo);
    demo.tracks = vec![demo.tracks.swap_remove(drums)];
    demo.tracks[0].instrument.midi_bank = kit;
    demo
}

fn render_score(font: &Arc<synth::SoundFont>, score: &Score) -> Vec<f32> {
    let sounds = offline::Sounds::new(font);
    let settings = Settings::default();
    render(&sounds, score, 0, &settings, 48_000, 4.0, 128, Some(0))
        .unwrap()
        .left
}

fn font() -> Option<Arc<synth::SoundFont>> {
    let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop");
    let path = find_soundfont(None, Some(&apps))?;
    Some(synth::load_soundfont(&std::fs::read(path).ok()?).ok()?.font)
}

#[test]
fn a_drum_track_on_kit_25_renders_unlike_kit_0() {
    let Some(font) = font() else {
        eprintln!("skipped: no SoundFont (run apps/desktop/scripts/fetch-sounds.sh)");
        return;
    };
    let standard = render_score(&font, &demo_drums_on(0));
    let tr808 = render_score(&font, &demo_drums_on(25));
    assert!(standard.iter().any(|x| x.abs() > 0.01));
    let difference: f32 = standard
        .iter()
        .zip(&tr808)
        .map(|(a, b)| (a - b).abs())
        .sum();
    assert!(difference > 1.0, "kit 25 renders like kit 0 ({difference})");
    // The plan names the kit, and an old song (kit 0) plays the Standard kit as before.
    let score = demo_drums_on(25);
    let plan = Plan::with(&score, 0, &Settings::default(), &Available::default());
    assert_eq!(
        plan.unwrap().instruments[0],
        Sound::SoundFont {
            program: score.tracks[0].instrument.midi_program,
            bank: 25,
            drums: true
        }
    );
}

#[test]
fn a_melodic_track_plays_the_variation_of_its_program() {
    let mut score = engine::demo::score();
    score.tracks.truncate(1);
    let track = &mut score.tracks[0];
    track.instrument.kind = model::InstrumentKind::Pitched;
    track.instrument.midi_program = 0;
    track.instrument.midi_bank = 8;
    let plan = Plan::with(&score, 0, &Settings::default(), &Available::default()).unwrap();
    assert_eq!(
        plan.instruments[0],
        Sound::SoundFont {
            program: 0,
            bank: 8,
            drums: false
        }
    );
    let Some(font) = font() else {
        eprintln!("skipped: no SoundFont (run apps/desktop/scripts/fetch-sounds.sh)");
        return;
    };
    let mellow = render_score(&font, &score);
    score.tracks[0].instrument.midi_bank = 0;
    let grand = render_score(&font, &score);
    assert_ne!(
        mellow, grand,
        "Mellow Grand Piano (8:0) sounds like Grand Piano (0:0)"
    );
}

#[test]
fn another_preset_switches_the_running_instrument() {
    let piano = |bank| Sound::SoundFont {
        program: 0,
        bank,
        drums: false,
    };
    let kit = |kit| Sound::SoundFont {
        program: 0,
        bank: kit,
        drums: true,
    };
    let guitar = Sound::Guitar(::guitar::Setup::new(
        ::guitar::Kind::Guitar,
        vec![64, 59, 55, 50, 45, 40],
    ));
    assert_eq!(preset(8, 0, false), (8, 0));
    assert_eq!(preset(40, 0, true), (128, 40));
    // Variations and kits switch in place.
    let old = [piano(0), kit(0), guitar.clone()];
    let new = [piano(8), kit(40), guitar.clone()];
    assert_eq!(
        preset_switches(&old, &new),
        Some(vec![(0, 8, 0), (1, 128, 40)])
    );
    assert_eq!(preset_switches(&old, &old), Some(Vec::new()));
    // Any other change swaps the instrument.
    assert_eq!(
        preset_switches(&[piano(0)], std::slice::from_ref(&guitar)),
        None
    );
    assert_eq!(preset_switches(&[piano(0)], &[kit(0)]), None);
    assert_eq!(preset_switches(&[piano(0)], &[piano(0), piano(0)]), None);

    // The switch is the first event at its frame of the new sequence, also past a loop end.
    let notes = [audio::Note {
        start: 0.5,
        length: 0.25,
        channel: 0,
        key: 60,
        velocity: 0.8,
    }];
    let switch = EventKind::Preset {
        bank: 8,
        program: 0,
    };
    for (position, local) in [(500, 500), (2500, 500)] {
        let mut sequence = Sequence::looped(&notes, 1.0, 0.0, RATE).with_event_at(position, switch);
        let mut out = Vec::with_capacity(16);
        sequence.seek(position);
        sequence.collect(position, 10, &mut out);
        assert_eq!(out[0].frame, 0, "at {position} ({local})");
        assert!(matches!(out[0].kind, EventKind::Preset { bank: 8, .. }));
        assert!(matches!(out[1].kind, EventKind::NoteOn { key: 60, .. }));
    }
}
