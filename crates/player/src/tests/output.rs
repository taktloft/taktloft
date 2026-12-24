// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The output device (#203), on pretend devices ([`audio::FakeOutputs`]) that run a callback
//! like a real one: another device, buffer or mode while the music plays, a device that is
//! missing or goes away, and the test sound.

use super::swells::sine_font;
use super::*;
use crate::output::Plucks;

fn device(id: &str, rate: u32) -> FakeDevice {
    FakeDevice::new(id, &format!("The {id}"), rate)
}

/// A player on pretend devices, of which the first is the system's default.
fn player(devices: Vec<FakeDevice>) -> (Player, FakeOutputs) {
    let outputs = FakeOutputs::new(devices);
    let request = OutputRequest {
        fake: Some(outputs.clone()),
        ..OutputRequest::default()
    };
    (Player::new(sine_font(), request), outputs)
}

fn choice(id: &str) -> OutputChoice {
    OutputChoice {
        id: Some(id.to_string()),
        name: Some(format!("The {id}")),
        ..OutputChoice::default()
    }
}

/// The device that plays, its rate, and what was given up.
fn plays_on(player: &Player) -> (String, u32, Option<Fallback>) {
    let o = player.output().expect("an output opened");
    (o.device.clone(), o.sample_rate, o.fallback)
}

/// The seconds of the song that are playing, once they are past `past`.
fn seconds(player: &mut Player, past: f64) -> f64 {
    let started = Instant::now();
    loop {
        match player.status() {
            Status::Playing(cursor) if cursor.seconds > past => return cursor.seconds,
            status => assert!(
                started.elapsed() < Duration::from_secs(5),
                "{status:?} instead of playing past {past} s"
            ),
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn demo() -> Score {
    score("gp5/repeat-close.gp5")
}

#[test]
fn another_device_takes_over_where_the_music_is() {
    let score = demo();
    let (mut player, _) = player(vec![device("speakers", 48_000), device("phones", 44_100)]);
    player.play(&score, 1, &soundfont()).unwrap();
    assert_eq!(plays_on(&player), ("The speakers".into(), 48_000, None));
    let before = seconds(&mut player, 0.0);
    let before = seconds(&mut player, before + 0.1);

    player.set_output(&score, choice("phones")).unwrap();
    assert_eq!(plays_on(&player), ("The phones".into(), 44_100, None));
    let after = seconds(&mut player, 0.0);
    assert!(
        after >= before - 0.05 && after < before + 1.0,
        "from {before} s to {after} s"
    );
    seconds(&mut player, after);
    assert_eq!(player.output_choice(), choice("phones"));
    // The settings go with it, without another count-in.
    let (from, settings) = player.active().unwrap();
    assert!(from.occurrence.is_some());
    assert_eq!(settings.sounds, soundfont().sounds);

    // The same choice again doesn't interrupt anything.
    let position = player.engine.as_ref().unwrap().position();
    player.set_output(&score, choice("phones")).unwrap();
    assert!(player.engine.as_ref().unwrap().position() >= position);
}

#[test]
fn a_change_during_the_count_in_starts_it_again() {
    let score = demo();
    let (mut player, _) = player(vec![device("speakers", 48_000), device("phones", 48_000)]);
    let settings = Settings {
        count_in: true,
        ..soundfont()
    };
    player.play(&score, 0, &settings).unwrap();
    assert!(matches!(player.status(), Status::CountIn { .. }));
    player.set_output(&score, choice("phones")).unwrap();
    assert!(matches!(player.status(), Status::CountIn { .. }));
}

#[test]
fn a_missing_device_falls_back_to_the_default_until_it_is_there_again() {
    let score = demo();
    let (mut player, outputs) = player(vec![device("speakers", 48_000)]);
    // Known at once, before anything plays.
    player.set_output(&score, choice("phones")).unwrap();
    let fallback = ("The speakers".into(), 48_000, Some(Fallback::Device));
    assert_eq!(plays_on(&player), fallback);
    player.play(&score, 0, &soundfont()).unwrap();
    assert_eq!(plays_on(&player), fallback);
    seconds(&mut player, 0.0);
    // The choice stays, and plays once the device is plugged in.
    assert_eq!(player.output_choice(), choice("phones"));
    outputs.plug(device("phones", 44_100));
    player.play(&score, 0, &soundfont()).unwrap();
    assert_eq!(plays_on(&player), ("The phones".into(), 44_100, None));
}

#[test]
fn an_unplugged_device_hands_the_music_to_the_default() {
    let score = demo();
    let (mut player, outputs) = player(vec![device("speakers", 48_000), device("phones", 44_100)]);
    let id = player
        .add_amp(1, 0, 0, AmpSettings::preset(amp::Preset::Crunch))
        .unwrap();
    player.set_output(&score, choice("phones")).unwrap();
    player.play(&score, 0, &soundfont()).unwrap();
    let before = seconds(&mut player, 0.1);
    assert!(!player.output_lost());

    outputs.unplug("phones");
    let started = Instant::now();
    while !player.output_lost() {
        assert!(started.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(2));
    }
    let started = Instant::now();
    player.restart_output(&score).unwrap();
    // The device that is gone isn't waited for.
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(
        plays_on(&player),
        ("The speakers".into(), 48_000, Some(Fallback::Device))
    );
    let after = seconds(&mut player, 0.0);
    assert!(after >= before - 0.05 && after < before + 1.0);
    // The inserts of the graph that was on it are still there.
    assert!(player.inserts().find(id).is_some());

    // Unplugged while nothing plays: the next play opens the output again.
    player.pause();
    outputs.unplug("speakers");
    outputs.plug(device("hdmi", 32_000));
    while !player.output_lost() {
        std::thread::sleep(Duration::from_millis(2));
    }
    player.play(&score, 0, &soundfont()).unwrap();
    assert_eq!(plays_on(&player).0, "The hdmi");
    seconds(&mut player, 0.0);
}

#[test]
fn without_any_device_playing_fails_and_nothing_is_left_hanging() {
    let score = demo();
    let (mut player, outputs) = player(vec![device("speakers", 48_000)]);
    player.play(&score, 0, &soundfont()).unwrap();
    outputs.unplug("speakers");
    while !player.output_lost() {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(player.restart_output(&score).is_err());
    assert_eq!(player.status(), Status::Stopped);
    assert!(player.play(&score, 0, &soundfont()).is_err());
    outputs.plug(device("speakers", 48_000));
    player.play(&score, 0, &soundfont()).unwrap();
    seconds(&mut player, 0.0);
}

#[test]
fn a_refused_mode_or_buffer_is_given_up_not_the_device() {
    let score = demo();
    let mut picky = device("phones", 48_000);
    picky.exclusive = false;
    picky.smallest_buffer = 256;
    let (mut player, _) = player(vec![device("speakers", 48_000), picky]);
    player.prepare(&score, &soundfont()).unwrap();
    let mut ask = |exclusive, buffer_frames| {
        let choice = OutputChoice {
            exclusive,
            buffer_frames,
            ..choice("phones")
        };
        player.set_output(&score, choice).unwrap();
        let (device, _, fallback) = plays_on(&player);
        assert_eq!(device, "The phones");
        fallback
    };
    assert_eq!(ask(false, Some(256)), None);
    assert_eq!(ask(false, Some(64)), Some(Fallback::Buffer));
    assert_eq!(ask(true, Some(256)), Some(Fallback::Exclusive));
    assert_eq!(ask(false, None), None);
}

#[test]
fn the_test_sound_plays_and_makes_way_for_the_song() {
    let score = demo();
    let (mut player, _) = player(vec![device("speakers", 48_000)]);
    player.play(&score, 0, &soundfont()).unwrap();
    assert!(player.test_sound().is_err(), "not over the music");
    player.pause();
    player.test_sound().unwrap();
    assert!(player.test.is_some());
    assert_eq!(player.status(), Status::Stopped);
    player.play(&score, 0, &soundfont()).unwrap();
    assert!(player.test.is_none());
    seconds(&mut player, 0.0);
}

#[test]
fn the_test_sound_is_heard_and_dies_away() {
    let mut plucks = Plucks::new(48_000.0);
    let mut render = |events: &[audio::Event]| {
        let (mut l, mut r) = (vec![0.0; 1024], vec![0.0; 1024]);
        plucks.process(events, &mut l, &mut r);
        assert_eq!(l, r);
        l.iter().fold(0.0_f32, |m, x| m.max(x.abs()))
    };
    let on = |frame| audio::Event {
        frame,
        kind: EventKind::NoteOn {
            channel: 0,
            key: 52,
            velocity: 0.8,
        },
    };
    assert_eq!(render(&[]), 0.0);
    let peak = render(&[on(10)]);
    assert!((0.1..0.5).contains(&peak), "{peak}");
    for _ in 0..100 {
        render(&[]);
    }
    assert!(render(&[]) < 0.001);
}
