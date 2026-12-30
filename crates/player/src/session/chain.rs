// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Portable insert presets. No channel IDs, file paths or send destinations.
use super::Session;
use crate::ampinsert::{AMP_KEY, AmpSettings};
use base64::prelude::{BASE64_STANDARD, Engine};
use serde::{Deserialize, Serialize};

const LIMIT: usize = 64 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
struct Chain {
    version: u8,
    inserts: Vec<Item>,
}
#[derive(Serialize, Deserialize)]
struct Item {
    key: String,
    name: String,
    bypass: bool,
    state: Option<String>,
    amp: Option<Amp>,
}
#[derive(Serialize, Deserialize)]
struct Amp {
    preset: String,
    gain: f32,
    volume: f32,
    bass: f32,
    middle: f32,
    treble: f32,
}

impl Session {
    fn chain_channel(&self, channel: Option<usize>) -> Result<usize, String> {
        match channel {
            None => Ok(audio::MASTER),
            Some(id) if id < self.tracks || self.console.has(id) => Ok(id),
            _ => Err("Unknown channel".into()),
        }
    }

    pub fn parameter_list(&mut self, track: usize, id: u64) -> Result<String, String> {
        serde_json::to_string(&self.player()?.inserts().parameters(track, id))
            .map_err(|e| e.to_string())
    }
    pub fn export_chain(&mut self, channel: Option<usize>) -> Result<String, String> {
        let track = self.chain_channel(channel)?;
        self.export_items(track, None)
    }
    fn export_items(&mut self, track: usize, only: Option<u64>) -> Result<String, String> {
        let host = self.player()?.inserts();
        if host
            .view(track, &[])
            .iter()
            .any(|e| e.crashed && only.is_none_or(|id| id == e.id))
        {
            return Err("Cannot save a stopped plugin".into());
        }
        let entries = host.export_selected(Some(track), only);
        if entries.is_empty() {
            return Err("Empty insert chain".into());
        }
        let mut inserts = Vec::new();
        for e in entries {
            if e.amp.is_none() && e.state.is_none() {
                return Err(format!("{} did not return its state", e.name));
            }
            inserts.push(Item {
                key: e.key,
                name: e.name,
                bypass: e.bypass,
                state: e.state.map(|s| BASE64_STANDARD.encode(s)),
                amp: e.amp.map(|a| Amp {
                    preset: a.preset.name().into(),
                    gain: a.controls.gain,
                    volume: a.controls.volume_db,
                    bass: a.controls.bass,
                    middle: a.controls.middle,
                    treble: a.controls.treble,
                }),
            });
        }
        let data = serde_json::to_string(&Chain {
            version: 1,
            inserts,
        })
        .map_err(|e| e.to_string())?;
        if data.len() > LIMIT {
            return Err("Chain exceeds 64 MiB".into());
        }
        Ok(data)
    }

    pub fn append_chain(
        &mut self,
        score: &model::Score,
        channel: Option<usize>,
        text: &str,
    ) -> Result<(), String> {
        self.insert_chain(score, channel, text, usize::MAX)
    }
    pub fn copy_insert(
        &mut self,
        score: &model::Score,
        id: u64,
        channel: Option<usize>,
        to: usize,
    ) -> Result<(), String> {
        let (source, _) = self.player()?.inserts().find(id).ok_or("Unknown insert")?;
        let data = self.export_items(source, Some(id))?;
        self.insert_chain(score, channel, &data, to)
    }
    fn insert_chain(
        &mut self,
        score: &model::Score,
        channel: Option<usize>,
        text: &str,
        at: usize,
    ) -> Result<(), String> {
        let track = self.chain_channel(channel)?;
        if text.len() > LIMIT {
            return Err("Chain exceeds 64 MiB".into());
        }
        let chain: Chain = serde_json::from_str(text).map_err(|_| "Invalid Taktloft chain")?;
        if chain.version != 1 || chain.inserts.is_empty() {
            return Err("Unsupported or empty chain".into());
        }
        let used = self.player()?.inserts().view(track, &[]).len();
        if chain.inserts.len() + used > audio::MAX_INSERTS {
            return Err(format!(
                "Only {} insert slots free",
                audio::MAX_INSERTS - used
            ));
        }
        // Resolve every entry against the local catalog before touching the destination.
        let mut prepared = Vec::new();
        for item in chain.inserts {
            let state = item
                .state
                .map(|s| BASE64_STANDARD.decode(s))
                .transpose()
                .map_err(|_| "Invalid plugin state")?;
            let (amp, plugin) = if item.key == AMP_KEY {
                let v = item.amp.ok_or("Missing amp settings")?;
                let preset = amp::Preset::from_name(&v.preset).ok_or("Unknown amp preset")?;
                let a = AmpSettings::preset(preset).changed(None, |k| {
                    Some(match k {
                        "gain" => v.gain,
                        "volume" => v.volume,
                        "bass" => v.bass,
                        "middle" => v.middle,
                        "treble" => v.treble,
                        _ => return None,
                    })
                })?;
                (Some(a), None)
            } else {
                let info = self
                    .catalog()
                    .find_saved(&item.key)
                    .filter(|p| p.kind != plugins::Kind::Instrument)
                    .ok_or_else(|| format!("Missing effect: {}", item.name))?;
                (None, Some(info))
            };
            prepared.push((amp, plugin, state, item.bypass));
        }
        let player = self.player()?;
        let mut added = Vec::new();
        let apply: Result<(), String> = (|| {
            for (amp, plugin, state, bypass) in prepared {
                let id = match (amp, plugin) {
                    (Some(a), _) => player.add_amp(score.tracks.len(), track, at, a),
                    (_, Some(info)) => player.add_insert(score.tracks.len(), track, at, &info),
                    _ => return Err("Invalid chain entry".into()),
                }
                .map_err(|e| e.to_string())?;
                added.push(id);
                player.set_insert_bypass(id, true);
                if let Some(data) = state
                    && !data.is_empty()
                    && !player.inserts().load_state(id, &data)
                {
                    return Err("Plugin rejected the saved state".into());
                }
                player.set_insert_bypass(id, bypass);
            }
            Ok(())
        })();
        if let Err(e) = apply {
            for id in added.into_iter().rev() {
                player.remove_insert(id);
            }
            return Err(e);
        }
        self.save_settings();
        Ok(())
    }
}
