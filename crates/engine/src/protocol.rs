// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The binary messages between the engine and the UI (plan §7: commands go in by element
//! ID, display lists come out).
//!
//! Everything is little-endian, and every section starts on a multiple of four bytes, so the
//! UI can view the item arrays as typed arrays and copy them into GPU buffers as they are.
//! An ID is three `u32`: origin low, origin high, counter.
//!
//! **Update** (engine → UI), the answer to every request:
//!
//! ```text
//! "TKLU"  u32 version (9)  u32 flags  u32 view generation
//! f32 × 4 timings in µs: operation, layout, encoding, total
//! if flags & RESET:   f32 system height
//!                     u32 n, n × staff:  f32 top, f32 line spacing, u8 lines, u8 kind, u16 model staff
//!                     u32 n, n × model staff:  id, u16 track, u8 instrument kind, u8 strings,
//!                                              i16 standard staff, i16 tab staff
//!                     u32 n, n × track:  u8 instrument kind, u8 strings, u8 MIDI program,
//!                                        u8 shown (1) or hidden (0), u8 bank, 3 × u8 0
//!                                        (the next fields stay aligned), u32 m, m × id: its
//!                                        staves (hidden tracks too: the UI copies and
//!                                        pastes whole tracks by them), string name
//!                     string: title
//!                     u32 n, n × id: master bars, in order
//!                     u32 m, m × section:  u32 first bar, id, string letter, string name
//! if flags & OFFSETS: u32 n, (n + 1) × f32: left edge of every column, then the end
//!                     (page view: x within its system, and the end of the last column)
//!                     u32 m, u32 s drawn staves, m × system:  u32 first column, u32 end
//!                     column, f32 width of the start (clefs and key before the first column),
//!                     f32 how far its staves are moved in (part of that width), f32 width of
//!                     the system, f32 its height, s × f32 top of each staff
//!                     (m = 0 in the horizontal view: one system, no start; then its height
//!                     and its staves' tops follow here);
//!                     f32 distance between two systems of the page view;
//!                     u32 p pages on paper (0 in the other views); if there are any:
//!                     f32 × 2 width and height of a page, f32 millimetres per staff space,
//!                     f32 left edge of the systems, p × u32 end system, m × f32 top of each
//!                     system on its page;
//!                     u32 d, d × u32 columns the UI holds that look different now and aren't
//!                     in this update: to be asked for again when they come into view
//! u32 n, n × column:  u32 index, f32 width, u32 glyphs, u32 quads, u32 bars, u32 beats,
//!                     u32 notes, u32 texts, u32 bands (staves + 1), bands × u32 where each staff's
//!                     glyphs start, bands × u32 where its quads start, then the six arrays
//!                     (layout::display: 16, 24, 20, 36, 24 and 28 bytes per item)
//! ```
//!
//! After the columns, in this order, each only if its flag is set:
//!
//! ```text
//! FLAG_CURSOR (16):    id staff, id bar, id beat (all 0xFF = end slot), u8 voice, u8 string,
//!                      u16 0, u32 column (44 bytes)
//! FLAG_SELECTION (32): the selection (see `edit`)
//! FLAG_PROBLEM (64):   u32 code (`edit::Problem`), string detail
//! FLAG_TITLE (128):    string title (the song information changed)
//! FLAG_DIRTY (256):    no payload; the document changed since it was last saved
//! ```
//!
//! In the page view, the start of a system (the clefs and key signature before its first
//! column) travels as a column with the index `START | first column`, without hit-test data,
//! and what a page on paper has besides its systems as one with the index `PAGE | page`, from
//! the page's top left corner.
//!
//! A string is `u32` byte length, UTF-8, zero bytes up to the next multiple of four.
//!
//! **Edit command** (UI → engine). The legacy command is 52 bytes:
//!
//! ```text
//! u8 kind  u8 voice  u8 string  u8 fret   id staff  id bar  id beat  id note (all 0xFF: none)
//! ```
//!
//! The editor's commands (version 2, marker byte `0xE0`) are described in [`crate::edit`].

use layout::display::{encode_bars, encode_beats, encode_notes, encode_texts};
use layout::{Column, Layout};
use model::{Id, InstrumentKind, Score};

/// The update format's version: 2 added each track's instrument and whether it is shown; 3
/// the systems of the page view; 4 the master bars and sections in a reset, and the cursor,
/// selection, problem, title and dirty sections; 6 each track's SoundFont bank or drum kit
/// (#487); 7 where each bar's content starts, for the cursor in an empty bar;
/// 8 each system's own height and staff tops, and columns to drop (#167);
/// 9 the pages on paper (#143).
pub const VERSION: u32 = 10;

/// Added to a column index to name the start of the system that begins with that column.
pub const START: u32 = 0x8000_0000;

/// Added to the number of a page to name its texts.
pub const PAGE: u32 = 0x4000_0000;

pub const FLAG_RESET: u32 = 1;
pub const FLAG_OFFSETS: u32 = 2;
pub const FLAG_CAN_UNDO: u32 = 4;
pub const FLAG_CAN_REDO: u32 = 8;
pub const FLAG_CURSOR: u32 = 16;
pub const FLAG_SELECTION: u32 = 32;
pub const FLAG_PROBLEM: u32 = 64;
pub const FLAG_TITLE: u32 = 128;
pub const FLAG_DIRTY: u32 = 256;
pub const FLAG_PICKUP: u32 = 512;
pub const FLAG_REPLAY: u32 = 1024;

/// What a request cost inside the engine, in microseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timings {
    pub operation: f32,
    pub layout: f32,
    pub encoding: f32,
    pub total: f32,
}

/// What a command adds to its update.
#[derive(Default)]
pub(crate) struct Extras<'a> {
    /// The cursor and the column of its bar.
    pub cursor: Option<(crate::edit::CursorRef, u32)>,
    pub selection: Option<&'a crate::edit::Selection>,
    pub problem: Option<(u32, &'a str)>,
    /// What an undo or redo did (an [`crate::api::ReplayInfo`] as JSON).
    pub replay: Option<&'a str>,
}

pub(crate) struct Update<'a> {
    pub flags: u32,
    pub generation: u32,
    /// The number of the latest undo step (`Document::latest_step`).
    pub step: u32,
    pub timings: Timings,
    pub score: &'a Score,
    pub layout: &'a Layout,
    pub columns: &'a [usize],
    /// Pages on paper whose texts go with this update.
    pub pages: &'a [usize],
    /// Columns the UI holds that look different now and don't come with this update.
    pub dropped: &'a [usize],
    pub extras: Extras<'a>,
}

/// Byte offset of the timings in an update, so the total can be filled in last.
pub(crate) const TIMINGS_OFFSET: usize = 16;

pub(crate) fn encode_update(update: &Update) -> Vec<u8> {
    let layout = update.layout;
    let mut out = Vec::with_capacity(4096);
    out.extend_from_slice(b"TKLU");
    put_u32(&mut out, VERSION);
    let mut update_flags = update.flags;
    if update.extras.cursor.is_some() {
        update_flags |= FLAG_CURSOR;
    }
    if update.extras.selection.is_some() {
        update_flags |= FLAG_SELECTION;
    }
    if update.extras.problem.is_some() {
        update_flags |= FLAG_PROBLEM;
    }
    if update.extras.replay.is_some() {
        update_flags |= FLAG_REPLAY;
    }
    let update = &Update {
        flags: update_flags,
        extras: Extras {
            cursor: update.extras.cursor,
            selection: update.extras.selection,
            problem: update.extras.problem,
            replay: update.extras.replay,
        },
        ..*update
    };
    put_u32(&mut out, update.flags);
    put_u32(&mut out, update.generation);
    let t = update.timings;
    for value in [t.operation, t.layout, t.encoding, t.total] {
        put_f32(&mut out, value);
    }
    put_u32(&mut out, update.step);
    if update.flags & FLAG_RESET != 0 {
        put_f32(&mut out, layout.height());
        put_u32(&mut out, layout.staves().len() as u32);
        for staff in layout.staves() {
            put_f32(&mut out, staff.top);
            put_f32(&mut out, staff.line_spacing);
            out.push(staff.lines);
            out.push(match staff.kind {
                layout::StaffKind::Standard => 0,
                layout::StaffKind::Tab => 1,
                layout::StaffKind::Percussion => 2,
                layout::StaffKind::Slash => 3,
            });
            out.extend_from_slice(&staff.model.to_le_bytes());
        }
        put_u32(&mut out, layout.model_staves().len() as u32);
        for staff in layout.model_staves() {
            put_id(&mut out, staff.id);
            out.extend_from_slice(&(staff.track as u16).to_le_bytes());
            out.push(instrument_kind(staff.kind));
            let strings = update.score.tracks[staff.track].staves[staff.staff]
                .tuning
                .len();
            out.push(strings.min(255) as u8);
            let index = |i: Option<usize>| i.map_or(-1i16, |i| i as i16);
            out.extend_from_slice(&index(staff.on_lines()).to_le_bytes());
            out.extend_from_slice(&index(staff.tab).to_le_bytes());
        }
        put_u32(&mut out, update.score.tracks.len() as u32);
        let count = update.score.tracks.len();
        for (index, track) in update.score.tracks.iter().enumerate() {
            out.push(instrument_kind(track.instrument.kind));
            let strings = track.staves.first().map_or(0, |s| s.tuning.len());
            out.push(strings.min(255) as u8);
            out.push(track.instrument.midi_program);
            out.push(u8::from(layout.options().shows_track(index, count)));
            out.extend_from_slice(&[track.instrument.midi_bank, 0, 0, 0]);
            put_u32(&mut out, track.staves.len() as u32);
            for staff in &track.staves {
                put_id(&mut out, staff.id);
            }
            put_string(&mut out, &track.name);
        }
        put_string(&mut out, &update.score.meta.title);
        put_u32(&mut out, update.score.master_bars.len() as u32);
        for bar in &update.score.master_bars {
            put_id(&mut out, bar.id);
        }
        put_u32(&mut out, update.score.sections.len() as u32);
        for section in &update.score.sections {
            put_u32(&mut out, section.first_bar as u32);
            put_id(&mut out, section.id);
            put_string(&mut out, &section.letter);
            put_string(&mut out, &section.name);
        }
    }
    if update.flags & FLAG_OFFSETS != 0 {
        let offsets = layout.offsets();
        put_u32(&mut out, layout.column_count() as u32);
        for x in offsets {
            put_f32(&mut out, x);
        }
        let systems = layout.systems();
        put_u32(&mut out, systems.len() as u32);
        put_u32(&mut out, layout.staves().len() as u32);
        for (k, system) in systems.iter().enumerate() {
            put_u32(&mut out, system.first as u32);
            put_u32(&mut out, system.end as u32);
            put_f32(&mut out, system.start_width);
            put_f32(&mut out, system.indent);
            put_f32(&mut out, system.width);
            put_placement(&mut out, layout, k);
        }
        if systems.is_empty() {
            put_placement(&mut out, layout, 0);
        }
        put_f32(
            &mut out,
            update.score.stylesheet.amount(model::Amount::SystemGap),
        );
        put_pages(&mut out, layout);
        put_u32(&mut out, update.dropped.len() as u32);
        for &index in update.dropped {
            put_u32(&mut out, index as u32);
        }
    }
    let mut columns: Vec<(u32, Column)> = Vec::new();
    for &i in update.columns {
        if let Some(column) = layout.placed_column(i) {
            columns.push((i as u32, column));
            // The start of the system this column begins.
            if let Some(start) = layout.placed_start(i) {
                columns.push((START | i as u32, start));
            }
        }
    }
    for &page in update.pages {
        let texts = layout.page_text(update.score, page);
        columns.push((PAGE | page as u32, Column::from(texts)));
    }
    put_u32(&mut out, columns.len() as u32);
    for (index, column) in columns {
        put_u32(&mut out, index);
        put_f32(&mut out, column.width);
        put_u32(&mut out, column.display.glyphs.len() as u32);
        put_u32(&mut out, column.display.quads.len() as u32);
        put_u32(&mut out, column.bars.len() as u32);
        put_u32(&mut out, column.beats.len() as u32);
        put_u32(&mut out, column.notes.len() as u32);
        put_u32(&mut out, column.texts.len() as u32);
        put_u32(&mut out, column.glyph_bands.len() as u32);
        for start in column.glyph_bands.iter().chain(&column.quad_bands) {
            put_u32(&mut out, *start);
        }
        column.display.encode_glyphs(&mut out);
        column.display.encode_quads(&mut out);
        encode_bars(&column.bars, &mut out);
        encode_beats(&column.beats, &mut out);
        encode_notes(&column.notes, &mut out);
        encode_texts(&column.texts, &mut out);
    }
    if let Some((cursor, column)) = &update.extras.cursor {
        put_id(&mut out, cursor.staff);
        put_id(&mut out, cursor.bar);
        match cursor.beat {
            Some(beat) => put_id(&mut out, beat),
            None => out.extend_from_slice(&[0xFF; 12]),
        }
        out.push(cursor.voice);
        out.push(cursor.string);
        out.extend_from_slice(&[0, 0]);
        put_u32(&mut out, *column);
    }
    if let Some(selection) = update.extras.selection {
        crate::edit::encode_selection(selection, &mut out);
    }
    if let Some((code, detail)) = update.extras.problem {
        put_u32(&mut out, code);
        put_string(&mut out, detail);
    }
    if update.flags & FLAG_TITLE != 0 {
        put_string(&mut out, &update.score.meta.title);
    }
    if let Some(replay) = update.extras.replay {
        put_string(&mut out, replay);
    }
    out
}

fn instrument_kind(kind: InstrumentKind) -> u8 {
    match kind {
        InstrumentKind::Fretted => 0,
        InstrumentKind::Drums => 1,
        InstrumentKind::Pitched => 2,
    }
}

/// Writes the total time into an encoded update.
pub(crate) fn set_total(message: &mut [u8], total: f32, encoding: f32) {
    message[TIMINGS_OFFSET + 8..TIMINGS_OFFSET + 12].copy_from_slice(&encoding.to_le_bytes());
    message[TIMINGS_OFFSET + 12..TIMINGS_OFFSET + 16].copy_from_slice(&total.to_le_bytes());
}

/// The height of a system and the tops of its staves.
fn put_placement(out: &mut Vec<u8>, layout: &Layout, system: usize) {
    if let Some(placement) = layout.placement(system) {
        put_f32(out, placement.height());
        for &top in placement.staff_tops() {
            put_f32(out, top);
        }
    }
}

/// The pages on paper: their size and where the systems are.
fn put_pages(out: &mut Vec<u8>, layout: &Layout) {
    let pages = layout.pages();
    put_u32(out, pages.len() as u32);
    if pages.is_empty() {
        return;
    }
    let [width, height] = layout.page_size();
    let left = layout.system_on_page(0).map_or(0.0, |(_, at)| at[0]);
    for value in [width, height, layout.space_mm(), left] {
        put_f32(out, value);
    }
    for page in pages {
        put_u32(out, page.systems.end as u32);
    }
    for &top in pages.iter().flat_map(|page| &page.tops) {
        put_f32(out, top);
    }
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_f32(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_id(out: &mut Vec<u8>, id: Id) {
    put_u32(out, id.origin as u32);
    put_u32(out, (id.origin >> 32) as u32);
    put_u32(out, id.counter);
}

fn put_string(out: &mut Vec<u8>, text: &str) {
    put_u32(out, text.len() as u32);
    out.extend_from_slice(text.as_bytes());
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

/// What an edit command asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommandKind {
    /// Set the fret of the note on `string` of the beat: change the note if `note` is given,
    /// otherwise add one.
    SetFret,
    RemoveNote,
    Undo,
    Redo,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Command {
    pub kind: CommandKind,
    pub voice: u8,
    pub string: u8,
    pub fret: u8,
    pub staff: Id,
    pub bar: Id,
    pub beat: Id,
    pub note: Option<Id>,
}

pub const COMMAND_BYTES: usize = 52;

pub fn decode_command(bytes: &[u8]) -> Option<Command> {
    if bytes.len() != COMMAND_BYTES {
        return None;
    }
    let kind = match bytes[0] {
        1 => CommandKind::SetFret,
        2 => CommandKind::RemoveNote,
        3 => CommandKind::Undo,
        4 => CommandKind::Redo,
        _ => return None,
    };
    let id = |offset: usize| -> Option<Id> {
        let word = |k: usize| {
            u32::from_le_bytes(
                bytes[offset + 4 * k..offset + 4 * k + 4]
                    .try_into()
                    .unwrap(),
            )
        };
        let (low, high, counter) = (word(0), word(1), word(2));
        (low != u32::MAX || high != u32::MAX || counter != u32::MAX).then_some(Id {
            origin: u64::from(low) | (u64::from(high) << 32),
            counter,
        })
    };
    Some(Command {
        kind,
        voice: bytes[1],
        string: bytes[2],
        fret: bytes[3],
        staff: id(4).unwrap_or(Id {
            origin: 0,
            counter: 0,
        }),
        bar: id(16).unwrap_or(Id {
            origin: 0,
            counter: 0,
        }),
        beat: id(28).unwrap_or(Id {
            origin: 0,
            counter: 0,
        }),
        note: id(40),
    })
}

/// The command in its binary form (what the UI sends); used by tests and benchmarks.
pub fn encode_command(command: &Command) -> Vec<u8> {
    let mut out = Vec::with_capacity(COMMAND_BYTES);
    out.push(match command.kind {
        CommandKind::SetFret => 1,
        CommandKind::RemoveNote => 2,
        CommandKind::Undo => 3,
        CommandKind::Redo => 4,
    });
    out.push(command.voice);
    out.push(command.string);
    out.push(command.fret);
    for id in [command.staff, command.bar, command.beat] {
        put_id(&mut out, id);
    }
    match command.note {
        Some(id) => put_id(&mut out, id),
        None => out.extend_from_slice(&[0xFF; 12]),
    }
    out
}

/// The glyph atlas the UI draws with (`layout::glyphs::atlas_package`): asked for once, at
/// start, by both hosts (#375).
pub fn atlas() -> Vec<u8> {
    layout::glyphs::atlas_package()
}
