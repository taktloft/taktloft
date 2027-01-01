// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each track plays on: the choices saved with the song and the JSON the UI lists them with.

use model::Score;

use crate::api;
use crate::saved::SavedSound;
use crate::sounds::{Available, default_choice, resolve};
use crate::{PlayFrom, Settings, Sound, SoundChoice, Status};

use super::{KitState, Session};

impl Session {
    /// Takes the saved sounds of the tracks back; instrument plugins are loaded again with
    /// their state, and those that can't be are remembered by name.
    pub(super) fn restore_sounds(&mut self, score: &Score, sounds: Vec<SavedSound>) {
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
            if let Err(e) = self.sync_returns(score) {
                self.missing.push(e);
            }
            self.save_settings();
            if self.player.is_some() {
                let _ = self.prepare(score);
            }
        }
        back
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

    /// The choices that were made (not the defaults left alone), with the instrument plugins' state, and those
    /// plugins that couldn't be restored.
    pub(super) fn current_sounds(&self) -> Vec<SavedSound> {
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

    /// What each track of the open song was told to play on, by track (shorter than the song,
    /// or [`SoundChoice::Auto`]: the track plays its default).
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
        if choice == SoundChoice::Auto {
            // There is no "automatic" to choose (#482): the default is one of the sounds.
            return Err("choose a sound".into());
        }
        self.note_instrument(score, track);
        self.change_sound(score, track, choice)
    }

    /// Remembers what is set in the instrument plugin of `track`, which is about to go.
    fn note_instrument(&mut self, score: &Score, track: usize) {
        let Some((player, t)) = self.player.as_ref().zip(score.tracks.get(track)) else {
            return;
        };
        if player.inserts().instrument(track, &[]).is_some()
            && let Some(last) =
                (player.inserts().export_instruments().into_iter()).find(|s| s.track == track)
        {
            self.left.note_sound(t.id, last);
        }
    }

    /// [`Session::set_track_sound`], which also takes [`SoundChoice::Auto`] (the track plays
    /// its default again), for an undo that takes a choice back.
    fn change_sound(
        &mut self,
        score: &Score,
        track: usize,
        choice: SoundChoice,
    ) -> Result<(), String> {
        let t = score
            .tracks
            .get(track)
            .ok_or_else(|| "the song has no such track".to_string())?;
        if choice != SoundChoice::Auto {
            crate::sounds::validate(t, &choice)?;
        }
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
        // The kit can be chosen while it isn't installed or still loads: the SoundFont plays
        // until it is there (#482), and the Track tab says so.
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
            // The plugin it had is gone: the track plays its default.
            if matches!(self.sounds.get(track), Some(SoundChoice::Plugin(_))) {
                self.set_choice(score, track, SoundChoice::Auto);
                let _ = self.sync_returns(score);
            }
            return Err(error);
        }
        self.set_choice(score, track, choice);
        self.kept_sounds.retain(|s| s.track != track);
        self.sync_returns(score)?;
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
                        count_in: 0,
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

    /// Gives `tracks` the sounds the song's mixer has (after an undo or redo; a change of
    /// instrument takes the sound with it, #523): a track the song has no choice for plays
    /// its default. An instrument plugin the song chose comes back with its state; one
    /// that is loaded and no longer chosen is unloaded. Returns whether any track changed.
    pub fn sync_sounds(
        &mut self,
        score: &Score,
        blob: &dyn Fn(&model::BlobHash) -> Option<Vec<u8>>,
        tracks: &[model::Id],
    ) -> bool {
        let wanted = crate::saved::from_mixer(score, blob)
            .map(|saved| saved.sounds)
            .unwrap_or_default();
        let mut changed = false;
        for track in 0..score.tracks.len() {
            if !tracks.contains(&score.tracks[track].id) {
                continue;
            }
            let want = wanted.iter().find(|s| s.track == track);
            let now = self.sounds.get(track).cloned().unwrap_or_default();
            let now = if now == SoundChoice::GuitarClean {
                SoundChoice::Guitar
            } else {
                now
            };
            let target = want.map_or(SoundChoice::Auto, |s| match &s.choice {
                SoundChoice::GuitarClean => SoundChoice::Guitar,
                other => other.clone(),
            });
            if now == target {
                continue;
            }
            let id = score.tracks[track].id;
            self.note_instrument(score, track);
            let done = match want {
                // Plugins come back with their saved state (the blob of the song's mixer).
                Some(sound) if matches!(sound.choice, SoundChoice::Plugin(_)) => {
                    self.pause();
                    let mut sound = sound.clone();
                    self.left.recall_sound(id, &mut sound);
                    self.restore_sounds(score, vec![sound]);
                    true
                }
                _ => self.change_sound(score, track, target).is_ok(),
            };
            changed |= done;
        }
        if changed {
            if let Err(e) = self.sync_returns(score) {
                self.missing.push(e);
            }
            self.save_settings();
        }
        changed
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
    ///  "tracks":[{"choice":"guitar","plays":"guitar","options":["guitar","soundfont","plugin"],
    ///             "coverage":null,"missing":null,"bank":0,
    ///             "presets":[{"bank":0,"program":29,"name":"Overdrive Guitar"}],
    ///             "plugin":{"key":"…","name":"…","format":"CLAP","editor":true,"editorOpen":false}}]}
    /// ```
    ///
    /// `choice` is the sound chosen for the track, or its default where none was chosen
    /// ([`default_choice`], #482); `plays` is what plays after any fallback (`guitar`,
    /// `soundfont`, `kit` or `plugin`: the kit isn't loaded, a plugin isn't installed);
    /// `options` are the choices the track allows: `guitar` for guitars and basses (General
    /// MIDI programs 24–39, #512), `kit` for
    /// drums (also while the kit isn't there), then `soundfont` and `plugin`; `coverage` is the
    /// share of a drum track's notes the kit has sounds for (0 to 1). Doesn't wait for anything.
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
        let presets = self
            .font_now()
            .map_or_else(Vec::new, |font| crate::presets::list(&font));
        let tracks: Vec<api::TrackSound> = (0..score.tracks.len())
            .map(|i| {
                let track = &score.tracks[i];
                let sound = resolve(score, i, &settings, &available);
                let plays = match &sound {
                    Sound::Guitar(_) => "guitar",
                    Sound::SoundFont { .. } => "soundfont",
                    Sound::Kit => "kit",
                    Sound::Plugin { .. } => "plugin",
                };
                let missing = self
                    .kept_sounds
                    .iter()
                    .find(|s| s.track == i)
                    .map(|s| s.name.clone());
                // A saved plugin that isn't installed is still the choice (it plays the
                // default meanwhile, and `missing` says so). A choice the track can't play
                // (the DI on a piano from an older song, #512) isn't: it plays the default.
                let choice = match self.sounds.get(i) {
                    _ if missing.is_some() => SoundChoice::Plugin(String::new()),
                    None | Some(SoundChoice::Auto) => default_choice(track, kit_keys.as_ref()),
                    Some(c) if crate::sounds::validate(track, c).is_err() => {
                        default_choice(track, kit_keys.as_ref())
                    }
                    Some(SoundChoice::GuitarClean) => SoundChoice::Guitar,
                    Some(c) => c.clone(),
                }
                .kind();
                let mut options = Vec::with_capacity(3);
                let setup = crate::sounds::guitar_setup(track);
                let model = setup.as_ref().map(crate::sounds::guitar_model);
                if setup.is_some() {
                    options.push("guitar");
                } else if track.instrument.kind == model::InstrumentKind::Drums {
                    options.push("kit");
                }
                options.extend(["soundfont", "plugin"]);
                let coverage = kit_keys
                    .as_ref()
                    .and_then(|keys| crate::sounds::drum_coverage(track, keys))
                    .map(|c| api::rounded(c, 4));
                let plugin = self
                    .player
                    .as_ref()
                    .and_then(|p| p.inserts().instrument(i, &open))
                    .map(|v| api::TrackPlugin {
                        key: v.key,
                        name: v.name,
                        format: v.format.name(),
                        editor: v.has_editor,
                        crashed: v.crashed,
                        editor_open: v.editor_open,
                    });
                api::TrackSound {
                    choice,
                    plays,
                    options,
                    model,
                    coverage,
                    missing,
                    plugin,
                    presets: crate::presets::for_track(&presets, track),
                    bank: track.instrument.midi_bank,
                }
            })
            .collect();
        let catalog = self.catalog();
        let instruments = catalog
            .instruments()
            .iter()
            .map(|p| api::InstrumentPlugin {
                key: crate::plugin_key(p),
                name: p.name.clone(),
                vendor: p.vendor.clone(),
                format: p.format.name(),
                drum: crate::catalog::is_drum(p),
            })
            .collect();
        api::to_json(&api::SoundState {
            step: None,
            kit: api::KitInfo { state: kit_state },
            scanning: catalog.is_scanning(),
            instruments,
            tracks,
        })
    }
}
