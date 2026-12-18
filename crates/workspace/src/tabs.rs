// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The songs of a window, one per tab. The host keeps the song in front (the active tab)
//! where it always has, so every request about "the song" goes on working; the other songs
//! wait here. Switching tabs swaps the two.
//!
//! A window can have no tabs (it shows the start page). The host then holds a placeholder: a
//! new song without a session, which is no tab and is given back for the host to discard as
//! soon as a song opens.

use std::path::Path;

use crate::{Restored, SongTabs, Source, Workspace};

/// The tabs of a window, apart from the song in front, which the host holds.
pub struct Tabs {
    /// The songs' IDs in tab order, the active one included.
    order: Vec<String>,
    /// The songs not in front.
    parked: Vec<Workspace>,
}

/// What closing a tab did.
pub struct Closed {
    /// The song whose tab was closed; the host calls [`Workspace::discard`] on it once the
    /// user has decided about its unsaved changes.
    pub song: Workspace,
    /// Whether another song came to the front (the closed one was active): the host opens it
    /// in the player.
    pub switched: bool,
}

impl Tabs {
    /// One tab: the song in front.
    pub fn new(active: &Workspace) -> Tabs {
        let tabs = Tabs {
            order: vec![active.id().to_string()],
            parked: Vec::new(),
        };
        tabs.write(active);
        tabs
    }

    /// No tabs: the window shows the start page.
    pub fn empty() -> Tabs {
        Tabs {
            order: Vec::new(),
            parked: Vec::new(),
        }
    }

    /// The songs of the last session, in their tab order: the active one (or the first) for
    /// the host to hold, and the tabs. None if nothing came back.
    pub fn from_restored(list: Vec<Restored>) -> Option<(Workspace, Tabs, Vec<bool>)> {
        let at = list.iter().position(|r| r.active).unwrap_or(0);
        let order: Vec<String> = list.iter().map(|r| r.workspace.id().to_string()).collect();
        let from_journal = list.iter().map(|r| r.from_journal).collect();
        let mut parked: Vec<Workspace> = list.into_iter().map(|r| r.workspace).collect();
        if parked.is_empty() {
            return None;
        }
        let active = parked.remove(at);
        let tabs = Tabs { order, parked };
        tabs.write(&active);
        Some((active, tabs, from_journal))
    }

    /// How many songs are open.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// The tab whose song came from `path` (its Taktloft file, or the Guitar Pro file it was
    /// imported from), if one is open.
    pub fn find_file(&self, active: &Workspace, path: &Path) -> Option<String> {
        let wanted = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        std::iter::once(active)
            .chain(&self.parked)
            .find(|ws| match ws.source() {
                Source::Native(p) | Source::Imported(p) => {
                    std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()) == wanted
                }
                _ => false,
            })
            .map(|ws| ws.id().to_string())
    }

    /// Opens `song` in a new tab after the active one and brings it to the front. When a file
    /// is opened, a new song or the demo that nobody changed gives up its tab instead; it is
    /// returned for the host to discard. So is the placeholder when there were no tabs.
    pub fn add(&mut self, active: &mut Workspace, song: Workspace) -> Option<Workspace> {
        let at = self.position(active.id());
        let id = song.id().to_string();
        let from_file = matches!(song.source(), Source::Native(_) | Source::Imported(_));
        let mut song = song;
        song.engine.take_over_from(&mut active.engine);
        let old = std::mem::replace(active, song);
        let replaced = if self.order.is_empty() {
            self.order.push(id);
            Some(old)
        } else if from_file && old.is_untouched() {
            self.order[at] = id;
            Some(old)
        } else {
            self.order.insert(at + 1, id);
            self.parked.push(old);
            None
        };
        self.write(active);
        replaced
    }

    /// Brings the song `id` to the front. False if there is no such tab; true if it is there
    /// (also when it already was).
    pub fn switch(&mut self, active: &mut Workspace, id: &str) -> bool {
        if self.order.is_empty() {
            return false;
        }
        if active.id() == id {
            return true;
        }
        let Some(at) = self.parked.iter().position(|ws| ws.id() == id) else {
            return false;
        };
        let incoming = &mut self.parked[at];
        incoming.engine.take_over_from(&mut active.engine);
        std::mem::swap(active, incoming);
        self.write(active);
        true
    }

    /// Closes the tab `id`. If it is the active one, the tab to its right comes to the front
    /// (else the one to its left). After the last tab there are none: the host holds
    /// `placeholder` (a new song without a session) and the window shows the start page.
    /// None if there is no such tab.
    pub fn close(
        &mut self,
        active: &mut Workspace,
        id: &str,
        placeholder: impl FnOnce() -> Workspace,
    ) -> Option<Closed> {
        let at = self.order.iter().position(|o| o == id)?;
        if active.id() != id {
            let parked_at = self.parked.iter().position(|ws| ws.id() == id)?;
            let song = self.parked.remove(parked_at);
            self.order.remove(at);
            self.write(active);
            return Some(Closed {
                song,
                switched: false,
            });
        }
        let next = self
            .order
            .get(at + 1)
            .or_else(|| at.checked_sub(1).and_then(|i| self.order.get(i)))
            .cloned();
        let mut incoming = match next {
            Some(next) => {
                let parked_at = self.parked.iter().position(|ws| ws.id() == next)?;
                self.parked.remove(parked_at)
            }
            None => placeholder(),
        };
        incoming.engine.take_over_from(&mut active.engine);
        let song = std::mem::replace(active, incoming);
        self.order.remove(at);
        self.write(active);
        Some(Closed {
            song,
            switched: true,
        })
    }

    /// Opens the songs of the last session ([`crate::LastSession::restore`]) in tabs after
    /// the active one, in their order, and brings the one that was in front to the front.
    /// With no tabs open, the placeholder is returned for the host to discard.
    pub fn add_restored(
        &mut self,
        active: &mut Workspace,
        list: Vec<crate::Restored>,
    ) -> Option<Workspace> {
        if list.is_empty() {
            return None;
        }
        let at = list.iter().position(|r| r.active).unwrap_or(0);
        let ids: Vec<String> = list.iter().map(|r| r.workspace.id().to_string()).collect();
        let front = ids[at].clone();
        let mut songs: Vec<Workspace> = list.into_iter().map(|r| r.workspace).collect();
        if self.order.is_empty() {
            let mut incoming = songs.remove(at);
            incoming.engine.take_over_from(&mut active.engine);
            let placeholder = std::mem::replace(active, incoming);
            self.order = ids;
            self.parked = songs;
            self.write(active);
            return Some(placeholder);
        }
        let after = self.position(active.id()) + 1;
        self.order.splice(after..after, ids);
        self.parked.extend(songs);
        self.switch(active, &front);
        self.write(active);
        None
    }

    /// Moves the tab `id` to position `to` (counted after it is taken out). False if there is
    /// no such tab.
    pub fn move_to(&mut self, active: &Workspace, id: &str, to: usize) -> bool {
        let Some(at) = self.order.iter().position(|o| o == id) else {
            return false;
        };
        let moved = self.order.remove(at);
        self.order.insert(to.min(self.order.len()), moved);
        self.write(active);
        true
    }

    /// The tabs for the UI, in tab order; `active` is null when there are no tabs.
    pub fn answer(&self, active: &Workspace) -> SongTabs {
        let songs = self
            .order
            .iter()
            .filter_map(|id| self.song(active, id))
            .map(Workspace::info)
            .collect();
        let front = (!self.order.is_empty()).then(|| active.id().to_string());
        SongTabs {
            active: front,
            songs,
            missing: None,
        }
    }

    /// [`Tabs::answer`] as the JSON text the hosts pass on.
    pub fn json(&self, active: &Workspace) -> String {
        serde_json::to_string(&self.answer(active)).expect("the tabs serialize")
    }

    /// The songs not in front, for what the host does with every song (writing the player's
    /// changes before a quit, ...).
    pub fn parked_mut(&mut self) -> impl Iterator<Item = &mut Workspace> {
        self.parked.iter_mut()
    }

    /// Closes the songs not in front as the app quits ([`Workspace::close`]); the host
    /// closes the active one.
    pub fn close_all(self) {
        for song in self.parked {
            song.close();
        }
    }

    /// Like [`Tabs::close_all`], for a restart that brings the songs back with their unsaved
    /// changes ([`Workspace::close_keeping_changes`]).
    pub fn close_all_keeping_changes(self) {
        for song in self.parked {
            song.close_keeping_changes();
        }
    }

    /// The song `id`, in front or not (never the placeholder).
    pub fn song<'a>(&'a self, active: &'a Workspace, id: &str) -> Option<&'a Workspace> {
        if self.order.is_empty() {
            None
        } else if active.id() == id {
            Some(active)
        } else {
            self.parked.iter().find(|ws| ws.id() == id)
        }
    }

    fn position(&self, id: &str) -> usize {
        self.order.iter().position(|o| o == id).unwrap_or(0)
    }

    /// The tab order and the active song into the session.
    fn write(&self, active: &Workspace) {
        if let Some(session) = active.session() {
            session.arrange(&self.order, active.id());
        }
    }
}
