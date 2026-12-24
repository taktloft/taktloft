// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The output device in the settings (#203): what there is to choose, the choice, and what
//! plays when it can't be had. The host keeps the choice, per computer.

use model::Score;

use super::Session;
use crate::api::{self, to_json};
use crate::output::{Fallback, OutputChoice};
use crate::player::Player;

impl Session {
    /// The output the user chose, also before anything has played.
    fn output_choice(&self) -> OutputChoice {
        OutputChoice {
            id: self.request.id.clone(),
            name: self.request.device.clone(),
            exclusive: self.request.exclusive,
            buffer_frames: self.request.buffer_frames,
        }
    }

    /// The devices to choose from, the one that plays and what is wrong with the choice, as
    /// JSON ([`api::AudioOutput`]). Opens nothing.
    pub fn audio_output_json(&self) -> String {
        let devices = audio::device_choices(self.request.fake.as_ref());
        to_json(&api::AudioOutput {
            default: devices
                .iter()
                .find(|d| d.is_default)
                .map(|d| d.name.clone()),
            devices: devices
                .into_iter()
                .map(|d| api::OutputDevice {
                    id: d.id,
                    name: d.name,
                })
                .collect(),
            can_be_exclusive: cfg!(windows) || self.request.fake.is_some(),
            sample_rate: self
                .player
                .as_ref()
                .and_then(Player::output)
                .map(|o| o.sample_rate),
            problem: self.output_problem(),
        })
    }

    /// What of the user's choice couldn't be had when the output opened.
    pub fn output_problem(&self) -> Option<api::OutputProblem> {
        let output = self.player.as_ref()?.output()?;
        let kind = match output.fallback? {
            Fallback::Device => "device",
            Fallback::Exclusive => "exclusive",
            Fallback::Buffer => "buffer",
        };
        Some(api::OutputProblem {
            kind,
            wanted: self
                .output_choice()
                .name
                .unwrap_or_else(|| output.device.clone()),
            device: output.device.clone(),
        })
    }

    /// Plays on `choice` from now on; music that plays goes on there from where it is.
    pub fn set_output(&mut self, score: &Score, choice: OutputChoice) -> Result<(), String> {
        self.request.id = choice.id.clone();
        self.request.device = choice.name.clone();
        self.request.exclusive = choice.exclusive;
        self.request.buffer_frames = choice.buffer_frames;
        match &mut self.player {
            Some(player) => player.set_output(score, choice).map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    /// Whether the output device went away under the engine ([`Session::recover_output`]).
    pub fn output_lost(&self) -> bool {
        self.player.as_ref().is_some_and(Player::output_lost)
    }

    /// The device is gone: music that plays goes on, on the system's default output.
    pub fn recover_output(&mut self, score: &Score) -> Result<(), String> {
        match &mut self.player {
            Some(player) if player.output_lost() => {
                player.restart_output(score).map_err(|e| e.to_string())
            }
            _ => Ok(()),
        }
    }

    /// Plays a few notes on the output chosen (waits for the SoundFont, as every play).
    pub fn test_sound(&mut self) -> Result<(), String> {
        self.player()?.test_sound().map_err(|e| e.to_string())
    }
}
