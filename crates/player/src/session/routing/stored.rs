// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The routing as the song stores it (`model::Mixer::routing`, #922): one entry per setting,
//! so each can be changed, merged and undone by itself. The player works with tracks by
//! position and strips by slot; the song names them for good.
//!
//! ```text
//! bus/<strip>/<field>                 name, db, pan, mute, solo, fx; of an instrument's output
//!                                     also label and slot
//! send/<strip>/<strip>/<in>/<field>   from, to; db, group, pre
//! input/<strip>/<field>               db, invert
//! style/<strip>/<field>               color, notes, collapsed, rank, allOutputs
//! drum/<strip>/<key>/<field>          db, mute, solo, color, mono
//! lane/<strip>/<in>/<param>/<field>   plugin, name, binary, points
//!
//! <strip>   master | t:<track ID> | b:<bus slot> | p:<track ID>:<pair> (an instrument's output)
//! <in>      i:<insert ID> | - (the strip itself) | s:<hash> (the instrument plugin of a lane)
//! ```
//!
//! A value is the field's JSON. What can't be read, or names something that isn't there, is
//! left out.

use std::collections::{BTreeMap, HashMap, HashSet};

use audio::{BUS_BASE, MASTER, is_bus};
use model::{Id, Mixer};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

use super::{Console, MAIN, Port};
use crate::saved::hash_bytes;

/// The settings by key, as in `model::Mixer::routing`.
type Entries = BTreeMap<String, String>;

/// The fields of an item, without those its key says.
fn fields(out: &mut Entries, item: &str, of: &impl Serialize, without: &[&str]) {
    let Ok(Value::Object(all)) = serde_json::to_value(of) else {
        return;
    };
    for (field, value) in all {
        if !without.contains(&field.as_str()) {
            out.insert(format!("{item}/{field}"), value.to_string());
        }
    }
}

fn read<T: DeserializeOwned>(mut item: Map<String, Value>, of_key: Value) -> Option<T> {
    if let Value::Object(of_key) = of_key {
        item.extend(of_key);
    }
    serde_json::from_value(Value::Object(item)).ok()
}

/// What the keys call the strip `id`.
fn strip(console: &Console, ids: &[Id], id: usize) -> Option<String> {
    if id == MAIN || id == MASTER {
        return Some("master".into());
    }
    if !is_bus(id) {
        return ids.get(id).map(|track| format!("t:{track}"));
    }
    let bus = console.buses.iter().find(|b| b.id == id)?;
    match &bus.port {
        None => Some(format!("b:{}", id - BUS_BASE)),
        Some(port) => Some(format!("p:{}:{}", ids.get(port.track)?, port.pair)),
    }
}

/// The item a key has a field of.
fn item(key: &str) -> &str {
    key.rsplit_once('/').map_or(key, |(item, _)| item)
}

/// The strip whose output (not a send) this setting is about.
fn output<'a>(key: &'a str, value: &str) -> Option<&'a str> {
    match *key.split('/').collect::<Vec<_>>().as_slice() {
        ["send", from, _, _, "group"] if value == "true" => Some(from),
        _ => None,
    }
}

/// What the keys call the input of an insert (a sidechain), or that of the strip itself.
fn input_name(insert: Option<u64>) -> String {
    insert.map_or("-".to_string(), |id| format!("i:{id}"))
}

impl Console {
    /// The settings of this routing for the song with the tracks `ids`.
    pub(crate) fn entries(&self, ids: &[Id]) -> Entries {
        let mut out = Entries::new();
        let strip = |id| strip(self, ids, id);
        for bus in &self.buses {
            let Some(name) = strip(bus.id) else { continue };
            let item = format!("bus/{name}");
            fields(&mut out, &item, bus, &["id", "port"]);
            if let Some(port) = &bus.port {
                out.insert(format!("{item}/label"), json!(port.label).to_string());
                out.insert(format!("{item}/slot"), (bus.id - BUS_BASE).to_string());
            }
        }
        for send in &self.sends {
            if let (Some(from), Some(to)) = (strip(send.from), strip(send.to)) {
                let item = format!("send/{from}/{to}/{}", input_name(send.key));
                fields(&mut out, &item, send, &["from", "to", "key"]);
            }
        }
        for input in &self.inputs {
            if let Some(name) = strip(input.id) {
                fields(&mut out, &format!("input/{name}"), input, &["id"]);
            }
        }
        for style in &self.styles {
            if let Some(name) = strip(style.id) {
                fields(&mut out, &format!("style/{name}"), style, &["id"]);
            }
        }
        for drum in &self.drums {
            if let Some(name) = strip(drum.track) {
                let item = format!("drum/{name}/{}", drum.key);
                fields(&mut out, &item, drum, &["track", "key"]);
            }
        }
        for lane in &self.parameters {
            let Some(name) = strip(lane.track) else {
                continue;
            };
            let on = match lane.insert {
                None => format!("s:{:x}", hash_bytes(lane.plugin.as_bytes())),
                insert => input_name(insert),
            };
            let item = format!("lane/{name}/{on}/{}", lane.param);
            fields(&mut out, &item, lane, &["track", "insert", "param"]);
        }
        out
    }

    /// The routing that `entries` hold for the tracks `ids`, without what names a track that
    /// isn't among them.
    pub(crate) fn from_entries<'a>(
        entries: impl IntoIterator<Item = (&'a str, &'a str)>,
        ids: &[Id],
    ) -> Console {
        let mut items: BTreeMap<&str, Map<String, Value>> = BTreeMap::new();
        for (key, value) in entries {
            if let (Some((item, field)), Ok(value)) =
                (key.rsplit_once('/'), serde_json::from_str(value))
            {
                let item = items.entry(item).or_default();
                item.insert(field.to_string(), value);
            }
        }
        let mut console = Console::default();
        let track = |id: &str| {
            let id = Id::parse(id)?;
            ids.iter().position(|t| *t == id)
        };
        // The buses first: the others name them.
        let mut slots: HashMap<&str, usize> = HashMap::new();
        let mut used = HashSet::new();
        let (ports, plain): (Vec<_>, Vec<_>) = (items.iter())
            .filter_map(|(item, values)| Some((item.strip_prefix("bus/")?, values)))
            .partition(|(name, _)| name.starts_with("p:"));
        // An instrument's outputs before the plain ones: when an undo has brought the instrument
        // back, the song can still hold the bus that its strip was meanwhile, in the same slot.
        for (name, values) in ports.into_iter().chain(plain) {
            let mut port = None;
            let slot = if let Some(slot) = name.strip_prefix("b:") {
                slot.parse().ok()
            } else {
                port = name
                    .strip_prefix("p:")
                    .and_then(|p| p.rsplit_once(':'))
                    .and_then(|(id, pair)| {
                        Some(Port {
                            track: track(id)?,
                            pair: pair.parse().ok()?,
                            label: values.get("label")?.as_str()?.to_string(),
                        })
                    });
                let slot = values.get("slot").and_then(Value::as_u64);
                port.as_ref()
                    .and(slot)
                    .and_then(|slot| usize::try_from(slot).ok())
            };
            let id = slot
                .and_then(|slot| slot.checked_add(BUS_BASE))
                .filter(|id| is_bus(*id) && !used.contains(id));
            if let Some(id) = id
                && let Some(bus) = read(values.clone(), json!({"id": id, "port": port}))
            {
                used.insert(id);
                slots.insert(name, id);
                console.buses.push(bus);
            }
        }
        let strip = |name: &str| match name.strip_prefix("t:") {
            Some(id) => track(id),
            None if name == "master" => Some(MAIN),
            None => slots.get(name).copied(),
        };
        // `Some(None)`: the strip itself.
        let input = |name: &str| match name.strip_prefix("i:") {
            Some(id) => id.parse::<u64>().ok().map(Some),
            None => Some(None),
        };
        for (item, values) in items {
            let parts: Vec<&str> = item.split('/').collect();
            match *parts.as_slice() {
                ["send", from, to, key] => {
                    if let (Some(from), Some(to), Some(key)) = (strip(from), strip(to), input(key))
                    {
                        let of_key = json!({"from": from, "to": to, "key": key});
                        console.sends.extend(read(values, of_key));
                    }
                }
                ["input", name] => {
                    if let Some(id) = strip(name) {
                        console.inputs.extend(read(values, json!({"id": id})));
                    }
                }
                ["style", name] => {
                    if let Some(id) = strip(name) {
                        console.styles.extend(read(values, json!({"id": id})));
                    }
                }
                ["drum", name, key] => {
                    if let (Some(track), Ok(key)) = (strip(name), key.parse::<u8>()) {
                        let of_key = json!({"track": track, "key": key});
                        console.drums.extend(read(values, of_key));
                    }
                }
                ["lane", name, on, param] => {
                    if let (Some(track), Some(insert), Ok(param)) =
                        (strip(name), input(on), param.parse::<u32>())
                    {
                        let of_key = json!({"track": track, "insert": insert, "param": param});
                        console.parameters.extend(read(values, of_key));
                    }
                }
                _ => {}
            }
        }
        console.sort();
        console
    }

    /// Takes out what names an insert on a channel where it isn't `there` (its plugin couldn't
    /// be loaded).
    pub(in crate::session) fn split_off_unheard(
        &mut self,
        there: impl Fn(u64, usize) -> bool,
    ) -> Console {
        let gone = |id: Option<u64>, on| id.is_some_and(|id| !there(id, super::channel(on)));
        let lanes = (self.parameters).extract_if(.., |lane| gone(lane.insert, lane.track));
        let sends = (self.sends).extract_if(.., |send| gone(send.key, send.to));
        Console {
            parameters: lanes.collect(),
            sends: sends.collect(),
            ..Console::default()
        }
    }

    /// Adds what [`Console::split_off_unheard`] took out of another.
    pub(in crate::session) fn add_unheard(&mut self, more: Console) {
        self.parameters.extend(more.parameters);
        self.sends.extend(more.sends);
    }

    /// Puts everything into the order the song gives it back in.
    pub(super) fn sort(&mut self) {
        self.buses.sort_by_key(|b| b.id);
        self.sends.sort_by_key(|a| (a.from, a.to, a.key));
        self.inputs.sort_by_key(|i| i.id);
        self.styles.sort_by_key(|s| s.id);
        self.drums.sort_by_key(|d| (d.track, d.key));
        self.parameters.sort_by(|a, b| {
            (a.track, a.insert, &a.plugin, a.param).cmp(&(b.track, b.insert, &b.plugin, b.param))
        });
    }

    /// This routing with what `stored` (the song's) has for the tracks `back`, which an undo has
    /// brought back: the song keeps the settings of a removed track. What the user has made
    /// since stays.
    pub(in crate::session) fn with_returned(
        &self,
        stored: &Console,
        ids: &[Id],
        back: &[Id],
    ) -> Console {
        let mut now = self.entries(ids);
        let stored = stored.entries(ids);
        let of_back = |key: &str| Mixer::route_tracks(key).any(|id| back.contains(&id));
        // A strip with effects stayed as a bus of its own when its instrument went: it is the
        // instrument's again.
        for (key, slot) in stored.iter().filter(|(key, _)| of_back(key)) {
            if let Some(name) = key
                .strip_prefix("bus/")
                .and_then(|k| k.strip_suffix("/slot"))
                && now.contains_key(&format!("bus/b:{slot}/name"))
            {
                let was = format!("b:{slot}");
                now = std::mem::take(&mut now)
                    .into_iter()
                    .map(|(key, value)| {
                        let parts = key.split('/').map(|p| if p == was { name } else { p });
                        (parts.collect::<Vec<_>>().join("/"), value)
                    })
                    .collect();
            }
        }
        // Where another instrument's strip has its slot by now, that one stays.
        let strip = |key: &str| Some(key.strip_prefix("bus/")?.strip_suffix("/slot")?.to_string());
        let taken: HashSet<String> = (stored.iter())
            .filter_map(|(key, slot)| Some((strip(key)?, slot)))
            .filter(|(name, slot)| {
                now.iter()
                    .any(|(key, of)| of == *slot && strip(key).is_some_and(|other| other != *name))
            })
            .map(|(name, _)| name)
            .collect();
        let have: HashSet<String> = now.keys().map(|key| item(key).to_string()).collect();
        // A strip has one output: the one it has now.
        let routed: HashSet<String> = (now.iter())
            .filter_map(|(key, value)| output(key, value))
            .map(str::to_string)
            .collect();
        let second: HashSet<&str> = (stored.iter())
            .filter(|(key, value)| output(key, value).is_some_and(|from| routed.contains(from)))
            .map(|(key, _)| item(key))
            .collect();
        let fits = |key: &str| !key.split('/').any(|part| taken.contains(part));
        for (key, value) in stored.iter().filter(|(key, _)| of_back(key) && fits(key)) {
            let of_port = key.ends_with("/label") || key.ends_with("/slot");
            if (!have.contains(item(key)) || of_port) && !second.contains(item(key)) {
                now.entry(key.clone()).or_insert_with(|| value.clone());
            }
        }
        Console::from_entries(now.iter().map(|(k, v)| (k.as_str(), v.as_str())), ids)
    }
}

#[cfg(test)]
#[path = "stored_tests.rs"]
mod tests;
