// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What Taktloft remembers about a song for the person using it, outside the song's file
//! (#144): the view it was last seen in, later the choices of its last print and export. A
//! song that is passed on doesn't carry it, and changing it doesn't make the song "changed".
//!
//! It is a JSON object per song, with a key per subject; what a key holds is up to who writes
//! it. Both hosts keep the songs' objects in one file next to the recent files:
//!
//! ```text
//! song-data.json   {"version":1,"songs":[{"path":"/songs/a.tlft","data":{"view":{...}}}, ...]}
//! ```
//!
//! The song used last comes first, and the list is capped. A song is known by its path, as in
//! [`crate::RecentFiles`]: one that is moved or renamed outside of Taktloft starts anew. A song
//! without a file keeps its object in the session ([`crate::SessionSong::data`]) until it is
//! saved.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Error, Source, Workspace};

/// What is remembered about one song, by subject.
pub type SongDataMap = Map<String, Value>;

#[derive(Serialize, Deserialize)]
struct Entry {
    path: PathBuf,
    #[serde(default)]
    data: SongDataMap,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    version: u32,
    #[serde(default)]
    songs: Vec<Entry>,
}

/// The file with what is remembered about songs.
pub struct SongData {
    file: PathBuf,
    max: usize,
    /// Two requests changing the file at once would lose one change.
    lock: Mutex<()>,
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

impl SongData {
    /// How many songs are remembered.
    pub const MAX: usize = 1000;

    pub fn new(file: impl Into<PathBuf>) -> SongData {
        SongData {
            file: file.into(),
            max: SongData::MAX,
            lock: Mutex::new(()),
        }
    }

    /// The songs; none if there is no file or it can't be read.
    fn read(&self) -> Vec<Entry> {
        std::fs::read(&self.file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Index>(&bytes).ok())
            .unwrap_or_default()
            .songs
    }

    /// What is remembered about the song at `path`; empty for a song that isn't known.
    pub fn get(&self, path: &Path) -> SongDataMap {
        let path = canonical(path);
        let found = self.read().into_iter().find(|song| song.path == path);
        found.map(|song| song.data).unwrap_or_default()
    }

    /// Remembers `data` about the song at `path`, in place of what was known about it.
    pub fn put(&self, path: &Path, data: &SongDataMap) -> Result<(), Error> {
        let path = canonical(path);
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut songs = self.read();
        songs.retain(|song| song.path != path);
        if !data.is_empty() {
            let data = data.clone();
            songs.insert(0, Entry { path, data });
        }
        songs.truncate(self.max);
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let index = Index { version: 1, songs };
        engine::native::write_atomic(&self.file, &serde_json::to_vec_pretty(&index)?)?;
        Ok(())
    }
}

impl Workspace {
    /// The file the song is known by: its own, or the one it was imported from.
    fn known_by(&self) -> Option<&Path> {
        match &self.source {
            Source::Native(path) | Source::Imported(path) => Some(path),
            Source::Demo | Source::New => None,
        }
    }

    /// What is remembered about the song, from `store` the first time.
    pub fn data(&mut self, store: Option<&SongData>) -> &SongDataMap {
        if self.data.is_none()
            && let (Some(store), Some(path)) = (store, self.known_by())
        {
            self.data = Some(store.get(path));
        }
        self.data.get_or_insert_default()
    }

    /// Remembers `value` about the song under `key`; null forgets it. The song itself doesn't
    /// change.
    pub fn set_data(
        &mut self,
        store: Option<&SongData>,
        key: &str,
        value: Value,
    ) -> Result<(), Error> {
        let mut data = self.data(store).clone();
        let before = if value.is_null() {
            data.remove(key)
        } else {
            data.insert(key.to_string(), value.clone())
        };
        if before.unwrap_or_default() == value {
            return Ok(());
        }
        self.data = Some(data);
        self.keep_data(store)
    }

    /// Writes down what is remembered about the song, for the file it has now: after a save
    /// under another name the copy starts with what the song had.
    pub fn keep_data(&mut self, store: Option<&SongData>) -> Result<(), Error> {
        let Some(data) = &self.data else {
            return Ok(());
        };
        match (store, self.known_by()) {
            (Some(store), Some(path)) => store.put(path, data),
            _ => {
                self.write_index();
                Ok(())
            }
        }
    }

    /// What the session has to keep: only a song without a file has no other place.
    pub(crate) fn session_data(&self) -> SongDataMap {
        match self.known_by() {
            Some(_) => SongDataMap::new(),
            None => self.data.clone().unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("taktloft-data-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn data(value: Value) -> SongDataMap {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn each_song_has_its_own_and_the_oldest_goes() {
        let dir = temp("own");
        let mut store = SongData::new(dir.join("config/song-data.json"));
        store.max = 2;
        let songs = ["a.tlft", "b.tlft", "c.tlft"].map(|name| dir.join(name));
        assert!(store.get(&songs[0]).is_empty());
        for (n, song) in songs.iter().enumerate() {
            std::fs::write(song, b"x").unwrap();
            store.put(song, &data(json!({ "n": n }))).unwrap();
        }
        assert!(store.get(&songs[0]).is_empty(), "only two are kept");
        assert_eq!(store.get(&songs[1])["n"], 1);
        // Another spelling of the path is the same song.
        assert_eq!(store.get(&dir.join("config/../c.tlft"))["n"], 2);
        store.put(&songs[1], &SongDataMap::new()).unwrap();
        assert_eq!(store.read().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreadable_file_is_empty_and_is_written_again() {
        let dir = temp("broken");
        let store = SongData::new(dir.join("song-data.json"));
        std::fs::write(dir.join("song-data.json"), b"{not json").unwrap();
        let song = dir.join("a.tlft");
        assert!(store.get(&song).is_empty());
        store.put(&song, &data(json!({ "view": 1 }))).unwrap();
        assert_eq!(store.get(&song)["view"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_song_takes_what_is_remembered_along_when_it_is_saved_under_another_name() {
        let dir = temp("save-as");
        let store = SongData::new(dir.join("song-data.json"));
        let store = Some(&store);
        let (first, second) = (dir.join("first.tlft"), dir.join("second.tlft"));
        let mut song = Workspace::blank("Guitar", None);
        song.set_data(store, "view", json!("grid")).unwrap();
        assert!(!song.engine.is_dirty(), "the song has not changed");
        song.save_blocking(Some(&first)).unwrap();
        song.keep_data(store).unwrap();
        song.save_blocking(Some(&second)).unwrap();
        song.keep_data(store).unwrap();
        song.set_data(store, "view", json!("pages")).unwrap();
        let open = |path: &Path| Workspace::open(&std::fs::read(path).unwrap(), path, None);
        assert_eq!(open(&first).unwrap().data(store)["view"], "grid");
        let mut song = open(&second).unwrap();
        assert_eq!(song.data(store)["view"], "pages");
        song.set_data(store, "view", Value::Null).unwrap();
        assert!(open(&second).unwrap().data(store).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_song_without_a_file_keeps_it_in_the_session() {
        let dir = temp("session");
        let session = crate::SessionDir::new(dir.join("session"));
        let mut song = Workspace::blank("Guitar", Some(&session));
        song.set_data(None, "view", json!("grid")).unwrap();
        song.close();
        let again = crate::SessionDir::new(dir.join("session"));
        let (mut songs, missing) = Workspace::restore(&again);
        assert!(missing.is_empty());
        assert_eq!(songs[0].workspace.data(None)["view"], "grid");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
