// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the desktop app and `tools/devserver` share: finding and loading the SoundFont and the
//! drum kit in the background, the player, what each track plays on (the SoundFont, the guitar
//! engine, the drum kit or an instrument plugin, chosen per track and saved with the song), and
//! the status as a small JSON message for the UI.

mod audition;
mod chain;
mod inserts;
mod json;
mod kit;
mod knobs;
mod mixer;
mod output;
mod routing;
pub(crate) use routing::Console;
mod sounds;
mod sync;
mod tracks;

pub use json::{settings_from, status_json};
pub use knobs::{KnobSetting, Turned};

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use audio::OutputRequest;
use model::Score;
use synth::SoundFont;

use audio::MASTER;

use crate::ampinsert::AmpSettings;
use crate::saved::{SavedInsert, SavedSong, SavedSound};
use crate::{AudioStats, MixState, PlayFrom, PlayTimes, Player, Settings, SoundChoice, Status};
use crate::{Catalog, Meters, Practice};

/// The SoundFont the app plays with (plan §12.6).
pub const FONT_FILE: &str = "MuseScore_General.sf3";
/// Environment variable naming a SoundFont file.
pub const FONT_VARIABLE: &str = "TAKTLOFT_SOUNDFONT";
/// The drum kit the app plays with (ADR 0006).
pub const KIT_FILE: &str = "Taktloft_Rock_Kit.zip";
/// Environment variable naming a drum kit file.
pub const KIT_VARIABLE: &str = "TAKTLOFT_KIT";

/// The SoundFont to use: `explicit`, else `$TAKTLOFT_SOUNDFONT`, else
/// `sounds/MuseScore_General.sf3` next to the program, in `resources` (where the installer put
/// it: the desktop app passes Tauri's resource directory, e.g. `/usr/lib/Taktloft` from the
/// Linux packages) or in the working directory.
pub fn find_soundfont(explicit: Option<&Path>, resources: Option<&Path>) -> Option<PathBuf> {
    find_sound(FONT_FILE, FONT_VARIABLE, explicit, resources)
}

/// The drum kit to use, searched like the SoundFont: `explicit`, else `$TAKTLOFT_KIT`, else
/// `sounds/Taktloft_Rock_Kit.zip` next to the program, in `resources` or in the working
/// directory.
pub fn find_kit(explicit: Option<&Path>, resources: Option<&Path>) -> Option<PathBuf> {
    find_sound(KIT_FILE, KIT_VARIABLE, explicit, resources)
}

fn find_sound(
    file: &str,
    variable: &str,
    explicit: Option<&Path>,
    resources: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(path) = explicit {
        return Some(path.to_path_buf());
    }
    if let Some(path) = std::env::var_os(variable) {
        return Some(PathBuf::from(path));
    }
    let next_to_program = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("sounds").join(file)));
    let installed = resources.map(|dir| dir.join("sounds").join(file));
    let here = Path::new("sounds").join(file);
    next_to_program
        .into_iter()
        .chain(installed)
        .chain([here])
        .find(|p| p.is_file())
}

/// A SoundFont the loading thread has finished: the font, how long loading took and when it
/// was done.
type Loaded = (Arc<SoundFont>, Duration, Instant);

enum Font {
    Loading(Receiver<Result<Loaded, String>>),
    Ready(Arc<SoundFont>),
    Failed(String),
}

enum KitState {
    /// No kit was asked for.
    Unset,
    /// There is no kit to be found.
    Absent,
    Loading(Receiver<Result<Arc<sampler::Kit>, String>>),
    Ready(Arc<sampler::Kit>),
    Failed(String),
}

/// A player whose SoundFont and drum kit load in the background.
pub struct Session {
    console: routing::Console,
    /// The song's routing that can't be heard here: of inserts that couldn't be loaded, or all of
    /// it without a SoundFont. The song keeps it ([`Session::song_routing`]).
    unheard: routing::Console,
    /// The song opened with settings from before #922, which the host is to write in the new way
    /// ([`Session::take_migrated`]).
    migrated: bool,
    font: Font,
    kit: KitState,
    /// How long loading the SoundFont took and when it was done, once it has loaded.
    font_loaded: Option<(Duration, Instant)>,
    request: OutputRequest,
    player: Option<Player>,
    /// The open song's mixer; `None` until asked for, then kept until another song opens.
    mix: Option<MixState>,
    /// Whether the song's own mix has been set (by the song, or by the user): until then the
    /// song says nothing about its mixer, and starts from what its file says.
    mix_set: bool,
    /// Where the list of installed plugins is cached.
    plugin_cache: Option<PathBuf>,
    /// Plugin folders scanned besides the standard ones (Taktloft's old own folder, #383).
    plugin_folders: Vec<PathBuf>,
    /// The installed plugins; scanned the first time they are asked for.
    catalog: Option<Catalog>,
    /// The settings as of the last change, for the host to write into the song
    /// ([`Session::take_changed`]).
    changed: Option<SavedSong>,
    /// The settings the song last got from the player, or opened with: a note of the same
    /// settings is no change (leaving a song nobody touched mustn't mark it as changed, #462).
    written: SavedSong,
    /// Saved inserts that couldn't be restored (plugin not installed, or not loadable):
    /// kept in the saved settings so they come back when the plugin does.
    kept: Vec<SavedInsert>,
    /// Names of those plugins, for the UI to tell the user.
    missing: Vec<String>,
    /// The inserts as of the last full save, so a mixer change can be saved without asking
    /// every plugin for its state again.
    saved_inserts: Vec<SavedInsert>,
    /// What each track of the open song plays on, by track (missing: automatic).
    sounds: Vec<SoundChoice>,
    /// Saved instrument plugins that couldn't be restored, kept for when they come back.
    kept_sounds: Vec<SavedSound>,
    /// The sounds as of the last full save (see `saved_inserts`).
    saved_sounds: Vec<SavedSound>,
    /// How many tracks the open song has: every one of their chains is saved, empty ones
    /// too (an empty chain says "no amp", issue #382).
    tracks: usize,
    /// The IDs of those tracks in order: what tells that they changed places (#579).
    track_ids: Vec<model::Id>,
    /// Mixer changes to tracks the player doesn't know yet, until it follows them (#848).
    early: Vec<(model::Id, crate::MixUpdate)>,
    /// Amps being previewed (a knob being dragged), with their settings from before.
    previews: Vec<(u64, AmpSettings)>,
    /// Whether the song was told all settings since it opened ([`Session::take_unsaid`]).
    said: bool,
    /// The plugins that were taken out.
    left: sync::Left,
    /// Knobs that the song isn't told yet, and those that wait for their plugin.
    turned: Vec<Turned>,
    waiting_knobs: Vec<KnobSetting>,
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
                    let started = Instant::now();
                    let loaded = std::fs::read(&path)
                        .map_err(|e| format!("{}: {e}", path.display()))
                        .and_then(|bytes| {
                            synth::load_soundfont(&bytes)
                                .map(|f| (f.font, started.elapsed(), Instant::now()))
                                .map_err(|e| format!("{}: {e}", path.display()))
                        });
                    let _ = send.send(loaded);
                });
                Font::Loading(receive)
            }
        };
        Session {
            font,
            kit: KitState::Unset,
            font_loaded: None,
            request,
            player: None,
            mix: None,
            mix_set: false,
            plugin_cache: None,
            plugin_folders: Vec::new(),
            catalog: None,
            changed: None,
            written: SavedSong::default(),
            kept: Vec::new(),
            missing: Vec::new(),
            saved_inserts: Vec::new(),
            console: Default::default(),
            migrated: false,
            unheard: Default::default(),
            sounds: Vec::new(),
            kept_sounds: Vec::new(),
            saved_sounds: Vec::new(),
            tracks: 0,
            track_ids: Vec::new(),
            early: Vec::new(),
            previews: Vec::new(),
            said: true,
            left: Default::default(),
            turned: Vec::new(),
            waiting_knobs: Vec::new(),
        }
    }

    /// Another song has been opened (`saved`: what the song says about its mixer, inserts and
    /// sounds, if anything; see [`crate::saved::from_mixer`]): playback stops, and the mixer
    /// is taken over at once, the plugin inserts (loaded again with their state) too, which
    /// can take a moment. Plugins that are no longer installed are listed in
    /// [`Session::inserts_json`].
    ///
    /// Tracks whose chain the song doesn't hold in the current version (a Guitar Pro file, a
    /// new track, a song saved before the amp was an insert) get the built-in amp the way
    /// their sound implied it ([`crate::saved::migrate_amps`], issue #382). Putting the amps
    /// in waits for the SoundFont (the player needs it); without one they are kept for the
    /// song all the same.
    pub fn open_song(&mut self, score: &Score, saved: Option<SavedSong>) {
        // Pausing saves the song being closed (its plugins' state isn't saved otherwise).
        self.pause();
        self.changed = None;
        self.reset_mixer();
        self.kept.clear();
        self.left = Default::default();
        self.turned.clear();
        self.waiting_knobs.clear();
        self.missing.clear();
        self.saved_inserts.clear();
        self.sounds.clear();
        self.kept_sounds.clear();
        self.saved_sounds.clear();
        self.tracks = score.tracks.len();
        self.track_ids = score.tracks.iter().map(|t| t.id).collect();
        let mut song = saved.unwrap_or_default();
        let without_id = song.inserts.iter().any(|i| i.id == 0);
        crate::saved::migrate_amps(score, &mut song);
        if let Some(mix) = song.mix.filter(|m| m.tracks.len() == score.tracks.len()) {
            self.mix = Some(mix);
            self.mix_set = true;
        }
        let inserts: Vec<SavedInsert> = song
            .inserts
            .into_iter()
            .filter(|i| i.track == MASTER || i.track < score.tracks.len())
            .collect();
        let mut inserts = inserts;
        for insert in inserts.iter_mut().filter(|i| i.id == 0) {
            insert.id = crate::inserts::new_id(insert.key == crate::AMP_KEY);
        }
        let old = Session::unpack_bus_inserts(&mut inserts);
        self.migrated = without_id || old.is_some();
        let routing = old.map_or(song.routing, |mut old| {
            old.name_inserts(&inserts);
            old
        });
        let ids = self.restore_inserts(score, inserts);
        self.connect_console(routing, &ids);
        self.saved_inserts = self.current_inserts();
        let sounds: Vec<SavedSound> = song
            .sounds
            .into_iter()
            .filter(|s| s.track < score.tracks.len())
            .collect();
        self.restore_sounds(score, sounds);
        if let Err(e) = self.sync_returns(score) {
            self.missing.push(e);
        }
        self.saved_inserts = self.current_inserts();
        self.saved_sounds = self.current_sounds();
        // What the song says now (and what the amps of a song without settings are migrated
        // to) isn't news to it: only a difference from this is a change.
        self.written = self.settings();
        self.said = false;
    }

    /// All settings, once, if the song opened with some from before #922: the host writes them
    /// into the song at once, without marking it as changed, so that what comes next can name
    /// an insert or a single setting of the routing.
    pub fn take_migrated(&mut self) -> Option<SavedSong> {
        std::mem::take(&mut self.migrated).then(|| self.written.clone())
    }

    /// All settings as they stood when the song opened, once: some of them the song has never
    /// been told (the amps its tracks got, #382). The host writes them into the song before the
    /// first undo step of the mixer, which then has only what the user did.
    pub fn take_unsaid(&mut self) -> Option<SavedSong> {
        (!std::mem::replace(&mut self.said, true)).then(|| self.written.clone())
    }

    /// The settings, if they changed since the last call: for the host to write into the
    /// song's document (`Engine::set_song_state`). Called after every command that can change
    /// them, and after pausing, which asks the plugins for their state again.
    pub fn take_changed(&mut self) -> Option<SavedSong> {
        self.changed.take()
    }

    /// Notes the open song's settings, asking every plugin for its state. Called when
    /// something changes that isn't noted by itself (inserts), when playback pauses, when
    /// another song opens and when the app closes.
    pub fn save_settings(&mut self) {
        self.saved_inserts = self.current_inserts();
        self.saved_sounds = self.current_sounds();
        self.write_settings();
    }

    /// The song's settings as they are now, all of them: also what the song has never been
    /// told (the amps its tracks got when it opened, #382). For the host to write into the
    /// song before an edit that an undo is to take back with the sound and the amp (#523),
    /// so the step has the old values to go back to.
    pub fn full_state(&mut self) -> SavedSong {
        self.save_settings();
        let state = self.settings();
        self.written = state.clone();
        self.changed = None;
        state
    }

    /// The settings as they stand, with the inserts of the last full save.
    fn settings(&self) -> SavedSong {
        SavedSong {
            mix: if self.mix_set { self.mix.clone() } else { None },
            inserts: {
                let mut data = self.saved_inserts.clone();
                Session::pack_bus_inserts(&mut data);
                data
            },
            routing: self.song_routing(),
            sounds: self.saved_sounds.clone(),
            amp_chains: (0..self.tracks).chain([MASTER]).collect(),
        }
    }

    /// Notes the settings with the inserts of the last full save, unless they are what the
    /// song has already (#462).
    fn write_settings(&mut self) {
        let settings = self.settings();
        if settings != self.written {
            self.written = settings.clone();
            self.changed = Some(settings);
        }
    }

    /// What the tracks play on (see [`Player::instruments_summary`]).
    pub fn instruments_summary(&self) -> String {
        self.player
            .as_ref()
            .map_or_else(String::new, Player::instruments_summary)
    }

    /// The audio callback's counters (see [`Player::audio_stats`]).
    pub fn audio_stats(&self) -> Option<AudioStats> {
        self.player.as_ref()?.audio_stats()
    }

    /// Where the time of the last play went (see [`PlayTimes`]).
    pub fn play_times(&self) -> PlayTimes {
        self.player
            .as_ref()
            .map_or_else(PlayTimes::default, Player::play_times)
    }

    /// When the first block after the last play is heard and the driver's output latency
    /// (see [`Player::first_sound`]); `None` until it has played.
    pub fn first_sound(&self) -> Option<(Instant, f64)> {
        self.player.as_ref()?.first_sound()
    }

    /// The player, once the SoundFont and the drum kit have loaded (waits for them; a kit that
    /// failed to load is no kit, and drums play on the SoundFont).
    fn player(&mut self) -> Result<&mut Player, String> {
        self.wait_for_font()?;
        let kit = self.wait_for_kit().ok();
        let player = match &self.font {
            Font::Ready(font) => self
                .player
                .get_or_insert_with(|| Player::new(font.clone(), self.request.clone())),
            Font::Failed(error) => return Err(error.clone()),
            Font::Loading(_) => unreachable!(),
        };
        player.set_kit(kit);
        Ok(player)
    }

    /// Gets playback of `score` ready (see [`Player::prepare`]), so that the first play
    /// doesn't build the instruments and open the device. Waits for the SoundFont.
    pub fn prepare(&mut self, score: &Score) -> Result<(), String> {
        let settings = Settings {
            mix: Some(self.mixer(score)),
            sounds: self.sounds.clone(),
            ..Settings::default()
        };
        self.player()?
            .prepare(score, &settings)
            .map_err(|e| e.to_string())
    }

    /// Plays `score` from `from` (see [`Player::play_from`]) with the song's mixer and sounds.
    pub fn play(
        &mut self,
        score: &Score,
        from: PlayFrom,
        settings: &Settings,
    ) -> Result<(), String> {
        let settings = Settings {
            mix: Some(self.mixer(score)),
            sounds: self.sounds.clone(),
            ..settings.clone()
        };
        let started = Instant::now();
        let _ = self.wait_for_font();
        let font_wait = started.elapsed();
        let started = Instant::now();
        let _ = self.wait_for_kit();
        let kit_wait = started.elapsed();
        let player = self.player()?;
        let played = player
            .play_from(score, from, &settings)
            .map_err(|e| e.to_string());
        player.times.font_wait = font_wait;
        player.times.kit_wait = kit_wait;
        played
    }

    /// Exports `request` of `score` into files at `target` with the song's mixer, sounds,
    /// inserts and instrument plugins ([`crate::export::export_files`]); the music stops.
    /// Waits for the SoundFont and the drum kit. Returns the files written.
    pub fn export_audio(
        &mut self,
        score: &Score,
        request: &crate::export::Request,
        target: &crate::export::Target,
        progress: &crate::export::Progress,
    ) -> Result<Vec<PathBuf>, crate::Error> {
        let settings = Settings {
            mix: Some(self.mixer(score)),
            sounds: self.sounds.clone(),
            ..Settings::default()
        };
        let player = self.player().map_err(crate::Error::Export)?;
        crate::export::export_files(player, score, request, &settings, target, progress)
    }

    pub fn pause(&mut self) {
        let Some(player) = &mut self.player else {
            return;
        };
        player.pause();
        // What was tweaked in a plugin's own window is saved when the music stops.
        self.save_settings();
    }

    /// The song was edited: if it plays, the edit is heard from the play position on (see
    /// [`Player::recue`]). Returns whether the music was cued again.
    pub fn recue(&mut self, score: &Score) -> Result<bool, String> {
        match &mut self.player {
            Some(player) => player.recue(score).map_err(|e| e.to_string()),
            None => Ok(false),
        }
    }

    /// The loop, the speed or the metronome changed while the music plays: it goes on where it
    /// is (see [`Player::change_play`]). Returns whether it did.
    pub fn change_play(&mut self, score: &Score, settings: &Settings) -> Result<bool, String> {
        match &mut self.player {
            Some(player) => player
                .change_play(score, settings)
                .map_err(|e| e.to_string()),
            None => Ok(false),
        }
    }

    pub fn status(&mut self) -> Status {
        self.player.as_mut().map_or(Status::Stopped, Player::status)
    }

    /// The speed and the beat now; `None` while nothing plays.
    pub fn practice(&self) -> Option<Practice> {
        self.player.as_ref()?.practice()
    }

    /// The levels since the last call, for the level meters; `None` while nothing plays.
    pub fn meters(&self) -> Option<Meters> {
        self.player.as_ref().and_then(Player::meters)
    }
}
