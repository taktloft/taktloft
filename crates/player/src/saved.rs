// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the player remembers about a song between sessions: the mixer and the plugin inserts
//! with their state.
//!
//! M1 only reads Guitar Pro files, so there is no file of ours to keep this in (the native
//! format comes with M2). It goes into the app's config folder instead, one small text file
//! per song, named after a hash of the song file's path, and holds the content hash of the
//! file it was saved for: when the file has changed, what was saved doesn't fit it any more
//! and is ignored.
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

use crate::SoundChoice;
use crate::mix::{MixState, TrackMix};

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
    /// The track (0-based), or [`MASTER`].
    pub track: usize,
    /// The plugin's name, to say which one is missing.
    pub name: String,
    /// The plugin's catalog key.
    pub key: String,
    pub bypass: bool,
    /// What the plugin saved (CLAP state, VST3 component state); none if it has none.
    pub state: Option<Vec<u8>>,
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
    /// What the tracks play on, if not left to the player; by track.
    pub sounds: Vec<SavedSound>,
}

/// The file in `dir` that holds the settings of the song at `path`.
pub fn file_for(dir: &Path, path: &str) -> PathBuf {
    dir.join(format!("{:016x}.song", hash_bytes(path.as_bytes())))
}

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
    /// The text to store for the song `key`.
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
                        track,
                        name,
                        key: plugin,
                        bypass,
                        state: (!state.is_empty()).then_some(state),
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

/// Writes `song` for `key` into `dir` (made if missing), through a temporary file so a crash
/// leaves the old one. Failing to save is not worth an error to the user: it returns it for
/// the caller to log.
pub fn save(dir: &Path, key: &SongKey, song: &SavedSong) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let file = file_for(dir, &key.path);
    let temporary = file.with_extension("tmp");
    std::fs::write(&temporary, song.to_text(key))?;
    std::fs::rename(&temporary, &file)
}

/// The saved settings of the song `key` from `dir`: none if there are none, they can't be
/// read, or they were saved for a file with other content.
pub fn load(dir: &Path, key: &SongKey) -> Option<SavedSong> {
    let text = std::fs::read_to_string(file_for(dir, &key.path)).ok()?;
    SavedSong::parse(&text, key)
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
                    track: 1,
                    name: "Reverb ä".into(),
                    key: "clap:com.example.reverb:0123abcd".into(),
                    bypass: true,
                    state: Some(vec![0, 1, 254, 255]),
                },
                SavedInsert {
                    track: MASTER,
                    name: "Limiter".into(),
                    key: "vst3:AABB:00000001".into(),
                    bypass: false,
                    state: None,
                },
            ],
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
        save(&dir, &key, &saved).unwrap();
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
