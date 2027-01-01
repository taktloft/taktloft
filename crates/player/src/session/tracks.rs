// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tracks changed places (#579): a track was added above others, moved or removed, or an
//! undo or redo did that. The player keeps a track's mixer, sound, amp and plugins by its
//! position, so they follow the track here: by its ID.

use model::{Id, Score};

use crate::SoundChoice;
use crate::mix::{MixState, initial_mix};
use crate::saved::{SavedInsert, SavedSong, SavedSound};
use audio::MASTER;

use super::{Font, Session};

impl Session {
    /// Whether the tracks of the song (their IDs in order) are not the ones the player holds
    /// the settings of: [`Session::follow_tracks`] is due.
    pub fn tracks_changed(&self, ids: &[Id]) -> bool {
        !self.track_ids.is_empty() && self.track_ids != ids
    }

    /// The IDs of the tracks the player holds the settings of, in their order: that of what
    /// [`Session::take_changed`] gives.
    pub fn known_tracks(&self) -> &[Id] {
        &self.track_ids
    }

    /// What [`Session::take_changed`] gave couldn't be written into the song, because its
    /// tracks are others by now: the settings are to be told again.
    pub fn untold(&mut self) {
        self.written = SavedSong::default();
        self.write_settings();
    }

    /// The tracks of `score` are not in the order the player knows (see
    /// [`Session::tracks_changed`]): every track keeps its mixer, sound, amp, inserts and
    /// instrument plugin, the way it was at its place before. A track that is new to the
    /// player (an undo brought it back) gets what the song's document holds for it, which is
    /// `saved` ([`crate::saved::from_mixer`] of `score`: by track ID, kept for a removed track
    /// so that undoing its removal gives it back). The tracks that are gone lose theirs from
    /// the player (not from the document).
    ///
    /// Playback stops: the graph is built for the old order, and the next play builds it
    /// again. The settings the player writes into the song next ([`Session::take_changed`])
    /// are in the new order. Returns whether anything had to be done.
    pub fn follow_tracks(&mut self, score: &Score, saved: Option<SavedSong>) -> bool {
        let ids: Vec<Id> = score.tracks.iter().map(|t| t.id).collect();
        if !self.tracks_changed(&ids) {
            return false;
        }
        let old = std::mem::replace(&mut self.track_ids, ids.clone());
        // Where each old track went, and where each new one came from.
        let went: Vec<Option<usize>> = old
            .iter()
            .map(|id| ids.iter().position(|n| n == id))
            .collect();
        let came: Vec<Option<usize>> = ids
            .iter()
            .map(|id| old.iter().position(|o| o == id))
            .collect();
        let count = ids.len();
        let saved = saved.unwrap_or_default();
        let new_here = |track: usize| came[track].is_none();
        // What was told is old: the settings the player holds are written again below, in the
        // new order, from the player's own state (even if they look the same by position).
        if self.changed.take().is_some() {
            self.written = SavedSong::default();
        }

        // The mixer: the tracks keep theirs; a returning one gets the document's.
        let fresh = initial_mix(score);
        let mix = self.mix.take().map(|old_mix| {
            let tracks = (0..count)
                .map(|i| {
                    came[i]
                        .and_then(|o| old_mix.tracks.get(o).copied())
                        .or_else(|| saved.mix.as_ref().and_then(|m| m.tracks.get(i)).copied())
                        .or_else(|| fresh.tracks.get(i).copied())
                        .unwrap_or_default()
                })
                .collect();
            let mut mix = MixState { tracks, ..old_mix };
            self.apply_early(&ids, &mut mix);
            mix
        });
        self.early.clear();
        let player_mix = mix.clone().unwrap_or_else(|| initial_mix(score));

        // The sound choices, and the saved plugins that couldn't be restored.
        let sounds: Vec<SoundChoice> = (0..count)
            .map(|i| {
                came[i]
                    .and_then(|o| self.sounds.get(o).cloned())
                    .unwrap_or(SoundChoice::Auto)
            })
            .collect();
        let move_insert = |mut item: SavedInsert| {
            if item.track != MASTER && !audio::is_bus(item.track) {
                item.track = went.get(item.track).copied().flatten()?;
            }
            Some(item)
        };
        let move_sound = |mut item: SavedSound| {
            item.track = went.get(item.track).copied().flatten()?;
            Some(item)
        };
        self.kept = std::mem::take(&mut self.kept)
            .into_iter()
            .filter_map(move_insert)
            .collect();
        self.kept_sounds = std::mem::take(&mut self.kept_sounds)
            .into_iter()
            .filter_map(move_sound)
            .collect();

        // The player: stops, and its inserts and plugins change their tracks.
        if let Some(player) = &mut self.player {
            player.remap_tracks(&went, &player_mix);
        }
        self.mix = mix;
        self.sounds = sounds;
        self.tracks = count;
        self.console.remap(&went);
        self.unheard.remap(&went);

        // The tracks that are new to the player take what the document has for them.
        let inserts: Vec<SavedInsert> = saved
            .inserts
            .into_iter()
            .filter(|i| i.track != MASTER && new_here(i.track))
            .collect();
        let choices: Vec<SavedSound> = saved
            .sounds
            .into_iter()
            .filter(|s| new_here(s.track))
            .collect();
        self.restore_inserts(score, inserts);
        self.restore_sounds(score, choices);
        let back: Vec<Id> = (0..count)
            .filter(|&t| new_here(t))
            .map(|t| ids[t])
            .collect();
        // Without a SoundFont nothing plays, and all of the routing is only remembered.
        let silent = matches!(self.font, Font::Failed(_));
        let now = if silent { &self.unheard } else { &self.console };
        let mut full = now.with_returned(&saved.routing, &ids, &back);
        if silent {
            self.unheard = std::mem::take(&mut full);
        }
        if let Some(player) = &self.player {
            let there = |id, on| player.inserts().find(id).is_some_and(|(t, _)| t == on);
            let unheard = full.split_off_unheard(there);
            self.unheard.add_unheard(unheard);
        }
        let without = std::mem::replace(&mut self.console, full);
        if self.sync_returns(score).is_err() {
            // What came back doesn't fit what the user has routed since.
            self.console = without;
            if let Err(e) = self.sync_returns(score) {
                self.missing.push(e);
            }
        }

        // What the song is to hold now, in the new order.
        self.save_settings();
        true
    }
}
