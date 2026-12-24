// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The speed trainer (#198), the speed while the music plays (#199) and the count-in (#201).

use audio::{Cue, Graph};

use super::swells::sine_font;
use super::*;
use crate::plan::tracks;

const TRAINER: Trainer = Trainer {
    from: 0.6,
    to: 1.0,
    step: 0.15,
    repeats: 2,
    at: None,
};

#[test]
fn the_steps_go_from_the_first_speed_to_exactly_the_last() {
    let speeds = |t: Trainer| -> Vec<f64> { (0..t.steps()).map(|k| t.speed(k)).collect() };
    let near = |a: Vec<f64>, b: &[f64]| {
        assert_eq!(a.len(), b.len(), "{a:?} {b:?}");
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9), "{a:?}");
    };
    near(speeds(TRAINER), &[0.6, 0.75, 0.9, 1.0]);
    // 5 % at a time is not 5 % too much at the end.
    let five = Trainer {
        step: 0.05,
        ..TRAINER
    };
    assert_eq!(five.steps(), 9);
    // Slower, too.
    let down = Trainer {
        from: 1.0,
        to: 0.8,
        step: 0.1,
        ..TRAINER
    };
    near(speeds(down), &[1.0, 0.9, 0.8]);
    let still = Trainer {
        from: 0.8,
        to: 0.8,
        ..TRAINER
    };
    near(speeds(still), &[0.8]);
    // Beyond the speeds there are, and a step of nothing.
    let wild = Trainer {
        from: 0.0,
        to: 9.0,
        step: 0.0,
        ..TRAINER
    };
    assert_eq!((wild.speed(0), wild.speed(wild.steps())), (0.1, 3.0));
    assert_eq!(TRAINER.speed(99), 1.0);
}

/// The plan of the step after `plan`'s, and the frame it begins at.
fn next(score: &Score, plan: &Plan, settings: &Settings, rate: f64) -> Option<(Plan, u64)> {
    let (trainer, at) = plan.timeline.next_step(rate, 0)?;
    let settings = Settings {
        trainer: Some(trainer),
        ..settings.clone()
    };
    Some((going_on(score, plan, &settings, at, rate), at))
}

/// The plan of `settings` from the start of `plan`'s loop, where one of its passes ends.
fn going_on(score: &Score, plan: &Plan, settings: &Settings, at: u64, rate: f64) -> Plan {
    let occurrence = plan.timeline.loop_occurrences.clone().unwrap().start;
    let origin = Origin::Resume {
        occurrence,
        bar: plan.timeline.performance.bars[occurrence].bar,
        offset: settings.loop_start,
        clock: at as f64 / rate,
    };
    let mut plan = Plan::build(score, origin, settings, &Available::default()).unwrap();
    plan.timeline.seamless = true;
    plan
}

/// A song whose tempo changes inside bar 2, from 120 to 90.
fn with_a_tempo_change() -> Score {
    let mut score = score("gp5/repeat-close.gp5");
    let first = score.tempo_changes[0].clone();
    let at = |bar, offset, quarters_per_minute| model::TempoChange {
        bar,
        offset,
        quarters_per_minute,
        ..first.clone()
    };
    score.tempo_changes = vec![
        at(0, Rational::ZERO, 120.0),
        at(2, Rational::new(1, 2), 90.0),
    ];
    score
}

#[test]
fn every_step_starts_on_the_frame_the_pass_before_it_ends() {
    // Bar 1 from its middle, the repeat of both bars, half of bar 2 at 120 and a quarter at 90.
    steps_follow_each_other(&with_a_tempo_change(), 6.0 + 60.0 / 90.0);
}

#[test]
fn a_fermata_in_the_loop_moves_the_steps_with_it() {
    let hold = |quarter, kind| model::Fermata::new(Rational::new(quarter, 4), kind);
    let seconds = 6.0 + 60.0 / 90.0;
    // On the second quarter of bar 2: a second more at 120.
    let mut score = with_a_tempo_change();
    score.master_bars[2].fermatas = vec![hold(1, model::FermataKind::Long)];
    steps_follow_each_other(&score, seconds + 1.0);
    // On its third, up to where the loop ends: a quarter more at 90.
    score.master_bars[2].fermatas = vec![hold(2, model::FermataKind::Medium)];
    steps_follow_each_other(&score, seconds + 60.0 / 90.0);
    // On the last of bar 1, which the loop plays twice: half a second more each time.
    let mut score = with_a_tempo_change();
    score.master_bars[1].fermatas = vec![hold(3, model::FermataKind::Medium)];
    steps_follow_each_other(&score, seconds + 1.0);
    // On the beat the loop starts with: the count-in doesn't wait for it.
    let mut score = with_a_tempo_change();
    score.master_bars[1].fermatas = vec![hold(2, model::FermataKind::Medium)];
    let (_, length) = Performance::compile(&score).count_in(1, 2);
    assert!((length - 4.0).abs() < 1e-9);
}

/// The trainer's steps on `score`, whose loop lasts `seconds`: every note and click where it
/// belongs, and the next step where the passes of the one before end.
fn steps_follow_each_other(score: &Score, seconds: f64) {
    // From the middle of bar 1 to three quarters into bar 2, over the tempo change, with a
    // count-in and the metronome.
    let settings = Settings {
        looping: Some(1..3),
        loop_start: 0.5,
        loop_end: Some(0.75),
        count_in: 2,
        metronome: true,
        trainer: Some(TRAINER),
        ..soundfont()
    };
    let from = PlayFrom {
        bar: 1,
        offset: 0.5,
        occurrence: None,
    };
    let origin = Origin::Start(from);
    let mut plan = Plan::build(score, origin, &settings, &Available::default()).unwrap();
    let (start, end) = plan.timeline.looping.unwrap();
    let performance = plan.timeline.performance.clone();
    assert!((end - start - seconds).abs() < 1e-6, "{start} {end}");
    let mut at = 0;
    let mut border = plan.timeline.count_in;
    assert!((border - 4.0 / 0.6).abs() < 1e-6, "{border}");
    for step in 0..TRAINER.steps() {
        let speed = TRAINER.speed(step);
        assert_eq!(plan.timeline.speed, speed);
        let following = next(score, &plan, &settings, GUITAR_RATE);
        let ends = following.as_ref().map_or(at + 600_000, |(_, f)| *f);
        // The track and the clicks as they are played in this step.
        let mut sequences = plan.sequences(score, GUITAR_RATE, &[]);
        let clicks = sequences.pop().unwrap();
        let ons = |mut sequence: Sequence| -> Vec<u64> {
            let mut out = Vec::with_capacity(4096);
            sequence.seek(at);
            assert_eq!(sequence.collect(at, (ends - at) as u32, &mut out), 0);
            out.iter()
                .filter(|e| matches!(e.kind, EventKind::NoteOn { .. }))
                .map(|e| at + u64::from(e.frame))
                .collect()
        };
        let expected = |times: Vec<f64>| -> Vec<u64> {
            let section = (end - start) / speed;
            (0..4)
                .flat_map(|pass| {
                    times
                        .iter()
                        .filter(|t| (start - 1e-9..end - 1e-9).contains(*t))
                        .map(move |t| border + f64::from(pass) * section + (t - start) / speed)
                })
                .map(|t| (t * GUITAR_RATE).round() as u64)
                .filter(|f| f + 2 < ends)
                .collect()
        };
        let same = |got: Vec<u64>, want: Vec<u64>| {
            assert_eq!(got.len(), want.len(), "step {step}");
            // The loop is a whole number of frames, so a pass may round differently.
            let off = got.iter().zip(&want).map(|(g, w)| g.abs_diff(*w)).max();
            assert!(off.unwrap() <= 2, "step {step}: {off:?} frames off");
        };
        let beats = performance.metronome(0..performance.bars.len());
        let mut heard = ons(clicks);
        if step == 0 {
            assert_eq!(heard.drain(..8).count(), 8);
        }
        // The lights are on the beat that clicks.
        for frame in heard.iter().filter(|f| **f >= at) {
            let t = *frame as f64 / GUITAR_RATE + 0.001;
            let from_loop = plan.timeline.performance_seconds(t);
            let clicked = beats.iter().rposition(|c| c.start <= from_loop).unwrap();
            let one = beats[..=clicked].iter().rposition(|c| c.accent).unwrap();
            let practice = plan.timeline.practice(t, GUITAR_RATE);
            assert_eq!(practice.beat as usize, clicked - one + 1, "at {from_loop}");
            assert_eq!(practice.speed, speed);
        }
        same(heard, expected(beats.iter().map(|c| c.start).collect()));
        let mut notes: Vec<f64> = performance.parts[0].notes.iter().map(|n| n.start).collect();
        notes.dedup();
        let mut heard = ons(sequences.swap_remove(0));
        heard.dedup();
        same(heard, expected(notes));
        let Some((then, begins)) = following else {
            assert_eq!(step, 3);
            break;
        };
        // Two passes later, to the frame.
        let passes = 2.0 * (end - start) / speed;
        let exact = ((border + passes) * GUITAR_RATE).round() as u64;
        assert!(begins.abs_diff(exact) <= 2, "step {step}: {begins} {exact}");
        assert_eq!(then.timeline.from, start);
        (plan, at) = (then, begins);
        border = begins as f64 / GUITAR_RATE;
    }
}

/// Two quarters before a bar of 4/4, at 120 beats per minute.
fn with_a_pickup() -> Score {
    let score = score("gp/anacrusis.gp");
    assert!(score.master_bars[0].pickup);
    score
}

#[test]
fn the_count_in_before_a_pickup_bar_ends_on_its_beat() {
    let mut score = with_a_pickup();
    // A hold on the pickup's first note isn't counted.
    let hold = model::Fermata::new(Rational::ZERO, model::FermataKind::Medium);
    score.master_bars[0].fermatas = vec![hold];
    for bars in 1..=4 {
        for speed in [0.5, 1.0, 2.0] {
            let settings = Settings {
                count_in: bars,
                speed,
                ..soundfont()
            };
            let plan = Plan::new(&score, 0, &settings).unwrap();
            let t = &plan.timeline;
            let beat = 0.5 / speed;
            let beats = 4 * bars + 2;
            assert!((t.count_in - f64::from(beats) * beat).abs() < 1e-9);
            for k in 0..beats {
                let counted = Status::CountIn {
                    beat: k % 4 + 1,
                    beats: 4,
                    bar: k / 4 + 1,
                    bars: bars + 1,
                };
                for within in [0.01, 0.99] {
                    let at = (f64::from(k) + within) * beat;
                    assert_eq!(t.status(at), counted, "{bars} bars at {speed}, {at}");
                }
            }
            // Then the music, on beat 3.
            assert!(matches!(t.status(t.count_in + 0.01), Status::Playing(c) if c.bar == 0));
            assert_eq!(t.practice(t.count_in + 0.01, RATE).beat, 3);
        }
    }
}

#[test]
fn a_pickup_off_the_beat_comes_after_the_last_count() {
    let mut score = with_a_pickup();
    let voice = &mut score.tracks[0].staves[0].bars[0].voices[0];
    voice.beats.truncate(1);
    voice.beats[0].duration.value = model::NoteValue::Eighth;
    let settings = Settings {
        count_in: 1,
        ..soundfont()
    };
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let t = &plan.timeline;
    let count = |seconds| match t.status(seconds) {
        Status::CountIn { beat, bar, .. } => (bar, beat),
        other => panic!("{other:?}"),
    };
    // Seven beats and a half: each is as long as in the music, the last one is cut.
    assert!((t.count_in - 3.75).abs() < 1e-9);
    let counted = [0.01, 0.49, 0.51, 2.01, 3.49, 3.51, 3.74].map(count);
    let want = [(1, 1), (1, 1), (1, 2), (2, 1), (2, 3), (2, 4), (2, 4)];
    assert_eq!(counted, want);
    assert_eq!(t.practice(3.76, RATE).beat, 4);
    assert_eq!(t.practice(4.01, RATE).beat, 1);
}

#[test]
fn a_change_inside_a_fermata_goes_on_from_the_same_place() {
    let mut score = with_a_pickup();
    let hold = model::Fermata::new(Rational::new(1, 4), model::FermataKind::Long);
    score.master_bars[1].fermatas = vec![hold];
    let plan = |speed, offset| {
        let settings = Settings {
            speed,
            ..soundfont()
        };
        let origin = Origin::Resume {
            occurrence: 1,
            bar: 1,
            offset,
            clock: 10.0,
        };
        Plan::build(&score, origin, &settings, &Available::default()).unwrap()
    };
    // Halfway through the held quarter (1.5 s at 100 %).
    let Status::Playing(there) = plan(1.0, 0.0).timeline.status(10.0 + 0.5 + 0.75) else {
        panic!("it plays");
    };
    assert!((there.offset - 0.375).abs() < 1e-6);
    // At half the speed the rest of the hold lasts twice as long, on beat 2 all the while.
    let slower = plan(0.5, there.offset).timeline;
    let beat = |t| slower.practice(10.0 + t, RATE).beat;
    assert_eq!([0.01, 1.49, 1.51, 2.51].map(beat), [2, 2, 3, 4]);
}

/// Renders `plan` for `frames`, going over to `then` at a frame if given.
fn rendered(
    score: &Score,
    plan: &Plan,
    then: Option<(&Plan, u64)>,
    frames: usize,
    leads: &[usize],
) -> Vec<f32> {
    let rate = 48_000;
    let (tracks, _) = tracks(&sine_font(), None, &plan.instruments, rate, |_| None).unwrap();
    let cue = |plan: &Plan, at: Option<u64>| Cue {
        sequences: plan.sequences(score, f64::from(rate), leads),
        automation: plan.automation(f64::from(rate)),
        position: 0,
        at,
        keep_notes: at.is_some(),
        instruments: Vec::new(),
    };
    let mut graph = Graph::with_workers(tracks, Vec::new(), 0);
    graph.cue(&mut cue(plan, None));
    if let Some((then, at)) = then {
        assert!(graph.schedule(Box::new(cue(then, Some(at)))).is_none());
    }
    graph.set_playing(true);
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    for (l, r) in left.chunks_mut(480).zip(right.chunks_mut(480)) {
        graph.render(l, r);
    }
    let allocations = audio::audio_thread_allocations() - before;
    audio::set_audio_thread(false);
    assert_eq!(allocations, 0);
    left
}

#[test]
fn going_over_to_the_next_step_sounds_like_any_loop_border() {
    let score = with_a_tempo_change();
    for (sounds, leads) in [(soundfont(), vec![]), (di(), vec![300])] {
        let settings = Settings {
            looping: Some(1..3),
            metronome: true,
            count_in: 1,
            ..sounds
        };
        let plan = Plan::new(&score, 1, &settings).unwrap();
        let (length, wrap) = plan.timeline.loop_frames(48_000.0).unwrap();
        let border = length + (length - wrap);
        // The same speed again: sample for sample what the loop plays by itself.
        let same = going_on(&score, &plan, &settings, border, 48_000.0);
        let frames = (border + (length - wrap)) as usize;
        let looped = rendered(&score, &plan, None, frames, &leads);
        let cued = rendered(&score, &plan, Some((&same, border)), frames, &leads);
        assert!(looped.iter().any(|s| s.abs() > 0.01));
        let first = looped.iter().zip(&cued).position(|(a, b)| a != b);
        assert_eq!(first, None, "of {frames}, the border at {border}");
        // A faster one leaves everything before it alone, and doesn't click there.
        let faster = Settings {
            speed: 1.5,
            ..settings.clone()
        };
        let faster = going_on(&score, &plan, &faster, border, 48_000.0);
        let stepped = rendered(&score, &plan, Some((&faster, border)), frames, &leads);
        let at = border as usize;
        assert_eq!(stepped[..at], looped[..at]);
        let jump = |s: &[f32]| {
            (at - 5..at + 5)
                .map(|i| (s[i + 1] - s[i]).abs())
                .fold(0.0, f32::max)
        };
        assert!(jump(&stepped) <= jump(&looped) * 1.5 + 1e-3);
        assert_ne!(stepped[at..], looped[at..]);
    }
}

#[test]
fn music_that_goes_on_keeps_the_strings_an_amp_would_be_late_for() {
    let score = score("gp5/repeat-close.gp5");
    let origin = Origin::Resume {
        occurrence: 1,
        bar: 1,
        offset: 0.0,
        clock: 3.0,
    };
    let plan = Plan::build(&score, origin, &di(), &Available::default()).unwrap();
    let onsets = |lead: usize| {
        let sequence = &plan.sequences(&score, GUITAR_RATE, &[lead])[0];
        guitar_onsets(sequence, 4 * 48_000)
    };
    let (plain, early) = (onsets(0), onsets(300));
    assert_eq!(plain[0].0, 144_000);
    // The first ones can't be early any more; the others are.
    for (p, e) in plain.iter().zip(&early) {
        assert_eq!(e.0, (p.0 - 300).max(144_000));
    }
    assert_eq!(plain.len(), early.len());
}

#[test]
fn a_silent_count_in_counts_without_clicks() {
    let score = score("gp5/repeat-close.gp5");
    let clicks = |silent: bool| {
        let settings = Settings {
            count_in: 3,
            silent_count_in: silent,
            ..soundfont()
        };
        let plan = Plan::new(&score, 0, &settings).unwrap();
        let t = &plan.timeline;
        let beat = t.count_in / 12.0;
        let place = |beats: f64| t.status(beats * beat);
        let counted = |beat, bar| Status::CountIn {
            beat,
            beats: 4,
            bar,
            bars: 3,
        };
        assert_eq!(place(0.0), counted(1, 1));
        assert_eq!(place(3.9), counted(4, 1));
        assert_eq!(place(4.1), counted(1, 2));
        assert_eq!(place(11.99), counted(4, 3));
        assert!(matches!(place(12.01), Status::Playing(_)));
        plan.sequences(&score, RATE, &[]).pop().unwrap()
    };
    assert_eq!(note_ons(&mut clicks(false), 60_000).len(), 12);
    assert_eq!(note_ons(&mut clicks(true), 60_000).len(), 0);
}

fn player() -> Player {
    let device = FakeDevice::new("speakers", "Speakers", 48_000);
    let request = OutputRequest {
        fake: Some(FakeOutputs::new(vec![device])),
        ..OutputRequest::default()
    };
    Player::new(sine_font(), request)
}

/// Polls like the UI until `done` says so.
fn until(player: &mut Player, mut done: impl FnMut(Status, Practice) -> bool) {
    let started = Instant::now();
    loop {
        let status = player.status();
        let practice = player.practice().expect("it plays");
        if done(status, practice) {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(20), "{practice:?}");
        std::thread::sleep(Duration::from_millis(3));
    }
}

/// One quarter of bar 0 at 180 to 300 %.
fn short_loop() -> Settings {
    Settings {
        looping: Some(0..1),
        loop_end: Some(0.25),
        trainer: Some(Trainer {
            from: 1.8,
            to: 3.0,
            step: 0.6,
            repeats: 2,
            at: None,
        }),
        ..soundfont()
    }
}

#[test]
fn a_player_goes_through_the_steps_and_stays_at_the_last() {
    let score = score("gp5/repeat-close.gp5");
    let mut player = player();
    player.play(&score, 0, &short_loop()).unwrap();
    let mut seen: Vec<(f64, u32, u32)> = Vec::new();
    until(&mut player, |_, p| {
        let t = p.trainer.unwrap();
        assert_eq!((t.steps, t.passes), (3, 2));
        let now = (p.speed, t.step, t.pass);
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        t.step == 3 && t.pass >= 4
    });
    // A look may miss a short pass, but every speed is there, in order, and no pass too many.
    let mut speeds = seen.iter().map(|s| s.0).collect::<Vec<_>>();
    speeds.dedup();
    assert_eq!(speeds.len(), 3, "{seen:?}");
    assert!(speeds.is_sorted(), "{seen:?}");
    assert!(seen.iter().all(|s| s.1 == 3 || s.2 <= 2), "{seen:?}");
    // What the music goes on with after another output or sound: from here.
    let (_, settings) = player.active().unwrap();
    assert_eq!(settings.trainer.unwrap().at, Some(2));
    player.pause();
    assert_eq!(player.practice(), None);
}

#[test]
fn the_speed_changes_while_the_music_goes_on() {
    let score = score("gp5/repeat-close.gp5");
    let mut player = player();
    let slow = Settings {
        speed: 0.5,
        ..soundfont()
    };
    assert!(!player.change_play(&score, &slow).unwrap());
    player.play(&score, 0, &slow).unwrap();
    let place = |status: Status| match status {
        Status::Playing(cursor) => cursor.seconds,
        other => panic!("{other:?}"),
    };
    let mut before = 0.0;
    until(&mut player, |status, _| {
        before = place(status);
        before > 0.1
    });
    let fast = Settings {
        speed: 2.0,
        ..soundfont()
    };
    assert!(player.change_play(&score, &fast).unwrap());
    // Not back to the start, and no jump.
    until(&mut player, |status, p| {
        let now = place(status);
        assert!(now >= before - 0.05 && now < before + 0.5, "{before} {now}");
        before = now;
        p.speed == 2.0
    });
    // The same again leaves the music alone.
    assert!(player.change_play(&score, &fast).unwrap());
    assert!(player.next.is_none());
}

#[test]
fn a_change_keeps_the_trainers_step_unless_it_names_one() {
    let score = score("gp5/repeat-close.gp5");
    let mut player = player();
    let settings = Settings {
        trainer: short_loop().trainer.map(|t| Trainer {
            from: 0.5,
            step: 0.5,
            repeats: 9,
            ..t
        }),
        looping: Some(0..2),
        ..soundfont()
    };
    let at = |step| Settings {
        trainer: settings.trainer.map(|t| Trainer { at: step, ..t }),
        ..settings.clone()
    };
    // As after a pause: from the third step.
    player.play(&score, 0, &at(Some(2))).unwrap();
    until(&mut player, |_, p| {
        p.trainer.unwrap().step == 3 && p.speed == 1.5
    });
    // The metronome comes on; an edit is heard; then one step up.
    let clicks = Settings {
        metronome: true,
        ..at(None)
    };
    assert!(player.change_play(&score, &clicks).unwrap());
    until(&mut player, |_, p| {
        assert_eq!(p.trainer.unwrap().step, 3);
        true
    });
    assert!(player.recue(&score).unwrap());
    let up = Settings {
        metronome: true,
        ..at(Some(3))
    };
    std::thread::sleep(Duration::from_millis(60));
    until(&mut player, |_, p| {
        assert_eq!(p.trainer.unwrap().step, 3);
        true
    });
    assert!(player.change_play(&score, &up).unwrap());
    until(&mut player, |_, p| {
        p.trainer.unwrap().step == 4 && p.speed == 2.0
    });
}

#[test]
fn a_change_during_the_count_in_counts_again() {
    let score = score("gp5/repeat-close.gp5");
    let mut player = player();
    let settings = Settings {
        count_in: 1,
        ..soundfont()
    };
    player.play(&score, 1, &settings).unwrap();
    until(&mut player, |status, _| {
        matches!(status, Status::CountIn { .. })
    });
    let faster = Settings {
        speed: 1.5,
        ..settings
    };
    assert!(player.change_play(&score, &faster).unwrap());
    until(&mut player, |status, p| {
        assert!(matches!(
            status,
            Status::CountIn {
                bar: 1,
                bars: 1,
                ..
            }
        ));
        p.speed == 1.5
    });
    assert_eq!(player.active().unwrap().0, PlayFrom::bar(1));
}

#[test]
fn a_new_play_starts_at_its_start_from_the_first_look_on() {
    let score = score("gp5/repeat-close.gp5");
    let mut player = player();
    let fast = Settings {
        speed: 3.0,
        ..soundfont()
    };
    player.play(&score, 0, &fast).unwrap();
    until(
        &mut player,
        |status, _| matches!(status, Status::Playing(c) if c.seconds > 1.0),
    );
    player.pause();
    player.play(&score, 0, &fast).unwrap();
    match player.status() {
        Status::Playing(cursor) => assert!(cursor.seconds < 0.5, "{cursor:?}"),
        other => panic!("{other:?}"),
    }
}
