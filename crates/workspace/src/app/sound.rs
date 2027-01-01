// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's commands: playback, the mixer, plugin inserts, sounds, the free instruments
//! and the measurements of playback the desktop app prints.

use std::sync::atomic::Ordering;
use std::sync::{Arc, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::request::number;
use super::{App, Failure, Reply, Request, SaveAsk, SaveKind, lock};

type Answer = Result<Reply, Failure>;

/// How long the first sound may take to be reported before it is given up on.
const FIRST_SOUND_TIMEOUT: Duration = Duration::from_secs(5);

/// Where the time of a play went, for [`App::report_first_sound`].
struct PlayTimes {
    /// When the play command arrived.
    pressed: Instant,
    /// Copying the score.
    copied: Duration,
    /// Waiting for the player, which an opening song may hold (it restores plugins).
    locked: Duration,
    /// The player's parts (SoundFont wait, compile, device, instruments, stream, sequences).
    player: player::PlayTimes,
    /// When the player had cued the music.
    returned: Instant,
    /// Whether the SoundFont was still loading when the command arrived.
    font_loading: bool,
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

impl App {
    /// Gets playback of the song just opened (`number`, see `latest_open`) ready in the
    /// background, if the host wants that: the instruments, the mixer and the device's stream
    /// (paused), so the first play only compiles and cues the music (plan §16, "play → first
    /// sound"). Waits for the SoundFont without holding the player; gives up when another
    /// song has been opened since.
    pub(super) fn prepare_playback(self: &Arc<Self>, number: u64) {
        if !self.options.prepare_playback {
            return;
        }
        let app = Arc::clone(self);
        std::thread::spawn(move || app.prepare_now(number));
    }

    /// What [`App::prepare_playback`] does.
    pub(super) fn prepare_now(&self, number: u64) {
        loop {
            let other = || self.latest_open.load(Ordering::SeqCst) != number;
            if other() {
                return;
            }
            if lock(&self.player).font_loading() {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            let Ok((score, mut session)) = self.player_and_score() else {
                return;
            };
            if other() {
                return;
            }
            let tests = &self.options.test_inserts;
            if number == 1 && !tests.is_empty() {
                let started = Instant::now();
                match session.add_test_inserts(&score, tests) {
                    Ok(0) => self.print("test inserts: none added, the song already has inserts"),
                    Ok(added) => self.print(&format!(
                        "test inserts: {added} added ({} on each of {} tracks) in {:.0} ms",
                        tests.join(" → "),
                        score.tracks.len(),
                        ms(started.elapsed())
                    )),
                    Err(error) => self.print(&format!("test inserts: {error}")),
                }
            }
            let started = Instant::now();
            match session.prepare(&score) {
                Ok(()) => self.print(&format!(
                    "playback prepared in {:.1} ms, process start + {:.0} ms: {}",
                    ms(started.elapsed()),
                    ms(self.started.elapsed()),
                    session.instruments_summary()
                )),
                Err(error) => self.print(&format!("preparing playback: {error}")),
            }
            return;
        }
    }

    /// Prints when the SoundFont has finished loading and how long it took, to tell from the
    /// report whether a play could have come while it loaded. Doesn't wait for the player
    /// while something else holds it.
    pub fn report_font_loaded(self: &Arc<Self>) {
        let app = Arc::clone(self);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(10));
                let mut session = match app.player.try_lock() {
                    Ok(session) => session,
                    Err(std::sync::TryLockError::WouldBlock) => continue,
                    Err(std::sync::TryLockError::Poisoned(_)) => return,
                };
                if let Some((took, done)) = session.font_loaded() {
                    drop(session);
                    app.print(&format!(
                        "SoundFont loaded in {:.0} ms, process start + {:.0} ms",
                        ms(took),
                        ms(done.duration_since(app.started))
                    ));
                    return;
                }
                if !session.font_loading() {
                    return;
                }
            }
        });
    }

    /// Prints how long it took from the play command until its first block is heard (plan
    /// §16, "play → first sound"), once the audio thread has played it, and where the time
    /// went.
    fn report_first_sound(self: &Arc<Self>, times: PlayTimes) {
        let app = Arc::clone(self);
        std::thread::spawn(move || {
            let since_start = |at: Instant| ms(at.duration_since(app.started));
            while times.pressed.elapsed() < FIRST_SOUND_TIMEOUT {
                std::thread::sleep(Duration::from_millis(1));
                let mut session = lock(&app.player);
                let Some((heard, latency)) = session.first_sound() else {
                    continue;
                };
                let font = session.font_loaded();
                drop(session);
                // `Engine::play` cleared the last play's value, so this is this play's. The
                // callback may have started a moment before the command came (saturates to 0).
                let latency = if latency > 0.0 {
                    format!("{:.1} ms", latency * 1000.0)
                } else {
                    "not reported".into()
                };
                let p = &times.player;
                let font = match font {
                    Some((took, done)) => format!(
                        "loaded in {:.0} ms, at process start + {:.0} ms",
                        ms(took),
                        since_start(done)
                    ),
                    None => "not loaded".into(),
                };
                app.print(&format!(
                    "play → first sound {:.1} ms, at process start + {:.0} ms: score copy {:.1}, waiting for the player {:.1}, SoundFont {:.1}, drum kit {:.1}, compile {:.1}, device {:.1}, instruments {:.1}, stream {:.1}, sequences {:.1}, first block {:.1} ms (output latency {latency}); SoundFont {} at the press, {font}",
                    ms(heard.duration_since(times.pressed)),
                    since_start(times.pressed),
                    ms(times.copied),
                    ms(times.locked),
                    ms(p.font_wait),
                    ms(p.kit_wait),
                    ms(p.compile),
                    ms(p.device),
                    ms(p.instruments),
                    ms(p.stream),
                    ms(p.sequences),
                    ms(heard.duration_since(times.returned)),
                    if times.font_loading {
                        "still loading"
                    } else {
                        "loaded"
                    },
                ));
                return;
            }
        });
    }

    /// Prints how the audio callback did since the music started (load, overruns, late
    /// callbacks, driver errors), once per play: when it is paused or has ended.
    fn report_audio(&self, session: &player::Session) {
        if !self.options.measure {
            return;
        }
        let Some(start) = lock(&self.play_stats).take() else {
            return;
        };
        let Some(now) = session.audio_stats() else {
            return;
        };
        let delta = now.snapshot.since(&start);
        let h = delta.load_histogram;
        let errors = if now.errors.is_empty() {
            "none".to_string()
        } else {
            now.errors.join(", ")
        };
        self.print(&format!(
            concat!(
                "audio while playing: {:.1} s, buffers {}–{} frames at {} Hz; ",
                "load {:.1} % average; callbacks by load <10% {}, <25% {}, <50% {}, <75% {}, ",
                "<100% {}, overrun {}; late callbacks {}; driver xruns {}, errors {} ",
                "(kinds since the device opened: {})"
            ),
            delta.frames as f64 / now.sample_rate,
            delta.min_frames,
            delta.max_frames,
            now.sample_rate,
            delta.average_load_percent(now.sample_rate),
            h[0],
            h[1],
            h[2],
            h[3],
            h[4],
            h[5],
            delta.late_callbacks,
            delta.xruns,
            delta.errors,
            errors,
        ));
    }

    /// Loads the SoundFont and the drum kit the app uses and prints where they came from and
    /// how long loading took. False if either can't be loaded.
    pub fn check_sounds(&self) -> bool {
        let path = |p: &Option<std::path::PathBuf>| {
            p.as_ref()
                .map_or_else(|| "none".into(), |p| p.display().to_string())
        };
        self.print(&format!("SoundFont: {}", path(&self.font)));
        let started = Instant::now();
        let mut ok = true;
        let mut session = lock(&self.player);
        match session.wait_for_font() {
            Ok(()) => self.print(&format!(
                "loaded in {:.2} s",
                started.elapsed().as_secs_f64()
            )),
            Err(error) => {
                self.print(&format!("not usable: {error}"));
                ok = false;
            }
        }
        let kit_path = path(&self.kit);
        match session.wait_for_kit() {
            Ok(kit) => {
                let info = kit.info();
                self.print(&format!(
                    "kit: {kit_path}, loaded in {:.2} s, {} regions, {} samples, {:.1} MB decoded",
                    info.load_time.as_secs_f64(),
                    info.regions,
                    info.samples,
                    info.bytes as f64 / 1e6
                ));
                for warning in &info.warnings {
                    self.print(&format!("kit warning: {warning}"));
                }
            }
            Err(error) => {
                self.print(&format!("kit: {kit_path}: not usable: {error}"));
                ok = false;
            }
        }
        ok
    }

    /// The player in step with the song's tracks, and a copy of the score ([`App::in_step`]).
    fn player_and_score(&self) -> Result<(model::Score, MutexGuard<'_, player::Session>), Failure> {
        self.in_step(|song| song.engine.document().score().clone())
    }

    /// What `read` says about the player and the song's score, by the tracks' positions.
    fn player_read(
        &self,
        read: impl FnOnce(&mut player::Session, &model::Score) -> Result<String, String>,
    ) -> Result<String, Failure> {
        let (score, mut session) = self.player_and_score()?;
        let text = read(&mut session, &score);
        self.tell_song(&mut session);
        text.map_err(Failure::Invalid)
    }

    /// [`App::player_read`] of what the plugins' windows belong to: knobs turned there become
    /// steps (#923), and the answer has the number of the latest.
    fn player_look(
        &self,
        read: impl FnOnce(&mut player::Session, &model::Score) -> String,
    ) -> Answer {
        let mut step = None;
        let json = self.player_read(|session, score| {
            step = self.take_knobs(session);
            Ok(read(session, score))
        })?;
        Ok(Reply::JsonText(with_step(json, step)))
    }

    /// Runs `f` on the player with the song's score, then writes what the player changed into
    /// the song. Answers with `answer`'s JSON.
    fn player_change(
        &self,
        f: impl FnOnce(&mut player::Session, &model::Score) -> Result<(), String>,
        answer: impl FnOnce(&mut player::Session, &model::Score) -> String,
    ) -> Answer {
        let (score, mut session) = self.player_and_score()?;
        let done = f(&mut session, &score).map(|()| answer(&mut session, &score));
        self.tell_song(&mut session);
        Ok(Reply::JsonText(done?))
    }

    /// [`App::player_change`] for what undo takes back (#867): the answer also has the number
    /// of the `step`, if one was made.
    fn player_step(
        &self,
        f: impl FnOnce(&mut player::Session, &model::Score) -> Result<(), String>,
        answer: impl FnOnce(&mut player::Session, &model::Score) -> String,
    ) -> Answer {
        let (score, mut session) = self.player_and_score()?;
        // What the song was never told (the amps its tracks got) isn't part of the step.
        if let Some(state) = session.take_unsaid() {
            self.write_settings(&mut session, &state);
        }
        // Nor is what was set in the plugins' own windows since the last time: a plugin that goes
        // is to come back with it, also once another song was open.
        session.save_settings();
        self.tell_song(&mut session);
        self.take_knobs(&mut session);
        let done = f(&mut session, &score).map(|()| answer(&mut session, &score));
        let step = self.tell_step(&mut session);
        Ok(Reply::JsonText(with_step(done?, step)))
    }

    /// [`App::tell_song`] as an undo step, whose number is the answer.
    fn tell_step(&self, session: &mut player::Session) -> Option<u64> {
        // An edit can have changed the song just now: the player follows it and tells again.
        for _ in 0..3 {
            let changed = session.take_changed()?;
            let mut step = None;
            if self.write_with(session, |song| step = song.take_player_step(&changed)) {
                return step;
            }
            self.follow_song(session, &mut |_| ()).ok()?;
        }
        None
    }
}

/// `json` (an object) with the number of the undo step that was made.
fn with_step(json: String, step: Option<u64>) -> String {
    match (step, json.strip_prefix('{')) {
        (Some(step), Some(rest)) => format!("{{\"step\":{step},{rest}"),
        _ => json,
    }
}

/// Starts playback at master bar `bar` (0-based): at beat `beat` of it (its text ID) if
/// given, else `offset` whole notes into it; `speed`, `metronome`, `countIn` and the other
/// settings of `player::settings_from`, and
/// `loopFrom..=loopTo` to loop those bars, from the beat `loopFromBeat` to the end of the
/// beat `loopToBeat` if given (#614). With `keep`, music that plays goes on where it is with
/// the loop, the speed and the metronome given, and only otherwise starts at `bar`.
pub fn play(app: &Arc<App>, request: &Request) -> Answer {
    let pressed = Instant::now();
    let bar = request.number("bar").unwrap_or(0.0) as usize;
    let beat = request.text("beat");
    // A copy, so the document stays free for edits while the SoundFont may still be loading.
    // The loop's first and last beat (`loopFromBeat`, `loopToBeat`, text IDs): it starts
    // where the first starts and ends where the last ends; without, at the bar's start/end.
    let loop_from = request.number("loopFrom").map(|bar| bar as usize);
    let loop_to = request.number("loopTo").map(|bar| bar as usize);
    let loop_from_beat = request
        .text("loopFromBeat")
        .and_then(|t| model::Id::parse(&t));
    let loop_to_beat = request
        .text("loopToBeat")
        .and_then(|t| model::Id::parse(&t));
    // The player follows the song first, so every track has its own sound (#858).
    let mut copied = Duration::ZERO;
    let locking = Instant::now();
    let ((score, onset, loop_start, loop_end), mut session) = app.in_step(|song| {
        let copying = Instant::now();
        let engine = &mut song.engine;
        let onset = beat
            .as_deref()
            .and_then(model::Id::parse)
            .and_then(|beat| engine.beat_onset(bar, beat));
        let loop_start = loop_from
            .zip(loop_from_beat)
            .and_then(|(bar, beat)| engine.beat_span(bar, beat))
            .map(|(start, _)| start);
        let loop_end = loop_to
            .zip(loop_to_beat)
            .and_then(|(bar, beat)| engine.beat_span(bar, beat))
            .map(|(_, end)| end);
        let found = (
            engine.document().score().clone(),
            onset,
            loop_start,
            loop_end,
        );
        copied = copying.elapsed();
        found
    })?;
    let locked = locking.elapsed().saturating_sub(copied);
    let from = player::PlayFrom {
        bar,
        offset: onset.or_else(|| request.number("offset")).unwrap_or(0.0),
        occurrence: None,
    };
    let mut settings = player::settings_from(|name| request.number(name));
    settings.loop_start = loop_start.unwrap_or(0.0);
    settings.loop_end = loop_end;
    let font_loading = session.font_loading();
    // `keep`: the loop, the speed or the metronome changed while the music plays; it goes on
    // where it is.
    if request.number("keep").is_some_and(|k| k != 0.0)
        && session
            .change_play(&score, &settings)
            .map_err(Failure::Internal)?
    {
        return Ok(Reply::Empty);
    }
    session
        .play(&score, from, &settings)
        .map_err(Failure::Internal)?;
    let times = PlayTimes {
        pressed,
        copied,
        locked,
        player: session.play_times(),
        returned: Instant::now(),
        font_loading,
    };
    let stats = session.audio_stats().map(|s| s.snapshot);
    // Before the player is let go: the next edit is cued into the music.
    app.playing.store(true, Ordering::Relaxed);
    drop(session);
    *lock(&app.play_stats) = stats;
    if app.options.measure {
        app.report_first_sound(times);
    }
    Ok(Reply::Empty)
}

pub fn pause(app: &Arc<App>, _: &Request) -> Answer {
    app.playing.store(false, Ordering::Relaxed);
    let mut session = lock(&app.player);
    app.report_audio(&session);
    session.pause();
    drop(session);
    // Pausing asks the plugins for their state again.
    app.sync_song();
    Ok(Reply::Empty)
}

/// Where playback is, as JSON (`player::status_json`), with the peak levels since the last
/// call while playing. Asked on every frame while playing.
pub fn playback(app: &Arc<App>, _: &Request) -> Answer {
    let mut session = lock(&app.player);
    if session.output_lost() {
        // The device is gone: the music goes on, on the system's default one (#203).
        drop(session);
        let score;
        (score, session) = app.player_and_score()?;
        if let Err(error) = session.recover_output(&score) {
            app.playing.store(false, Ordering::Relaxed);
            return Err(Failure::Internal(error));
        }
    }
    let status = session.status();
    if status == player::Status::Stopped {
        app.playing.store(false, Ordering::Relaxed);
        app.report_audio(&session);
    }
    let meters = session.meters();
    let practice = session.practice();
    let output = session.output_problem();
    drop(session);
    Ok(Reply::JsonText(app.with_engine(|engine| {
        player::status_json(
            status,
            practice,
            |bar, offset| engine.playhead_x(bar, offset),
            meters.as_ref(),
            output,
        )
    })?))
}

/// The output devices, the one that plays and what is wrong with the choice, as JSON
/// (`player::api::AudioOutput`).
pub fn audio_output(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(lock(&app.player).audio_output_json()))
}

/// Plays on the device `id` (named `name`; the system's default without) from now on, with a
/// buffer of `buffer` frames (the device's own without) and, on Windows, `exclusive`ly. Music
/// that plays goes on from where it is. The UI keeps the choice and sends it at its start.
/// Answers like `audio_output`.
pub fn set_audio_output(app: &Arc<App>, request: &Request) -> Answer {
    let text = |name| request.text(name).filter(|t| !t.is_empty());
    let id = text("id");
    let choice = player::OutputChoice {
        name: id.is_some().then(|| text("name")).flatten(),
        id,
        exclusive: request.flag("exclusive").unwrap_or(false),
        buffer_frames: request
            .number("buffer")
            .filter(|n| (16.0..=16_384.0).contains(n))
            .map(|n| n as u32),
    };
    let (score, mut session) = app.player_and_score()?;
    session
        .set_output(&score, choice)
        .map_err(Failure::Internal)?;
    Ok(Reply::JsonText(session.audio_output_json()))
}

/// Plays a few notes on the chosen output; refused while music plays. Answers like
/// `audio_output`.
pub fn test_sound(app: &Arc<App>, _: &Request) -> Answer {
    let mut session = lock(&app.player);
    if session.status() != player::Status::Stopped {
        return Err(Failure::Busy("the music is playing".into()));
    }
    session.test_sound().map_err(Failure::Internal)?;
    Ok(Reply::JsonText(session.audio_output_json()))
}

/// The input devices there are (`player::api::AudioInputs`).
pub fn audio_inputs(app: &Arc<App>, _: &Request) -> Answer {
    let inputs = lock(&app.tuner).inputs();
    Ok(Reply::Value(json!(inputs)))
}

/// What the tuner hears (`player::api::TunerStatus`) of the `strings` (MIDI notes) on the
/// input `id` (named `name`; the system's default without), `channel` (from 0; all of them
/// together without), with A4 at `a4` Hz; with `one`, of one string at a time. The first call opens the input; the panel asks again
/// and again, and the input is closed by `tuner_stop` or when nobody asks any more.
pub fn tuner(app: &Arc<App>, request: &Request) -> Answer {
    let text = |name| request.text(name).filter(|t| !t.is_empty());
    let id = text("id");
    let wanted = player::TunerRequest {
        input: player::InputChoice {
            name: id.is_some().then(|| text("name")).flatten(),
            channel: request.number("channel").map(|n| n as u16),
            id,
        },
        strings: request
            .numbers("strings")
            .unwrap_or_default()
            .into_iter()
            .filter(|&n| n < 128)
            .take(16)
            .map(|n| n as u8)
            .collect(),
        a4: request
            .number("a4")
            .filter(|hz| (400.0..=480.0).contains(hz))
            .unwrap_or(440.0),
        one: request.flag("one").unwrap_or(false),
    };
    Ok(Reply::Value(json!(lock(&app.tuner).listen(&wanted))))
}

/// Closes the tuner's input.
pub fn tuner_stop(app: &Arc<App>, _: &Request) -> Answer {
    lock(&app.tuner).stop();
    Ok(Reply::Empty)
}

/// The beat of voice `voice` of staff `staff` (text ID) that plays `offset` whole notes into
/// master bar `bar`: its text ID, or `null` (`Engine::beat_at`).
pub fn beat_at(app: &Arc<App>, request: &Request) -> Answer {
    let Some(staff) = request.text("staff").as_deref().and_then(model::Id::parse) else {
        return Ok(Reply::Value(Value::Null));
    };
    let beat = app.with_engine(|engine| {
        engine.beat_at(
            request.number("bar").unwrap_or(0.0) as usize,
            request.number("offset").unwrap_or(0.0),
            staff,
            request.number("voice").unwrap_or(0.0) as u8,
        )
    })?;
    Ok(Reply::Value(
        beat.map_or(Value::Null, |id| Value::String(id.to_string())),
    ))
}

/// The mixer of the open song as JSON (`player::MixState::to_json`): decibels, pan, mute,
/// solo per track and the master.
pub fn mixer(app: &Arc<App>, _: &Request) -> Answer {
    app.player_read(|session, score| Ok(session.mixer(score).to_json()))
        .map(Reply::JsonText)
}

/// Changes the mixer, heard at once while playing: `track` and any of `volume` (dB), `pan`,
/// `mute`, `solo`; `master` and `metronome` (dB) need no track. Answers with the mixer.
pub fn set_mixer(app: &Arc<App>, request: &Request) -> Answer {
    let (track, update) = player::update_from(|name| request.number(name));
    app.player_change(
        |session, score| {
            session.set_mixer(score, track, &update);
            Ok(())
        },
        |session, score| session.mixer(score).to_json(),
    )
}

/// A fader or pan knob was let go (#863): the change since `volume`, `pan` or (without a
/// `track`) `master`, the values before it, becomes one undo step. Answers with the step's
/// number, or null if nothing changed: `{"step": 12}`. With `routing`, what moved is a bus's
/// fader or pan, or an input's trim (the action `route` with `hold`, see [`insert_change`]).
pub fn mixer_step(app: &Arc<App>, request: &Request) -> Answer {
    let (track, before) = player::update_from(|name| request.number(name));
    let (channel, mut player) = app.in_step(|song| match track {
        None => Some(None),
        Some(track) => {
            let tracks = &song.engine.document().score().tracks;
            tracks.get(track).map(|t| Some(t.id))
        }
    })?;
    // What the player still has to tell the song goes into it first.
    app.tell_song(&mut player);
    let step = match channel {
        _ if request.flag("routing") == Some(true) => {
            app.with_engine(engine::Engine::record_held_routing)?
        }
        None => None,
        Some(id) => app.with_song(|song| {
            let volume = if id.is_some() {
                before.volume_db
            } else {
                before.master_db
            };
            song.engine.record_levels(id, volume, before.pan)
        })?,
    };
    drop(player);
    Ok(Reply::Value(serde_json::json!({ "step": step })))
}

/// The installed plugins that can be inserts as JSON (`player::Catalog::to_json`); the first
/// call starts scanning in the background if there is no cache.
pub fn plugins(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(lock(&app.player).plugins_json()))
}

/// Scans for plugins again, in the background.
pub fn rescan_plugins(app: &Arc<App>, _: &Request) -> Answer {
    lock(&app.player).rescan_plugins();
    Ok(Reply::Empty)
}

/// The plugin inserts of the open song as JSON (`player::Session::inserts_json`).
pub fn inserts(app: &Arc<App>, _: &Request) -> Answer {
    app.player_look(|session, score| session.inserts_json(score))
}

/// Puts the plugin with catalog key `plugin` (`builtin:amp`: the built-in amp, with the
/// amp `preset` if one is named) on `track` (none or `master`: the master) at `index`
/// (default: the end), heard at once while playing. Loading takes as long as the plugin needs.
/// Answers with the inserts.
pub fn insert_add(app: &Arc<App>, request: &Request) -> Answer {
    let track = request.number("track").map(|t| t as usize);
    let index = request.number("index").map(|i| i as usize);
    let plugin = request.text("plugin").unwrap_or_default();
    let preset = request.text("preset");
    app.player_step(
        |session, score| {
            session
                .add_insert(score, track, index, &plugin, preset.as_deref())
                .map(|_| ())
        },
        |session, score| session.inserts_json(score),
    )
}

/// Changes insert `id` (`action`: `remove`, `move` to `to`, `bypass` to `on`, `editor`
/// opening or closing its window with `on` or `open`, `amp`: see [`amp_change`]). Answers
/// with the inserts.
pub fn insert_change(app: &Arc<App>, request: &Request) -> Answer {
    let id = request.number("id").unwrap_or(0.0) as u64;
    let action = request.text("action").unwrap_or_default();
    let channel = request.number("track").map(|v| v as usize);
    if action == "parameters" {
        return app
            .player_read(|session, _| session.parameter_list(channel.unwrap_or(usize::MAX), id))
            .map(Reply::JsonText);
    }
    if action == "saveChain" {
        let data = app.player_read(|session, _| session.export_chain(channel))?;
        if request.flag("download") == Some(true) {
            return Ok(Reply::JsonText(data));
        }
        let ask = SaveAsk {
            kind: SaveKind::Export,
            suggested: "Taktloft",
            chosen: None,
            extension: "tlchain",
            label: "Taktloft Plugin Chain",
            folder: None,
        };
        if let Some(file) = app.host.save_path(&ask)? {
            std::fs::write(file, data).map_err(|e| Failure::Save(e.to_string()))?;
        }
        return Ok(Reply::Empty);
    }
    if action == "amp" {
        return amp_change(app, request, id);
    }
    let on = request
        .flag("on")
        .or_else(|| request.flag("open"))
        .unwrap_or(true);
    let to = request.number("to").unwrap_or(0.0) as usize;
    let change = |session: &mut player::Session, score: &model::Score| {
        let found = || "no such insert".to_string();
        match action.as_str() {
            "copy" => session.copy_insert(score, id, channel, to),
            "loadChain" => session.append_chain(score, channel, &request.json_text("chain")),
            "soloOnly" => session.solo_only(score, channel.ok_or("Missing solo channel")?),
            "route" => session.set_routing(score, &request.json_text("routing")),
            "remove" => session.remove_insert(id).then_some(()).ok_or_else(found),
            "move" => session.move_insert(id, to).then_some(()).ok_or_else(found),
            "bypass" => session
                .set_insert_bypass(id, on)
                .then_some(())
                .ok_or_else(found),
            "editor" => session.set_insert_editor(id, on),
            _ => Err("unknown action".into()),
        }
    };
    let answer = |session: &mut player::Session, score: &model::Score| session.inserts_json(score);
    // A fader that moves is one step when it is let go ([`mixer_step`]).
    let held = request.flag("hold") == Some(true);
    if held {
        app.with_engine(engine::Engine::hold_routing)?;
    }
    if held || matches!(action.as_str(), "editor" | "soloOnly") {
        app.player_change(change, answer)
    } else {
        app.player_step(change, answer)
    }
}

/// Sets the built-in amp `id` (#382): another `preset` (with its own knobs unless knobs come
/// too) and knobs by name (`gain`, `volume`, `bass`, `middle`, `treble`; in `knobs` or at the
/// top). Heard at once. With `commit` (the default) it is one undo step of the song; without,
/// a preview while a knob is dragged.
fn amp_change(app: &Arc<App>, request: &Request, id: u64) -> Answer {
    let preset = request.text("preset");
    let commit = request.flag("commit").unwrap_or(true);
    let (mut score, mut session) = app.player_and_score()?;
    let settings = session
        .amp(id)
        .ok_or("no such amp")?
        .changed(preset.as_deref(), |name| {
            request
                .grouped("knobs", name)
                .and_then(number)
                .map(|v| v as f32)
        })?;
    if commit {
        // The song holds the amp as it was (before any preview), so the step has something
        // to take back.
        session.end_amp_preview(id);
        session.save_settings();
        drop(session);
        app.sync_song();
        // Another edit can have moved the tracks since.
        (score, session) = app.player_and_score()?;
    }
    session.set_amp(id, settings, commit)?;
    let json = session.inserts_json(&score);
    // The player is held until the song has the amp too, so it is still the same song.
    let step = if commit {
        app.tell_step(&mut session)
    } else {
        app.tell_song(&mut session);
        None
    };
    Ok(Reply::JsonText(with_step(json, step)))
}

/// What each track of the open song plays on, and the instruments and the kit that are there
/// to choose from, as JSON (`player::Session::sounds_json`).
pub fn sounds(app: &Arc<App>, _: &Request) -> Answer {
    app.player_look(|session, score| session.sounds_json(score))
}

/// The SoundFont's presets that a track can be given, by bank and program, with their names
/// (#487; the Add Track dialog's variations and kits, #484). Waits for the SoundFont.
pub fn soundfont_presets(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(lock(&app.player).presets_json()))
}

/// Makes `track` play `kind` (`soundfont`, `guitar` (the DI guitar; the old `guitar-clean` is
/// read as it), `kit` or `plugin` with the catalog key `plugin`). There is no `auto` (#482): a
/// track without a choice plays its default, which the sounds name as its choice. Loading a
/// plugin takes as long as the plugin needs; if the music plays it goes on from the current
/// bar. Answers with the sounds.
pub fn set_sound(app: &Arc<App>, request: &Request) -> Answer {
    let track = request.number("track").unwrap_or(0.0) as usize;
    let kind = request
        .text("kind")
        .ok_or_else(|| Failure::Invalid("which sound? (kind)".into()))?;
    let choice = player::SoundChoice::parse(&kind, request.text("plugin").as_deref())
        .filter(|c| *c != player::SoundChoice::Auto)
        .ok_or_else(|| Failure::Invalid(format!("unknown sound {kind:?}")))?;
    app.player_step(
        |session, score| session.set_track_sound(score, track, choice),
        |session, score| session.sounds_json(score),
    )
}

/// Starts (`on`) or ends joining the sound and amp changes to the undo step of the next edit
/// (#523: changing a track's instrument, its sound and its amp is one step). The caller turns
/// it on, makes the edit, changes the sound and amp, and turns it off. Turning it on first
/// writes everything the player has into the song, turning it off what it changed since.
pub fn join_mixer(app: &Arc<App>, request: &Request) -> Answer {
    let on = request.flag("on").unwrap_or(false);
    if on {
        // The song learns everything the player has (also the amps a track got when the song
        // opened), so the step has the old sound and amp to go back to.
        let ((), mut session) = app.in_step(|_| ())?;
        let state = session.full_state();
        app.write_settings(&mut session, &state);
    } else {
        app.sync_song();
    }
    app.with_engine(|engine| engine.join_mixer_to_next_step(on))?;
    Ok(Reply::JsonText("{}".into()))
}

/// Opens or closes (`open`) the window of the instrument plugin of `track`. Answers with the
/// sounds.
pub fn sound_editor(app: &Arc<App>, request: &Request) -> Answer {
    let track = request.number("track").unwrap_or(0.0) as usize;
    let open = request.flag("open").unwrap_or(false);
    app.player_change(
        |session, _| session.set_sound_editor(track, open),
        |session, score| session.sounds_json(score),
    )
}

/// Loads the song's instrument plugins that weren't installed when it opened (after a
/// download, #383). Answers with the sounds.
pub fn restore_sounds(app: &Arc<App>, _: &Request) -> Answer {
    app.player_change(
        |session, score| {
            session.restore_missing_sounds(score);
            Ok(())
        },
        |session, score| session.sounds_json(score),
    )
}

// ---- Free instruments (#383) ----------------------------------------------------------------

fn downloads(app: &App) -> Result<&downloads::Downloads, Failure> {
    app.downloads
        .get()
        .ok_or_else(|| Failure::Invalid("Taktloft has no plugin folder on this system".into()))
}

/// The free instruments on offer, whether they are installed and how a download goes, as
/// JSON (`downloads::Downloads::to_json`), with the plugins' catalog keys.
pub fn downloads_state(app: &Arc<App>, _: &Request) -> Answer {
    let downloads = downloads(app)?;
    if downloads.packages().is_empty() || downloads.is_fake() {
        // Nothing to look up (nothing offered here, or a fake download, which installs no
        // plugin): no plugin scan for it.
        return Ok(Reply::JsonText(downloads.to_json(false, |_, _| None)));
    }
    let mut session = lock(&app.player);
    let scanning = session.plugins_scanning();
    Ok(Reply::JsonText(
        downloads.to_json(scanning, |package, dir| {
            session.instrument_key(&package.folder_in(dir), &package.name)
        }),
    ))
}

/// Starts downloading `id` in the background; once it is installed, the plugins are scanned
/// again so it can be chosen. Answers with the offers.
pub fn download_start(app: &Arc<App>, request: &Request) -> Answer {
    let id = request.text("id").unwrap_or_default();
    let rescan = Arc::clone(app);
    downloads(app)?.start(&id, move || lock(&rescan.player).rescan_plugins())?;
    downloads_state(app, request)
}

pub fn download_cancel(app: &Arc<App>, request: &Request) -> Answer {
    downloads(app)?.cancel(&request.text("id").unwrap_or_default());
    downloads_state(app, request)
}

/// Takes a downloaded instrument away and scans the plugins again.
pub fn download_remove(app: &Arc<App>, request: &Request) -> Answer {
    downloads(app)?.remove(&request.text("id").unwrap_or_default())?;
    lock(&app.player).rescan_plugins();
    downloads_state(app, request)
}

/// What the user answered when asked at start: `answer` is `ask`, `later` or `never`.
pub fn download_answer(app: &Arc<App>, request: &Request) -> Answer {
    let answer = request.text("answer").unwrap_or_default();
    let parsed = downloads::Answer::parse(&answer)
        .ok_or_else(|| Failure::Invalid(format!("unknown answer {answer:?}")))?;
    downloads(app)?.answer(&request.text("id").unwrap_or_default(), parsed)?;
    downloads_state(app, request)
}
