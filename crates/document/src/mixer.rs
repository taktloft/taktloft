// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mixer, plugin inserts and sound choices in the store (plan §9, ADR 0007).
//!
//! ```text
//! "mixer"    map   "master" | "t:<track id>"  →  binary {u8 v=2, f32 volume_db, f32 pan, u8 flags}
//!                                                flags: 1 mute, 2 solo
//! "chains"   map   "master" | "t:<track id>"  →  binary {u8 v=2, u16 n, n × insert}
//!                                                insert: text plugin key, text name, u8 bypass,
//!                                                        u8 has_state, [32] state hash,
//!                                                        u8 has_amp, [amp]
//!                                                amp: text preset, u8 m, m × (text name, f32)
//!                                                     names: gain, volume, bass, middle, treble
//!                                                then, if there are more bytes: n × u64 insert ID
//! "sounds"   map   "t:<track id>"             →  binary {u8 v=1, text kind, text plugin key,
//!                                                        text name, u8 has_state, [32] hash}
//! "routing"  map   <setting>                  →  string, the setting's value as JSON
//! ```
//!
//! (`text` is a u16 length and UTF-8 bytes; numbers are little-endian.) One value per channel
//! and per chain: last writer wins per key, and concurrent edits of the same channel are
//! rare. A track with no entry starts from what the file says; a chain with no entry is
//! empty. Entries with a version this app doesn't know are skipped, not misread, and stay in
//! the store. Keys are track IDs, so a removed and restored track keeps its settings.
//!
//! The state hashes name blobs of the native file (`io-native`); the document does not hold
//! them.
//!
//! **Channels, version 2** (issue #695): volumes go down to -100 dB, which is silence. In
//! version 1 the bottom of the fader and silence was -60 dB, so a version 1 channel at the
//! bottom reads as silent.
//!
//! **Chains, version 2** (issue #382): the built-in amp is an insert (plugin key
//! `builtin:amp`), with its settings as named values, so a later version can add a knob and
//! an older one skips knobs it doesn't know. Version 1 entries (no amp field) are still read;
//! they come from before the amp was an insert, so their track is listed in
//! [`Mixer::legacy_chains`] and the player adds the amp the track's sound implied. A chain
//! the player changes is written as version 2 (a whole mixer copied into a new store keeps
//! its version 1 chains as they are, so the migration still happens when the song is played);
//! an empty version 2 chain is kept (it says "no amp", where a missing entry lets the player
//! add the default one). An older Taktloft skips version 2 chains, so it shows such a song
//! without inserts but doesn't change them.

//!
//! **Insert IDs and routing** (issue #922): an insert's ID is behind the chain, where a version
//! that doesn't know it doesn't look. The routing was one JSON value in the master's chain
//! before (plugin key `builtin:routing-v1`, by track position); the player still reads that and
//! writes it here, one entry per setting, by track, bus and insert ID. An older Taktloft shows
//! such a song without its buses and sends.

use loro::{LoroDoc, LoroValue, ValueOrContainer};
use model::{AmpSpec, BlobHash, ChannelMix, Id, InsertSpec, Mixer, SoundSpec};

use crate::Error;

pub(crate) const MIXER: &str = "mixer";
pub(crate) const CHAINS: &str = "chains";
pub(crate) const SOUNDS: &str = "sounds";
pub(crate) const ROUTING: &str = "routing";

const VERSION: u8 = 1;
/// The version channels are written in (see the module documentation).
const CHANNEL_VERSION: u8 = 2;
/// The version chains are written in (see the module documentation).
const CHAIN_VERSION: u8 = 2;

fn key(track: Option<Id>) -> String {
    match track {
        None => "master".to_string(),
        Some(id) => format!("t:{id}"),
    }
}

fn parse_key(key: &str) -> Option<Option<Id>> {
    if key == "master" {
        return Some(None);
    }
    Some(Some(Id::parse(key.strip_prefix("t:")?)?))
}

// ---- Values ---------------------------------------------------------------------------------

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn f32(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn text(&mut self) -> Option<String> {
        let n = usize::from(self.u16()?);
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
    fn hash(&mut self) -> Option<Option<BlobHash>> {
        let has = self.u8()? == 1;
        let bytes: BlobHash = self.take(32)?.try_into().ok()?;
        Some(has.then_some(bytes))
    }
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    // Names and keys are short; a longer one is cut at a character boundary.
    let mut end = text.len().min(usize::from(u16::MAX));
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    out.extend_from_slice(&(end as u16).to_le_bytes());
    out.extend_from_slice(&text.as_bytes()[..end]);
}

fn put_hash(out: &mut Vec<u8>, hash: &Option<BlobHash>) {
    out.push(u8::from(hash.is_some()));
    out.extend_from_slice(&hash.unwrap_or([0; 32]));
}

pub(crate) fn encode_channel(mix: &ChannelMix) -> Vec<u8> {
    let mut out = vec![CHANNEL_VERSION];
    out.extend_from_slice(&mix.volume_db.to_le_bytes());
    out.extend_from_slice(&mix.pan.to_le_bytes());
    out.push(u8::from(mix.mute) | (u8::from(mix.solo) << 1));
    out
}

fn decode_channel(bytes: &[u8]) -> Option<ChannelMix> {
    let mut r = Reader(bytes);
    let version = r.u8()?;
    (1..=CHANNEL_VERSION).contains(&version).then_some(())?;
    let (mut volume_db, pan) = (r.f32()?, r.f32()?);
    if version == 1 && volume_db <= crate::codec::OLD_SILENCE_DB {
        volume_db = model::VOLUME_MIN_DB;
    }
    let flags = r.u8()?;
    Some(ChannelMix {
        volume_db,
        pan,
        mute: flags & 1 != 0,
        solo: flags & 2 != 0,
    })
}

pub(crate) fn encode_chain(inserts: &[InsertSpec]) -> Vec<u8> {
    let mut out = vec![CHAIN_VERSION];
    out.extend_from_slice(&(inserts.len().min(usize::from(u16::MAX)) as u16).to_le_bytes());
    for insert in inserts.iter().take(usize::from(u16::MAX)) {
        put_text(&mut out, &insert.plugin_key);
        put_text(&mut out, &insert.name);
        out.push(u8::from(insert.bypass));
        put_hash(&mut out, &insert.state);
        match &insert.amp {
            None => out.push(0),
            Some(amp) => {
                out.push(1);
                put_text(&mut out, &amp.preset);
                let values = amp_values(amp);
                out.push(values.len() as u8);
                for (name, value) in values {
                    put_text(&mut out, name);
                    out.extend_from_slice(&value.to_le_bytes());
                }
            }
        }
    }
    for insert in inserts.iter().take(usize::from(u16::MAX)) {
        out.extend_from_slice(&insert.id.to_le_bytes());
    }
    out
}

/// A chain in version 1 (no amp settings), for a chain that is still in it.
fn encode_chain_v1(inserts: &[InsertSpec]) -> Vec<u8> {
    let mut out = vec![1];
    out.extend_from_slice(&(inserts.len().min(usize::from(u16::MAX)) as u16).to_le_bytes());
    for insert in inserts.iter().take(usize::from(u16::MAX)) {
        put_text(&mut out, &insert.plugin_key);
        put_text(&mut out, &insert.name);
        out.push(u8::from(insert.bypass));
        put_hash(&mut out, &insert.state);
    }
    out
}

fn amp_values(amp: &AmpSpec) -> [(&'static str, f32); 5] {
    [
        ("gain", amp.gain),
        ("volume", amp.volume_db),
        ("bass", amp.bass),
        ("middle", amp.middle),
        ("treble", amp.treble),
    ]
}

/// A chain and the version it was written in (1 or 2).
fn decode_chain(bytes: &[u8]) -> Option<(u8, Vec<InsertSpec>)> {
    let mut r = Reader(bytes);
    let version = r.u8()?;
    if version != 1 && version != CHAIN_VERSION {
        return None;
    }
    let n = r.u16()?;
    let mut inserts = Vec::new();
    for _ in 0..n {
        let mut insert = InsertSpec {
            id: 0,
            plugin_key: r.text()?,
            name: r.text()?,
            bypass: r.u8()? == 1,
            state: r.hash()?,
            amp: None,
        };
        if version >= 2 && r.u8()? == 1 {
            let mut amp = AmpSpec {
                preset: r.text()?,
                gain: f32::NAN,
                volume_db: 0.0,
                bass: f32::NAN,
                middle: f32::NAN,
                treble: f32::NAN,
            };
            for _ in 0..r.u8()? {
                let name = r.text()?;
                let value = r.f32()?;
                match name.as_str() {
                    "gain" => amp.gain = value,
                    "volume" => amp.volume_db = value,
                    "bass" => amp.bass = value,
                    "middle" => amp.middle = value,
                    "treble" => amp.treble = value,
                    // A knob of a later version.
                    _ => {}
                }
            }
            insert.amp = Some(amp);
        }
        inserts.push(insert);
    }
    for insert in &mut inserts {
        insert.id = r.u64().unwrap_or(0);
    }
    Some((version, inserts))
}

/// Gives the `ordinal`-th built-in amp of `chain` (counting only amps) the settings `amp`;
/// returns the settings it had, or `None` if the chain has no such amp.
pub(crate) fn set_amp(chain: &mut [InsertSpec], ordinal: usize, amp: AmpSpec) -> Option<AmpSpec> {
    let insert = chain.iter_mut().filter(|i| i.amp.is_some()).nth(ordinal)?;
    insert.amp.replace(amp)
}

/// The chain of `track` as the store has it now (empty if it has none).
pub(crate) fn read_chain(doc: &LoroDoc, track: Option<Id>) -> Vec<InsertSpec> {
    match doc.get_map(CHAINS).get(&key(track)) {
        Some(ValueOrContainer::Value(LoroValue::Binary(bytes))) => {
            decode_chain(bytes.as_slice()).map_or_else(Vec::new, |(_, c)| c)
        }
        _ => Vec::new(),
    }
}

pub(crate) fn encode_sound(sound: &SoundSpec) -> Vec<u8> {
    let mut out = vec![VERSION];
    put_text(&mut out, &sound.kind);
    put_text(&mut out, &sound.plugin_key);
    put_text(&mut out, &sound.name);
    put_hash(&mut out, &sound.state);
    out
}

fn decode_sound(bytes: &[u8]) -> Option<SoundSpec> {
    let mut r = Reader(bytes);
    (r.u8()? == VERSION).then_some(())?;
    Some(SoundSpec {
        kind: r.text()?,
        plugin_key: r.text()?,
        name: r.text()?,
        state: r.hash()?,
    })
}

// ---- The store ------------------------------------------------------------------------------

/// Reads the four maps. Entries that can't be read (a version from a later app, a damaged
/// value) are skipped.
pub(crate) fn read_mixer(doc: &LoroDoc) -> Mixer {
    fn entries(doc: &LoroDoc, name: &str) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        doc.get_map(name).for_each(|k, v| {
            if let ValueOrContainer::Value(LoroValue::Binary(bytes)) = v {
                out.push((k.to_string(), bytes.as_slice().to_vec()));
            }
        });
        out
    }
    let mut mixer = Mixer::default();
    for (k, bytes) in entries(doc, MIXER) {
        if let (Some(track), Some(mix)) = (parse_key(&k), decode_channel(&bytes)) {
            mixer.channels.push((track, mix));
        }
    }
    for (k, bytes) in entries(doc, CHAINS) {
        if let (Some(track), Some((version, chain))) = (parse_key(&k), decode_chain(&bytes)) {
            if version < CHAIN_VERSION {
                mixer.legacy_chains.push(track);
                if chain.is_empty() {
                    continue;
                }
            }
            mixer.chains.push((track, chain));
        }
    }
    for (k, bytes) in entries(doc, SOUNDS) {
        if let (Some(Some(track)), Some(sound)) = (parse_key(&k), decode_sound(&bytes)) {
            mixer.sounds.push((track, sound));
        }
    }
    doc.get_map(ROUTING).for_each(|k, v| {
        if let ValueOrContainer::Value(LoroValue::String(value)) = v {
            mixer.routing.push((k.to_string(), value.to_string()));
        }
    });
    mixer.routing.sort();
    mixer.channels.sort_by_key(|e| e.0);
    mixer.chains.sort_by_key(|e| e.0);
    mixer.sounds.sort_by_key(|e| e.0);
    mixer.legacy_chains.sort();
    mixer
}

pub(crate) fn write_channel(
    doc: &LoroDoc,
    track: Option<Id>,
    mix: &ChannelMix,
) -> Result<(), Error> {
    doc.get_map(MIXER)
        .insert(&key(track), encode_channel(mix))?;
    Ok(())
}

/// An empty chain is stored as an empty list, so it overrides a chain another replica wrote.
pub(crate) fn write_chain(
    doc: &LoroDoc,
    track: Option<Id>,
    inserts: &[InsertSpec],
) -> Result<(), Error> {
    doc.get_map(CHAINS)
        .insert(&key(track), encode_chain(inserts))?;
    Ok(())
}

pub(crate) fn write_sound(
    doc: &LoroDoc,
    track: Id,
    sound: Option<&SoundSpec>,
) -> Result<(), Error> {
    let map = doc.get_map(SOUNDS);
    match sound {
        Some(sound) => map.insert(&key(Some(track)), encode_sound(sound))?,
        None => {
            if map.get(&key(Some(track))).is_some() {
                map.delete(&key(Some(track)))?;
            }
        }
    }
    Ok(())
}

/// Writes one setting of the routing; `None` removes it.
pub(crate) fn write_route(doc: &LoroDoc, key: &str, value: Option<&str>) -> Result<(), Error> {
    let map = doc.get_map(ROUTING);
    match value {
        Some(value) => map.insert(key, value)?,
        None if map.get(key).is_some() => map.delete(key)?,
        None => {}
    }
    Ok(())
}

/// Writes a whole mixer into an empty store.
pub(crate) fn write_mixer(doc: &LoroDoc, mixer: &Mixer) -> Result<(), Error> {
    for (track, mix) in &mixer.channels {
        write_channel(doc, *track, mix)?;
    }
    for (track, chain) in &mixer.chains {
        if mixer.legacy_chains.contains(track) {
            // Still from before the amp was an insert: keep it that way, so the migration
            // happens when the player opens the song.
            doc.get_map(CHAINS)
                .insert(&key(*track), encode_chain_v1(chain))?;
        } else {
            write_chain(doc, *track, chain)?;
        }
    }
    for (track, sound) in &mixer.sounds {
        write_sound(doc, *track, Some(sound))?;
    }
    for (key, value) in &mixer.routing {
        write_route(doc, key, Some(value))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_round_trip() {
        let mix = ChannelMix {
            volume_db: -3.5,
            pan: 0.25,
            mute: true,
            solo: false,
        };
        assert_eq!(decode_channel(&encode_channel(&mix)), Some(mix));
        let chain = vec![
            InsertSpec {
                id: 7,
                plugin_key: "clap:x:1".into(),
                name: "Reverb ä".into(),
                bypass: true,
                state: Some([7; 32]),
                amp: None,
            },
            InsertSpec {
                id: (1 << 53) - 1,
                plugin_key: "builtin:amp".into(),
                name: "Taktloft Amp".into(),
                bypass: false,
                state: None,
                amp: Some(AmpSpec {
                    preset: "crunch".into(),
                    gain: 6.5,
                    volume_db: -3.0,
                    bass: 4.0,
                    middle: 7.5,
                    treble: 6.0,
                }),
            },
            InsertSpec {
                id: 9,
                plugin_key: String::new(),
                name: String::new(),
                bypass: false,
                state: None,
                amp: None,
            },
        ];
        assert_eq!(
            decode_chain(&encode_chain(&chain)),
            Some((2, chain.clone()))
        );
        // A version 1 entry (before the amp was an insert) still reads, as version 1.
        let mut old = vec![1u8, 1, 0];
        for text in ["clap:x:1", "Reverb"] {
            old.extend_from_slice(&(text.len() as u16).to_le_bytes());
            old.extend_from_slice(text.as_bytes());
        }
        old.extend_from_slice(&[1, 0]);
        old.extend_from_slice(&[0; 32]);
        let (version, read) = decode_chain(&old).unwrap();
        assert_eq!(version, 1);
        assert_eq!(read[0].name, "Reverb");
        assert!(read[0].bypass && read[0].amp.is_none());
        // A knob from a later version is skipped; one that is missing reads as not a number
        // (the player takes the preset's own setting).
        let mut amp_only = chain[1..2].to_vec();
        amp_only[0].id = 0;
        // As it was written before inserts had an ID: without the eight bytes at the end.
        let mut bytes = encode_chain(&amp_only);
        bytes.truncate(bytes.len() - 8);
        // The count of values comes before five (name, value) pairs: 56 bytes.
        let at = bytes.len() - 56 - 1;
        bytes[at] = 6;
        bytes.extend_from_slice(&3u16.to_le_bytes());
        bytes.extend_from_slice(b"air");
        bytes.extend_from_slice(&1.0f32.to_le_bytes());
        assert_eq!(decode_chain(&bytes), Some((2, amp_only.clone())));
        assert_eq!(
            set_amp(&mut amp_only, 1, chain[1].amp.clone().unwrap()),
            None
        );
        let sound = SoundSpec {
            kind: "plugin".into(),
            plugin_key: "vst3:a".into(),
            name: "Synth".into(),
            state: Some([1; 32]),
        };
        assert_eq!(decode_sound(&encode_sound(&sound)), Some(sound));
        // A later version, or a cut-off value, is skipped.
        let mut later = encode_channel(&mix);
        later[0] = CHANNEL_VERSION + 1;
        assert_eq!(decode_channel(&later), None);
        // Version 1: the bottom of the fader was -60 dB, everything above means the same.
        for (old, now) in [(-60.0, model::VOLUME_MIN_DB), (-59.5, -59.5), (0.0, 0.0)] {
            let mut before = encode_channel(&ChannelMix {
                volume_db: old,
                ..mix
            });
            assert_eq!(decode_channel(&before).unwrap().volume_db, old);
            before[0] = 1;
            assert_eq!(decode_channel(&before).unwrap().volume_db, now);
        }
        assert_eq!(decode_channel(&encode_channel(&mix)[..5]), None);
        assert_eq!(
            parse_key("t:1f.2"),
            Some(Some(Id {
                origin: 0x1f,
                counter: 2
            }))
        );
        assert_eq!(parse_key("master"), Some(None));
        assert_eq!(parse_key("x"), None);
    }
}
