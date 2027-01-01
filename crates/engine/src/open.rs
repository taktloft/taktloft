// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Making an [`Engine`]: from a score, another program's file, a native file or a blank song, and
//! replacing the song of an engine that is already open.

use std::time::Instant;

use document::Document;
use layout::{Layout, Options};
use model::{ImportReport, Score};

use crate::{
    Engine, Error, NativeExtras, OpenTimings, Opened, ViewMode, demo, edit, next_generation,
    stylesheet,
};

/// What an importer gives.
type Imported = (Score, ImportReport);

impl Engine {
    pub fn from_score(score: Score) -> Result<Engine, Error> {
        let started = Instant::now();
        let document = Document::from_score(score)?;
        let document_time = started.elapsed().as_secs_f64() * 1000.0;
        let mut engine = Engine::from_document(document);
        engine.open_timings = OpenTimings {
            import: 0.0,
            document: document_time,
        };
        Ok(engine)
    }

    /// Opens a Guitar Pro file from its bytes.
    pub fn from_gp(bytes: &[u8]) -> Result<Engine, Error> {
        Ok(Engine::import(bytes, Engine::read_gp)?.0)
    }

    fn read_gp(bytes: &[u8]) -> Result<Imported, Error> {
        let import = io_gp::import(bytes)?;
        let report = import.info.report();
        Ok((import.score, report))
    }

    fn read_tuxguitar(bytes: &[u8]) -> Result<Imported, Error> {
        let import = io_tuxguitar::import(bytes)?;
        Ok((import.score, import.report))
    }

    fn read_midi(bytes: &[u8]) -> Result<Imported, Error> {
        let import = io_midi::import(bytes)?;
        Ok((import.score, import.report))
    }

    fn read_musescore(bytes: &[u8]) -> Result<Imported, Error> {
        let import = io_mscz::import(bytes)?;
        Ok((import.score, import.report))
    }

    fn read_musicxml(bytes: &[u8]) -> Result<Imported, Error> {
        let import = io_musicxml::import(bytes)?;
        Ok((import.score, import.report))
    }

    /// Opens what an importer reads, and measures it.
    fn import(
        bytes: &[u8],
        read: fn(&[u8]) -> Result<Imported, Error>,
    ) -> Result<(Engine, ImportReport), Error> {
        let started = Instant::now();
        let (score, report) = read(bytes)?;
        let import = started.elapsed().as_secs_f64() * 1000.0;
        let mut engine = Engine::from_score(score)?;
        engine.open_timings.import = import;
        Ok((engine, report))
    }

    /// Opens a song from its bytes: a Taktloft file (sniffed: a ZIP whose first entry is the
    /// `mimetype`), a TuxGuitar, MIDI, MuseScore or MusicXML file or a Guitar Pro file.
    pub fn from_bytes(bytes: &[u8]) -> Result<(Engine, Opened), Error> {
        if io_native::is_native(bytes) {
            return Ok((Engine::from_native(bytes)?, Opened::Native));
        }
        let read = if io_tuxguitar::is_tuxguitar(bytes) {
            Engine::read_tuxguitar
        } else if io_midi::is_midi(bytes) {
            Engine::read_midi
        } else if io_mscz::is_musescore(bytes) {
            // Before MusicXML: both can be archives with a container that names the score.
            Engine::read_musescore
        } else if io_musicxml::is_musicxml(bytes) {
            Engine::read_musicxml
        } else {
            Engine::read_gp
        };
        let (engine, report) = Engine::import(bytes, read)?;
        Ok((engine, Opened::Imported(report)))
    }

    /// Opens a Taktloft file: the snapshot, the updates after it, the blobs.
    pub fn from_native(bytes: &[u8]) -> Result<Engine, Error> {
        let started = Instant::now();
        let file = io_native::read(bytes)?;
        let mut document = Document::open(&file.snapshot)?;
        for updates in &file.updates {
            document.apply_updates(updates)?;
        }
        // What opening applied is in the file already.
        let _ = document.take_updates();
        let mut engine = Engine::from_document(document);
        engine.open_timings.document = started.elapsed().as_secs_f64() * 1000.0;
        engine.blobs = file
            .blobs
            .into_iter()
            .map(|(hash, data)| (hash, std::sync::Arc::new(data)))
            .collect();
        engine.extras = NativeExtras {
            manifest: file.extra_manifest,
            entries: file.extra_entries,
        };
        Ok(engine)
    }

    /// An engine for a document that was opened or recovered.
    pub fn from_document(mut document: Document) -> Engine {
        document.take_changes();
        let layout = Layout::new(document.score(), Options::default());
        let sent = vec![false; layout.column_count()];
        Engine {
            player_mixer: document.score().mixer.clone(),
            document,
            layout,
            mode: ViewMode::Horizontal,
            page_width: 0.0,
            sent,
            sent_pages: Vec::new(),
            pages_out: Vec::new(),
            dropped: Vec::new(),
            line_fits: false,
            generation: 0,
            open_timings: OpenTimings::default(),
            clipboard: None,
            entry: edit::EntryState::default(),
            shown_tracks: None,
            dirty: false,
            revision: 0,
            mixer_changed: false,
            held_routing: None,
            audition: None,
            join_after: None,
            journal: None,
            blobs: std::collections::BTreeMap::new(),
            extras: NativeExtras::default(),
        }
    }

    /// The small song of the tests ([`demo`]).
    pub fn demo() -> Engine {
        Engine::from_score(demo::score()).expect("the demo song is valid")
    }

    /// The demo song ([`crate::showcase`]).
    #[expect(
        clippy::expect_used,
        reason = "the song is part of the program, and a test opens it"
    )]
    pub fn showcase() -> Engine {
        Engine::from_score(crate::showcase::score()).expect("the demo song is valid")
    }

    /// A new, empty song ([`demo::blank`]): one guitar track named `track`.
    pub fn blank(track: &str) -> Engine {
        Engine::from_score(demo::blank(track)).expect("the blank song is valid")
    }

    /// A new, empty song like [`Engine::blank`], with the user's default stylesheet: a JSON
    /// object of stylesheet settings ([`stylesheet`]), applied to the defaults. What can't
    /// be read is ignored.
    pub fn blank_with_stylesheet(track: &str, stylesheet: Option<&str>) -> Engine {
        let mut score = demo::blank(track);
        if let Some(Ok(serde_json::Value::Object(change))) =
            stylesheet.map(serde_json::from_str::<serde_json::Value>)
        {
            score.stylesheet = stylesheet::from_change(&change);
        }
        Engine::from_score(score).expect("the blank song is valid")
    }

    /// Another song of the window takes over from `from` (the user switched tabs): what was
    /// copied there can be pasted here.
    pub fn take_over_from(&mut self, from: &mut Engine) {
        if from.clipboard.is_some() {
            self.clipboard = from.clipboard.take();
        }
    }

    /// Opens another Guitar Pro file in place of the current song: a new document with all
    /// tracks shown, undo history cleared. Views keep counting, so the UI can tell the new
    /// song's messages from late answers about the old one. On error nothing changes.
    pub fn open(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.replace(Engine::from_bytes(bytes)?.0);
        Ok(())
    }

    /// Takes over the song of `other` (opened without holding a lock on this one), like
    /// [`Engine::open`].
    pub fn replace(&mut self, other: Engine) {
        *self = Engine {
            generation: self.generation,
            ..other
        };
    }

    /// Shows only `tracks` (indices into the score's tracks) in the layout, or every track
    /// with `None` ([`Options::tracks`]). The layout starts again; the UI asks for a new
    /// [`Engine::view`]. Playback is not affected: it plays the document.
    pub fn show_tracks(&mut self, tracks: Option<Vec<usize>>) {
        let score = self.document.score();
        self.shown_tracks = tracks.as_ref().map(|indices| {
            indices
                .iter()
                .filter_map(|&i| score.tracks.get(i).map(|t| t.id))
                .collect()
        });
        let options = Options {
            tracks,
            ..self.layout.options().clone()
        };
        self.set_layout_options(options);
    }

    /// Gives every track at least `spaces` staff spaces of height ([`Options::track_room`]):
    /// room for the controls beside the track names (#571). A change starts the layout again,
    /// like [`Engine::show_tracks`]; the UI asks for a new [`Engine::view`].
    pub fn set_track_room(&mut self, spaces: u16) {
        let options = Options {
            track_room: spaces,
            ..self.layout.options().clone()
        };
        self.set_layout_options(options);
    }

    /// What the score marks ([`Engine::set_checks`]).
    pub fn checks(&self) -> layout::Checks {
        self.layout.options().checks
    }

    /// What the score marks as probably wrong ([`Options::checks`], #203). A change starts the
    /// layout again, like [`Engine::set_track_room`].
    pub fn set_checks(&mut self, checks: layout::Checks) {
        let options = Options {
            checks,
            ..self.layout.options().clone()
        };
        self.set_layout_options(options);
    }

    fn set_layout_options(&mut self, options: Options) {
        if &options != self.layout.options() {
            self.layout = Layout::new(self.document.score(), options);
            self.sent = vec![false; self.layout.column_count()];
            // A view of the old layout can't be resumed.
            self.generation = next_generation();
        }
    }
}
