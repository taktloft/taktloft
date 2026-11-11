// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine behind the UI (plan §7; spike S2, ADR 0004): it owns the document and its
//! layout, takes commands that name elements by ID, and answers with display lists.
//!
//! ```text
//!  UI ── edit command (52 bytes) ──▶ Engine::edit ──▶ Document (op, undo) ──▶ changes
//!   ▲                                                                           │
//!   └──────── update (changed columns, offsets) ◀── Layout::relayout_bar ◀──────┘
//! ```
//!
//! The engine knows nothing about how messages travel: the desktop app passes them through
//! Tauri's IPC, `tools/devserver` through HTTP. Both run the same code. The message formats
//! are in [`protocol`].

use std::ops::Range;
use std::time::Instant;

use document::{BeatRef, Change, Document, NoteRef, Op, VoiceRef};
use layout::{Layout, Options};
use model::{NotePitch, Score};

pub mod demo;
pub mod protocol;

use protocol::{
    Command, CommandKind, FLAG_CAN_REDO, FLAG_CAN_UNDO, FLAG_OFFSETS, FLAG_RESET, Timings, Update,
    decode_command, encode_update, set_total,
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Import(#[from] io_gp::Error),
    #[error(transparent)]
    Document(#[from] document::Error),
    #[error("the command is not valid ({0} bytes)")]
    InvalidCommand(usize),
}

/// How long opening took, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OpenTimings {
    /// Reading the Guitar Pro file into a score (0 for the demo).
    pub import: f64,
    /// Building the document store from the score.
    pub document: f64,
}

pub struct Engine {
    document: Document,
    layout: Layout,
    /// Counts views: a new one starts when the layout is made from scratch.
    generation: u32,
    open_timings: OpenTimings,
}

impl Engine {
    pub fn from_score(score: Score) -> Result<Engine, Error> {
        let started = Instant::now();
        let document = Document::from_score(score)?;
        let open_timings = OpenTimings {
            import: 0.0,
            document: started.elapsed().as_secs_f64() * 1000.0,
        };
        let layout = Layout::new(document.score(), Options::default());
        Ok(Engine {
            document,
            layout,
            generation: 0,
            open_timings,
        })
    }

    /// Opens a Guitar Pro file from its bytes.
    pub fn from_gp(bytes: &[u8]) -> Result<Engine, Error> {
        let started = Instant::now();
        let score = io_gp::import(bytes)?.score;
        let import = started.elapsed().as_secs_f64() * 1000.0;
        let mut engine = Engine::from_score(score)?;
        engine.open_timings.import = import;
        Ok(engine)
    }

    /// The demo song ([`demo`]).
    pub fn demo() -> Engine {
        Engine::from_score(demo::score()).expect("the demo song is valid")
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn open_timings(&self) -> OpenTimings {
        self.open_timings
    }

    /// Starts a view: everything about the system, and the first columns, enough to fill
    /// `width` staff spaces. The rest comes through [`Engine::columns`].
    pub fn view(&mut self, width: f32) -> Vec<u8> {
        let started = Instant::now();
        self.generation += 1;
        let score = self.document.score();
        let mut laid_out = Vec::new();
        let mut x = 0.0;
        let mut next = 0;
        // A few columns at a time until the screen is full.
        while x < width && next < self.layout.column_count() {
            let end = (next + 4).min(self.layout.column_count());
            self.layout.lay_out(score, next..end);
            for index in next..end {
                x += self.layout.width_or_estimate(index);
                laid_out.push(index);
            }
            next = end;
        }
        let layout_time = micros(started);
        self.encode(
            FLAG_RESET | FLAG_OFFSETS,
            &laid_out,
            0.0,
            layout_time,
            started,
        )
    }

    /// The columns in `range`, laid out now if they aren't yet, with the current offsets.
    pub fn columns(&mut self, range: Range<usize>) -> Vec<u8> {
        let started = Instant::now();
        let range =
            range.start.min(self.layout.column_count())..range.end.min(self.layout.column_count());
        self.layout.lay_out(self.document.score(), range.clone());
        let layout_time = micros(started);
        let columns: Vec<usize> = range.collect();
        self.encode(FLAG_OFFSETS, &columns, 0.0, layout_time, started)
    }

    /// Performs an edit command in its binary form ([`protocol`]).
    pub fn edit(&mut self, bytes: &[u8]) -> Result<Vec<u8>, Error> {
        let command = decode_command(bytes).ok_or(Error::InvalidCommand(bytes.len()))?;
        self.edit_command(&command)
    }

    pub fn edit_command(&mut self, command: &Command) -> Result<Vec<u8>, Error> {
        let started = Instant::now();
        let voice = VoiceRef {
            staff: command.staff,
            bar: command.bar,
            voice: command.voice,
        };
        let beat = BeatRef {
            voice,
            beat: command.beat,
        };
        match (command.kind, command.note) {
            (CommandKind::SetFret, Some(note)) => {
                self.document.apply(Op::SetPitch {
                    note: NoteRef { beat, note },
                    pitch: NotePitch::Fretted {
                        string: command.string,
                        fret: command.fret,
                    },
                })?;
            }
            (CommandKind::SetFret, None) => {
                self.document.apply(Op::AddNote {
                    beat,
                    pitch: NotePitch::Fretted {
                        string: command.string,
                        fret: command.fret,
                    },
                })?;
            }
            (CommandKind::RemoveNote, Some(note)) => {
                self.document.apply(Op::RemoveNote {
                    note: NoteRef { beat, note },
                })?;
            }
            (CommandKind::RemoveNote, None) => {}
            (CommandKind::Undo, _) => {
                self.document.undo()?;
            }
            (CommandKind::Redo, _) => {
                self.document.redo()?;
            }
        }
        let operation = micros(started);

        let layout_started = Instant::now();
        let mut columns = Vec::new();
        let mut flags = FLAG_OFFSETS;
        for change in self.document.take_changes() {
            match change {
                Change::Bar { bar, .. } => {
                    columns.extend(self.layout.relayout_bar(self.document.score(), bar));
                }
                Change::Tempo | Change::Meta => {}
                Change::Tracks | Change::MasterBars | Change::Staff { .. } => {
                    // The structure changed: a new view. The UI asks for its columns again.
                    self.layout = Layout::new(self.document.score(), self.layout.options());
                    self.generation += 1;
                    flags |= FLAG_RESET;
                    columns.clear();
                    break;
                }
            }
        }
        columns.sort_unstable();
        columns.dedup();
        let layout_time = micros(layout_started);
        Ok(self.encode(flags, &columns, operation, layout_time, started))
    }

    fn encode(
        &self,
        flags: u32,
        columns: &[usize],
        operation: f32,
        layout: f32,
        started: Instant,
    ) -> Vec<u8> {
        let encoding_started = Instant::now();
        let mut flags = flags;
        if self.document.can_undo() {
            flags |= FLAG_CAN_UNDO;
        }
        if self.document.can_redo() {
            flags |= FLAG_CAN_REDO;
        }
        let mut message = encode_update(&Update {
            flags,
            generation: self.generation,
            timings: Timings {
                operation,
                layout,
                encoding: 0.0,
                total: 0.0,
            },
            score: self.document.score(),
            layout: &self.layout,
            columns,
        });
        set_total(&mut message, micros(started), micros(encoding_started));
        message
    }
}

fn micros(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1e6
}

#[cfg(test)]
mod tests;
