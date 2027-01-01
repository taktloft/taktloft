// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Routing lives with the song, one entry per setting ([`stored`]). Bus chains use the same
//! state blobs as track inserts.
use super::Session;
use crate::MixUpdate;
use crate::saved::SavedInsert;
use audio::{BUS_BASE, BUS_COUNT, MASTER, is_bus};
use model::BUS_KEY;
use serde::{Deserialize, Serialize};
mod stored;

/// Where a song from before #922 holds its routing: as the state of this insert of the master,
/// by the position of tracks and inserts.
const META: &str = "builtin:routing-v1";
const MAIN: usize = BUS_BASE - 1;
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub(crate) struct Console {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    parameters: Vec<ParameterLane>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    inputs: Vec<Input>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    styles: Vec<StripStyle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    drums: Vec<crate::mix::DrumFader>,
    buses: Vec<Bus>,
    sends: Vec<Link>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct StripStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rank: Option<usize>,
    #[serde(
        default,
        rename = "allOutputs",
        skip_serializing_if = "std::ops::Not::not"
    )]
    all_outputs: bool,
    id: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(default)]
    notes: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    collapsed: Option<bool>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Input {
    id: usize,
    #[serde(default)]
    db: f32,
    #[serde(default)]
    invert: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Bus {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    port: Option<Port>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    solo: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    fx: bool,
    id: usize,
    name: String,
    db: f32,
    pan: f32,
    mute: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Port {
    track: usize,
    pair: usize,
    label: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Link {
    from: usize,
    to: usize,
    key: Option<u64>,
    db: f32,
    group: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pre: bool,
}
fn channel(id: usize) -> usize {
    if id == MAIN { MASTER } else { id }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct ParameterLane {
    track: usize,
    insert: Option<u64>,
    plugin: String,
    param: u32,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    binary: Option<bool>,
    points: Vec<ParamPoint>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct ParamPoint {
    time: f64,
    value: f64,
    shape: String,
}
impl ParameterLane {
    fn normalize_switch(&mut self) {
        if self.binary == Some(true) {
            for pt in &mut self.points {
                pt.value = if pt.value >= 0.5 { 1. } else { 0. };
                if pt.shape != "step" {
                    pt.shape = "step".into();
                }
            }
        }
    }
}
impl Console {
    pub(super) fn mono_buses(&self, inserts: &crate::inserts::Inserts) -> Vec<usize> {
        self.buses
            .iter()
            .filter(|b| {
                inserts.mono(
                    b.id,
                    b.port.as_ref().map(|p| (p.track, p.pair.saturating_add(1))),
                    b.port.as_ref().is_some_and(|p| {
                        p.pair >= 128
                            && self
                                .drums
                                .iter()
                                .find(|d| d.track == p.track && usize::from(d.key) + 128 == p.pair)
                                .and_then(|d| d.mono)
                                .unwrap_or(matches!(p.pair, 163 | 164))
                    }),
                )
            })
            .map(|b| b.id)
            .collect()
    }
    pub(super) fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
    pub(super) fn last_slot(&self) -> usize {
        self.buses
            .iter()
            .filter(|b| is_bus(b.id))
            .map(|b| b.id - BUS_BASE + 1)
            .max()
            .unwrap_or_default()
    }
    pub(super) fn has(&self, id: usize) -> bool {
        self.buses.iter().any(|b| b.id == id)
    }
    /// Whether `id` is the strip of an instrument's separate output that isn't in use: the
    /// track's "separate outputs" are off, so the strip isn't shown and must not sound. Many
    /// synths send their parts to them all the time, besides the main output, where neither the
    /// track's volume, mute and solo nor the plugin's own volume would reach them (#695).
    fn unused_output(&self, id: usize) -> bool {
        self.buses
            .iter()
            .find(|b| b.id == id)
            .and_then(|b| b.port.as_ref())
            .is_some_and(|p| p.pair < 128 && !self.separate_outputs(p.track))
    }
    fn separate_outputs(&self, track: usize) -> bool {
        self.styles.iter().any(|v| v.id == track && v.all_outputs)
    }
    fn build(&self, s: &Session) -> Result<audio::Routing, String> {
        if self.buses.len() > BUS_COUNT || self.sends.len() > 256 {
            return Err("Routing capacity exceeded".into());
        }
        let mut r = audio::Routing::default();
        let mut counts = std::collections::HashMap::new();
        for p in &self.parameters {
            if (p.track >= s.tracks && !self.has(p.track))
                || p.points.windows(2).any(|w| w[0].time >= w[1].time)
                || p.points
                    .iter()
                    .any(|pt| pt.time < 0. || !(0.0..=1.0).contains(&pt.value))
            {
                return Err("Invalid automation".into());
            }
            if p.points.is_empty() || self.unused_output(p.track) {
                continue;
            }
            let count = counts.entry((p.track, p.insert)).or_insert(0);
            *count += 1;
            if *count > 256 {
                return Err("Maximum 256 automated parameters per instance".into());
            }
            let Some(host) = s.player.as_ref().map(|p| p.inserts()) else {
                continue;
            };
            if let Some(id) = p.insert {
                if !host.find(id).is_some_and(|(t, _)| t == p.track) {
                    continue;
                }
            } else if is_bus(p.track) {
                if p.plugin != "builtin:pan" {
                    continue;
                }
            } else if !host
                .instrument(p.track, &[])
                .is_some_and(|i| i.key == p.plugin)
            {
                continue;
            }
            r.parameters.push(audio::PluginLane {
                track: p.track,
                insert: p.insert,
                param: p.param,
                points: p
                    .points
                    .iter()
                    .map(|pt| {
                        (
                            pt.time,
                            pt.value,
                            match pt.shape.as_str() {
                                "step" => 0,
                                "exponential" => 2,
                                "sCurve" => 3,
                                _ => 1,
                            },
                        )
                    })
                    .collect(),
            });
        }
        for input in &self.inputs {
            let id = channel(input.id);
            if !(id < s.tracks || id == MASTER || self.has(id))
                || !(-18.0..=18.0).contains(&input.db)
                || r.inputs.iter().any(|v| v.0 == id)
            {
                return Err("Invalid input channel or trim".into());
            }
            let gain = audio::db_to_gain(input.db);
            r.inputs.push((id, if input.invert { -gain } else { gain }));
        }
        for bus in &self.buses {
            if !is_bus(bus.id)
                || bus.name.trim().is_empty()
                || bus.name.len() > 128
                || r.buses.iter().any(|b| b.0 == bus.id)
            {
                return Err("Invalid bus".into());
            }
            if self.unused_output(bus.id) {
                continue;
            }
            if bus.solo {
                r.solo_buses.push(bus.id);
            }
            if bus.mute {
                r.muted_buses.push(bus.id);
            }
            if let Some(port) = &bus.port {
                if port.track >= s.tracks
                    || (63..128).contains(&port.pair)
                    || port.pair >= 256
                    || bus.id < BUS_BASE + 16
                    || r.returns
                        .iter()
                        .any(|&(_, t, p, _)| t == port.track && p == port.pair)
                {
                    return Err("Invalid instrument output".into());
                }
                r.returns.push((bus.id, port.track, port.pair, bus.solo));
            }
            let (l, right) = audio::pan_gains(bus.pan.clamp(-1., 1.));
            let g = if bus.mute {
                0.
            } else {
                audio::db_to_gain(bus.db.clamp(audio::MIN_DB, crate::MAX_DB))
            };
            r.buses.push((bus.id, l * g, right * g));
        }
        for link in &self.sends {
            let to = channel(link.to);
            if !(link.from < s.tracks || self.has(link.from))
                || !(to < s.tracks || to == MASTER || self.has(to))
            {
                return Err("Unknown routing channel".into());
            }
            if self.unused_output(link.from) || self.unused_output(link.to) {
                continue;
            }
            if let Some(id) = link.key
                && !s.player.as_ref().is_some_and(|p| {
                    p.inserts()
                        .view(to, &[])
                        .iter()
                        .any(|e| e.id == id && e.sidechain)
                })
            {
                return Err("Sidechain input unavailable".into());
            }
            if r.sends
                .iter()
                .any(|a| a.from == link.from && a.to == to && a.insert == link.key)
            {
                return Err("Duplicate send".into());
            }
            r.sends.push(audio::AudioSend {
                from: link.from,
                to,
                insert: link.key,
                group: link.group,
                pre: link.pre && !link.group,
                gain: if link.group {
                    1.
                } else {
                    audio::db_to_gain(link.db.clamp(audio::MIN_DB, crate::MAX_DB))
                },
            });
        }
        Ok(r)
    }
    pub(super) fn remap(&mut self, went: &[Option<usize>]) {
        for b in &mut self.buses {
            if let Some(p) = &mut b.port {
                p.track = went.get(p.track).copied().flatten().unwrap_or(usize::MAX);
            }
        }
        let map = |i: usize| {
            if i >= MAIN {
                Some(i)
            } else {
                went.get(i).copied().flatten()
            }
        };
        self.parameters.retain_mut(|p| {
            map(p.track).is_some_and(|t| {
                p.track = t;
                true
            })
        });
        self.drums.retain_mut(|v| {
            map(v.track).is_some_and(|id| {
                v.track = id;
                true
            })
        });
        self.styles.retain_mut(|v| {
            map(v.id).is_some_and(|id| {
                v.id = id;
                true
            })
        });
        self.inputs.retain_mut(|input| {
            if let Some(id) = map(input.id) {
                input.id = id;
                true
            } else {
                false
            }
        });
        self.sends.retain_mut(|a| {
            if let (Some(from), Some(to)) = (map(a.from), map(a.to)) {
                a.from = from;
                a.to = to;
                true
            } else {
                false
            }
        });
    }
}
impl Console {
    /// The routing of a song from before #922 names inserts by their position in the chain:
    /// from here on by the ID they have among `inserts`.
    pub(super) fn name_inserts(&mut self, inserts: &[SavedInsert]) {
        let find = |place: u64, on: usize| {
            let mut chain = inserts.iter().filter(|i| i.track == channel(on));
            Some(chain.nth(usize::try_from(place).ok()?)?.id)
        };
        self.parameters.retain_mut(|a| {
            let Some(place) = a.insert else { return true };
            a.insert = find(place, a.track);
            a.insert.is_some()
        });
        self.sends.retain_mut(|a| {
            let Some(place) = a.key else { return true };
            a.key = find(place, a.to);
            a.key.is_some()
        });
    }
}
impl Session {
    /// The routing for the song: what plays, and what can't be heard here as far as its strips
    /// and inserts are still there.
    pub(super) fn song_routing(&self) -> Console {
        let mut all = if self.console == Console::default() {
            Console {
                parameters: Vec::new(),
                sends: Vec::new(),
                ..self.unheard.clone()
            }
        } else {
            self.console.clone()
        };
        let strips: Vec<usize> = all.buses.iter().map(|b| b.id).collect();
        let strip = |id: usize| id < self.tracks || channel(id) == MASTER || strips.contains(&id);
        let inserts = self.player.as_ref().map(|p| p.inserts());
        let insert = |id: Option<u64>| {
            id.is_none_or(|id| {
                self.kept.iter().any(|i| i.id == id)
                    || inserts.is_some_and(|i| i.find(id).is_some())
            })
        };
        for lane in &self.unheard.parameters {
            let key = |l: &ParameterLane| (l.track, l.insert, l.plugin.clone(), l.param);
            if strip(lane.track)
                && insert(lane.insert)
                && all.parameters.iter().all(|l| key(l) != key(lane))
            {
                all.parameters.push(lane.clone());
            }
        }
        for send in &self.unheard.sends {
            // A strip has one output: the one it has now.
            let there = |s: &Link| {
                let same = (s.to, s.key) == (send.to, send.key);
                s.from == send.from && (same || s.group && send.group)
            };
            if strip(send.from)
                && strip(send.to)
                && insert(send.key)
                && !all.sends.iter().any(there)
            {
                all.sends.push(send.clone());
            }
        }
        all.sort();
        all
    }

    /// Replace all direct solos as a single song edit. Bus members and their
    /// parents are opened by the routing graph, never stored as extra solos.
    pub fn solo_only(&mut self, score: &model::Score, channel: usize) -> Result<(), String> {
        if channel >= score.tracks.len() && !self.console.has(channel) {
            return Err("Unknown solo channel".into());
        }
        let reroute = self
            .console
            .buses
            .iter()
            .any(|b| b.solo != (b.id == channel));
        if reroute || self.console.drums.iter().any(|d| d.solo) {
            let mut next = self.console.clone();
            for bus in &mut next.buses {
                bus.solo = bus.id == channel;
            }
            for drum in &mut next.drums {
                drum.solo = false;
            }
            self.update_console(next, reroute)?;
        }
        // By the tracks' IDs, like every change of the mixer (#848); the new solo first, so no
        // moment without one is heard.
        let tracks = self.mixer(score).tracks;
        let solo = |on| MixUpdate {
            solo: Some(on),
            ..MixUpdate::default()
        };
        if tracks.get(channel).is_some_and(|t| !t.solo) {
            self.set_mixer(score, Some(channel), &solo(true));
        }
        for (i, track) in tracks.iter().enumerate() {
            if track.solo && i != channel {
                self.set_mixer(score, Some(i), &solo(false));
            }
        }
        self.mix_set = true;
        self.write_settings();
        Ok(())
    }

    pub fn set_routing(&mut self, score: &model::Score, json: &str) -> Result<(), String> {
        let new: Console = serde_json::from_str(json).map_err(|e| e.to_string())?;
        // Only instrument changes can create, move or remove return sources.
        let ports = |c: &Console| {
            c.buses
                .iter()
                .filter_map(|b| {
                    b.port
                        .as_ref()
                        .filter(|p| p.pair < 128)
                        .map(|p| (b.id, p.track, p.pair))
                })
                .collect::<Vec<_>>()
        };
        if new.buses.iter().filter_map(|b| b.port.as_ref()).any(|p| {
            p.pair >= 128
                && !score
                    .tracks
                    .get(p.track)
                    .is_some_and(|t| t.instrument.kind == model::InstrumentKind::Drums)
        }) {
            return Err("Invalid drum source".into());
        }
        if ports(&new) != ports(&self.console) {
            return Err("Instrument outputs changed, refresh the mixer".into());
        }
        // A bus goes with its inserts.
        let left: Vec<usize> = (self.console.buses.iter().map(|b| b.id))
            .filter(|id| !new.has(*id))
            .collect();
        self.kept.retain(|i| !left.contains(&i.track));
        if let Some(player) = &mut self.player {
            let mut inserts = Vec::new();
            for bus in left {
                inserts.extend(player.inserts().export_tracks(Some(bus)));
            }
            let any = !inserts.is_empty();
            for insert in inserts {
                player.remove_insert(insert.id);
                self.left.note_insert(insert);
            }
            if any {
                self.saved_inserts = self.current_inserts();
            }
        }
        let routing_changed = new.parameters != self.console.parameters
            || new.inputs != self.console.inputs
            || new.buses != self.console.buses
            || new.sends != self.console.sends
            || (0..self.tracks)
                .any(|t| new.separate_outputs(t) != self.console.separate_outputs(t));
        self.update_console(new, routing_changed)?;
        self.write_settings();
        Ok(())
    }
    pub(super) fn apply_console(&mut self, new: Console) -> Result<(), String> {
        self.update_console(new, true)
    }
    fn update_console(&mut self, mut new: Console, reroute: bool) -> Result<(), String> {
        let mut known = std::collections::HashSet::new();
        new.parameters
            .retain(|p| !is_bus(p.track) || new.buses.iter().any(|b| b.id == p.track));
        new.styles.retain(|v| {
            (v.id < self.tracks || v.id == MAIN || new.buses.iter().any(|b| b.id == v.id))
                && known.insert(v.id)
                && v.color.as_ref().is_none_or(|s| {
                    s.len() == 7
                        && s.starts_with('#')
                        && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
                })
        });
        let mut keys = std::collections::HashSet::new();
        if new.drums.iter().any(|d| {
            d.track >= self.tracks
                || d.key >= 128
                || d.color.as_ref().is_some_and(|s| {
                    s.len() != 7
                        || !s.starts_with('#')
                        || !s[1..].bytes().all(|b| b.is_ascii_hexdigit())
                })
                || !(audio::MIN_DB..=crate::MAX_DB).contains(&d.db)
                || !keys.insert((d.track, d.key))
        }) {
            return Err("Invalid drum fader".into());
        }
        if reroute {
            // Older projects saved no switch metadata. Query each affected
            // plugin once here, never from the audio thread or on every move.
            let mut descriptors = std::collections::HashMap::new();
            if let Some(player) = &self.player {
                for lane in &mut new.parameters {
                    if lane.binary.is_none() && lane.plugin != "builtin:pan" {
                        let id = lane.insert.unwrap_or(0);
                        let params = descriptors
                            .entry((lane.track, id))
                            .or_insert_with(|| player.inserts().parameters(lane.track, id));
                        lane.binary = params.iter().find(|p| p.0 == lane.param).map(|p| p.3);
                    }
                    lane.normalize_switch();
                }
            }
            let r = new.build(self)?;
            let tracks = self.tracks + 1;
            let plan = r.compile(tracks)?;
            if !self.player()?.change_routing(plan, r) {
                return Err("Mixer busy".into());
            }
        }
        self.player()?.set_drums(&new.drums);
        new.sort();
        // What can't be heard goes with its bus: the next one in the slot is another.
        let gone = |id: usize| is_bus(id) && !new.has(id);
        self.unheard.parameters.retain(|lane| !gone(lane.track));
        (self.unheard.sends).retain(|send| !gone(send.from) && !gone(send.to));
        self.console = new;
        Ok(())
    }
    /// Reconcile the session's mixer with the physical ports reported at load.
    /// Keep a strip's ID (and therefore inserts and sends) across track reorders.
    pub(super) fn sync_returns(&mut self, score: &model::Score) -> Result<(), String> {
        let Some(player) = &self.player else {
            return Ok(());
        };
        let inserts = player.inserts();
        let mut next = self.console.clone();
        let mut removed = Vec::new();
        next.buses.retain_mut(|b| {
            let Some(port) = &mut b.port else {
                return true;
            };
            if port.pair >= 128
                && score
                    .tracks
                    .get(port.track)
                    .is_some_and(|t| t.instrument.kind == model::InstrumentKind::Drums)
            {
                if inserts.instrument_tracks().contains(&port.track) {
                    b.solo = false;
                }
                return true;
            }
            if let Some(label) = inserts.outputs(port.track).get(port.pair) {
                port.label.clone_from(label);
                return true;
            }
            if self.kept_sounds.iter().any(|s| s.track == port.track) {
                b.solo = false;
                return true;
            }
            // Keep a configured effect chain accessible on instrument replacement.
            if !inserts.view(b.id, &[]).is_empty() || self.kept.iter().any(|s| s.track == b.id) {
                b.port = None;
                b.solo = false;
                return true;
            }
            removed.push(b.id);
            false
        });
        next.parameters.retain(|p| !removed.contains(&p.track));
        next.inputs.retain(|i| !removed.contains(&i.id));
        next.sends
            .retain(|a| !removed.contains(&a.from) && !removed.contains(&a.to));
        for track in inserts.instrument_tracks() {
            let Some(t) = score.tracks.get(track) else {
                continue;
            };
            for (pair, label) in inserts.outputs(track).iter().enumerate() {
                if next.buses.iter().any(|b| {
                    b.port
                        .as_ref()
                        .is_some_and(|p| p.track == track && p.pair == pair)
                }) {
                    continue;
                }
                let Some(id) = (BUS_BASE + 16..BUS_BASE + BUS_COUNT).find(|&id| !next.has(id))
                else {
                    return Err("Maximum of 128 additional instrument outputs reached".into());
                };
                let title = label
                    .split_whitespace()
                    .last()
                    .filter(|s| {
                        s.contains('/') && s.chars().all(|c| c.is_ascii_digit() || c == '/')
                    })
                    .unwrap_or(label);
                let name = format!(
                    "{} {}",
                    t.name.chars().take(10).collect::<String>(),
                    title.chars().take(20).collect::<String>()
                );
                next.buses.push(Bus {
                    id,
                    port: Some(Port {
                        track,
                        pair,
                        label: label.clone(),
                    }),
                    solo: false,
                    fx: false,
                    name,
                    db: 0.,
                    pan: 0.,
                    mute: false,
                });
                // Into the instrument's track, whose volume, mute and solo then cover it; the
                // strip's output menu can send it elsewhere.
                next.sends.push(Link {
                    from: id,
                    to: track,
                    key: None,
                    db: 0.,
                    group: true,
                    pre: false,
                });
            }
        }
        self.apply_console(next)
    }
    pub(super) fn unlink(&mut self, id: u64) {
        if self.console.parameters.iter().any(|a| a.insert == Some(id))
            || self.console.sends.iter().any(|a| a.key == Some(id))
        {
            let mut next = self.console.clone();
            next.parameters.retain(|a| a.insert != Some(id));
            next.sends.retain(|a| a.key != Some(id));
            if self.apply_console(next.clone()).is_err() {
                if let Some(p) = &mut self.player {
                    p.release_engine();
                }
                let _ = self.apply_console(next);
            }
        }
    }
    /// The inserts of the buses go into the master's chain, where the song holds them.
    pub(super) fn pack_bus_inserts(inserts: &mut [SavedInsert]) {
        for i in inserts.iter_mut().filter(|i| is_bus(i.track)) {
            i.key = format!("{BUS_KEY}{}/{}", i.track, i.key);
            i.track = MASTER;
        }
    }
    /// The other way round. If the song holds its routing in the old way, that is the answer,
    /// with the inserts it names by their position.
    pub(super) fn unpack_bus_inserts(inserts: &mut Vec<SavedInsert>) -> Option<Console> {
        let mut old = None;
        inserts.retain_mut(|i| {
            if i.track != MASTER {
                return true;
            }
            if i.key == META {
                old = (i.state.as_deref()).and_then(|data| serde_json::from_slice(data).ok());
                return false;
            }
            if let Some((id, key)) = i.key.strip_prefix(BUS_KEY).and_then(|k| k.split_once('/'))
                && let Ok(id) = id.parse()
                && is_bus(id)
            {
                i.track = id;
                i.key = key.to_owned();
            }
            true
        });
        old
    }
    /// Takes the routing of an opened song over, without what names an insert that couldn't be
    /// loaded (`restored`: those that were), which is only remembered.
    pub(super) fn connect_console(&mut self, mut c: Console, restored: &[(usize, Option<u64>)]) {
        if c == Console::default() {
            return;
        }
        self.unheard = c.split_off_unheard(|id, on| restored.contains(&(on, Some(id))));
        if let Err(e) = self.apply_console(c.clone()) {
            self.missing.push(format!("Routing: {e}"));
            self.unheard.sends.append(&mut c.sends);
            if self.apply_console(c.clone()).is_err() {
                let unheard = std::mem::replace(&mut self.unheard, c);
                self.unheard.add_unheard(unheard);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An instrument with a separate output, as `sync_returns` sets its strip up.
    fn console(all_outputs: bool) -> Console {
        serde_json::from_value(serde_json::json!({
            "styles": [{"id": 1, "allOutputs": all_outputs}],
            "buses": [{"id": BUS_BASE + 16, "name": "Scene A", "db": 0.0, "pan": 0.0,
                "mute": false, "solo": true, "port": {"track": 1, "pair": 0, "label": "Scene A"}}],
            "sends": [{"from": BUS_BASE + 16, "to": 1, "key": null, "db": 0.0, "group": true}]
        }))
        .unwrap()
    }

    #[test]
    fn separate_outputs_sound_only_when_switched_on_and_then_through_the_track() {
        let score = engine::demo::score();
        let mut session = Session::new(None, Default::default());
        session.open_song(&score, None);
        // Off: nothing of the strip reaches the mix, not even its forgotten solo (#695).
        let off = console(false).build(&session).unwrap();
        assert!(off.buses.is_empty() && off.sends.is_empty());
        assert!(off.returns.is_empty() && off.solo_buses.is_empty());
        let on = console(true).build(&session).unwrap();
        assert_eq!(on.returns, [(BUS_BASE + 16, 1, 0, true)]);
        assert_eq!((on.sends[0].to, on.sends[0].group), (1, true));
        assert!(on.compile(score.tracks.len() + 1).unwrap().is_some());
        assert!(console(true).separate_outputs(1) && !console(true).separate_outputs(0));
    }

    #[test]
    fn switch_points_are_binary_and_hold_until_the_next_point() {
        let mut lane: ParameterLane = serde_json::from_str(
            r#"{"track":0,"insert":1,"plugin":"EQ","param":7,"name":"Low Cut On","points":[
            {"time":0,"value":0.2,"shape":"linear"},{"time":1,"value":0.5,"shape":"sCurve"},
            {"time":2,"value":0.49,"shape":"step"}]}"#,
        )
        .unwrap();
        lane.normalize_switch();
        assert_eq!(lane.points[0].value, 0.2);
        lane.binary = Some(true);
        lane.normalize_switch();
        assert!(lane.points.iter().all(|p| p.shape == "step"));
        let playback = audio::PluginLane {
            track: lane.track,
            insert: lane.insert,
            param: lane.param,
            points: lane.points.iter().map(|p| (p.time, p.value, 0)).collect(),
        };
        for (t, value) in [(0., 0.), (0.999, 0.), (1., 1.), (1.999, 1.), (2., 0.)] {
            assert_eq!(playback.value(t), Some(value));
        }
        let saved = serde_json::to_string(&lane).unwrap();
        assert_eq!(serde_json::from_str::<ParameterLane>(&saved).unwrap(), lane);
    }
}
