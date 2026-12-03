<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0007: The native file format, autosave and session restore

Status: built (M2 editor core, step 5), 2026-11-20. Resolves "format evolution is not solved"
in [ADR 0003](0003-document-store.md). The extension is `.tlft` (owner, 2026-11-20; it was
`.taktloft` until then).

## Context

Until now Taktloft only read Guitar Pro files. M2 lets users edit, so songs need a file of our
own that keeps everything: the CRDT document with its history, the mixer, the plugin inserts
with their state, the sound choices. Work must not be lost to a crash, and the app should come
back as the user left it.

## Decisions

**Extension.** `.tlft`, media type `application/x-taktloft`, both in one place:
`io_native::EXTENSION` and `io_native::MIME`. The UI asks `editor_info` for it, the dialogs and
docgen read the constant, and a test pins `apps/desktop/tauri.bundle.json`
(`bundle.fileAssociations`) to it. Changing it is one edit.

**Container** (`crates/io-native`): a ZIP.

```text
mimetype                    "application/x-taktloft", stored, first entry
manifest.json               format "taktloft", container 1, level, app, loro, saved, title,
                            snapshot, updates[], blobs[{hash "sha256:<hex>", path, size, kind}]
document/snapshot.loro      Document::snapshot(), with history
document/updates/NNNN.loro  optional; applied in order (v1 writes none)
blobs/<sha256 hex>          plugin states (audio comes with M6)
```

The first entry lets `is_native` tell our files from Guitar Pro 7/8 files (also ZIPs) by
reading the first bytes only. A reader refuses `container > 1` and `level > FORMAT_LEVEL`
("made with a newer Taktloft"). Unknown manifest keys and unknown entries are ignored and
copied through when the song is saved again. Entries are size-capped when read; blobs are
checked against their hash. Writing goes to a temporary file in the same folder, is flushed,
and is renamed over the target.

**Format evolution: a minimum-version rule per document**, not tagged fields carried along
unread. Every writer records the level it writes under its own key in the `format` map
(`level:<n>`), so concurrent writers merge to the highest; an app refuses a document above its
own level. Carrying unknown fields would need an opaque "extra" on every read-model object,
and an old app could still change a value without the fields that depend on it. The cost:
bandmates must update to edit a song saved by a newer version. A read-only view for older
apps can come later. The mixer containers below needed no bump: an older reader ignores them
and keeps them in the snapshot.

**Mixer, inserts and sounds live in the document** (root containers named in
`document::schema`): `mixer` (map: `master` or `t:<track id>` to volume, pan, mute, solo),
`chains` (same keys, the list of inserts: plugin key, name, bypass, state hash and, since
chain version 2, the built-in amp's settings) and `sounds` (`t:<track id>`: kind, plugin key,
name, state hash). One binary value per key, last writer
wins; entries are versioned and entries of a later version are skipped, not misread. Keys are
track IDs, so a removed and restored track keeps its mix. The read model is `model::Mixer`
(`Score::mixer`). `Op::SetChannel`, `SetChain` and `SetSound` are written with
`Document::apply_untracked`: no undo step (as in Guitar Pro), the redo stack is kept. Plugin
states are blobs addressed by SHA-256 (`sha2`), identical states are stored once.

**The amp is an insert** (chain version 2, 2026-12-03, #382): Taktloft's built-in amp is an
insert with plugin key `builtin:amp`; its settings are structured values in the chain entry,
not a blob: a preset name and named numbers (`gain`, `volume`, `bass`, `middle`, `treble`), so
a later version can add a knob and an older one skips what it doesn't know (a missing knob
means the preset's value). Version 1 chains are still read; they come from before the amp was
an insert (`Mixer::legacy_chains`), and the player migrates them from the track's sound: the
old kind `guitar` becomes the DI guitar with the amp first in its chain, `guitar-clean` the DI
guitar without amp, automatic the DI guitar with the amp its sound implies (`preset_for`).
The kind `guitar-clean` is still read and plays as `guitar`. An empty version 2 chain means
"no amp"; a missing entry gets the default amp. Changing an amp's settings is the one mixer
change with an undo step (`Op::SetAmp`, addressed by the amp's place among the chain's
amps), since it is sound design rather than mixing; the host applies the song's settings to
the player's amps after an undo or redo (`Engine::take_mixer_changed`, `Session::sync_amps`).

**The player** takes its mix from the score (`player::saved::from_mixer`) and reports changes
(`Session::take_changed`), which the host writes into the document
(`Workspace::take_player_changes`). The old per-song side file is only read, once, when a
Guitar Pro file is opened whose document has no settings (`migrate_old_settings`); without a
native file there is nothing else that keeps them. It is never written again and stays until
1.0.

**Guitar Pro files stay imports.** "Save" on one asks for a `.tlft` name; the name gets
the extension, and an existing file that is not a Taktloft song is never overwritten.

**Autosave** (`crates/workspace`, `io_native::journal`). The engine hands every change to a
channel (`Engine::flush_journal`: `Document::take_updates`, a version-vector export, cheap).
A worker thread per song keeps a shadow `document::Store` and appends to `journal.tkj`; it
takes its first snapshot from a shared handle on its own thread, so opening doesn't wait. The
disk is flushed at most once per second. Saving is a message to the same thread: it writes
its shadow store's snapshot, so the engine lock is never held during an export or file write
and typing continues (the first save of the 687 KB benchmark snapshot took 180-210 ms,
ADR 0003). A save marks the song clean only if nothing changed since it started
(`Engine::revision`).

Journal: `TKJ1`, version, then records `u32 length, u32 crc32, u8 kind, payload`; kinds BASE
(snapshot), UPDATES, SAVED (time, path), BLOB. Recovery reads up to the first torn or
mismatching record. A journal whose last record is SAVED is clean. It is compacted into one
BASE when it passes 8 MB or 2000 records. A new journal replaces an old one by rename.

**Session** (`<app data>/session/`, devserver `--session-dir`): `session.json` holds the open
songs (file, imported file, demo, title, an opaque `view` from the UI: mode, zoom, scroll,
cursor, shown tracks) and `songs/<id>/journal.tkj`. At start each song comes back from its
journal if that has unsaved changes, else from its file. A song whose file is gone and that
has no journal is reported. A deliberate close deletes the journal and keeps the entry, so the
next start opens the file again; a crash leaves the journal. The index lists the songs in tab
order and names the active one (`active`); a new song is marked `blank` and comes back from its
journal, which a deliberate close keeps (it has no file), unless its changes were discarded.

**Tabs** (added 2026-11-20). A window holds several songs, one per tab
(`workspace::Tabs`). The host keeps the song in front where it kept the only song before, so
every request about "the song" is unchanged; the other songs are parked in `Tabs`, and
switching swaps the two. Before the swap the player's state (mixer, plugins with their state,
sounds) is written into the outgoing song and playback stops; afterwards the incoming song is
opened in the player (`Workspace::for_player`, taken without holding the song, since the
cueing thread takes the player first). The engine's clipboard moves to the song in front, so
a copy pastes into another song. View generations come from one counter for all engines, so
the UI never mistakes a view of one song for another's. Opening a file adds a tab after the
active one (an untouched new song or demo gives up its tab; a file that is open already comes
to the front); closing the active tab brings its right neighbour, else its left one; the last
tab closed is replaced by a new song. API: `GET /api/songs`, `POST /api/songs/{new,switch,close,move}`
(devserver), `songs`, `new_song`, `switch_song`, `close_song`, `move_song` (desktop).

**Unsaved changes.** The engine tracks `dirty` (set by every change, cleared by a save that
saw the latest revision) and reports it in every update (`FLAG_DIRTY`). The window title and
the song's tab show it. Closing a tab or the window with unsaved changes asks first, song by
song (desktop: `close-requested` event; the host refuses to close a tab with unsaved changes
without `discard`). Opening a song never asks: it gets a tab.

## Open points

- **Loro compatibility.** Whether every 1.x release reads documents of earlier 1.x releases is
  not stated in anything we could read: the 1.0 post answered 403; Loro's `encoding.rs` shows
  that decoding refuses obsolete modes and flags a newer encoding
  (`IncompatibleFutureEncodingError`), i.e. it fails cleanly rather than misreading. The
  `loro` version is in the manifest; a test fixture file from this version should be kept
  and opened by every Loro upgrade.
- Several open songs in one window (tabs); a read-only view for newer files; the journal's
  sync interval under heavy typing on slow disks.
- The extension (owner decision).
