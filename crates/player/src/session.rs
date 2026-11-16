// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the desktop app and `tools/devserver` share: finding and loading the SoundFont in
//! the background, the player, and the status as a small JSON message for the UI.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use audio::OutputRequest;
use model::Score;
use synth::SoundFont;

use crate::{MixState, MixUpdate, Player, Settings, Status, initial_mix};

/// The SoundFont the app plays with (plan §12.6).
pub const FONT_FILE: &str = "MuseScore_General.sf3";
/// Environment variable naming a SoundFont file.
pub const FONT_VARIABLE: &str = "TAKTLOFT_SOUNDFONT";

/// The SoundFont to use: `explicit`, else `$TAKTLOFT_SOUNDFONT`, else
/// `sounds/MuseScore_General.sf3` next to the program, in `resources` (where the installer put
/// it: the desktop app passes Tauri's resource directory, e.g. `/usr/lib/Taktloft` from the
/// Linux packages) or in the working directory.
pub fn find_soundfont(explicit: Option<&Path>, resources: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return Some(path.to_path_buf());
    }
    if let Some(path) = std::env::var_os(FONT_VARIABLE) {
        return Some(PathBuf::from(path));
    }
    let next_to_program = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("sounds").join(FONT_FILE)));
    let installed = resources.map(|dir| dir.join("sounds").join(FONT_FILE));
    let here = Path::new("sounds").join(FONT_FILE);
    next_to_program
        .into_iter()
        .chain(installed)
        .chain([here])
        .find(|p| p.is_file())
}

enum Font {
    Loading(Receiver<Result<Arc<SoundFont>, String>>),
    Ready(Arc<SoundFont>),
    Failed(String),
}

/// A player whose SoundFont loads in the background.
pub struct Session {
    font: Font,
    request: OutputRequest,
    player: Option<Player>,
    /// The open song's mixer; `None` until asked for, then kept until another song opens.
    mix: Option<MixState>,
}

impl Session {
    /// Starts loading `font` (from [`find_soundfont`]) on another thread.
    pub fn new(font: Option<PathBuf>, request: OutputRequest) -> Session {
        let font = match font {
            None => Font::Failed(format!(
                "no SoundFont found: put {FONT_FILE} into a folder \"sounds\" next to the program, or name one in {FONT_VARIABLE}"
            )),
            Some(path) => {
                let (send, receive) = channel();
                std::thread::spawn(move || {
                    let loaded = std::fs::read(&path)
                        .map_err(|e| format!("{}: {e}", path.display()))
                        .and_then(|bytes| {
                            synth::load_soundfont(&bytes)
                                .map(|f| f.font)
                                .map_err(|e| format!("{}: {e}", path.display()))
                        });
                    let _ = send.send(loaded);
                });
                Font::Loading(receive)
            }
        };
        Session {
            font,
            request,
            player: None,
            mix: None,
        }
    }

    /// Another song has been opened: its mixer starts from its file again.
    pub fn reset_mixer(&mut self) {
        self.mix = None;
    }

    /// The mixer of `score`: what the file says until it has been changed.
    pub fn mixer(&mut self, score: &Score) -> &MixState {
        let mix = self.mix.get_or_insert_with(|| initial_mix(score));
        if mix.tracks.len() != score.tracks.len() {
            *mix = initial_mix(score);
        }
        mix
    }

    /// Changes the mixer of `score` (see [`MixState::update`]); heard at once if playing, and
    /// kept for every later play. Doesn't wait for the SoundFont.
    pub fn set_mixer(&mut self, score: &Score, track: Option<usize>, update: &MixUpdate) {
        let mut mix = self.mixer(score).clone();
        mix.update(track, update);
        if let Some(player) = &mut self.player {
            player.set_mix(&mix);
        }
        self.mix = Some(mix);
    }

    /// Waits until the SoundFont has loaded; the error says why it didn't.
    pub fn wait_for_font(&mut self) -> Result<(), String> {
        if let Font::Loading(receive) = &self.font {
            self.font = match receive.recv() {
                Ok(Ok(font)) => Font::Ready(font),
                Ok(Err(error)) => Font::Failed(error),
                Err(_) => Font::Failed("loading the SoundFont failed".into()),
            };
        }
        match &self.font {
            Font::Failed(error) => Err(error.clone()),
            _ => Ok(()),
        }
    }

    /// The player, once the SoundFont has loaded (waits for it).
    fn player(&mut self) -> Result<&mut Player, String> {
        self.wait_for_font()?;
        match &self.font {
            Font::Ready(font) => Ok(self
                .player
                .get_or_insert_with(|| Player::new(font.clone(), self.request.clone()))),
            Font::Failed(error) => Err(error.clone()),
            Font::Loading(_) => unreachable!(),
        }
    }

    pub fn play(
        &mut self,
        score: &Score,
        from_bar: usize,
        settings: &Settings,
    ) -> Result<(), String> {
        let settings = Settings {
            mix: Some(self.mixer(score).clone()),
            ..settings.clone()
        };
        self.player()?
            .play(score, from_bar, &settings)
            .map_err(|e| e.to_string())
    }

    pub fn pause(&mut self) {
        if let Some(player) = &mut self.player {
            player.pause();
        }
    }

    pub fn status(&mut self) -> Status {
        self.player.as_mut().map_or(Status::Stopped, Player::status)
    }
}

/// The status as JSON for the UI: `{"state":"stopped"}`,
/// `{"state":"countIn","beat":1,"beats":4}` or
/// `{"state":"playing","bar":3,"offset":0.25,"x":123.5}`, with `x` from `playhead_x`
/// (staff spaces from the system start).
pub fn status_json(status: Status, playhead_x: impl FnOnce(usize, f64) -> Option<f32>) -> String {
    match status {
        Status::Stopped => r#"{"state":"stopped"}"#.to_string(),
        Status::CountIn { beat, beats } => {
            format!(r#"{{"state":"countIn","beat":{beat},"beats":{beats}}}"#)
        }
        Status::Playing(cursor) => {
            let x = playhead_x(cursor.bar, cursor.offset)
                .filter(|x| x.is_finite())
                .map_or("null".to_string(), |x| format!("{x:.3}"));
            format!(
                r#"{{"state":"playing","bar":{},"offset":{:.6},"x":{x}}}"#,
                cursor.bar, cursor.offset
            )
        }
    }
}

/// Settings from the UI's parameters: `speed` (a factor), `metronome` and `countIn` (0 or 1),
/// `loopFrom` and `loopTo` (master bars, first and last, 0-based).
pub fn settings_from(param: impl Fn(&str) -> Option<f64>) -> Settings {
    let looping = match (param("loopFrom"), param("loopTo")) {
        (Some(a), Some(b)) if a >= 0.0 && b >= a => Some(a as usize..b as usize + 1),
        _ => None,
    };
    Settings {
        speed: param("speed").filter(|s| *s > 0.0).unwrap_or(1.0),
        metronome: param("metronome").is_some_and(|v| v != 0.0),
        count_in: param("countIn").is_some_and(|v| v != 0.0),
        looping,
        ..Settings::default()
    }
}
