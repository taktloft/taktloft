// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Loading the SoundFont and the drum kit in the background.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use super::{Font, KIT_FILE, KIT_VARIABLE, KitState, Loaded, Session};

impl Session {
    /// Starts loading the drum kit (from [`find_kit`]) on another thread; `None` records that
    /// there is none. Drum tracks play it once it has loaded ([`Session::player`] waits).
    pub fn load_kit(&mut self, path: Option<PathBuf>) {
        self.kit = match path {
            None => KitState::Absent,
            Some(path) => {
                let (send, receive) = channel();
                std::thread::spawn(move || {
                    let loaded = sampler::load(&path)
                        .map(Arc::new)
                        .map_err(|e| format!("{}: {e}", path.display()));
                    let _ = send.send(loaded);
                });
                KitState::Loading(receive)
            }
        };
    }

    /// Whether the drum kit is still loading.
    pub fn kit_loading(&mut self) -> bool {
        if let KitState::Loading(receive) = &self.kit {
            match receive.try_recv() {
                Ok(Ok(kit)) => self.kit = KitState::Ready(kit),
                Ok(Err(error)) => self.kit = KitState::Failed(error),
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.kit = KitState::Failed("loading the drum kit failed".into());
                }
            }
        }
        false
    }

    /// Waits until the drum kit has loaded; the error says why it didn't (or that none was
    /// asked for).
    pub fn wait_for_kit(&mut self) -> Result<Arc<sampler::Kit>, String> {
        if let KitState::Loading(receive) = &self.kit {
            self.kit = match receive.recv() {
                Ok(Ok(kit)) => KitState::Ready(kit),
                Ok(Err(error)) => KitState::Failed(error),
                Err(_) => KitState::Failed("loading the drum kit failed".into()),
            };
        }
        match &self.kit {
            KitState::Ready(kit) => Ok(Arc::clone(kit)),
            KitState::Failed(error) => Err(error.clone()),
            KitState::Absent => Err(format!(
                "no drum kit found: put {KIT_FILE} into a folder \"sounds\" next to the program, or name one in {KIT_VARIABLE}"
            )),
            _ => Err("no drum kit was asked for".into()),
        }
    }

    /// What the loaded drum kit is and what loading it took; `None` while it loads or if it
    /// failed.
    pub fn kit_info(&mut self) -> Option<sampler::KitInfo> {
        self.kit_loading();
        match &self.kit {
            KitState::Ready(kit) => Some(kit.info().clone()),
            _ => None,
        }
    }

    /// Whether the SoundFont is still loading (a play would wait for it).
    pub fn font_loading(&mut self) -> bool {
        if let Font::Loading(receive) = &self.font {
            match receive.try_recv() {
                Ok(Ok(loaded)) => self.font = self.ready(loaded),
                Ok(Err(error)) => self.font = Font::Failed(error),
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.font = Font::Failed("loading the SoundFont failed".into());
                }
            }
        }
        false
    }

    fn ready(&mut self, (font, took, done): Loaded) -> Font {
        self.font_loaded = Some((took, done));
        Font::Ready(font)
    }

    /// How long loading the SoundFont took and when it was done; `None` while it loads (or
    /// if it failed). See [`Session::font_loading`].
    pub fn font_loaded(&mut self) -> Option<(Duration, Instant)> {
        self.font_loading();
        self.font_loaded
    }

    /// Waits until the SoundFont has loaded; the error says why it didn't.
    /// The SoundFont if it has loaded; doesn't wait.
    pub(super) fn font_now(&mut self) -> Option<Arc<synth::SoundFont>> {
        if let Font::Loading(receive) = &self.font {
            self.font = match receive.try_recv() {
                Ok(Ok(loaded)) => self.ready(loaded),
                Ok(Err(error)) => Font::Failed(error),
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                Err(_) => Font::Failed("loading the SoundFont failed".into()),
            };
        }
        match &self.font {
            Font::Ready(font) => Some(font.clone()),
            _ => None,
        }
    }

    /// The SoundFont's presets as JSON ([`crate::api::SoundFontPresets`]): every preset a
    /// track can be given (the Add Track dialog's variations and kits, #484). Waits for the
    /// SoundFont; none if it failed to load.
    pub fn presets_json(&mut self) -> String {
        let presets = match self.wait_for_font() {
            Ok(()) => self
                .font_now()
                .map_or_else(Vec::new, |f| crate::presets::list(&f)),
            Err(_) => Vec::new(),
        };
        crate::api::to_json(&crate::api::SoundFontPresets { presets })
    }

    pub fn wait_for_font(&mut self) -> Result<(), String> {
        if let Font::Loading(receive) = &self.font {
            self.font = match receive.recv() {
                Ok(Ok(loaded)) => self.ready(loaded),
                Ok(Err(error)) => Font::Failed(error),
                Err(_) => Font::Failed("loading the SoundFont failed".into()),
            };
        }
        match &self.font {
            Font::Failed(error) => Err(error.clone()),
            _ => Ok(()),
        }
    }
}
