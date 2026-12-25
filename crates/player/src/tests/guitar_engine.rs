// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The guitar engine on the timeline: its notes follow the SoundFont's, and it plays without allocating.

use super::*;

/// Compares the guitar's onsets of track 0 with the SoundFont's note-ons of the same track
/// under the same settings: every SoundFont note has a guitar note on its string within
/// 30 ms (strums move them), and most are much closer. Played without humanizing: the
/// players' own timing (several milliseconds, #586, #606) is not what this checks.
fn assert_guitar_follows_soundfont(score: &Score, from: usize, settings: &Settings) {
    let mut exact = score.clone();
    for track in &mut exact.tracks {
        track.humanize = model::Humanize::NONE;
    }
    let score = &exact;
    let guitar_plan = Plan::new(score, from, settings).unwrap();
    assert!(matches!(guitar_plan.instruments[0], Sound::Guitar(..)));
    let font_plan = Plan::new(
        score,
        from,
        &Settings {
            sounds: vec![SoundChoice::SoundFont],
            ..settings.clone()
        },
    )
    .unwrap();
    let span = (guitar_plan.timeline.end * GUITAR_RATE) as u64;
    let guitar = guitar_onsets(&guitar_plan.sequences(score, GUITAR_RATE, &[])[0], span);
    let font = note_ons(
        &mut font_plan.sequences(score, GUITAR_RATE, &[])[0].clone(),
        span as u32,
    );
    assert!(!font.is_empty());
    // The SoundFont's note-ons carry keys, the guitar's strings: match by time and string.
    let strings: Vec<u8> = font_plan.timeline.performance.parts[0]
        .notes
        .iter()
        .map(|n| n.string.unwrap())
        .collect();
    let notes = &font_plan.timeline.performance.parts[0].notes;
    let mut errors = Vec::new();
    for (on, _) in &font {
        // The played note this note-on came from (they are in the same order).
        let note = notes
            .iter()
            .zip(&strings)
            .find(|(n, _)| (font_plan.timeline.at(n.start) * GUITAR_RATE).round() as u32 == *on);
        let Some((_, &string)) = note else { continue };
        let nearest = guitar
            .iter()
            .filter(|g| g.1 == string)
            .map(|g| (g.0 as f64 - f64::from(*on)).abs() / GUITAR_RATE)
            .fold(f64::INFINITY, f64::min);
        errors.push(nearest);
    }
    assert!(
        errors.len() * 10 >= font.len() * 9,
        "{} of {}",
        errors.len(),
        font.len()
    );
    errors.sort_by(f64::total_cmp);
    let median = errors[errors.len() / 2];
    let worst = *errors.last().unwrap();
    assert!(median < 0.006, "median {median} s");
    assert!(worst < 0.03, "worst {worst} s");
}

#[test]
fn guitar_tracks_play_on_the_guitar_engine() {
    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &di()).unwrap();
    assert!(matches!(plan.instruments[0], Sound::Guitar(..)));
    // The fallback puts it back on the SoundFont.
    let plan = Plan::new(&score, 0, &soundfont()).unwrap();
    assert!(matches!(plan.instruments[0], Sound::SoundFont { .. }));
    // Drums stay on the SoundFont.
    let drums = score_with_drums();
    let plan = Plan::new(&drums, 0, &Settings::default()).unwrap();
    let kinds: Vec<bool> = plan
        .instruments
        .iter()
        .map(|s| matches!(s, Sound::Guitar(..)))
        .collect();
    for (track, guitar) in drums.tracks.iter().zip(kinds) {
        assert_eq!(
            guitar,
            track.instrument.kind == model::InstrumentKind::Fretted,
            "{}",
            track.name
        );
    }
}

#[test]
fn guitar_follows_repeats_speed_and_count_in() {
    let score = score("gp5/repeat-close.gp5");
    assert_guitar_follows_soundfont(&score, 0, &di());
    assert_guitar_follows_soundfont(
        &score,
        2,
        &Settings {
            speed: 0.7,
            count_in: 1,
            metronome: true,
            ..di()
        },
    );
}

#[test]
fn guitar_follows_tempo_ramps_and_grace_notes() {
    let mut score = score("gp/grace.gp");
    // A ramp from the first tempo to twice as fast over the song.
    let first = score.tempo_changes[0].clone();
    score.tempo_changes[0].ramp_to_next = true;
    score.tempo_changes.push(model::TempoChange {
        bar: score.master_bars.len() - 1,
        quarters_per_minute: 2.0 * first.quarters_per_minute,
        ramp_to_next: false,
        text: String::new(),
        ..first
    });
    assert_guitar_follows_soundfont(&score, 0, &di());
}

#[test]
fn guitar_loops_with_the_other_tracks() {
    let score = score("gp5/repeat-close.gp5");
    let settings = Settings {
        looping: Some(2..3),
        count_in: 1,
        ..di()
    };
    let plan = Plan::new(&score, 2, &settings).unwrap();
    let t = &plan.timeline;
    let (start, end) = t.looping.unwrap();
    let sequences = plan.sequences(&score, GUITAR_RATE, &[]);
    // The guitar's loop is as long as the SoundFont's (the click track's).
    assert_eq!(sequences[0].length(), sequences.last().unwrap().length());
    let intro = (t.at(start) * GUITAR_RATE).round() as u64;
    let span = ((end - start) / t.speed * GUITAR_RATE).round() as u64;
    let onsets = guitar_onsets(&sequences[0], intro + 3 * span);
    let pass = |k: u64| -> Vec<(u64, u8)> {
        onsets
            .iter()
            .filter(|o| o.0 >= intro + k * span && o.0 < intro + (k + 1) * span)
            .map(|o| (o.0 - k * span, o.1))
            .collect()
    };
    assert!(!pass(0).is_empty());
    assert_eq!(pass(1), pass(0));
    assert_eq!(pass(2), pass(0));
    // Nothing plays during the count-in.
    assert!(
        onsets
            .iter()
            .all(|o| o.0 >= intro.saturating_sub(GUITAR_RATE as u64 / 20))
    );
}

#[test]
fn the_guitar_instrument_sounds_without_allocating() {
    sounds_without_allocating(&score("gp5/repeat-close.gp5"), 3);
}

/// Knocks, pick scrapes, rasgueados, wide vibratos and slurs (#185).
#[test]
fn guitar_techniques_sound_without_allocating() {
    use model::{Golpe, Rasgueado, Vibrato, slide};
    let mut song = score("gp5/repeat-close.gp5");
    let bars = song.tracks[0].staves[0].bars.iter_mut();
    let beats = bars.flat_map(|b| &mut b.voices).flat_map(|v| &mut v.beats);
    for (k, beat) in beats.enumerate() {
        beat.marks.golpe = Some([Golpe::Finger, Golpe::Thumb][k % 2]);
        beat.marks.legato = k % 3 == 0;
        beat.marks.bar_vibrato = (k % 4 == 1).then_some(Vibrato::Wide);
        beat.marks.rasgueado = (k % 4 == 2).then_some(Rasgueado::Eamii);
        for note in &mut beat.notes {
            note.effects.slide_flags = [0, 0, 0, slide::SCRAPE_DOWN, slide::SCRAPE_UP][k % 5];
        }
    }
    sounds_without_allocating(&song, 4);
}

fn sounds_without_allocating(score: &Score, seconds: usize) {
    use audio::{Cue, Graph};

    let plan = Plan::new(score, 0, &di()).unwrap();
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
    let mut graph = Graph::with_workers(vec![track], Vec::new(), 0);
    let mut sequences = plan.sequences(score, f64::from(rate), &[]);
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
    let mut left = vec![0.0; seconds * rate as usize];
    let mut right = left.clone();
    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    for (l, r) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
        graph.render(l, r);
    }
    let allocations = audio::audio_thread_allocations() - before;
    audio::set_audio_thread(false);
    assert_eq!(allocations, 0);
    assert_eq!(left, right);
    let peak = left.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(peak > 0.01 && peak < 1.0, "peak {peak}");
    // Silence before the first note, sound right after it.
    let first = plan.timeline.performance.parts[0].notes[0].start;
    let at = (first * f64::from(rate)) as usize;
    let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    if at > 2400 {
        assert!(rms(&left[..at - 1200]) < 1e-4);
    }
    assert!(rms(&left[at..at + 4800]) > 0.005);
}
