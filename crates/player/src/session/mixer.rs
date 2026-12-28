// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mixer of the open song.

use model::Score;

use crate::{MixState, MixUpdate, initial_mix};

use super::Session;

impl Session {
    /// Another song has been opened: its mixer starts from its file again, and its plugin
    /// inserts start empty.
    pub fn reset_mixer(&mut self) {
        self.mix = None;
        self.console = Default::default();
        self.removed = Default::default();
        self.mix_set = false;
        self.sounds.clear();
        if let Some(player) = &mut self.player {
            player.reset_inserts();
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
    ///
    /// The metronome's level is the user's, not the song's: changing only that is heard and
    /// kept, but the song's settings don't change (the UI sets it after every song opens, and
    /// the song must stay clean for it, #462).
    pub fn set_mixer(&mut self, score: &Score, track: Option<usize>, update: &MixUpdate) {
        let mut mix = self.mixer(score).clone();
        mix.update(track, update);
        if let Some(player) = &mut self.player {
            player.set_mix(&mix);
        }
        self.mix = Some(mix);
        if update.volume_db.is_some()
            || update.pan.is_some()
            || update.mute.is_some()
            || update.solo.is_some()
            || update.master_db.is_some()
        {
            self.mix_set = true;
            self.write_settings();
        }
    }
}
