// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An edit is heard (#768): through the commands of the UI, on the fake output device, by the
//! mixer's peaks.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;

use super::sound_tests::{Quiet, app_with_sounds_and, edit};
use super::tests::run;
use super::{App, lock};

/// The loudest each track has been until one is heard or `within` is over, by track.
fn peaks(app: &Arc<App>, within: Duration) -> Vec<f32> {
    let until = Instant::now() + within;
    let mut peaks: Vec<f32> = Vec::new();
    loop {
        if let Some(meters) = lock(&app.player).meters() {
            peaks.resize(meters.tracks.len().max(peaks.len()), 0.0);
            for (peak, now) in peaks.iter_mut().zip(&meters.tracks) {
                *peak = peak.max(now[0]).max(now[1]);
            }
        }
        if peaks.iter().any(|&p| p > 0.0) || Instant::now() >= until {
            return peaks;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn silent(peaks: &[f32]) -> bool {
    peaks.iter().all(|&p| p == 0.0)
}

#[test]
fn an_edit_is_heard_on_its_track_alone_when_the_setting_is_on() {
    use engine::edit::EditCode::{RemoveNote, Undo};
    let app = app_with_sounds_and("audition", Box::new(Quiet));

    // Off, as an app starts until the UI says otherwise.
    edit(&app, RemoveNote);
    assert!(silent(&peaks(&app, Duration::from_millis(300))));
    edit(&app, Undo);

    run(&app, "set_audition", json!({"on": true})).unwrap();
    run(&app, "set_mixer", json!({"track": 0, "mute": true})).unwrap();
    edit(&app, RemoveNote);
    let heard = peaks(&app, Duration::from_secs(10));
    assert!(heard[0] > 0.0, "muted or not, the edit is heard: {heard:?}");
    assert!(silent(&heard[1..]), "{heard:?}");
    // It is no play.
    let status = lock(&app.player).status();
    assert_eq!(status, player::Status::Stopped);
}

#[test]
fn nothing_is_auditioned_while_the_song_plays() {
    use engine::edit::EditCode::RemoveNote;
    let app = app_with_sounds_and("audition-playing", Box::new(Quiet));
    // The place of a removed chord note: the engine names it.
    let audition = app
        .with_engine(|engine| {
            let score = engine.document().score();
            let staff = &score.tracks[0].staves[0];
            let cursor = engine::edit::CursorRef {
                staff: staff.id,
                bar: score.master_bars[0].id,
                beat: Some(staff.bars[0].voices[0].beats[0].id),
                voice: 0,
                string: 1,
            };
            let command = engine::edit::EditCommand::new(RemoveNote, cursor);
            engine.edit(&engine::edit::encode_edit(&command)).unwrap();
            let place = engine.take_audition().unwrap();
            player::Audition::of(engine.document().score(), &place)
        })
        .unwrap()
        .unwrap();
    run(&app, "play", json!({"bar": 0})).unwrap();
    assert_eq!(lock(&app.player).audition(&audition), Ok(None));
    run(&app, "pause", json!({})).unwrap();
    let number = lock(&app.player).audition(&audition).unwrap();
    assert!(number.is_some());
}
