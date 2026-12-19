// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plugins installed on this machine: scanned in the background, cached on disk.
//!
//! Scanning loads every plugin library into this process (a broken plugin can take the app
//! down; out-of-process scanning comes with out-of-process hosting, plan §3.9), so it runs
//! once, when there is no cache yet, and again only when the user asks. The cache is a small
//! tab-separated file in the app's config folder; the list is available at once from it.
//!
//! Where it looks: the standard CLAP and VST3 folders of the platform
//! ([`plugins::default_paths`], where Taktloft downloads free instruments for the user, #383,
//! #510), the extra folders given to [`Catalog::with_folders`] (Taktloft's old own plugin
//! folder) and the folders in `TAKTLOFT_PLUGIN_PATH`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use plugins::{Format, Kind, PluginInfo};

use crate::api;

/// Environment variable with extra plugin folders (separated like `PATH`).
pub const PATH_VARIABLE: &str = "TAKTLOFT_PLUGIN_PATH";

const CACHE_HEADER: &str = "taktloft-plugins 1";

#[derive(Default)]
struct State {
    plugins: Vec<PluginInfo>,
    scanning: bool,
    /// Plugin files that failed to load in the last scan.
    skipped: Vec<String>,
}

/// The installed plugins.
#[derive(Clone)]
pub struct Catalog {
    state: Arc<Mutex<State>>,
    cache: Option<PathBuf>,
    /// Folders scanned besides the standard ones (Taktloft's old own plugin folder).
    folders: Vec<PathBuf>,
}

/// A stable key for a plugin: its format, id and a hash of its path (one file can hold
/// several plugins; one id can exist in two folders).
pub fn key(info: &PluginInfo) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in info.path.to_string_lossy().bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
    format!(
        "{}:{}:{:08x}",
        info.format.name().to_lowercase(),
        info.id,
        hash as u32
    )
}

/// Whether `info` is a drum instrument: its categories say "drum" (EZdrummer, Superior Drummer,
/// Addictive Drums, ... list "Instrument|Drum" or similar).
pub fn is_drum(info: &PluginInfo) -> bool {
    info.categories.to_lowercase().contains("drum")
}

impl Catalog {
    /// The list from `cache` (if there is one); scans in the background if there is none.
    pub fn new(cache: Option<PathBuf>) -> Catalog {
        Catalog::with_folders(cache, Vec::new())
    }

    /// As [`Catalog::new`], scanning `folders` too (always, in addition to the standard
    /// folders).
    pub fn with_folders(cache: Option<PathBuf>, folders: Vec<PathBuf>) -> Catalog {
        // A fixture-only scan must neither read nor replace the user's normal catalog.
        let cache = cache.filter(|_| std::env::var_os("TAKTLOFT_PLUGIN_PATH_ONLY").is_none());
        let plugins = cache.as_deref().and_then(read_cache);
        let catalog = Catalog {
            state: Arc::new(Mutex::new(State {
                plugins: plugins.clone().unwrap_or_default(),
                ..State::default()
            })),
            cache,
            folders,
        };
        if plugins.is_none() {
            catalog.rescan();
        }
        catalog
    }

    /// Scans on another thread (a scan already running goes on).
    pub fn rescan(&self) {
        #[cfg(test)]
        if std::env::var_os("TAKTLOFT_PLUGIN_PATH_ONLY").is_none() {
            return;
        }
        {
            let mut state = self.state.lock().unwrap();
            if state.scanning {
                return;
            }
            state.scanning = true;
        }
        let state = Arc::clone(&self.state);
        let cache = self.cache.clone();
        let mut extra = self.folders.clone();
        std::thread::Builder::new()
            .name("plugin scan".into())
            .spawn(move || {
                extra.extend(
                    std::env::var_os(PATH_VARIABLE)
                        .map(|v| std::env::split_paths(&v).collect::<Vec<_>>())
                        .unwrap_or_default(),
                );
                let (mut found, failures) = plugins::scan(&extra);
                found.sort_by(|a, b| {
                    a.name
                        .to_lowercase()
                        .cmp(&b.name.to_lowercase())
                        .then(a.format.cmp(&b.format))
                });
                if let Some(cache) = &cache {
                    write_cache(cache, &found);
                }
                let mut state = state.lock().unwrap();
                state.plugins = found;
                state.skipped = failures
                    .into_iter()
                    .map(|(p, _)| {
                        p.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    })
                    .collect();
                state.scanning = false;
            })
            .expect("the scan thread starts");
    }

    pub fn is_scanning(&self) -> bool {
        self.state.lock().unwrap().scanning
    }

    /// Every plugin found, effects and instruments.
    pub fn plugins(&self) -> Vec<PluginInfo> {
        self.state.lock().unwrap().plugins.clone()
    }

    /// The instruments found (CLAP and VST3 plugins the scan calls instruments), drum plugins
    /// first, then by name.
    pub fn instruments(&self) -> Vec<PluginInfo> {
        let mut list: Vec<PluginInfo> = self
            .state
            .lock()
            .unwrap()
            .plugins
            .iter()
            .filter(|p| p.kind == Kind::Instrument)
            .cloned()
            .collect();
        list.sort_by_key(|p| (!is_drum(p), p.name.to_lowercase()));
        list
    }

    /// The plugin a song saved under `saved_key`: the one with that [`key`], else one with the
    /// same format and id in another folder (the plugin moved).
    pub fn find_saved(&self, saved_key: &str) -> Option<PluginInfo> {
        self.find(saved_key).or_else(|| {
            let (kind, _) = saved_key.rsplit_once(':')?;
            self.state
                .lock()
                .unwrap()
                .plugins
                .iter()
                .find(|p| key(p).rsplit_once(':').is_some_and(|(k, _)| k == kind))
                .cloned()
        })
    }

    /// The key of the instrument plugin in `folder` (CLAP before VST3), else of an instrument
    /// called `name` anywhere (installed by the user).
    pub fn instrument_key(&self, folder: &Path, name: &str) -> Option<String> {
        let state = self.state.lock().unwrap();
        let instruments = || state.plugins.iter().filter(|p| p.kind == Kind::Instrument);
        let pick = |list: Vec<&PluginInfo>| {
            list.iter()
                .find(|p| p.format == Format::Clap)
                .or(list.first())
                .map(|p| key(p))
        };
        pick(
            instruments()
                .filter(|p| p.path.starts_with(folder))
                .collect(),
        )
        .or_else(|| {
            pick(
                instruments()
                    .filter(|p| p.name.eq_ignore_ascii_case(name))
                    .collect(),
            )
        })
    }

    /// The plugin with this [`key`].
    pub fn find(&self, key_: &str) -> Option<PluginInfo> {
        self.state
            .lock()
            .unwrap()
            .plugins
            .iter()
            .find(|p| key(p) == key_)
            .cloned()
    }

    /// The list for the UI: `{"scanning":false,"failed":0,"plugins":[{"key":…,"name":…,
    /// "vendor":…,"format":"CLAP","kind":"effect"}]}`. Only what can be an insert: effects
    /// (and plugins that don't say what they are), not instruments.
    pub fn list(&self) -> api::PluginList {
        let state = self.state.lock().unwrap();
        api::PluginList {
            scanning: state.scanning,
            failed: state.skipped.len(),
            skipped: state.skipped.clone(),
            plugins: state
                .plugins
                .iter()
                .filter(|p| p.kind != Kind::Instrument)
                .map(|p| api::PluginEntry {
                    key: key(p),
                    name: p.name.clone(),
                    vendor: p.vendor.clone(),
                    format: p.format.name(),
                    kind: if p.kind == Kind::Effect {
                        "effect"
                    } else {
                        "other"
                    },
                })
                .collect(),
        }
    }

    /// [`Catalog::list`] as JSON.
    pub fn to_json(&self) -> String {
        api::to_json(&self.list())
    }
}

fn field(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ")
}

fn write_cache(path: &Path, plugins: &[PluginInfo]) {
    let mut text = format!("{CACHE_HEADER}\n");
    for p in plugins {
        let kind = match p.kind {
            Kind::Instrument => "instrument",
            Kind::Effect => "effect",
            Kind::Other => "other",
        };
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            p.format.name(),
            field(&p.path.to_string_lossy()),
            field(&p.id),
            field(&p.name),
            field(&p.vendor),
            field(&p.version),
            kind,
            field(&p.categories)
        ));
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // Write beside, then rename: a crash leaves the old cache, not half of a new one.
    let temporary = path.with_extension("tmp");
    if std::fs::write(&temporary, text).is_ok() {
        let _ = std::fs::rename(&temporary, path);
    }
}

fn read_cache(path: &Path) -> Option<Vec<PluginInfo>> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    if lines.next()? != CACHE_HEADER {
        return None;
    }
    let mut plugins = Vec::new();
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 8 {
            return None;
        }
        plugins.push(PluginInfo {
            format: match f[0] {
                "CLAP" => Format::Clap,
                "VST3" => Format::Vst3,
                _ => return None,
            },
            path: PathBuf::from(f[1]),
            id: f[2].into(),
            name: f[3].into(),
            vendor: f[4].into(),
            version: f[5].into(),
            kind: match f[6] {
                "instrument" => Kind::Instrument,
                "effect" => Kind::Effect,
                _ => Kind::Other,
            },
            categories: f[7].into(),
        });
    }
    Some(plugins)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(format: Format, name: &str, path: &str) -> PluginInfo {
        PluginInfo {
            format,
            path: PathBuf::from(path),
            id: format!("id.{name}"),
            name: name.into(),
            vendor: "V\tendor".into(),
            version: "1.0".into(),
            kind: Kind::Effect,
            categories: "fx|reverb".into(),
        }
    }

    #[test]
    fn instruments_are_listed_with_drum_plugins_first() {
        let mut synth = info(Format::Clap, "Zebra", "/a/zebra.clap");
        synth.kind = Kind::Instrument;
        synth.categories = "instrument|synthesizer".into();
        let mut drums = info(Format::Vst3, "Zonk Drummer", "/b/zonk.vst3");
        drums.kind = Kind::Instrument;
        drums.categories = "Instrument|Drum".into();
        let effect = info(Format::Clap, "Room", "/a/room.clap");
        let catalog = Catalog {
            state: Arc::new(Mutex::new(State {
                plugins: vec![synth, effect, drums],
                ..State::default()
            })),
            cache: None,
            folders: Vec::new(),
        };
        let names: Vec<String> = catalog.instruments().into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["Zonk Drummer", "Zebra"]);
        assert!(is_drum(&catalog.instruments()[0]));
        assert!(!is_drum(&catalog.instruments()[1]));
    }

    #[test]
    fn a_downloaded_instrument_is_found_in_its_folder_first() {
        let mut list = Vec::new();
        for (format, path) in [
            (Format::Vst3, "/own/Surge XT/Surge XT.vst3"),
            (Format::Clap, "/usr/lib/clap/Surge XT.clap"),
            (Format::Clap, "/own/Surge XT/Surge XT.clap"),
        ] {
            let mut p = info(format, "Surge XT", path);
            p.kind = Kind::Instrument;
            list.push(p);
        }
        let catalog = Catalog {
            state: Arc::new(Mutex::new(State {
                plugins: list.clone(),
                ..State::default()
            })),
            cache: None,
            folders: Vec::new(),
        };
        let own = Path::new("/own/Surge XT");
        assert_eq!(catalog.instrument_key(own, "Surge XT"), Some(key(&list[2])));
        // Not downloaded, but installed by the user.
        let elsewhere = Path::new("/nowhere");
        assert_eq!(
            catalog.instrument_key(elsewhere, "surge xt"),
            Some(key(&list[1]))
        );
        assert_eq!(catalog.instrument_key(elsewhere, "Dexed"), None);
    }

    #[test]
    fn the_cache_round_trips_and_keys_tell_plugins_apart() {
        let dir = std::env::temp_dir().join(format!("taktloft-catalog-{}", std::process::id()));
        let file = dir.join("plugins.tsv");
        let list = vec![
            info(Format::Clap, "Room", "/a/room.clap"),
            info(Format::Vst3, "Room", "/b/room.vst3"),
        ];
        write_cache(&file, &list);
        let read = read_cache(&file).unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].name, "Room");
        assert_eq!(read[1].format, Format::Vst3);
        assert_eq!(read[0].vendor, "V endor");
        assert_ne!(key(&read[0]), key(&read[1]));
        assert_eq!(key(&read[0]), key(&list[0]));
        // Something else in the file's place is no cache.
        std::fs::write(&file, "nonsense").unwrap();
        assert!(read_cache(&file).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
