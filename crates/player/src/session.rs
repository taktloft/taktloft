// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the desktop app and `tools/devserver` share: finding and loading the SoundFont and the
//! drum kit in the background, the player, what each track plays on (the SoundFont, the guitar
//! engine, the drum kit or an instrument plugin, chosen per track and saved with the song), and
//! the status as a small JSON message for the UI.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use audio::OutputRequest;
use model::Score;
use synth::SoundFont;

use audio::MASTER;

use crate::ampinsert::{AMP_FORMAT, AMP_KEY, AMP_NAME, AmpSettings};
use crate::saved::{SavedInsert, SavedSong, SavedSound};
use crate::sounds::{Available, resolve};
use crate::{
    AudioStats, InsertView, MixState, MixUpdate, PlayFrom, PlayTimes, Player, Settings, Sound,
    SoundChoice, Status, initial_mix,
};
use crate::{Catalog, Meters};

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
    /// Taktloft's own plugin folder (free instruments downloaded for the user, #383).
    own_plugins: Option<PathBuf>,
    /// The installed plugins; scanned the first time they are asked for.
    catalog: Option<Catalog>,
    /// The settings as of the last change, for the host to write into the song
    /// ([`Session::take_changed`]).
    changed: Option<SavedSong>,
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
    /// Amps being previewed (a knob being dragged), with their settings from before.
    previews: Vec<(u64, AmpSettings)>,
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
            own_plugins: None,
            catalog: None,
            changed: None,
            kept: Vec::new(),
            missing: Vec::new(),
            saved_inserts: Vec::new(),
            sounds: Vec::new(),
            kept_sounds: Vec::new(),
            saved_sounds: Vec::new(),
            tracks: 0,
            previews: Vec::new(),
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
        self.missing.clear();
        self.saved_inserts.clear();
        self.sounds.clear();
        self.kept_sounds.clear();
        self.saved_sounds.clear();
        self.tracks = score.tracks.len();
        let mut song = saved.unwrap_or_default();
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
        self.restore_inserts(score, inserts);
        self.saved_inserts = self.current_inserts();
        let sounds: Vec<SavedSound> = song
            .sounds
            .into_iter()
            .filter(|s| s.track < score.tracks.len())
            .collect();
        self.restore_sounds(score, sounds);
        self.saved_inserts = self.current_inserts();
        self.saved_sounds = self.current_sounds();
    }

    /// The settings, if they changed since the last call: for the host to write into the
    /// song's document (`Engine::set_song_state`). Called after every command that can change
    /// them, and after pausing, which asks the plugins for their state again.
    pub fn take_changed(&mut self) -> Option<SavedSong> {
        self.changed.take()
    }

    /// Takes the saved sounds of the tracks back; instrument plugins are loaded again with
    /// their state, and those that can't be are remembered by name.
    fn restore_sounds(&mut self, score: &Score, sounds: Vec<SavedSound>) {
        if sounds
            .iter()
            .any(|s| matches!(s.choice, SoundChoice::Plugin(_)))
        {
            self.wait_for_scan();
        }
        for item in sounds {
            let SoundChoice::Plugin(key) = &item.choice else {
                self.set_choice(score, item.track, item.choice);
                continue;
            };
            let loaded = match self.catalog().find_saved(key) {
                Some(info) => self.load_instrument(score, item.track, Some(&info)),
                None => Err("not installed".to_string()),
            };
            match loaded {
                Ok(()) => {
                    self.set_choice(score, item.track, item.choice.clone());
                    if let (Some(player), Some(state)) = (&self.player, &item.state)
                        && let Some(view) = player.inserts().instrument(item.track, &[])
                    {
                        player.inserts().load_state(view.id, state);
                    }
                }
                Err(_) => {
                    self.missing.push(item.name.clone());
                    self.kept_sounds.push(item);
                }
            }
        }
    }

    /// Loads the saved instrument plugins that weren't installed when the song opened, now
    /// that they may be (after a download, #383), with their saved state. Stops the music.
    /// Returns how many came back; the others stay remembered.
    pub fn restore_missing_sounds(&mut self, score: &Score) -> usize {
        if self.kept_sounds.is_empty() {
            return 0;
        }
        self.pause();
        let kept = std::mem::take(&mut self.kept_sounds);
        let before = kept.len();
        self.missing
            .retain(|name| !kept.iter().any(|k| &k.name == name));
        self.restore_sounds(score, kept);
        let back = before - self.kept_sounds.len();
        if back > 0 {
            self.save_settings();
            if self.player.is_some() {
                let _ = self.prepare(score);
            }
        }
        back
    }

    /// Waits for a running plugin scan (a first scan, with no cache yet, takes seconds).
    fn wait_for_scan(&mut self) {
        let catalog = self.catalog().clone();
        let mut waited = 0;
        while catalog.is_scanning() && waited < 1200 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            waited += 1;
        }
    }

    /// Remembers that `track` plays `choice` (no check, no restart).
    fn set_choice(&mut self, score: &Score, track: usize, choice: SoundChoice) {
        self.sounds.resize(score.tracks.len(), SoundChoice::Auto);
        if let Some(slot) = self.sounds.get_mut(track) {
            *slot = choice;
        }
    }

    /// Loads `info` as the instrument of `track` (`None`: unloads it), if that changes
    /// anything. Waits for the SoundFont and the kit (the player needs them).
    fn load_instrument(
        &mut self,
        score: &Score,
        track: usize,
        info: Option<&plugins::PluginInfo>,
    ) -> Result<(), String> {
        let tracks = score.tracks.len();
        if info.is_none()
            && !self
                .player
                .as_ref()
                .is_some_and(|p| p.inserts().instrument_tracks().contains(&track))
        {
            return Ok(());
        }
        let player = self.player()?;
        player
            .set_instrument_plugin(tracks, track, info)
            .map_err(|e| e.to_string())
    }

    /// The choices that aren't automatic, with the instrument plugins' state, and those
    /// plugins that couldn't be restored.
    fn current_sounds(&self) -> Vec<SavedSound> {
        let mut sounds: Vec<SavedSound> = self
            .sounds
            .iter()
            .enumerate()
            .filter(|(_, c)| !matches!(c, SoundChoice::Auto | SoundChoice::Plugin(_)))
            .map(|(track, choice)| SavedSound {
                track,
                choice: choice.clone(),
                name: String::new(),
                state: None,
            })
            .collect();
        if let Some(player) = &self.player {
            sounds.extend(player.inserts().export_instruments());
        }
        sounds.extend(self.kept_sounds.iter().cloned());
        sounds.sort_by_key(|s| s.track);
        sounds
    }

    /// Loads the saved inserts again; those that can't be loaded are remembered by name.
    fn restore_inserts(&mut self, score: &Score, inserts: Vec<SavedInsert>) {
        if inserts.is_empty() {
            return;
        }
        // A first scan (no cache yet) is a matter of seconds; the built-in amp needs none.
        let catalog = self.catalog().clone();
        let mut waited = 0;
        while inserts.iter().any(|i| i.key != AMP_KEY) && catalog.is_scanning() && waited < 1200 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            waited += 1;
        }
        for item in inserts {
            if item.key == AMP_KEY {
                let settings = item.amp.unwrap_or(AmpSettings::preset(amp::Preset::Clean));
                let tracks = score.tracks.len();
                let added = self.player().and_then(|p| {
                    let id = p
                        .add_amp(tracks, item.track, usize::MAX, settings)
                        .map_err(|e| e.to_string())?;
                    p.set_insert_bypass(id, item.bypass);
                    Ok(id)
                });
                if added.is_err() {
                    self.kept.push(item);
                }
                continue;
            }
            let Some(info) = catalog.find_saved(&item.key) else {
                self.missing.push(item.name.clone());
                self.kept.push(item);
                continue;
            };
            let track = (item.track != MASTER).then_some(item.track);
            let added = self.add_insert_info(score, track, None, &info);
            match added {
                Ok(id) => {
                    if let Some(player) = &mut self.player {
                        player.set_insert_bypass(id, item.bypass);
                        if let Some(state) = &item.state {
                            player.inserts().load_state(id, state);
                        }
                    }
                }
                Err(_) => {
                    self.missing.push(item.name.clone());
                    self.kept.push(item);
                }
            }
        }
    }

    /// The inserts as they are now, plus those that couldn't be restored.
    fn current_inserts(&self) -> Vec<SavedInsert> {
        let mut inserts = self
            .player
            .as_ref()
            .map_or_else(Vec::new, |p| p.inserts().export());
        inserts.extend(self.kept.iter().cloned());
        inserts
    }

    /// Notes the open song's settings, asking every plugin for its state. Called when
    /// something changes that isn't noted by itself (inserts), when playback pauses, when
    /// another song opens and when the app closes.
    pub fn save_settings(&mut self) {
        self.saved_inserts = self.current_inserts();
        self.saved_sounds = self.current_sounds();
        self.write_settings();
    }

    /// Notes the settings with the inserts of the last full save.
    fn write_settings(&mut self) {
        self.changed = Some(SavedSong {
            mix: if self.mix_set { self.mix.clone() } else { None },
            inserts: self.saved_inserts.clone(),
            sounds: self.saved_sounds.clone(),
            amp_chains: (0..self.tracks).chain([MASTER]).collect(),
        });
    }

    /// Keeps the list of installed plugins in `file` (in the app's config folder).
    pub fn set_plugin_cache(&mut self, file: PathBuf) {
        self.plugin_cache = Some(file);
    }

    /// Scans `folder` (Taktloft's own plugin folder) too, always. Set it before the plugins
    /// are first asked for.
    pub fn set_own_plugin_folder(&mut self, folder: PathBuf) {
        self.own_plugins = Some(folder);
    }

    /// The catalog key of the instrument plugin in `folder`, else of an instrument called
    /// `name` (installed by the user); `None` until a scan has found it.
    pub fn instrument_key(&mut self, folder: &Path, name: &str) -> Option<String> {
        self.catalog().instrument_key(folder, name)
    }

    /// Whether a plugin scan is running.
    pub fn plugins_scanning(&mut self) -> bool {
        self.catalog().is_scanning()
    }

    /// Another song has been opened: its mixer starts from its file again, and its plugin
    /// inserts start empty.
    pub fn reset_mixer(&mut self) {
        self.mix = None;
        self.mix_set = false;
        self.sounds.clear();
        if let Some(player) = &mut self.player {
            player.reset_inserts();
        }
    }

    /// The installed plugins; the first call starts scanning if there is no cache yet.
    fn catalog(&mut self) -> &Catalog {
        let cache = &self.plugin_cache;
        let own = &self.own_plugins;
        self.catalog.get_or_insert_with(|| {
            Catalog::with_folders(cache.clone(), own.iter().cloned().collect())
        })
    }

    /// The installed plugins that can be inserts, as JSON (see [`Catalog::to_json`]), with
    /// the built-in amp first (`"format":"built-in"`, vendor Taktloft).
    pub fn plugins_json(&mut self) -> String {
        let json = self.catalog().to_json();
        let amp = format!(
            r#"{{"key":"{AMP_KEY}","name":"{AMP_NAME}","vendor":"Taktloft","format":"{AMP_FORMAT}","kind":"effect"}}"#
        );
        match json.split_once(r#""plugins":["#) {
            Some((head, rest)) => {
                let comma = if rest.starts_with(']') { "" } else { "," };
                format!(r#"{head}"plugins":[{amp}{comma}{rest}"#)
            }
            None => json,
        }
    }

    /// Scans for plugins again, in the background.
    pub fn rescan_plugins(&mut self) {
        self.catalog().rescan();
    }

    /// The plugin inserts of `score` as JSON:
    /// `{"max":8,"missing":["name"…],"master":[insert…],"tracks":[[insert…],…]}` (`missing`:
    /// plugins saved with the song that are no longer installed), an insert being
    /// `{"id":1,"name":"…","format":"CLAP","bypass":false,"latency":0,"editor":true,
    /// "editorOpen":false,"amp":null}`; the built-in amp has `"format":"built-in"` and its
    /// settings in `amp` ([`AmpSettings::to_json`]).
    pub fn inserts_json(&mut self, score: &Score) -> String {
        let views = |track: usize, open: &[u64]| -> String {
            let list: Vec<InsertView> = self
                .player
                .as_ref()
                .map_or_else(Vec::new, |p| p.inserts().view(track, open));
            let json: Vec<String> = list
                .iter()
                .map(|v| {
                    format!(
                        r#"{{"id":{},"name":{},"format":"{}","bypass":{},"latency":{},"editor":{},"editorOpen":{},"amp":{}}}"#,
                        v.id,
                        json_string(&v.name),
                        v.format,
                        v.bypass,
                        v.latency,
                        v.has_editor,
                        v.editor_open,
                        v.amp.map_or("null".to_string(), |a| a.to_json())
                    )
                })
                .collect();
            format!("[{}]", json.join(","))
        };
        let open = self
            .player
            .as_ref()
            .map_or_else(Vec::new, |p| p.inserts().open_editors());
        let tracks: Vec<String> = (0..score.tracks.len()).map(|t| views(t, &open)).collect();
        let missing: Vec<String> = self.missing.iter().map(|n| json_string(n)).collect();
        format!(
            r#"{{"max":{},"missing":[{}],"master":{},"tracks":[{}]}}"#,
            audio::MAX_INSERTS,
            missing.join(","),
            views(MASTER, &open),
            tracks.join(",")
        )
    }

    /// Puts the plugin with catalog key `key` on `track` of `score` (`None`: the master) at
    /// `index` (default: the end). Returns the new insert's id.
    pub fn add_insert(
        &mut self,
        score: &Score,
        track: Option<usize>,
        index: Option<usize>,
        key: &str,
    ) -> Result<u64, String> {
        if key == AMP_KEY {
            // The preset the track's sound calls for; clean where it calls for none.
            let preset = track
                .and_then(|t| score.tracks.get(t))
                .and_then(crate::sounds::default_amp)
                .unwrap_or(amp::Preset::Clean);
            let tracks = score.tracks.len();
            let id = self
                .player()?
                .add_amp(
                    tracks,
                    track.unwrap_or(MASTER),
                    index.unwrap_or(usize::MAX),
                    AmpSettings::preset(preset),
                )
                .map_err(|e| e.to_string())?;
            self.save_settings();
            return Ok(id);
        }
        let info = self
            .catalog()
            .find(key)
            .ok_or_else(|| "that plugin is not in the list (scan again?)".to_string())?;
        let id = self.add_insert_info(score, track, index, &info)?;
        self.save_settings();
        Ok(id)
    }

    fn add_insert_info(
        &mut self,
        score: &Score,
        track: Option<usize>,
        index: Option<usize>,
        info: &plugins::PluginInfo,
    ) -> Result<u64, String> {
        let tracks = score.tracks.len();
        self.player()?
            .add_insert(
                tracks,
                track.unwrap_or(MASTER),
                index.unwrap_or(usize::MAX),
                info,
            )
            .map_err(|e| e.to_string())
    }

    pub fn remove_insert(&mut self, id: u64) -> bool {
        let removed = self.player.as_mut().is_some_and(|p| p.remove_insert(id));
        if removed {
            self.save_settings();
        }
        removed
    }

    pub fn move_insert(&mut self, id: u64, to: usize) -> bool {
        let moved = self.player.as_mut().is_some_and(|p| p.move_insert(id, to));
        if moved {
            self.save_settings();
        }
        moved
    }

    pub fn set_insert_bypass(&mut self, id: u64, bypass: bool) -> bool {
        let set = self
            .player
            .as_mut()
            .is_some_and(|p| p.set_insert_bypass(id, bypass));
        if set {
            self.save_settings();
        }
        set
    }

    /// Gives the built-in amp `id` new settings, heard at once. With `save`, they are noted
    /// for the song ([`Session::take_changed`]); without, it is a preview (a knob being
    /// dragged), saved by the call that ends it. Returns where the amp is: its track
    /// ([`MASTER`] for the master) and which amp of that chain it is, counting only amps, for
    /// the host's undo step (`engine::Engine::set_amp`).
    pub fn set_amp(
        &mut self,
        id: u64,
        settings: AmpSettings,
        save: bool,
    ) -> Result<(usize, u16), String> {
        let player = self.player.as_mut().ok_or("no such insert")?;
        let before = player.inserts().amp(id).ok_or("no such insert")?;
        if !save && !self.previews.iter().any(|(p, _)| *p == id) {
            self.previews.push((id, before));
        }
        player.set_amp(id, settings).map_err(|e| e.to_string())?;
        let place = player
            .inserts()
            .find(id)
            .and_then(|(track, _)| {
                let ordinal = player
                    .inserts()
                    .amps(track)
                    .iter()
                    .position(|(a, _)| *a == id)?;
                Some((track, ordinal as u16))
            })
            .ok_or("no such insert")?;
        if save {
            self.save_settings();
        }
        Ok(place)
    }

    /// Ends a preview of amp `id` (see [`Session::set_amp`]): it goes back to its settings
    /// from before, so that the step that ends the preview starts from them.
    pub fn end_amp_preview(&mut self, id: u64) {
        let Some(at) = self.previews.iter().position(|(p, _)| *p == id) else {
            return;
        };
        let (_, before) = self.previews.swap_remove(at);
        if let Some(player) = &mut self.player {
            let _ = player.set_amp(id, before);
        }
    }

    /// The settings of built-in amp `id`.
    pub fn amp(&self, id: u64) -> Option<AmpSettings> {
        self.player.as_ref()?.inserts().amp(id)
    }

    /// Hands the amps the settings `mixer` (the song's, after an undo or redo) has for them:
    /// the n-th amp of a chain gets the n-th amp's settings there. Returns whether any amp
    /// changed.
    pub fn sync_amps(&mut self, score: &Score) -> bool {
        let Some(player) = &mut self.player else {
            return false;
        };
        let mut changed = false;
        let channels = (0..score.tracks.len())
            .map(|t| (t, Some(score.tracks[t].id)))
            .chain([(MASTER, None)]);
        for (track, id) in channels {
            let wanted: Vec<AmpSettings> = score
                .mixer
                .chain(id)
                .iter()
                .filter_map(|i| i.amp.as_ref().map(AmpSettings::from_spec))
                .collect();
            for ((amp, now), settings) in player.inserts().amps(track).into_iter().zip(wanted) {
                if now != settings && player.set_amp(amp, settings).is_ok() {
                    changed = true;
                }
            }
        }
        if changed {
            self.save_settings();
        }
        changed
    }

    /// Opens (or closes) the plugin's own window.
    pub fn set_insert_editor(&mut self, id: u64, open: bool) -> Result<(), String> {
        let player = self.player.as_mut().ok_or("no such insert")?;
        if open {
            player.open_insert_editor(id).map_err(|e| e.to_string())
        } else {
            player.close_insert_editor(id);
            Ok(())
        }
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
        // The metronome's level is the user's, not the song's.
        if update.volume_db.is_some()
            || update.pan.is_some()
            || update.mute.is_some()
            || update.solo.is_some()
            || update.master_db.is_some()
        {
            self.mix_set = true;
        }
        self.write_settings();
    }

    /// Starts loading the drum kit (from [`find_kit`]) on another thread; `None` records that
    /// there is none. Drum tracks play it once it has loaded ([`Session::player`] waits).
    pub fn load_kit(&mut self, path: Option<PathBuf>) {
        self.kit = match path {
            None => KitState::Absent,
            Some(path) => {
                let (send, receive) = channel();
                std::thread::spawn(move || {
                    let loaded = sampler::load(&path)
                        .map(Arc::new)
                        .map_err(|e| format!("{}: {e}", path.display()));
                    let _ = send.send(loaded);
                });
                KitState::Loading(receive)
            }
        };
    }

    /// Whether the drum kit is still loading.
    pub fn kit_loading(&mut self) -> bool {
        if let KitState::Loading(receive) = &self.kit {
            match receive.try_recv() {
                Ok(Ok(kit)) => self.kit = KitState::Ready(kit),
                Ok(Err(error)) => self.kit = KitState::Failed(error),
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.kit = KitState::Failed("loading the drum kit failed".into());
                }
            }
        }
        false
    }

    /// Waits until the drum kit has loaded; the error says why it didn't (or that none was
    /// asked for).
    pub fn wait_for_kit(&mut self) -> Result<Arc<sampler::Kit>, String> {
        if let KitState::Loading(receive) = &self.kit {
            self.kit = match receive.recv() {
                Ok(Ok(kit)) => KitState::Ready(kit),
                Ok(Err(error)) => KitState::Failed(error),
                Err(_) => KitState::Failed("loading the drum kit failed".into()),
            };
        }
        match &self.kit {
            KitState::Ready(kit) => Ok(Arc::clone(kit)),
            KitState::Failed(error) => Err(error.clone()),
            KitState::Absent => Err(format!(
                "no drum kit found: put {KIT_FILE} into a folder \"sounds\" next to the program, or name one in {KIT_VARIABLE}"
            )),
            _ => Err("no drum kit was asked for".into()),
        }
    }

    /// What the loaded drum kit is and what loading it took; `None` while it loads or if it
    /// failed.
    pub fn kit_info(&mut self) -> Option<sampler::KitInfo> {
        self.kit_loading();
        match &self.kit {
            KitState::Ready(kit) => Some(kit.info().clone()),
            _ => None,
        }
    }

    /// Whether the SoundFont is still loading (a play would wait for it).
    pub fn font_loading(&mut self) -> bool {
        if let Font::Loading(receive) = &self.font {
            match receive.try_recv() {
                Ok(Ok(loaded)) => self.font = self.ready(loaded),
                Ok(Err(error)) => self.font = Font::Failed(error),
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.font = Font::Failed("loading the SoundFont failed".into());
                }
            }
        }
        false
    }

    fn ready(&mut self, (font, took, done): Loaded) -> Font {
        self.font_loaded = Some((took, done));
        Font::Ready(font)
    }

    /// How long loading the SoundFont took and when it was done; `None` while it loads (or
    /// if it failed). See [`Session::font_loading`].
    pub fn font_loaded(&mut self) -> Option<(Duration, Instant)> {
        self.font_loading();
        self.font_loaded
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

    /// For load tests: puts the plugins `selectors` name (part of the name, optionally
    /// `clap:` or `vst3:` first, as in `audiocheck`) in this order on every track of `score`.
    /// Does nothing (returns 0) when the song already has inserts, such as the ones saved the
    /// last time this was done, so they aren't added twice. Returns how many were added.
    pub fn add_test_inserts(
        &mut self,
        score: &Score,
        selectors: &[String],
    ) -> Result<usize, String> {
        if self
            .player
            .as_ref()
            .is_some_and(|p| !p.inserts().export().is_empty())
        {
            return Ok(0);
        }
        let catalog = self.catalog().clone();
        let mut waited = 0;
        while catalog.is_scanning() && waited < 1200 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            waited += 1;
        }
        let installed = catalog.plugins();
        let mut chain = Vec::new();
        for selector in selectors {
            match plugins::select(&installed, selector).as_slice() {
                [one] => chain.push((*one).clone()),
                [] => return Err(format!("no plugin matches {selector:?}")),
                _ => {
                    return Err(format!(
                        "{selector:?} matches several plugins; add clap: or vst3:"
                    ));
                }
            }
        }
        let mut added = 0;
        for track in 0..score.tracks.len() {
            for info in &chain {
                self.add_insert_info(score, Some(track), None, info)?;
                added += 1;
            }
        }
        Ok(added)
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

    /// Waits until the SoundFont has loaded; the error says why it didn't.
    pub fn wait_for_font(&mut self) -> Result<(), String> {
        if let Font::Loading(receive) = &self.font {
            self.font = match receive.recv() {
                Ok(Ok(loaded)) => self.ready(loaded),
                Ok(Err(error)) => Font::Failed(error),
                Err(_) => Font::Failed("loading the SoundFont failed".into()),
            };
        }
        match &self.font {
            Font::Failed(error) => Err(error.clone()),
            _ => Ok(()),
        }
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
            mix: Some(self.mixer(score).clone()),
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
            mix: Some(self.mixer(score).clone()),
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
            mix: Some(self.mixer(score).clone()),
            sounds: self.sounds.clone(),
            ..Settings::default()
        };
        let player = self.player().map_err(crate::Error::Export)?;
        crate::export::export_files(player, score, request, &settings, target, progress)
    }

    // Sounds and instruments (M2)

    /// What each track of the open song plays on, by track (shorter than the song: the rest
    /// is automatic).
    pub fn sound_choices(&self) -> &[SoundChoice] {
        &self.sounds
    }

    /// Makes track `track` of `score` play `choice`, and saves it with the song. A plugin is
    /// looked up in the catalog (waiting for a running scan) and loaded, which takes as long as
    /// the plugin needs. If the music plays, it goes on where it is: the new instrument takes
    /// over in the running graph ([`Player::swap_sounds`]), or, where the graph has to be
    /// built anew (an instrument plugin comes or goes), it starts again at the beat it was
    /// at. Else the next play uses it.
    pub fn set_track_sound(
        &mut self,
        score: &Score,
        track: usize,
        choice: SoundChoice,
    ) -> Result<(), String> {
        let t = score
            .tracks
            .get(track)
            .ok_or_else(|| "the song has no such track".to_string())?;
        crate::sounds::validate(t, &choice)?;
        // The old word for the guitar without the amp: the amp is an insert now.
        let choice = match choice {
            SoundChoice::GuitarClean => SoundChoice::Guitar,
            other => other,
        };
        let info =
            match &choice {
                SoundChoice::Plugin(key) => {
                    if self.catalog().find(key).is_none() {
                        self.wait_for_scan();
                    }
                    Some(self.catalog().find(key).ok_or_else(|| {
                        "that plugin is not in the list (scan again?)".to_string()
                    })?)
                }
                _ => None,
            };
        if choice == SoundChoice::Kit {
            // Waits for the kit; without one there is nothing to choose.
            let player = self.player()?;
            if player.available().kit_keys.is_none() {
                return Err("the drum kit isn't installed".into());
            }
        }
        // Where the music plays now, to go on from there.
        let restart = self.player.as_mut().and_then(|p| match p.status() {
            Status::Playing(cursor) => p.active().map(|(_, s)| {
                let at = PlayFrom {
                    bar: cursor.bar,
                    offset: cursor.offset,
                    occurrence: Some(cursor.occurrence),
                };
                (at, s.clone(), true)
            }),
            Status::CountIn { .. } => p.active().map(|(at, s)| (*at, s.clone(), false)),
            Status::Stopped => None,
        });
        let loaded = self.load_instrument(score, track, info.as_ref());
        if let Err(error) = loaded {
            // The plugin it had is gone.
            if matches!(self.sounds.get(track), Some(SoundChoice::Plugin(_))) {
                self.set_choice(score, track, SoundChoice::Auto);
            }
            return Err(error);
        }
        self.set_choice(score, track, choice);
        self.kept_sounds.retain(|s| s.track != track);
        self.save_settings();
        match restart {
            Some((at, settings, playing)) => {
                // The new instrument takes over where the music is, without a break.
                let sounds = self.sounds.clone();
                let swapped = playing
                    && self
                        .player
                        .as_mut()
                        .is_some_and(|p| p.swap_sounds(score, &sounds).unwrap_or(false));
                if !swapped {
                    let settings = Settings {
                        count_in: false,
                        ..settings
                    };
                    self.play(score, at, &settings)?;
                }
            }
            // The graph is rebuilt, so have it ready for the next play.
            None if self.player.is_some() => {
                let _ = self.prepare(score);
            }
            None => {}
        }
        Ok(())
    }

    /// Opens (or closes) the window of the instrument plugin of `track`.
    pub fn set_sound_editor(&mut self, track: usize, open: bool) -> Result<(), String> {
        let player = self
            .player
            .as_mut()
            .ok_or("the track has no instrument plugin")?;
        let id = player
            .inserts()
            .instrument(track, &[])
            .map(|v| v.id)
            .ok_or("the track has no instrument plugin")?;
        self.set_insert_editor(id, open)
    }

    /// The sounds of `score` as JSON, for the inspector:
    ///
    /// ```text
    /// {"kit":{"state":"ready|loading|missing|failed"},"scanning":false,
    ///  "instruments":[{"key":"…","name":"Surge XT","vendor":"…","format":"CLAP","drum":false}],
    ///  "tracks":[{"choice":"auto","plays":"guitar","options":["auto","guitar",…],
    ///             "coverage":null,"missing":null,
    ///             "plugin":{"key":"…","name":"…","format":"CLAP","editor":true,"editorOpen":false}}]}
    /// ```
    ///
    /// `plays` is what the track plays after settling "automatic" and any fallback (`guitar`,
    /// `soundfont`, `kit` or `plugin`); `options` are the choices the track
    /// allows; `coverage` is the share of a drum track's notes the kit has sounds for (0 to 1).
    /// Doesn't wait for anything.
    pub fn sounds_json(&mut self, score: &Score) -> String {
        self.kit_loading();
        let kit_state = match &self.kit {
            KitState::Ready(_) => "ready",
            KitState::Loading(_) => "loading",
            KitState::Unset | KitState::Absent => "missing",
            KitState::Failed(_) => "failed",
        };
        let kit_keys = match &self.kit {
            KitState::Ready(kit) => Some(kit.keys()),
            _ => None,
        };
        let open = self
            .player
            .as_ref()
            .map_or_else(Vec::new, |p| p.inserts().open_editors());
        let available = Available {
            kit_keys,
            plugin_tracks: self
                .player
                .as_ref()
                .map_or_else(Vec::new, |p| p.inserts().instrument_tracks()),
        };
        let settings = Settings {
            sounds: self.sounds.clone(),
            ..Settings::default()
        };
        let tracks: Vec<String> = (0..score.tracks.len())
            .map(|i| {
                let track = &score.tracks[i];
                let sound = resolve(score, i, &settings, &available);
                let plays = match &sound {
                    Sound::Guitar(_) => "guitar",
                    Sound::SoundFont { .. } => "soundfont",
                    Sound::Kit => "kit",
                    Sound::Plugin { .. } => "plugin",
                };
                let choice = match self.sounds.get(i) {
                    Some(c) => c.kind(),
                    None => "auto",
                };
                let mut options = vec!["auto"];
                if ::guitar::score::setup(track).is_some() {
                    options.push("guitar");
                }
                if kit_keys.is_some() && track.instrument.kind == model::InstrumentKind::Drums {
                    options.push("kit");
                }
                options.extend(["soundfont", "plugin"]);
                let options: Vec<String> = options.iter().map(|o| json_string(o)).collect();
                let coverage = kit_keys
                    .as_ref()
                    .and_then(|keys| crate::sounds::drum_coverage(track, keys))
                    .map_or("null".to_string(), |c| format!("{c:.4}"));
                let missing = self
                    .kept_sounds
                    .iter()
                    .find(|s| s.track == i)
                    .map_or("null".to_string(), |s| json_string(&s.name));
                let plugin = self
                    .player
                    .as_ref()
                    .and_then(|p| p.inserts().instrument(i, &open))
                    .map_or("null".to_string(), |v| {
                        format!(
                            r#"{{"key":{},"name":{},"format":"{}","editor":{},"editorOpen":{}}}"#,
                            json_string(&v.key),
                            json_string(&v.name),
                            v.format.name(),
                            v.has_editor,
                            v.editor_open
                        )
                    });
                format!(
                    r#"{{"choice":"{choice}","plays":"{plays}","options":[{}],"coverage":{coverage},"missing":{missing},"plugin":{plugin}}}"#,
                    options.join(","),
                )
            })
            .collect();
        let catalog = self.catalog();
        let instruments: Vec<String> = catalog
            .instruments()
            .iter()
            .map(|p| {
                format!(
                    r#"{{"key":{},"name":{},"vendor":{},"format":"{}","drum":{}}}"#,
                    json_string(&crate::plugin_key(p)),
                    json_string(&p.name),
                    json_string(&p.vendor),
                    p.format.name(),
                    crate::catalog::is_drum(p)
                )
            })
            .collect();
        format!(
            r#"{{"kit":{{"state":"{kit_state}"}},"scanning":{},"instruments":[{}],"tracks":[{}]}}"#,
            catalog.is_scanning(),
            instruments.join(","),
            tracks.join(",")
        )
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

    pub fn status(&mut self) -> Status {
        self.player.as_mut().map_or(Status::Stopped, Player::status)
    }

    /// The levels since the last call, for the level meters; `None` while nothing plays.
    pub fn meters(&self) -> Option<Meters> {
        self.player.as_ref().and_then(Player::meters)
    }
}

/// `text` as a JSON string.
pub fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The status as JSON for the UI: `{"state":"stopped"}`,
/// `{"state":"countIn","beat":1,"beats":4}` or
/// `{"state":"playing","bar":3,"offset":0.25,"x":123.5}`, with `x` from `playhead_x`
/// (staff spaces from the system start). While playing or counting in, `meters` (if any) adds
/// `,"meters":{"tracks":[0.1234,...],"master":[0.5,0.4]}`: the peak levels since the last poll.
pub fn status_json(
    status: Status,
    playhead_x: impl FnOnce(usize, f64) -> Option<f32>,
    meters: Option<&Meters>,
) -> String {
    let meters = meters.map_or(String::new(), |m| {
        let tracks: Vec<String> = m.tracks.iter().map(|v| format!("{v:.4}")).collect();
        format!(
            r#","meters":{{"tracks":[{}],"master":[{:.4},{:.4}]}}"#,
            tracks.join(","),
            m.master[0],
            m.master[1]
        )
    });
    match status {
        Status::Stopped => r#"{"state":"stopped"}"#.to_string(),
        Status::CountIn { beat, beats } => {
            format!(r#"{{"state":"countIn","beat":{beat},"beats":{beats}{meters}}}"#)
        }
        Status::Playing(cursor) => {
            let x = playhead_x(cursor.bar, cursor.offset)
                .filter(|x| x.is_finite())
                .map_or("null".to_string(), |x| format!("{x:.3}"));
            format!(
                r#"{{"state":"playing","bar":{},"offset":{:.6},"x":{x}{meters}}}"#,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn meters() -> Meters {
        Meters {
            tracks: vec![0.1, 0.5],
            master: [0.25, 1.0],
        }
    }

    #[test]
    fn status_json_adds_the_meters_while_playing_and_counting_in() {
        let status = Status::CountIn { beat: 1, beats: 4 };
        assert_eq!(
            status_json(status, |_, _| None, Some(&meters())),
            r#"{"state":"countIn","beat":1,"beats":4,"meters":{"tracks":[0.1000,0.5000],"master":[0.2500,1.0000]}}"#
        );
        assert_eq!(
            status_json(status, |_, _| None, None),
            r#"{"state":"countIn","beat":1,"beats":4}"#
        );
        // Stopped has no meters, even if some are passed.
        assert_eq!(
            status_json(Status::Stopped, |_, _| None, Some(&meters())),
            r#"{"state":"stopped"}"#
        );
    }
}
