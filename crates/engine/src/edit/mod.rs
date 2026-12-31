// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The editing commands (command protocol version 2, plan §7).
//!
//! The UI keeps the cursor and the selection, so moving needs no round trip; every command
//! carries the cursor, and the engine applies the Guitar Pro keyboard rules and answers with
//! where the cursor ends up (and the selection after a paste). Every command is one undo
//! step ([`document::Document::group`]).
//!
//! ```text
//! 0   u8   0xE0                (v2 marker; legacy commands start with 1–4)
//! 1   u8   code                (EditCode)
//! 2   u8   flags               1 SELECTION in tail, 2 TEXT in tail, 4 KEEP_FRET, 8 AFTER
//! 3   u8   voice               0–3
//! 4   u8   string              fretted: 0 = lowest; drums: index of the beat's note ordered
//!                              by staff line (top first); 255 = none
//! 5   u8   a                   code-specific
//! 6   u8   b
//! 7   u8   c
//! 8   id   staff               model staff
//! 20  id   bar                 master or local bar
//! 32  id   beat                all 0xFF = end slot
//! 44  u32  tail length
//! 48  u32  0 (reserved)
//! 52  tail: [Selection if SELECTION][MoveTarget if code = MoveNote]
//!           [section id, bar id before if code is a Section code][PasteOptions if OPTIONS]
//!           [UTF-8 text if TEXT]
//! ```
//!
//! Selection (also in updates and in `copy`): `id start bar, id start beat (FF = bar start),
//! id end bar, id end beat (FF = bar end; inclusive), u8 voices mask, u8 flags (1 = whole
//! bars, 2 = whole tracks: the staves are all staves of a range of tracks, hidden ones too, and
//! a clip copied from them pastes track for track), u16 staff count, u16 piece count (0 = all), u16 note count (0 = all), staff count ×
//! id, piece count × u16, note count × id, zero padding to a multiple of four`. With notes, only
//! those notes are selected (a selection of single notes, issue #104): note commands change only
//! them, beat commands the beats that hold them.
//!
//! MoveTarget: `id bar, id beat (FF = end slot), u8 voice, u8 string, u8 fret, u8 0`.
//!
//! PasteOptions (a paste without them pastes everything once, from the cursor's staff on):
//! `u8 what (0 all, 1 rhythm, 2 pitches, 3 effects, 4 dynamics), u8 flags (1 = keep pitch), i8
//! octaves, u8 0, u16 repeat, u16 fill bars, u16 piece count, u16 remap count, u16 staff
//! count, u16 0, pieces × u16, remap × (u16 from, u16 to), staves × id, zero padding to a
//! multiple of four`. The mode (insert, overwrite, merge) is `a`.
//!
//! The keyboard rules are in `entry.rs`, copy and paste in `clipboard.rs`, bars and
//! sections in `arranger.rs`.

use document::{Document, Error};
use model::Id;

mod arranger;
mod automation;
pub(crate) mod clef;
mod clipboard;
mod cursor;
mod entry;
pub(crate) mod fermata;
mod finger;
pub(crate) mod grace;
mod lyrics;
mod paste;
pub(crate) mod pedal;
mod replay;
mod selection;
pub(crate) mod simile;
mod staves;
mod targets;
#[cfg(test)]
mod tests;
mod text;
mod transpose;

pub use clipboard::Clip;
pub(crate) use clipboard::{copy, musicxml::write as clip_musicxml};
pub(crate) use cursor::{locate, staff_of};
pub(crate) use entry::{DYNAMICS, NOTE_VALUES, new_beat, note_at};
pub use paste::{PasteOptions, PasteWhat};
pub use replay::Place;
pub(crate) use replay::place;
pub(crate) use selection::{beats_in, master_range, resolve as resolve_selection};
pub(crate) use targets::{
    beats as target_beats, entry_duration as entry_duration_at, master_index, notes as target_notes,
};
pub(crate) use text::{first_beat, typed};

/// The highest fret the keyboard accepts.
pub use fingering::MAX_FRET;

/// Tells of the notes that a change of strings left out or moved by octaves.
pub(crate) fn fingering_notices(stats: &fingering::Stats, notices: &mut Vec<(Problem, String)>) {
    if stats.dropped > 0 {
        notices.push((Problem::NotesDropped, stats.dropped.to_string()));
    }
    if stats.shifted > 0 {
        notices.push((Problem::NotesShifted, stats.shifted.to_string()));
    }
}

pub const MARKER: u8 = 0xE0;
pub const HEADER_BYTES: usize = 52;

pub const FLAG_SELECTION: u8 = 1;
pub const FLAG_TEXT: u8 = 2;
pub const FLAG_KEEP_FRET: u8 = 4;
pub const FLAG_AFTER: u8 = 8;
pub const FLAG_OPTIONS: u8 = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum EditCode {
    /// Fret, MIDI note or drum sound `a`. With `b` = 1 a drum sound the kit lacks is added to it
    /// (the drum kit view, #192), as the drum grid does.
    SetFret = 1,
    RemoveNote = 2,
    Undo = 3,
    Redo = 4,
    SetNoteValue = 5,
    Longer = 6,
    Shorter = 7,
    ToggleDot = 8,
    ToggleDoubleDot = 9,
    ToggleTuplet = 10,
    ToggleRest = 11,
    ToggleTie = 12,
    InsertBeat = 13,
    DeleteBeat = 14,
    ToggleNoteEffect = 15,
    ToggleBeatEffect = 16,
    /// Sets the dynamic of the beats (index `a`, ppp = 0 … fff = 7; `b` = 0), or makes each
    /// one step louder (`b` = 1) or softer (`b` = 2), stopping at fff and ppp.
    SetDynamic = 17,
    InsertBars = 18,
    DeleteBars = 19,
    AddStaffPosition = 20,
    MoveNote = 21,
    Paste = 22,
    ClearSelection = 23,
    Duplicate = 24,
    SectionMove = 25,
    SectionDelete = 26,
    SectionDuplicate = 27,
    /// Sets the syllable of lyric line `a` on the sung beat at the cursor (the text; none:
    /// only moves) and moves the cursor as `b` says (0 stays, 1 next sung beat, 2 previous).
    SetLyric = 28,
    /// Spreads the text over the sung beats from the cursor on, on lyric line `a`.
    PasteLyrics = 29,
    /// Moves the notes to the next higher (`b` = 0) or lower (`b` = 1) string, keeping their
    /// pitch (`transpose.rs`).
    ShiftString = 30,
    /// Transposes the notes by `a` semitones, up (`b` = 0) or down (`b` = 1)
    /// (`transpose.rs`).
    Transpose = 31,
    /// Moves the notes to the staff above (`b` = 0) or below (`b` = 1) of their track, the
    /// other hand of a grand staff (`staves.rs`, issue #142).
    MoveToStaff = 32,
    /// Writes the text above the beat at the cursor (the text; none: only moves) and moves the
    /// cursor as `b` says (0 stays, 1 next beat, 2 previous; `text.rs`, issue #138).
    SetText = 33,
}

impl EditCode {
    pub fn from_u8(code: u8) -> Option<EditCode> {
        use EditCode::*;
        const ALL: [EditCode; 33] = [
            SetFret,
            RemoveNote,
            Undo,
            Redo,
            SetNoteValue,
            Longer,
            Shorter,
            ToggleDot,
            ToggleDoubleDot,
            ToggleTuplet,
            ToggleRest,
            ToggleTie,
            InsertBeat,
            DeleteBeat,
            ToggleNoteEffect,
            ToggleBeatEffect,
            SetDynamic,
            InsertBars,
            DeleteBars,
            AddStaffPosition,
            MoveNote,
            Paste,
            ClearSelection,
            Duplicate,
            SectionMove,
            SectionDelete,
            SectionDuplicate,
            SetLyric,
            PasteLyrics,
            ShiftString,
            Transpose,
            MoveToStaff,
            SetText,
        ];
        usize::from(code)
            .checked_sub(1)
            .and_then(|index| ALL.get(index))
            .copied()
    }

    fn has_section(self) -> bool {
        matches!(
            self,
            EditCode::SectionMove | EditCode::SectionDelete | EditCode::SectionDuplicate
        )
    }
}

/// Where the cursor is: a position in one voice of one bar of one model staff.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CursorRef {
    pub staff: Id,
    pub bar: Id,
    pub voice: u8,
    /// `None`: the end slot, after the last beat of the voice in this bar (also an empty
    /// voice or bar). Typing there appends.
    pub beat: Option<Id>,
    /// Fretted: 0 = lowest string; 255 = none.
    pub string: u8,
}

/// A range of beats: from (bar, beat | bar start) to (bar, beat | bar end), inclusive, on a
/// set of staves, in a set of voices, optionally only some drum pieces.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Selection {
    pub start_bar: Id,
    pub start_beat: Option<Id>,
    pub end_bar: Id,
    pub end_beat: Option<Id>,
    pub staves: Vec<Id>,
    /// Bit `k`: voice `k`.
    pub voices: u8,
    /// Drum pieces (indices of the kit); `None`: all.
    pub pieces: Option<Vec<u16>>,
    /// Only these notes (by ID); `None`: every note of the selected beats. Beat commands work
    /// on the beats that hold one of them.
    pub notes: Option<Vec<Id>>,
    pub whole_bars: bool,
    /// `staves` are every staff of a range of tracks, chosen as whole tracks (copy all
    /// tracks, a selection in the track overview), hidden tracks included. A clip copied from
    /// it pastes track for track ([`Clip::whole_tracks`]).
    pub whole_tracks: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MoveTarget {
    pub bar: Id,
    /// `None`: the end slot of the voice.
    pub beat: Option<Id>,
    pub voice: u8,
    pub string: u8,
    pub fret: u8,
}

/// The tail of a section command: the section, and the bar a copy or a move goes in front
/// of (`None`: the end of the song).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SectionTail {
    pub section: Id,
    pub before: Option<Id>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EditCommand {
    pub code: EditCode,
    pub flags: u8,
    pub cursor: CursorRef,
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub selection: Option<Selection>,
    pub target: Option<MoveTarget>,
    pub section: Option<SectionTail>,
    /// Paste: what to paste and where (see [`PasteOptions`]).
    pub paste: Option<PasteOptions>,
    pub text: Option<String>,
}

impl EditCommand {
    /// A command with no arguments at a cursor.
    pub fn new(code: EditCode, cursor: CursorRef) -> EditCommand {
        EditCommand {
            code,
            flags: 0,
            cursor,
            a: 0,
            b: 0,
            c: 0,
            selection: None,
            target: None,
            section: None,
            paste: None,
            text: None,
        }
    }
}

/// Why a command did nothing (or not everything). The UI words these; the codes are part of
/// the update format.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Problem {
    NoteOutOfRange = 1,
    NotInKit = 2,
    Occupied = 3,
    ClipboardEmpty = 4,
    NothingSelected = 5,
    LastBar = 6,
    Incompatible = 7,
    Layered = 8,
    NoString = 9,
    RegionCrossesSection = 10,
    TooManyNotes = 11,
    /// A grid hit or a split that the rhythm can't be cut for.
    CannotSplit = 12,
    LastTrack = 13,
    /// Notes on removed strings were deleted (the detail is how many).
    NotesRemoved = 14,
    /// A chord was to be named from the notes of a beat that has none (or none on strings).
    NoNotes = 15,
    /// Lyrics were typed or pasted where no beat after the cursor has a struck note.
    NotSung = 16,
    /// The text to paste has no syllables.
    NoLyrics = 17,
    /// A pasted text was longer than the sung beats left (the detail is how many
    /// syllables were left over).
    LyricsCut = 18,
    /// A new meter region would meet a region the staff has already.
    RegionExists = 19,
    /// A new meter region would cross the edge of a section.
    RegionSection = 20,
    /// The cursor is in no meter region.
    NoRegion = 21,
    /// The bars of a region can't be filled up exactly with the signature (the rest can't
    /// be written as a time signature).
    RegionRemainder = 22,
    /// Inserting or deleting bars would cut a track's own meter in two.
    RegionInside = 23,
    /// A paste into another instrument left out notes that have no string on the target (the
    /// detail is how many).
    NotesDropped = 24,
    /// A paste into another instrument moved notes by octaves to bring them into the
    /// instrument's range (the detail is how many).
    NotesShifted = 25,
    /// A note can't move to the next string: there is none, or the fret would be out of
    /// range.
    NoStringThere = 26,
    /// Drum notes have no pitch to transpose or to move to another string.
    NoPitch = 27,
    /// Dividing a beat of the drum grid anew (or writing a triplet there) would put two hits on
    /// one cell.
    HitsCollide = 28,
    /// A track's staves can't be merged into one (issue #141): the detail is the bar (from
    /// 1) whose notes don't fit into four voices; empty when a staff has a meter of its own.
    CannotMerge = 29,
    /// Notes were to move to the staff above or below, and their track has none there
    /// (issue #142).
    NoOtherStaff = 30,
    /// Notes can't move to the other staff: the detail is the bar (from 1) where it has no
    /// beat at their time and no free voice; empty when a staff has a meter of its own.
    StaffHasNoRoom = 31,
    /// A track with notes can't change between drums and a melodic instrument (#523): drum
    /// notes are pieces of a kit, not pitches.
    DrumsLocked = 32,
    /// A text needs a beat to stand on, and there is none at the cursor (#138).
    NoBeat = 33,
    /// A paste from another program left out drum notes whose sound the kit doesn't have (the
    /// detail is how many).
    DrumsDropped = 34,
    /// A simile sign (#179) would have no bar, or no two, before it to repeat.
    SimileFirst = 35,
    /// A simile sign for two bars would need a bar after the last one.
    SimileLast = 36,
    /// Where a track has its own meter there are no simile signs.
    SimileRegion = 37,
    /// The pedal and fingers (#238) are for pianos and the like, not for guitars, basses
    /// and drums.
    KeyboardOnly = 38,
    /// A drum grid change was worked out from an older state of the song (#901): it is to be
    /// worked out again.
    SongChanged = 39,
}

/// What a command did.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Outcome {
    /// Where the cursor goes (`None`: the command doesn't say; the UI keeps its own).
    pub cursor: Option<CursorRef>,
    /// The selection after a paste, an undo or a redo.
    pub selection: Option<Selection>,
    /// What an undo or redo did, and where that is.
    pub replay: Option<(document::Replay, Place)>,
    /// A problem that stopped the command (nothing changed), or informational ones. The
    /// first is sent to the UI, with a detail for the message (a number or a name).
    pub problems: Vec<(Problem, String)>,
}

impl Outcome {
    fn at(cursor: CursorRef) -> Outcome {
        Outcome {
            cursor: Some(cursor),
            ..Outcome::default()
        }
    }

    fn stopped(problem: Problem, detail: impl Into<String>, cursor: CursorRef) -> Outcome {
        Outcome {
            cursor: Some(cursor),
            problems: vec![(problem, detail.into())],
            ..Outcome::default()
        }
    }
}

/// State the keyboard rules keep between commands.
#[derive(Clone, Debug, Default)]
pub struct EntryState {
    /// A note value chosen at an end slot, before the note is typed: (staff, bar, voice) and
    /// the duration the next beat there gets.
    pending: Option<(Id, Id, u8, model::Duration)>,
}

/// Performs one command on the document. `staff_order` lists the model staves in the order
/// the UI shows them (a paste goes from the cursor's staff to the following ones).
pub(crate) fn perform(
    doc: &mut Document,
    clip: &mut Option<Clip>,
    entry: &mut EntryState,
    staff_order: &[Id],
    command: &EditCommand,
) -> Result<Outcome, Error> {
    use EditCode::*;
    match command.code {
        Undo | Redo => entry::undo_redo(doc, command),
        SetFret | RemoveNote | SetNoteValue | Longer | Shorter | ToggleDot | ToggleDoubleDot
        | ToggleTuplet | ToggleRest | ToggleTie | InsertBeat | DeleteBeat | ToggleNoteEffect
        | ToggleBeatEffect | SetDynamic | InsertBars | DeleteBars | AddStaffPosition | MoveNote
        | ClearSelection => entry::perform(doc, entry, command),
        Paste => clipboard::paste(doc, clip, staff_order, command),
        SetLyric => doc.group(|doc| lyrics::set_lyric(doc, command)),
        SetText => doc.group(|doc| text::set_text(doc, command)),
        PasteLyrics => doc.group(|doc| lyrics::paste_lyrics(doc, command)),
        Duplicate | SectionMove | SectionDelete | SectionDuplicate => {
            arranger::perform(doc, command)
        }
        ShiftString | Transpose => doc.group(|doc| transpose::perform(doc, command)),
        MoveToStaff => doc.group(|doc| staves::perform(doc, command)),
    }
}

// ---- Binary form ---------------------------------------------------------------------------

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let taken = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(taken)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// An ID; all bytes 0xFF mean none.
    fn id(&mut self) -> Option<Option<Id>> {
        let (low, high, counter) = (self.u32()?, self.u32()?, self.u32()?);
        Some(
            (low != u32::MAX || high != u32::MAX || counter != u32::MAX).then_some(Id {
                origin: u64::from(low) | (u64::from(high) << 32),
                counter,
            }),
        )
    }

    /// An ID that has to be there.
    fn some_id(&mut self) -> Option<Id> {
        self.id()?
    }
}

fn put_id(out: &mut Vec<u8>, id: Option<Id>) {
    match id {
        Some(id) => {
            out.extend_from_slice(&(id.origin as u32).to_le_bytes());
            out.extend_from_slice(&((id.origin >> 32) as u32).to_le_bytes());
            out.extend_from_slice(&id.counter.to_le_bytes());
        }
        None => out.extend_from_slice(&[0xFF; 12]),
    }
}

/// The selection in its binary form (a part of commands and updates, and the argument of
/// `Engine::copy`).
pub fn encode_selection(selection: &Selection, out: &mut Vec<u8>) {
    let start = out.len();
    put_id(out, Some(selection.start_bar));
    put_id(out, selection.start_beat);
    put_id(out, Some(selection.end_bar));
    put_id(out, selection.end_beat);
    out.push(selection.voices);
    out.push(u8::from(selection.whole_bars) | (u8::from(selection.whole_tracks) << 1));
    out.extend_from_slice(&(selection.staves.len() as u16).to_le_bytes());
    let pieces = selection.pieces.as_deref().unwrap_or(&[]);
    out.extend_from_slice(&(pieces.len() as u16).to_le_bytes());
    let notes = selection.notes.as_deref().unwrap_or(&[]);
    out.extend_from_slice(&(notes.len() as u16).to_le_bytes());
    for &staff in &selection.staves {
        put_id(out, Some(staff));
    }
    for &piece in pieces {
        out.extend_from_slice(&piece.to_le_bytes());
    }
    for &note in notes {
        put_id(out, Some(note));
    }
    while !(out.len() - start).is_multiple_of(4) {
        out.push(0);
    }
}

fn read_selection(r: &mut Reader) -> Option<Selection> {
    let start = r.at;
    let start_bar = r.some_id()?;
    let start_beat = r.id()?;
    let end_bar = r.some_id()?;
    let end_beat = r.id()?;
    let voices = r.u8()?;
    let flags = r.u8()?;
    let staff_count = usize::from(r.u16()?);
    let piece_count = usize::from(r.u16()?);
    let note_count = usize::from(r.u16()?);
    let mut staves = Vec::with_capacity(staff_count);
    for _ in 0..staff_count {
        staves.push(r.some_id()?);
    }
    let mut pieces = Vec::with_capacity(piece_count);
    for _ in 0..piece_count {
        pieces.push(r.u16()?);
    }
    let mut notes = Vec::with_capacity(note_count);
    for _ in 0..note_count {
        notes.push(r.some_id()?);
    }
    while !(r.at - start).is_multiple_of(4) {
        r.u8()?;
    }
    Some(Selection {
        start_bar,
        start_beat,
        end_bar,
        end_beat,
        staves,
        voices,
        pieces: (piece_count > 0).then_some(pieces),
        notes: (note_count > 0).then_some(notes),
        whole_bars: flags & 1 != 0,
        whole_tracks: flags & 2 != 0,
    })
}

/// Decodes a selection that makes up the whole of `bytes`.
pub fn decode_selection(bytes: &[u8]) -> Option<Selection> {
    let mut r = Reader { bytes, at: 0 };
    let selection = read_selection(&mut r)?;
    (r.at == bytes.len()).then_some(selection)
}

/// Decodes an edit command of protocol version 2. `None` for anything that is not one.
pub fn decode_edit(bytes: &[u8]) -> Option<EditCommand> {
    if bytes.len() < HEADER_BYTES || bytes[0] != MARKER {
        return None;
    }
    let mut r = Reader { bytes, at: 1 };
    let code = EditCode::from_u8(r.u8()?)?;
    let flags = r.u8()?;
    if flags & !31 != 0 {
        return None;
    }
    let voice = r.u8()?;
    let string = r.u8()?;
    let (a, b, c) = (r.u8()?, r.u8()?, r.u8()?);
    let none = Id {
        origin: 0,
        counter: 0,
    };
    let staff = r.id()?.unwrap_or(none);
    let bar = r.id()?.unwrap_or(none);
    let beat = r.id()?;
    let tail = r.u32()? as usize;
    if r.u32()? != 0 || voice > 3 || bytes.len() != HEADER_BYTES + tail {
        return None;
    }
    let mut command = EditCommand {
        code,
        flags: flags & (FLAG_KEEP_FRET | FLAG_AFTER),
        cursor: CursorRef {
            staff,
            bar,
            voice,
            beat,
            string,
        },
        a,
        b,
        c,
        selection: None,
        target: None,
        section: None,
        paste: None,
        text: None,
    };
    if flags & FLAG_SELECTION != 0 {
        command.selection = Some(read_selection(&mut r)?);
    }
    if code == EditCode::MoveNote {
        let bar = r.some_id()?;
        let beat = r.id()?;
        let voice = r.u8()?;
        let string = r.u8()?;
        let fret = r.u8()?;
        r.u8()?;
        if voice > 3 {
            return None;
        }
        command.target = Some(MoveTarget {
            bar,
            beat,
            voice,
            string,
            fret,
        });
    }
    if code.has_section() {
        command.section = Some(SectionTail {
            section: r.some_id()?,
            before: r.id()?,
        });
    }
    if flags & FLAG_OPTIONS != 0 {
        command.paste = Some(PasteOptions::read(&mut r)?);
    }
    if flags & FLAG_TEXT != 0 {
        let rest = r.take(bytes.len() - r.at)?;
        command.text = Some(String::from_utf8(rest.to_vec()).ok()?);
    } else if r.at != bytes.len() {
        return None;
    }
    Some(command)
}

/// The command in its binary form (what the UI sends); used by tests and benchmarks.
pub fn encode_edit(command: &EditCommand) -> Vec<u8> {
    let mut tail = Vec::new();
    let mut flags = command.flags & (FLAG_KEEP_FRET | FLAG_AFTER);
    if let Some(selection) = &command.selection {
        flags |= FLAG_SELECTION;
        encode_selection(selection, &mut tail);
    }
    if let Some(target) = &command.target {
        put_id(&mut tail, Some(target.bar));
        put_id(&mut tail, target.beat);
        tail.extend_from_slice(&[target.voice, target.string, target.fret, 0]);
    }
    if let Some(section) = &command.section {
        put_id(&mut tail, Some(section.section));
        put_id(&mut tail, section.before);
    }
    if let Some(options) = &command.paste {
        flags |= FLAG_OPTIONS;
        options.encode(&mut tail);
    }
    if let Some(text) = &command.text {
        flags |= FLAG_TEXT;
        tail.extend_from_slice(text.as_bytes());
    }
    let mut out = Vec::with_capacity(HEADER_BYTES + tail.len());
    out.push(MARKER);
    out.push(command.code as u8);
    out.push(flags);
    out.push(command.cursor.voice);
    out.push(command.cursor.string);
    out.extend_from_slice(&[command.a, command.b, command.c]);
    put_id(&mut out, Some(command.cursor.staff));
    put_id(&mut out, Some(command.cursor.bar));
    put_id(&mut out, command.cursor.beat);
    out.extend_from_slice(&(tail.len() as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&tail);
    out
}
