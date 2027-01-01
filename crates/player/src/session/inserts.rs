// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plugin inserts, instrument plugins and the built-in amp of the open song.

use std::path::{Path, PathBuf};

use model::Score;

use audio::MASTER;

use crate::Catalog;
use crate::InsertView;
use crate::ampinsert::{AMP_FORMAT, AMP_KEY, AMP_NAME, AmpSettings};
use crate::api;
use crate::saved::SavedInsert;

use super::Session;

impl Session {
    /// Loads the saved inserts again; those that can't be loaded are remembered by name.
    pub(super) fn restore_inserts(
        &mut self,
        score: &Score,
        inserts: Vec<SavedInsert>,
    ) -> Vec<(usize, Option<u64>)> {
        let mut ids = Vec::new();
        if inserts.is_empty() {
            return ids;
        }
        // A first scan (no cache yet) is a matter of seconds; the built-in amp needs none.
        let catalog = self.catalog().clone();
        let mut waited = 0;
        while inserts.iter().any(|i| i.key != AMP_KEY) && catalog.is_scanning() && waited < 1200 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            waited += 1;
        }
        for item in inserts {
            let at = ids.len();
            ids.push((item.track, None));
            if item.key == AMP_KEY {
                let settings = item.amp.unwrap_or(AmpSettings::preset(amp::Preset::Clean));
                let tracks = score.tracks.len();
                let added = self.player().and_then(|p| {
                    let id = p
                        .add_amp_as(tracks, item.track, usize::MAX, settings, item.id)
                        .map_err(|e| e.to_string())?;
                    p.set_insert_bypass(id, item.bypass);
                    Ok(id)
                });
                ids[at].1 = added.as_ref().ok().copied();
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
            let added = self.add_insert_info(score, track, None, &info, item.id);
            match added {
                Ok(id) => {
                    ids[at].1 = Some(id);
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
        ids
    }

    /// The inserts as they are now, plus those that couldn't be restored.
    pub(super) fn current_inserts(&self) -> Vec<SavedInsert> {
        let mut inserts = self
            .player
            .as_ref()
            .map_or_else(Vec::new, |p| p.inserts().export());
        inserts.extend(self.kept.iter().cloned());
        inserts
    }

    /// Waits for a running plugin scan (a first scan, with no cache yet, takes seconds).
    pub(super) fn wait_for_scan(&mut self) {
        let catalog = self.catalog().clone();
        let mut waited = 0;
        while catalog.is_scanning() && waited < 1200 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            waited += 1;
        }
    }

    /// Keeps the list of installed plugins in `file` (in the app's config folder).
    pub fn set_plugin_cache(&mut self, file: PathBuf) {
        self.plugin_cache = Some(file);
    }

    /// Scans `folders` too, always, besides the standard plugin folders (Taktloft's old own
    /// folder, or a `--plugin-dir` somewhere else). Set them before the plugins are first
    /// asked for.
    pub fn set_plugin_folders(&mut self, folders: Vec<PathBuf>) {
        self.plugin_folders = folders;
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

    /// The installed plugins; the first call starts scanning if there is no cache yet.
    pub(super) fn catalog(&mut self) -> &Catalog {
        let cache = &self.plugin_cache;
        let folders = &self.plugin_folders;
        self.catalog
            .get_or_insert_with(|| Catalog::with_folders(cache.clone(), folders.clone()))
    }

    /// The installed plugins that can be inserts, as JSON (see [`Catalog::list`]), with
    /// the built-in amp first (`"format":"built-in"`, vendor Taktloft).
    pub fn plugins_json(&mut self) -> String {
        let mut list = self.catalog().list();
        list.plugins.insert(
            0,
            api::PluginEntry {
                key: AMP_KEY.to_string(),
                name: AMP_NAME.to_string(),
                vendor: "Taktloft".to_string(),
                format: AMP_FORMAT,
                kind: "effect",
            },
        );
        api::to_json(&list)
    }

    /// Scans for plugins again, in the background.
    pub fn rescan_plugins(&mut self) {
        self.catalog().rescan();
    }

    /// The plugin inserts of `score` as JSON (an [`api::InsertState`]):
    /// `{"max":8,"missing":["name"…],"master":[insert…],"tracks":[[insert…],…]}` (`missing`:
    /// plugins saved with the song that are no longer installed), an insert being
    /// `{"id":1,"name":"…","format":"CLAP","bypass":false,"latency":0,"editor":true,
    /// "editorOpen":false,"amp":null}`; the built-in amp has `"format":"built-in"` and its
    /// settings in `amp` ([`AmpSettings::to_json`]).
    pub fn inserts_json(&mut self, score: &Score) -> String {
        let views = |track: usize, open: &[u64]| -> Vec<api::InsertInfo> {
            let list: Vec<InsertView> = self
                .player
                .as_ref()
                .map_or_else(Vec::new, |p| p.inserts().view(track, open));
            list.iter()
                .map(|v| api::InsertInfo {
                    id: v.id,
                    name: v.name.clone(),
                    format: v.format,
                    amp: v.amp.map(|a| a.view()),
                    bypass: v.bypass,
                    latency: v.latency,
                    editor: v.has_editor,
                    crashed: v.crashed,
                    sidechain: v.sidechain,
                    editor_open: v.editor_open,
                })
                .collect()
        };
        let open = self
            .player
            .as_ref()
            .map_or_else(Vec::new, |p| p.inserts().open_editors());
        use crate::sounds::SoundChoice;
        let mut mono = Vec::new();
        let inserts = self.player.as_ref().map(|p| p.inserts());
        for (i, track) in score.tracks.iter().enumerate() {
            let guitar = match self.sounds.get(i) {
                None | Some(SoundChoice::Auto) => matches!(
                    crate::sounds::default_choice(track, None),
                    SoundChoice::Guitar
                ),
                Some(choice) => matches!(choice, SoundChoice::Guitar | SoundChoice::GuitarClean),
            };
            if inserts.map_or(guitar, |v| v.mono(i, Some((i, 0)), guitar)) {
                mono.push(i);
            }
        }
        if let Some(v) = inserts {
            mono.extend(self.console.mono_buses(v));
        }
        api::to_json(&api::InsertState {
            mono: (!mono.is_empty()).then_some(mono),
            max: audio::MAX_INSERTS,
            missing: self.missing.clone(),
            routing: self.console.json(),
            buses: (0..audio::BUS_COUNT)
                .take(self.console.last_slot())
                .map(|i| views(audio::BUS_BASE + i, &open))
                .collect(),
            master: views(MASTER, &open),
            tracks: (0..score.tracks.len()).map(|t| views(t, &open)).collect(),
        })
    }

    /// Puts the plugin with catalog key `key` on `track` of `score` (`None`: the master) at
    /// `index` (default: the end). Returns the new insert's id. The built-in amp starts with
    /// the preset named `preset` (`clean`, `crunch`, `high-gain`, `bass`; the Add Track
    /// dialog's choice, #484), by default the one the track's sound calls for.
    pub fn add_insert(
        &mut self,
        score: &Score,
        track: Option<usize>,
        index: Option<usize>,
        key: &str,
        preset: Option<&str>,
    ) -> Result<u64, String> {
        if track.is_some_and(|id| audio::is_bus(id) && !self.console.has(id)) {
            return Err("Unknown bus".into());
        }
        if key == AMP_KEY {
            let preset = match preset {
                Some(name) => {
                    amp::Preset::from_name(name).ok_or_else(|| format!("no amp preset {name:?}"))?
                }
                // The preset the track's sound calls for; clean where it calls for none.
                None => track
                    .and_then(|t| score.tracks.get(t))
                    .and_then(crate::sounds::default_amp)
                    .unwrap_or(amp::Preset::Clean),
            };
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
        let id = self.add_insert_info(score, track, index, &info, 0)?;
        self.save_settings();
        Ok(id)
    }

    fn add_insert_info(
        &mut self,
        score: &Score,
        track: Option<usize>,
        index: Option<usize>,
        info: &plugins::PluginInfo,
        id: u64,
    ) -> Result<u64, String> {
        let tracks = score.tracks.len();
        self.player()?
            .add_insert_as(
                tracks,
                track.unwrap_or(MASTER),
                index.unwrap_or(usize::MAX),
                info,
                id,
            )
            .map_err(|e| format!("{}: {e}", info.name))
    }

    pub fn remove_insert(&mut self, id: u64) -> bool {
        let removed = self.player.as_mut().is_some_and(|p| p.remove_insert(id));
        if removed {
            self.unlink(id);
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

    /// Brings the built-in amps of `chains` (`None`: the master) to what the song's mixer has
    /// after an undo or redo: each gets its settings there, and those that the song has more or
    /// fewer of than the player are added (at their place in the chain, with their ID) or
    /// removed, as when a change of instrument took the amp away or gave it (#523). Plugin
    /// inserts stay as they are. Returns whether anything changed.
    pub fn sync_amps(&mut self, score: &Score, chains: &[Option<model::Id>]) -> bool {
        let Some(player) = &mut self.player else {
            return false;
        };
        let tracks = score.tracks.len();
        let mut changed = false;
        let channels = (0..tracks)
            .map(|t| (t, Some(score.tracks[t].id)))
            .chain([(MASTER, None)]);
        for (track, id) in channels.filter(|(_, id)| chains.contains(id)) {
            // The wanted amps by ID, with their place in the chain.
            let wanted: Vec<(usize, u64, AmpSettings)> = score
                .mixer
                .chain(id)
                .iter()
                .enumerate()
                .filter_map(|(at, i)| {
                    (i.amp.as_ref()).map(|a| (at, i.id, AmpSettings::from_spec(a)))
                })
                .collect();
            let have = player.inserts().amps(track);
            for (amp, _) in &have {
                if wanted.iter().all(|(_, id, _)| id != amp) {
                    changed |= player.remove_insert(*amp);
                }
            }
            for (at, id, settings) in wanted {
                match have.iter().find(|(amp, _)| *amp == id) {
                    Some((_, now)) => {
                        changed |= *now != settings && player.set_amp(id, settings).is_ok();
                    }
                    // What the song names by its ID (a lane, a step) is to find it again.
                    None => {
                        let index = at.min(player.inserts().len(track));
                        let added = player.add_amp_as(tracks, track, index, settings, id);
                        changed |= added.is_ok();
                    }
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
                self.add_insert_info(score, Some(track), None, info, 0)?;
                added += 1;
            }
        }
        Ok(added)
    }
}
