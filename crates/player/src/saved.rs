// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the player remembers about a song: the mixer, the plugin inserts with their state and
//! the sound choices ([`SavedSong`]), and how that goes into and out of the song itself.
//!
//! Since the native file format (ADR 0007) these live in the song's document (`model::Mixer`,
//! the CRDT containers `mixer`, `chains` and `sounds`, with plugin states as blobs of the
//! file): [`from_mixer`] makes a `SavedSong` out of a score for the player to take over,
//! and [`to_mixer`] the other way round. Nothing is written to a side file any more.
//!
//! **Migration.** Guitar Pro files opened before the native format had their settings in a
//! small text file per song in the app's config folder, named after a hash of the song
//! file's path, holding the content hash of the file it was saved for. That file is still
//! *read*, once, when a Guitar Pro file is opened and its document has no settings of its
//! own: [`load`] finds it and the host writes it into the document. It stays on disk until
//! 1.0 (it is the only copy for songs that were never saved as `.tlft`).
//!
//! ```text
//! taktloft-song 1
//! path <path of the song file>
//! hash <hex>
//! master <dB>
//! track <dB> <pan> <mute 0|1> <solo 0|1>        (one per track, in order)
//! insert <track number|master> <bypass 0|1> <name, hex> <plugin key, hex> <state, hex|->
//! sound <track number> <soundfont|guitar|guitar-clean|kit|plugin> <name, hex|-> <plugin key, hex|-> <state, hex|->
//! ```
//!
//! A `sound` line is a track's chosen sound ([`SoundChoice`]); "automatic" isn't written. A
//! plugin's name, key and state are those of its instrument.
//!
//! Numbers are written the way Rust prints them, which reads back exactly. The plugin key is
//! [`crate::plugin_key`]; a plugin that has moved is found again by its format and id.

use std::path::{Path, PathBuf};

use audio::MASTER;

use model::{BlobHash, ChannelMix, InsertSpec, Mixer, Score, SoundSpec};
use sha2::{Digest, Sha256};

use crate::SoundChoice;
use crate::ampinsert::{AMP_KEY, AMP_NAME, AmpSettings};
use crate::mix::{MixState, TrackMix, initial_mix};
use crate::session::Console;

const HEADER: &str = "taktloft-song 1";

/// Which song file the settings belong to.
#[derive(Clone, Debug, PartialEq)]
pub struct SongKey {
    /// Where the file is (any text that tells the song apart: a path, or a name for songs
    /// that arrive as bytes).
    pub path: String,
    /// [`hash_bytes`] of the file's content.
    pub hash: u64,
}

/// A hash of `bytes` (FNV-1a, 64 bit): enough to tell a changed file from an unchanged one.
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
    hash
}

/// One saved plugin insert.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedInsert {
    /// The insert's ID in the song, for good; 0 if it has none yet.
    pub id: u64,
    /// The track (0-based), or [`MASTER`].
    pub track: usize,
    /// The plugin's name, to say which one is missing.
    pub name: String,
    /// The plugin's catalog key.
    pub key: String,
    pub bypass: bool,
    /// What the plugin saved (CLAP state, VST3 component state); none if it has none.
    pub state: Option<Vec<u8>>,
    /// The built-in amp's settings, for the amp insert (key [`crate::AMP_KEY`]).
    pub amp: Option<AmpSettings>,
}

/// A track's chosen sound that isn't automatic.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedSound {
    pub track: usize,
    pub choice: SoundChoice,
    /// The instrument plugin's name, to say which one is missing (empty for the built-in
    /// sounds).
    pub name: String,
    /// What the instrument plugin saved; none if it has none.
    pub state: Option<Vec<u8>>,
}

/// The settings of one song.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedSong {
    pub mix: Option<MixState>,
    /// In chain order, tracks one after the other.
    pub inserts: Vec<SavedInsert>,
    /// Buses, sends and the like.
    pub(crate) routing: Console,
    /// What the tracks play on, if not left to the player; by track.
    pub sounds: Vec<SavedSound>,
    /// The tracks (and [`MASTER`]) whose chain the song holds as it is now, with the built-in
    /// amp as an insert (issue #382), even if empty. The others are migrated when the song
    /// opens: their amp is what their sound implied ([`crate::Session::open_song`]).
    pub amp_chains: Vec<usize>,
}

/// The old settings file in `dir` that holds the settings of the song at `path`.
pub fn file_for(dir: &Path, path: &str) -> PathBuf {
    dir.join(format!("{:016x}.song", hash_bytes(path.as_bytes())))
}

#[cfg(test)]
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text == "-" {
        return Some(Vec::new());
    }
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok())
        .collect()
}

impl SavedSong {
    /// The text of a settings file for the song `key` (the migration only reads them; tests
    /// make them).
    #[cfg(test)]
    pub fn to_text(&self, key: &SongKey) -> String {
        let mut out = format!(
            "{HEADER}\npath {}\nhash {:016x}\n",
            key.path.replace('\n', " "),
            key.hash
        );
        if let Some(mix) = &self.mix {
            out.push_str(&format!("master {}\n", mix.master_db));
            for t in &mix.tracks {
                out.push_str(&format!(
                    "track {} {} {} {}\n",
                    t.volume_db,
                    t.pan,
                    u8::from(t.mute),
                    u8::from(t.solo)
                ));
            }
        }
        for insert in &self.inserts {
            let track = if insert.track == MASTER {
                "master".to_string()
            } else {
                insert.track.to_string()
            };
            out.push_str(&format!(
                "insert {track} {} {} {} {}\n",
                u8::from(insert.bypass),
                hex(insert.name.as_bytes()),
                hex(insert.key.as_bytes()),
                insert.state.as_deref().map_or("-".into(), hex),
            ));
        }
        for sound in &self.sounds {
            let plugin = match &sound.choice {
                SoundChoice::Plugin(key) => hex(key.as_bytes()),
                _ => "-".to_string(),
            };
            out.push_str(&format!(
                "sound {} {} {} {plugin} {}\n",
                sound.track,
                sound.choice.kind(),
                hex(sound.name.as_bytes()),
                sound.state.as_deref().map_or("-".into(), hex),
            ));
        }
        out
    }

    /// What `text` holds, if it was saved for the song `key` (the same file content).
    pub fn parse(text: &str, key: &SongKey) -> Option<SavedSong> {
        let mut lines = text.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut song = SavedSong::default();
        let mut hash = None;
        let mut master = None;
        let mut tracks = Vec::new();
        for line in lines {
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            let mut fields = rest.split(' ');
            match word {
                "hash" => hash = u64::from_str_radix(rest, 16).ok(),
                "master" => master = rest.parse::<f32>().ok(),
                "track" => {
                    let mut number = || fields.next()?.parse::<f32>().ok();
                    let (volume_db, pan) = (number()?, number()?);
                    let mut flag = || Some(fields.next()? == "1");
                    tracks.push(TrackMix {
                        volume_db,
                        pan,
                        mute: flag()?,
                        solo: flag()?,
                    });
                }
                "insert" => {
                    let track = match fields.next()? {
                        "master" => MASTER,
                        n => n.parse().ok()?,
                    };
                    let bypass = fields.next()? == "1";
                    let name = String::from_utf8(unhex(fields.next()?)?).ok()?;
                    let plugin = String::from_utf8(unhex(fields.next()?)?).ok()?;
                    let state = unhex(fields.next()?)?;
                    song.inserts.push(SavedInsert {
                        id: 0,
                        track,
                        name,
                        key: plugin,
                        bypass,
                        state: (!state.is_empty()).then_some(state),
                        amp: None,
                    });
                }
                "sound" => {
                    let track = fields.next()?.parse().ok()?;
                    let kind = fields.next()?;
                    let name = String::from_utf8(unhex(fields.next()?)?).ok()?;
                    let plugin = String::from_utf8(unhex(fields.next()?)?).ok()?;
                    let state = unhex(fields.next()?)?;
                    // A kind a later version added is skipped, like an unknown line.
                    let Some(choice) = SoundChoice::parse(kind, Some(&plugin)) else {
                        continue;
                    };
                    song.sounds.push(SavedSound {
                        track,
                        choice,
                        name,
                        state: (!state.is_empty()).then_some(state),
                    });
                }
                _ => {}
            }
        }
        if hash? != key.hash {
            return None;
        }
        if let Some(master_db) = master {
            song.mix = Some(MixState {
                tracks,
                master_db,
                metronome_db: 0.0,
            });
        }
        Some(song)
    }
}

/// The saved settings of the song `key` from `dir`: none if there are none, they can't be
/// read, or they were saved for a file with other content.
pub fn load(dir: &Path, key: &SongKey) -> Option<SavedSong> {
    let text = std::fs::read_to_string(file_for(dir, &key.path)).ok()?;
    SavedSong::parse(&text, key)
}

// ---- In and out of the document ---------------------------------------------------------

/// Blobs (plugin states) by hash.
pub type Blobs = Vec<(BlobHash, Vec<u8>)>;

/// The SHA-256 of a plugin state: the name of its blob.
pub fn hash_state(state: &[u8]) -> BlobHash {
    Sha256::digest(state).into()
}

/// The settings a score's mixer holds, for the player to take over (see
/// [`crate::Session::open_song`]): channels, chains and sounds by track ID become tracks by
/// index; entries of tracks that are gone are dropped. `blob` gives a plugin state by hash
/// (a state that isn't there becomes no state). `None` if the score's mixer is empty: the
/// song starts from what its file says.
pub fn from_mixer(score: &Score, blob: &dyn Fn(&BlobHash) -> Option<Vec<u8>>) -> Option<SavedSong> {
    let mixer = &score.mixer;
    if mixer.is_empty() {
        return None;
    }
    let index = |id: model::Id| score.tracks.iter().position(|t| t.id == id);
    let mix = (!mixer.channels.is_empty()).then(|| {
        let mut mix = initial_mix(score);
        for (track, channel) in &mixer.channels {
            match track {
                None => mix.master_db = channel.volume_db,
                Some(id) => {
                    if let Some(slot) = index(*id).and_then(|i| mix.tracks.get_mut(i)) {
                        *slot = TrackMix {
                            volume_db: channel.volume_db,
                            pan: channel.pan,
                            mute: channel.mute,
                            solo: channel.solo,
                        };
                    }
                }
            }
        }
        mix
    });
    let mut inserts = Vec::new();
    let mut chains: Vec<_> = mixer
        .chains
        .iter()
        .filter_map(|(track, chain)| match track {
            None => Some((MASTER, chain)),
            Some(id) => index(*id).map(|i| (i, chain)),
        })
        .collect();
    // Tracks in order, the master last (as the player exports them).
    chains.sort_by_key(|(track, _)| *track);
    for (track, chain) in chains {
        for insert in chain {
            inserts.push(SavedInsert {
                id: insert.id,
                track,
                name: insert.name.clone(),
                key: insert.plugin_key.clone(),
                bypass: insert.bypass,
                state: insert.state.as_ref().and_then(blob),
                amp: insert.amp.as_ref().map(AmpSettings::from_spec),
            });
        }
    }
    let amp_chains = mixer
        .chains
        .iter()
        .map(|(track, _)| *track)
        .filter(|track| !mixer.legacy_chains.contains(track))
        .filter_map(|track| match track {
            None => Some(MASTER),
            Some(id) => index(id),
        })
        .collect();
    let mut sounds = Vec::new();
    for (id, sound) in &mixer.sounds {
        let (Some(track), Some(choice)) = (
            index(*id),
            SoundChoice::parse(&sound.kind, Some(&sound.plugin_key)),
        ) else {
            continue;
        };
        sounds.push(SavedSound {
            track,
            choice,
            name: sound.name.clone(),
            state: sound.state.as_ref().and_then(blob),
        });
    }
    sounds.sort_by_key(|s| s.track);
    let ids: Vec<_> = score.tracks.iter().map(|t| t.id).collect();
    let entries = mixer.routing.iter().map(|(k, v)| (k.as_str(), v.as_str()));
    Some(SavedSong {
        mix,
        inserts,
        routing: Console::from_entries(entries, &ids),
        sounds,
        amp_chains,
    })
}

/// The mixer for the document, and the blobs (plugin states) it names: the other way round
/// from [`from_mixer`]. Tracks are named by their ID in `score`.
pub fn to_mixer(score: &Score, song: &SavedSong) -> (Mixer, Blobs) {
    let mut mixer = Mixer::default();
    let mut blobs = Vec::new();
    let mut state = |state: &Option<Vec<u8>>| -> Option<BlobHash> {
        let state = state.as_ref().filter(|s| !s.is_empty())?;
        let hash = hash_state(state);
        blobs.push((hash, state.clone()));
        Some(hash)
    };
    if let Some(mix) = &song.mix {
        mixer.channels.push((
            None,
            ChannelMix {
                volume_db: mix.master_db,
                pan: 0.0,
                mute: false,
                solo: false,
            },
        ));
        for (track, t) in score.tracks.iter().zip(&mix.tracks) {
            mixer.channels.push((
                Some(track.id),
                ChannelMix {
                    volume_db: t.volume_db,
                    pan: t.pan,
                    mute: t.mute,
                    solo: t.solo,
                },
            ));
        }
    }
    for insert in &song.inserts {
        let track = if insert.track == MASTER {
            None
        } else if let Some(track) = score.tracks.get(insert.track) {
            Some(track.id)
        } else {
            continue;
        };
        let spec = InsertSpec {
            id: insert.id,
            plugin_key: insert.key.clone(),
            name: insert.name.clone(),
            bypass: insert.bypass,
            state: state(&insert.state),
            amp: insert.amp.as_ref().map(AmpSettings::to_spec),
        };
        match mixer.chains.iter_mut().find(|(t, _)| *t == track) {
            Some((_, chain)) => chain.push(spec),
            None => mixer.chains.push((track, vec![spec])),
        }
    }
    // Every chain the player has settled is written, empty ones too: "no amp" is a setting.
    for &track in &song.amp_chains {
        let id = if track == MASTER {
            None
        } else if let Some(t) = score.tracks.get(track) {
            Some(t.id)
        } else {
            continue;
        };
        if !mixer.chains.iter().any(|(t, _)| *t == id) {
            mixer.chains.push((id, Vec::new()));
        }
    }
    for sound in &song.sounds {
        let Some(track) = score.tracks.get(sound.track) else {
            continue;
        };
        let plugin_key = match &sound.choice {
            SoundChoice::Plugin(key) => key.clone(),
            _ => String::new(),
        };
        mixer.sounds.push((
            track.id,
            SoundSpec {
                kind: sound.choice.kind().to_string(),
                plugin_key,
                name: sound.name.clone(),
                state: state(&sound.state),
            },
        ));
    }
    let ids: Vec<_> = score.tracks.iter().map(|t| t.id).collect();
    mixer.routing = song.routing.entries(&ids).into_iter().collect();
    mixer.channels.sort_by_key(|e| e.0);
    mixer.chains.sort_by_key(|e| e.0);
    mixer.sounds.sort_by_key(|e| e.0);
    (mixer, blobs)
}

/// Gives the tracks whose chain `song` doesn't hold in the current version (not in
/// [`SavedSong::amp_chains`]: a Guitar Pro file, a new track, a song saved before the amp was
/// an insert) the built-in amp the way their sound implied it (issue #382): automatic and the
/// old `guitar` get the amp [`crate::sounds::default_amp`] picks as their first insert
/// (acoustic and nylon guitars get none), the old `guitar-clean` becomes the guitar without
/// it, and other sounds stay as they are. Afterwards every chain counts as current.
pub fn migrate_amps(score: &Score, song: &mut SavedSong) {
    for (track, t) in score.tracks.iter().enumerate() {
        if song.amp_chains.contains(&track) {
            continue;
        }
        song.amp_chains.push(track);
        let sound = song.sounds.iter_mut().find(|s| s.track == track);
        match sound.as_ref().map_or(&SoundChoice::Auto, |s| &s.choice) {
            SoundChoice::GuitarClean => {
                if let Some(sound) = sound {
                    sound.choice = SoundChoice::Guitar;
                }
            }
            SoundChoice::Auto | SoundChoice::Guitar => {
                let Some(preset) = crate::sounds::default_amp(t) else {
                    continue;
                };
                // Chains are in track order, the master last: the amp goes first in its own.
                let at = song
                    .inserts
                    .iter()
                    .position(|i| i.track >= track)
                    .unwrap_or(song.inserts.len());
                song.inserts.insert(
                    at,
                    SavedInsert {
                        id: 0,
                        track,
                        name: AMP_NAME.into(),
                        key: AMP_KEY.into(),
                        bypass: false,
                        state: None,
                        amp: Some(AmpSettings::preset(preset)),
                    },
                );
            }
            _ => {}
        }
    }
    if !song.amp_chains.contains(&MASTER) {
        song.amp_chains.push(MASTER);
    }
}

/// The settings of the old side file for a Guitar Pro song that has none in its document yet,
/// as a mixer and blobs for `Engine::set_song_state` (the one-time migration; see the module
/// documentation). `None` if the document has settings already, or there is no file, or it
/// belongs to another version of the song file.
pub fn migrate_old_settings(score: &Score, dir: &Path, key: &SongKey) -> Option<(Mixer, Blobs)> {
    if !score.mixer.is_empty() {
        return None;
    }
    let mut old = load(dir, key)?;
    // Written before the amp was an insert: it gets the amps its sounds implied.
    migrate_amps(score, &mut old);
    Some(to_mixer(score, &old))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> SavedSong {
        SavedSong {
            mix: Some(MixState {
                tracks: vec![
                    TrackMix {
                        volume_db: -3.25,
                        pan: 0.3,
                        mute: true,
                        solo: false,
                    },
                    TrackMix {
                        volume_db: -60.0,
                        pan: -1.0,
                        mute: false,
                        solo: true,
                    },
                ],
                master_db: -1.5,
                metronome_db: -12.0,
            }),
            inserts: vec![
                SavedInsert {
                    id: 0,
                    track: 1,
                    name: "Reverb ä".into(),
                    key: "clap:com.example.reverb:0123abcd".into(),
                    bypass: true,
                    state: Some(vec![0, 1, 254, 255]),
                    amp: None,
                },
                SavedInsert {
                    id: 0,
                    track: MASTER,
                    name: "Limiter".into(),
                    key: "vst3:AABB:00000001".into(),
                    bypass: false,
                    state: None,
                    amp: None,
                },
            ],
            amp_chains: Vec::new(),
            routing: Console::default(),
            sounds: vec![
                SavedSound {
                    track: 0,
                    choice: SoundChoice::SoundFont,
                    name: String::new(),
                    state: None,
                },
                SavedSound {
                    track: 3,
                    choice: SoundChoice::Plugin("clap:org.example.synth:0123abcd".into()),
                    name: "Synth ö".into(),
                    state: Some(vec![9, 0, 255]),
                },
                SavedSound {
                    track: 4,
                    choice: SoundChoice::Kit,
                    name: String::new(),
                    state: None,
                },
            ],
        }
    }

    #[test]
    fn songs_without_sound_lines_still_parse() {
        let key = SongKey {
            path: "x".into(),
            hash: 7,
        };
        let text = "taktloft-song 1\nhash 0000000000000007\nmaster -1\ntrack 0 0 0 0\n";
        let song = SavedSong::parse(text, &key).unwrap();
        assert!(song.sounds.is_empty());
        assert!(song.mix.is_some());
        // A kind from a later version, or a malformed number, doesn't spoil the rest.
        let text =
            "taktloft-song 1\nhash 0000000000000007\nsound 1 harp - - -\nsound 2 kit - - -\n";
        let song = SavedSong::parse(text, &key).unwrap();
        assert_eq!(song.sounds.len(), 1);
        assert_eq!(song.sounds[0].track, 2);
    }

    #[test]
    fn settings_round_trip_through_text_and_a_file() {
        let key = SongKey {
            path: "/songs/some song.gp".into(),
            hash: hash_bytes(b"content"),
        };
        let saved = song();
        let text = saved.to_text(&key);
        let mut expected = saved.clone();
        // The metronome level is a preference, not part of the song.
        expected.mix.as_mut().unwrap().metronome_db = 0.0;
        assert_eq!(SavedSong::parse(&text, &key), Some(expected.clone()));

        let dir = std::env::temp_dir().join(format!("taktloft-saved-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file_for(&dir, &key.path), &text).unwrap();
        assert_eq!(load(&dir, &key), Some(expected));
        // The same path with other content (the file was changed): nothing is taken over.
        let changed = SongKey {
            hash: hash_bytes(b"other content"),
            ..key.clone()
        };
        assert_eq!(load(&dir, &changed), None);
        // Another song has its own file.
        let other = SongKey {
            path: "/songs/other.gp".into(),
            ..key
        };
        assert_eq!(load(&dir, &other), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn garbage_is_not_a_song() {
        let key = SongKey {
            path: "x".into(),
            hash: 1,
        };
        assert_eq!(SavedSong::parse("", &key), None);
        assert_eq!(SavedSong::parse("taktloft-song 2\n", &key), None);
        assert_eq!(
            SavedSong::parse("taktloft-song 1\nhash 0000000000000001\ntrack x y\n", &key),
            None
        );
        // Unknown lines are skipped, so later versions can add to the file.
        assert!(
            SavedSong::parse("taktloft-song 1\nhash 0000000000000001\nfuture 1\n", &key).is_some()
        );
    }
}
