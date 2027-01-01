// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Commands that change the song: the binary edit commands, the clipboard and the typed
//! edit commands of the UI.

use std::time::Instant;

use document::{BeatRef, NoteRef, Op, VoiceRef};
use model::NotePitch;

use crate::api::{ReplayInfo, ReplayNote};
use crate::protocol::{Command, CommandKind, Extras, decode_command};
use crate::{Engine, Error, edit, json_string, micros, to_json};

/// Whether an edit by `code` is heard: one that writes or changes notes. Not undo and redo,
/// pasting, or what inserts, deletes or moves beats and bars.
fn is_heard(code: edit::EditCode) -> bool {
    use edit::EditCode::*;
    !matches!(
        code,
        Undo | Redo
            | InsertBeat
            | DeleteBeat
            | InsertBars
            | DeleteBars
            | Paste
            | ClearSelection
            | Duplicate
            | SectionMove
            | SectionDelete
            | SectionDuplicate
    )
}

impl Engine {
    /// Performs an edit command in its binary form: the legacy command of [`protocol`] (52
    /// bytes, first byte 1 to 4) or an editor command of [`edit`] (first byte `0xE0`).
    pub fn edit(&mut self, bytes: &[u8]) -> Result<Vec<u8>, Error> {
        if bytes.first() == Some(&edit::MARKER) {
            let command = edit::decode_edit(bytes).ok_or(Error::InvalidCommand(bytes.len()))?;
            return self.edit_v2(&command);
        }
        let command = decode_command(bytes).ok_or(Error::InvalidCommand(bytes.len()))?;
        self.edit_command(&command)
    }

    /// Performs an editor command and answers with the update, including where the cursor
    /// ends up.
    pub fn edit_v2(&mut self, command: &edit::EditCommand) -> Result<Vec<u8>, Error> {
        Ok(self.edit_v2_outcome(command)?.0)
    }

    /// Like [`Engine::edit_v2`], and also says what the command did (for tests and tools).
    pub fn edit_v2_outcome(
        &mut self,
        command: &edit::EditCommand,
    ) -> Result<(Vec<u8>, edit::Outcome), Error> {
        let started = Instant::now();
        let order: Vec<model::Id> = self.layout.model_staves().iter().map(|s| s.id).collect();
        // Before the command: it may replace the beats the selection names.
        let several =
            crate::audition::several_beats(self.document.score(), command.selection.as_ref());
        let outcome = edit::perform(
            &mut self.document,
            &mut self.clipboard,
            &mut self.entry,
            &order,
            command,
        )?;
        let operation = micros(started);
        let layout_started = Instant::now();
        let (flags, columns) = self.relayout();
        if several || !is_heard(command.code) {
            self.audition = None;
        }
        let layout_time = micros(layout_started);
        let cursor = outcome.cursor.map(|c| {
            let column = self.column_of(c.bar);
            (c, column)
        });
        let problem = outcome
            .problems
            .first()
            .map(|(p, d)| (*p as u32, d.as_str()));
        let replay = outcome
            .replay
            .as_ref()
            .map(|(replay, place)| to_json(&self.replay_info(replay, place)));
        let message = self.encode(
            flags,
            &columns,
            operation,
            layout_time,
            started,
            Extras {
                cursor,
                selection: outcome.selection.as_ref(),
                problem,
                replay: replay.as_deref(),
            },
        );
        Ok((message, outcome))
    }

    fn replay_info(&self, replay: &document::Replay, place: &edit::Place) -> ReplayInfo {
        let selection = place.selection.as_ref();
        let notes = selection.and_then(|s| s.notes.as_deref()).unwrap_or(&[]);
        ReplayInfo {
            step: replay.step as u32,
            undone: replay.undone,
            kind: replay.kind.name(),
            values: replay.values.map(|(from, to)| [from, to]),
            in_score: place.in_score,
            bar: place.cursor.map(|c| self.column_of(c.bar)),
            track: place.track,
            master: place.master,
            bus: place.bus,
            insert: place.insert,
            knobs: replay.touched.knobs.clone(),
            also: replay.also,
            notes: notes
                .iter()
                .zip(&place.note_beats)
                .map(|(note, at)| ReplayNote {
                    id: note.to_string(),
                    staff: at.voice.staff.to_string(),
                    bar: at.voice.bar.to_string(),
                    beat: at.beat.to_string(),
                    column: self.column_of(at.voice.bar),
                })
                .collect(),
        }
    }

    /// The layout column that shows a bar: its master bar's, or the first one a meter region
    /// covers.
    pub(crate) fn column_of(&self, bar: model::Id) -> u32 {
        let score = self.document.score();
        score
            .master_bar_index(bar)
            .or_else(|| {
                score
                    .tracks
                    .iter()
                    .flat_map(|t| &t.staves)
                    .flat_map(|s| &s.regions)
                    .find(|r| r.bars.iter().any(|b| b.id == bar))
                    .and_then(|r| score.master_bar_index(r.first_bar))
            })
            .unwrap_or(0) as u32
    }

    /// Copies a selection (in the binary form of [`edit`]) into this window's clipboard and
    /// answers with JSON: `{"text": "<ASCII tab>", "musicxml": "<the same as MusicXML; empty for a large selection>", "bars": n, "staves": n, "kinds": [instrument kind
    /// of each clip staff: 0 fretted, 1 drums, 2 pitched], "pieces": [{"piece": kit index, "name":
    /// text}] (the drum pieces the clip uses)}`. Text and MusicXML are for
    /// the system clipboard; pasting it back into this window pastes the exact copy.
    pub fn copy(&mut self, selection: &[u8]) -> Result<String, Error> {
        let selection =
            edit::decode_selection(selection).ok_or(Error::InvalidCommand(selection.len()))?;
        let clip =
            edit::copy(self.document.score(), &selection).map_err(|_| Error::NothingToCopy)?;
        let bars = if clip.whole_bars {
            clip.master.len()
        } else {
            clip.bar_lines.len() + 1
        };
        let kinds: Vec<String> = clip
            .staves
            .iter()
            .map(|s| (s.kind as u8).to_string())
            .collect();
        let pieces: Vec<String> = clip
            .pieces
            .iter()
            .map(|(piece, name)| format!("{{\"piece\":{piece},\"name\":{}}}", json_string(name)))
            .collect();
        let xml = edit::clip_musicxml(self.document.score(), &selection, &clip);
        let json = format!(
            "{{\"text\":{},\"musicxml\":{},\"bars\":{},\"staves\":{},\"kinds\":[{}],\"pieces\":[{}]}}",
            json_string(&clip.text),
            json_string(&xml.unwrap_or_default()),
            bars,
            clip.staves.len(),
            kinds.join(","),
            pieces.join(",")
        );
        self.clipboard = Some(clip);
        Ok(json)
    }

    /// The clipboard's contents as text another window can paste (a header line and the clip
    /// in the document's value encoding, base64).
    pub fn clipboard_text(&self) -> Option<String> {
        self.clipboard.as_ref().map(edit::Clip::to_text)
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
        let (flags, columns) = self.relayout();
        if matches!(command.kind, CommandKind::Undo | CommandKind::Redo) {
            self.audition = None;
        }
        let layout_time = micros(layout_started);
        Ok(self.encode(
            flags,
            &columns,
            operation,
            layout_time,
            started,
            Extras::default(),
        ))
    }
}
