// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Humanizing on every sound (#606): how a track's amount reaches the notes of the SoundFont,
//! the kit and plugins, and that it doesn't depend on where or how playback starts.

use super::*;

/// The fixture with `amount` percent on every track.
fn humanized(amount: u8) -> Score {
    let mut score = score("gp5/repeat-close.gp5");
    for track in &mut score.tracks {
        track.humanize = model::Humanize::new(amount);
    }
    score
}

/// Note-ons of track 0 as (frame, key, velocity), over the whole play.
fn ons(score: &Score, from: usize, settings: &Settings) -> (Vec<(u32, u8, f32)>, f64) {
    let plan = Plan::new(score, from, settings).unwrap();
    let mut sequence = plan.sequences(score, GUITAR_RATE, &[])[0].clone();
    // `collect` keeps what fits into the vector's capacity.
    let mut out = Vec::with_capacity(1 << 16);
    sequence.seek(0);
    assert_eq!(sequence.collect(0, 10_000_000, &mut out), 0);
    let ons = out
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, velocity, .. } => Some((e.frame, key, velocity)),
            _ => None,
        })
        .collect();
    (ons, plan.timeline.from)
}

fn sorted(mut ons: Vec<(u32, u8, f32)>) -> Vec<(u32, u8, f32)> {
    ons.sort_by(|a, b| (a.1, a.0).cmp(&(b.1, b.0)));
    ons
}

#[test]
fn a_track_at_zero_plays_as_written_and_at_half_a_little_off_the_beat() {
    let (exact, _) = ons(&humanized(0), 0, &soundfont());
    let (loose, _) = ons(&humanized(50), 0, &soundfont());
    assert_eq!(exact.len(), loose.len());
    let (exact, loose) = (sorted(exact), sorted(loose));
    let mut moved = 0;
    for (e, l) in exact.iter().zip(&loose) {
        assert_eq!(e.1, l.1);
        let apart = (f64::from(l.0) - f64::from(e.0)) / GUITAR_RATE;
        assert!(apart.abs() < 0.04, "{apart} s");
        moved += usize::from(l.0 != e.0);
        assert!((0.0..=1.0).contains(&l.2));
    }
    assert!(moved * 2 > exact.len(), "{moved} of {} moved", exact.len());
    // Strength varies as well.
    assert!(exact.iter().zip(&loose).any(|(e, l)| e.2 != l.2));
    // The same track plays the same again.
    let (again, _) = ons(&humanized(50), 0, &soundfont());
    assert_eq!(sorted(again), loose);
}

#[test]
fn each_track_has_its_own_amount() {
    // Two tracks that play the same part.
    let mut exact = score("gp5/repeat-close.gp5");
    let mut second = exact.tracks[0].clone();
    second.id = model::Id {
        origin: 99,
        counter: 1,
    };
    exact.tracks.push(second);
    let mut score = exact.clone();
    score.tracks[0].humanize = model::Humanize::new(80);
    let notes_of = |score: &Score, track: usize| {
        let plan = Plan::new(score, 0, &soundfont()).unwrap();
        let mut sequence = plan.sequences(score, GUITAR_RATE, &[])[track].clone();
        sorted(
            note_ons(&mut sequence, 10_000_000)
                .into_iter()
                .map(|(f, k)| (f, k, 0.0))
                .collect(),
        )
    };
    assert_ne!(notes_of(&score, 0), notes_of(&exact, 0));
    // The other tracks are left alone.
    assert_eq!(notes_of(&score, 1), notes_of(&exact, 1));
}

#[test]
fn a_note_sounds_the_same_wherever_playback_starts() {
    let score = humanized(100);
    let (whole, _) = ons(&score, 0, &soundfont());
    // Starting at bar 2 (after the repeat), the notes of the rest come at the same times.
    let plan = Plan::new(&score, 2, &soundfont()).unwrap();
    let from = plan.timeline.from;
    let (later, _) = ons(&score, 2, &soundfont());
    assert!(!later.is_empty());
    let offset = (from * GUITAR_RATE).round() as i64;
    // A note that moved from before the start to after it (or the other way) is the one
    // difference there may be: the notes are chosen by where they are written.
    let mut missing = 0;
    for (frame, key, velocity) in &later {
        let at = i64::from(*frame) + offset;
        let found = whole.iter().any(|(f, k, v)| {
            k == key && (i64::from(*f) - at).abs() <= 1 && (v - velocity).abs() < 1e-6
        });
        missing += usize::from(!found);
    }
    assert_eq!(missing, 0, "{missing} of {} differ", later.len());
}

#[test]
fn a_loop_keeps_its_first_note_and_repeats_every_note() {
    let score = humanized(100);
    let settings = Settings {
        looping: Some(2..3),
        ..soundfont()
    };
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let (start, end) = plan.timeline.looping.unwrap();
    let mut sequence = plan.sequences(&score, GUITAR_RATE, &[])[0].clone();
    let span = ((end - start) * GUITAR_RATE).round() as u32;
    let ons = note_ons(&mut sequence, 3 * span);
    let per_pass = ons.iter().filter(|o| o.0 < span).count();
    assert!(per_pass > 0);
    assert_eq!(ons.len(), 3 * per_pass);
    // Every pass has the same notes at the same places.
    for pass in 1..3 {
        let this: Vec<_> = ons
            .iter()
            .filter(|o| o.0 >= pass * span && o.0 < (pass + 1) * span)
            .map(|o| (o.0 - pass * span, o.1))
            .collect();
        let first: Vec<_> = ons.iter().filter(|o| o.0 < span).copied().collect();
        assert_eq!(this, first);
    }
}

#[test]
fn a_note_ends_before_the_next_one_on_its_key_starts() {
    let score = humanized(100);
    let plan = Plan::new(&score, 0, &soundfont()).unwrap();
    let mut sequence = plan.sequences(&score, GUITAR_RATE, &[])[0].clone();
    let mut out = Vec::with_capacity(1 << 16);
    sequence.seek(0);
    assert_eq!(sequence.collect(0, 10_000_000, &mut out), 0);
    // Per key: a note-off comes before the next note-on of that key.
    let mut sounding = [0i32; 16 * 128];
    for e in &out {
        match e.kind {
            EventKind::NoteOn { channel, key, .. } => {
                let at = usize::from(channel) * 128 + usize::from(key);
                sounding[at] += 1;
                assert!(sounding[at] <= 1, "key {key} at {}", e.frame);
            }
            EventKind::NoteOff { channel, key } => {
                sounding[usize::from(channel) * 128 + usize::from(key)] -= 1;
            }
            _ => {}
        }
    }
}

#[test]
fn drums_are_humanized_on_the_soundfont_and_on_the_kit() {
    let mut score = score_with_drums();
    let drums = drum_track(&score);
    let exact = |score: &Score, settings: &Settings| {
        let plan = Plan::new(score, 0, settings).unwrap();
        let mut sequence = plan.sequences(score, GUITAR_RATE, &[])[drums].clone();
        sorted(
            note_ons(&mut sequence, 10_000_000)
                .into_iter()
                .map(|(f, k)| (f, k, 0.0))
                .collect(),
        )
    };
    let settings = Settings {
        sounds: vec![SoundChoice::SoundFont; 64],
        ..Settings::default()
    };
    score.tracks[drums].humanize = model::Humanize::NONE;
    let written = exact(&score, &settings);
    score.tracks[drums].humanize = model::Humanize::new(100);
    let played = exact(&score, &settings);
    assert_eq!(written.len(), played.len());
    assert_ne!(written, played);
}
