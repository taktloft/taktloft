// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The session's side of an audition (`crate::audition`).

use super::Session;
use crate::{Audition, Settings};

impl Session {
    /// Plays `audition` once with the song's mixer and sounds (see [`Player::audition`]).
    /// Nothing while the sounds are still loading (an edit is not heard late), or if there are
    /// none or there is no device to play them on: pressing play says so.
    pub fn audition(&mut self, audition: &Audition) -> Result<Option<u64>, String> {
        if self.font_loading() || self.wait_for_font().is_err() {
            return Ok(None);
        }
        let settings = Settings {
            mix: Some(self.mixer(&audition.score)),
            sounds: self.sounds.clone(),
            ..Settings::default()
        };
        match self.player()?.audition(audition, &settings) {
            Err(crate::Error::Audio(_)) => Ok(None),
            played => played.map_err(|e| e.to_string()),
        }
    }

    /// See [`Player::end_audition`].
    pub fn end_audition(&mut self, number: u64) {
        if let Some(player) = &mut self.player {
            player.end_audition(number);
        }
    }
}
