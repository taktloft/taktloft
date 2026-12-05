// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The store without a read model: `Store`, for the autosave's thread.

use crate::{Document, Error, check_level};
use loro::{ExportMode, LoroDoc};

/// A copy of a document's store without a read model: it takes in updates and writes
/// snapshots. The autosave keeps one on its own thread, so that saving never has to touch
/// the document that is being edited.
pub struct Store {
    store: LoroDoc,
}

impl Store {
    /// A store from a snapshot of [`Document::snapshot`].
    pub fn from_snapshot(snapshot: &[u8]) -> Result<Store, Error> {
        let store = LoroDoc::from_snapshot(snapshot)?;
        check_level(&store)?;
        Ok(Store { store })
    }

    /// Merges updates from [`Document::take_updates`].
    pub fn import(&mut self, updates: &[u8]) -> Result<(), Error> {
        self.store.import(updates)?;
        Ok(())
    }

    /// The whole store with its history, like [`Document::snapshot`].
    pub fn snapshot(&self) -> Result<Vec<u8>, Error> {
        Ok(self.store.export(ExportMode::Snapshot)?)
    }
}

impl Document {
    /// A handle on this document's store that another thread can export a snapshot from (it
    /// shares the store: the export waits for a moment where nothing is being written). The
    /// autosave takes its first snapshot this way, so that opening a song doesn't wait for it.
    pub fn store_handle(&self) -> Store {
        Store {
            store: self.store.clone(),
        }
    }
}
