// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chasing notes and re-cueing after an edit.

use super::*;

/// A fixture with a note that starts in one bar and still sounds when the next bar (the first
/// occurrence of the master bar `bar`) begins: (score, track, bar, key).
fn held_across_a_bar() -> (Score, usize, usize, u8) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab");
    let mut files = Vec::new();
    for dir in ["gp5", "gp"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            files.push(format!(
                "{dir}/{}",
                entry.unwrap().file_name().into_string().unwrap()
            ));
        }
    }
    files.sort();
    for file in files {
        let Some(score) = std::fs::read(root.join(&file))
            .ok()
            .and_then(|bytes| io_gp::import(&bytes).ok())
            .map(|i| i.score)
        else {
            continue;
        };
        let performance = Performance::compile(&score);
        for (track, part) in performance.parts.iter().enumerate() {
            if part.drums {
                continue;
            }
            for (k, occurrence) in performance.bars.iter().enumerate().skip(1) {
                if performance.first_occurrence(occurrence.bar) != Some(k) {
                    continue;
                }
                let at = performance.bar_seconds[k];
                // One note held and none starting there, so counts are unambiguous.
                let held: Vec<_> = part.notes.iter().filter(|n| chased(n, at)).collect();
                let starting = part.notes.iter().filter(|n| (n.start - at).abs() < 1e-3);
                if held.len() == 1 && starting.count() == 0 {
                    return (score, track, occurrence.bar, held[0].key);
                }
            }
        }
    }
    panic!("no fixture has a note held across a bar line");
}

#[test]
fn a_note_held_into_the_play_position_sounds_from_it() {
    let (score, track, bar, key) = held_across_a_bar();
    let plan = Plan::new(&score, bar, &soundfont()).unwrap();
    let mut sequence = plan.sequences(&score, RATE, &[])[track].clone();
    let ons = note_ons(&mut sequence, 10_000_000);
    // Played from the bar, the held note starts right away, once.
    assert_eq!(ons.iter().filter(|o| o.1 == key && o.0 == 0).count(), 1);
    // It ends where it would have: its note-off is in the sequence.
    let mut out = Vec::with_capacity(4096);
    sequence.seek(0);
    sequence.collect(0, 10_000_000, &mut out);
    let offs = out
        .iter()
        .filter(|e| matches!(e.kind, EventKind::NoteOff { key: k, .. } if k == key))
        .count();
    assert!(offs >= 1);
}

#[test]
fn a_loop_picks_up_held_notes_once_per_pass() {
    let (score, track, bar, key) = held_across_a_bar();
    let settings = Settings {
        looping: Some(bar..bar + 1),
        ..soundfont()
    };
    let plan = Plan::new(&score, bar, &settings).unwrap();
    let t = &plan.timeline;
    let (start, end) = t.looping.unwrap();
    let span = ((end - start) / t.speed * RATE).round() as u32;
    let mut sequence = plan.sequences(&score, RATE, &[])[track].clone();
    let mut out = Vec::with_capacity(4096);
    sequence.seek(0);
    sequence.collect(0, span * 3, &mut out);
    let at_start: Vec<u32> = out
        .iter()
        .filter(|e| matches!(e.kind, EventKind::NoteOn { key: k, .. } if k == key))
        .map(|e| e.frame)
        .filter(|f| f % span == 0)
        .collect();
    // Frames 0, span and 2 * span: one note-on each, none doubled.
    assert_eq!(at_start, vec![0, span, 2 * span]);
}

#[test]
fn starting_inside_a_loop_plays_on_and_then_repeats_the_whole_section() {
    let score = score("gp5/repeat-close.gp5");
    let settings = Settings {
        looping: Some(0..2),
        ..soundfont()
    };
    let whole = Plan::new(&score, 0, &settings).unwrap();
    let (start, end) = whole.timeline.looping.unwrap();
    let section = ((end - start) * RATE).round() as u32;
    // Resume in the middle of the second bar, with the engine's clock at 10 s.
    let from = whole.timeline.performance.bar_seconds[1] + 0.2;
    let o = &whole.timeline.performance.bars[1];
    let offset = whole.timeline.performance.tempo.position(from) - o.start.to_f64();
    let plan = Plan::build(
        &score,
        Origin::Resume {
            occurrence: 1,
            bar: o.bar,
            offset,
            clock: 10.0,
        },
        &settings,
        &Available::default(),
    )
    .unwrap();
    let t = &plan.timeline;
    assert!(t.starts_inside_loop());
    let sequences = plan.sequences(&score, RATE, &[]);
    let rest = ((end - t.from) * RATE).round() as u32;
    let origin = (10.0 * RATE) as u64;
    let mut out = Vec::with_capacity(8192);
    let mut sequence = sequences[0].clone();
    sequence.seek(origin);
    sequence.collect(origin, rest + 3 * section, &mut out);
    // After the rest of the section, every pass is the whole section again.
    let ons = |from: u32, to: u32| -> Vec<(u32, u8)> {
        out.iter()
            .filter_map(|e| match e.kind {
                EventKind::NoteOn { key, .. } if e.frame >= from && e.frame < to => {
                    Some((e.frame - from, key))
                }
                _ => None,
            })
            .collect()
    };
    let first = ons(rest, rest + section);
    assert!(!first.is_empty());
    assert_eq!(ons(rest + section, rest + 2 * section), first);
    assert_eq!(ons(rest + 2 * section, rest + 3 * section), first);
    // The status follows: after `rest` frames the clock is at the section's start again.
    let seconds = t.performance_seconds(10.0 + f64::from(rest) / RATE + 0.001);
    assert!(
        (seconds - (start + 0.001)).abs() < 1e-6,
        "{seconds} {start}"
    );
}

#[test]
fn a_ringing_string_is_picked_up_again_quieter() {
    use ::guitar::{Action, Attack, Mute, Touch};
    let pluck = |pitch: f32, velocity: f32| Action::Pluck {
        pitch,
        velocity,
        attack: Attack::Pick,
        mute: Mute::Open,
        harmonic: 1,
        upstroke: false,
        touch: Touch::default(),
    };
    let events = vec![
        (100, 0, pluck(40.0, 0.8)),
        (150, 1, pluck(45.0, 0.8)),
        (400, 1, Action::Release),
        (
            500,
            0,
            Action::Legato {
                pitch: 42.0,
                velocity: 0.8,
                attack: Attack::Pick,
            },
        ),
        (900, 2, pluck(50.0, 0.8)),
    ];
    let resumed = guitar::resume(&events, 800, 1000);
    // String 0 rings (moved to 42 by the hammer-on), string 1 was damped: the note comes
    // back at frame 0, quieter; what follows is shifted.
    assert_eq!(resumed.len(), 2);
    match resumed[0] {
        (
            0,
            0,
            Action::Pluck {
                pitch, velocity, ..
            },
        ) => {
            assert_eq!(pitch, 42.0);
            assert!(velocity < 0.8 && velocity > 0.28, "{velocity}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(resumed[1].0, 100);
    // Starting after the damping picks up nothing on that string.
    assert!(guitar::resume(&events, 450, 1000).iter().all(|e| e.1 != 1));
}

/// A score with the notes of master bar `bar` removed from every track.
fn silenced(score: &Score, bar: usize) -> Score {
    let mut edited = score.clone();
    for track in &mut edited.tracks {
        for staff in &mut track.staves {
            if let Some(b) = staff.bars.get_mut(bar) {
                for voice in &mut b.voices {
                    for beat in &mut voice.beats {
                        beat.notes.clear();
                    }
                }
            }
        }
    }
    edited
}

#[test]
fn a_recue_hears_the_edit_from_the_play_position_on() {
    let score = score("gp5/repeat-close.gp5");
    let edited = silenced(&score, score.master_bars.len() - 1);
    let settings = soundfont();
    let plain = Plan::new(&score, 0, &settings).unwrap();
    let clock = plain.timeline.performance.bar_seconds[1] + 0.1;
    let seconds = plain.timeline.performance_seconds(clock);
    let cursor = plain.timeline.performance.locate(seconds).unwrap();
    let origin = Origin::Resume {
        occurrence: cursor.occurrence,
        bar: cursor.bar,
        offset: cursor.offset,
        clock,
    };
    let same = Plan::build(&score, origin, &settings, &Available::default()).unwrap();
    let after = Plan::build(&edited, origin, &settings, &Available::default()).unwrap();
    // The playhead didn't move.
    assert!((same.timeline.from - after.timeline.from).abs() < 1e-9);
    let count = |plan: &Plan, score: &Score| -> usize {
        plan.sequences(score, RATE, &[])[..score.tracks.len()]
            .iter()
            .cloned()
            .map(|mut s| {
                let mut out = Vec::with_capacity(4096);
                let position = (clock * RATE) as u64;
                s.seek(position);
                s.collect(position, 10_000_000, &mut out);
                out.iter()
                    .filter(|e| matches!(e.kind, EventKind::NoteOn { .. }))
                    .count()
            })
            .sum()
    };
    let (before, now) = (count(&same, &score), count(&after, &edited));
    assert!(now < before, "{now} notes after the edit, {before} before");
}

#[test]
fn a_scheduled_cue_swaps_at_its_frame_without_allocating() {
    use audio::{Cue, Graph};

    let score = score("gp5/repeat-close.gp5");
    let edited = silenced(&score, 0);
    let rate = 48_000u32;
    let settings = di();
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let Sound::Guitar(setup) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
    let track = Track {
        name: "guitar".into(),
        instrument: Box::new(guitar::GuitarInstrument::new(setup, rate)),
        inserts: Vec::new(),
        sequence: Sequence::default(),
        gain: guitar::GUITAR_GAIN,
    };
    let mut graph = Graph::with_workers(vec![track], Vec::new(), 0);
    let mut sequences = plan.sequences(&score, f64::from(rate), &[]);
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

    // At 0.5 s the music is swapped for the edited one (bar 0 silenced); the clock goes on.
    let at = u64::from(rate) / 2;
    let swapped = Plan::build(
        &edited,
        Origin::Resume {
            occurrence: 0,
            bar: 0,
            offset: 0.0,
            clock: at as f64 / f64::from(rate),
        },
        &settings,
        &Available::default(),
    )
    .unwrap();
    let mut new_sequences = swapped.sequences(&edited, f64::from(rate), &[]);
    new_sequences.truncate(1);
    let mut cue = Some(Box::new(Cue {
        sequences: new_sequences,
        automation: Default::default(),
        position: 0,
        at: Some(at),
        keep_notes: false,
        instruments: Vec::new(),
    }));
    let total = 2 * rate as usize;
    let mut left = vec![0.0; total];
    let mut right = left.clone();
    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    let mut applied = None;
    for (i, (l, r)) in left.chunks_mut(100).zip(right.chunks_mut(100)).enumerate() {
        if i == 3 {
            // Commands arrive between blocks, before the frame is reached.
            assert!(graph.schedule(cue.take().unwrap()).is_none());
        }
        graph.render(l, r);
        applied = applied.or_else(|| graph.take_applied());
    }
    let allocations = audio::audio_thread_allocations() - before;
    audio::set_audio_thread(false);
    assert_eq!(allocations, 0);
    // It took effect once, the position just went on, and the old sequence came back.
    assert_eq!(graph.position(), total as u64);
    let applied = applied.expect("the cue took effect");
    assert!(applied.sequences[0].event_count() > 0);
}

#[test]
fn a_speed_change_while_playing_goes_on_where_the_music_is_at_the_new_speed() {
    // Played at 50 %, then switched to 100 % in the second bar: the playhead stays where it
    // is, and from there the music runs twice as fast (the speed menu while playing).
    let score = score("gp5/repeat-close.gp5");
    let slow = Settings {
        speed: 0.5,
        ..soundfont()
    };
    let plain = Plan::new(&score, 0, &slow).unwrap();
    let t = &plain.timeline;
    let clock = t.performance.bar_seconds[1] / 0.5 + 0.1;
    let seconds = t.performance_seconds(clock);
    let cursor = t.performance.locate(seconds).unwrap();
    let origin = Origin::Resume {
        occurrence: cursor.occurrence,
        bar: cursor.bar,
        offset: cursor.offset,
        clock,
    };
    let fast = Settings {
        speed: 1.0,
        ..soundfont()
    };
    let resumed = Plan::build(&score, origin, &fast, &Available::default()).unwrap();
    let r = &resumed.timeline;
    assert!(
        (r.performance_seconds(clock) - seconds).abs() < 1e-6,
        "the playhead jumped"
    );
    // One second later the music is one second further on, not half a second.
    let later = r.performance_seconds(clock + 1.0) - seconds;
    assert!((later - 1.0).abs() < 1e-6, "{later} s of music in 1 s");
    assert!((t.performance_seconds(clock + 1.0) - seconds - 0.5).abs() < 1e-6);
}
