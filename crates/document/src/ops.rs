// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Editing operations (plan §9, rule 5).
//!
//! An [`Op`] says what to change and names every object by ID. [`Document::apply`]
//! translates it into changes of the store; the read model follows through the store's
//! change events, the same way it does for changes from other replicas.
//!
//! **Undo** is built on the same mechanism. Performing an action returns the action that
//! takes it back, again by ID: "set the fret back to 5", "put this beat back in front of
//! that one". Undo performs those, so it is as fast as editing, only ever touches what this
//! replica changed itself, and leaves alone what others did in the meantime, even to the
//! same beat. Where the target of an undo no longer exists (someone deleted the bar), that
//! part of the undo is skipped. Loro's own undo manager is not used: it gets slower with
//! every step and with the size of the document (ADR 0003).
//!
//! The set covers what the editor needs: notes (pitch, effects, ties, moving), beats and
//! their properties (also the chord a beat shows; the chords themselves are staff entries), bars and their properties, sections, tempo, automation lanes, song
//! information, tracks and tunings. How each one merges with the same operation on another replica is listed
//! in ADR 0003: operations in voice lists are last-writer-wins per beat, map operations
//! last-writer-wins per key, and inserts are always both kept.
//!
//! Operations that create things give them fresh IDs ([`Document::created`] lists them);
//! the ones that delete things never delete a container, only the reference in an ordered
//! list, so an undo (or a bandmate's concurrent edit) finds everything where it was.
//!
//! Operations don't judge the music: a bar may end up too full or too empty (rule 4), and a
//! meter region may stop fitting its master bars. The model reports such things; the store
//! never refuses them, because a merge could produce them anyway.

mod bars;
mod beats;
mod info;
mod notes;
mod sections;
mod sound;
mod staves;
mod tempo;
mod tracks;

use loro::LoroMovableList;
use model::{AmpSpec, ChannelMix, InsertSpec, SoundSpec, StyleField, StyleValue};
use model::{AutomationTarget, CurveShape};
use model::{
    BarClef, Beat, BeatProperties, Chord, Clef, DrumLanes, Duration, Groove, Humanize, Id,
    Instrument, MasterBarProperties, MetaField, MeterRegion, Notation, Note, NoteEffects,
    NotePitch, Simile, Tempo,
};
use timing::TimeSignature;

use crate::codec::{self, SectionMark};
use crate::order::List;
use crate::patch::Patch;
use crate::schema;
use crate::{Document, Error};
use notes::check_note_count;

/// A point of an automation lane in an operation: where (a master bar by ID), what value and
/// which curve to the next point. `id` is the identity of a point that already exists.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointAt {
    pub id: Option<Id>,
    pub bar: Id,
    /// Whole notes from the start of the bar, not negative.
    pub offset: timing::Rational,
    pub value: f32,
    pub shape: CurveShape,
}

/// One voice of one bar of one staff. `bar` is a master bar ID, or a local bar ID inside a
/// meter region. The voice doesn't have to hold beats yet.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct VoiceRef {
    pub staff: Id,
    pub bar: Id,
    /// 0 to 3.
    pub voice: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BeatRef {
    pub voice: VoiceRef,
    pub beat: Id,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NoteRef {
    pub beat: BeatRef,
    pub note: Id,
}

/// The letter and name of a section.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SectionText {
    pub letter: String,
    pub name: String,
}

/// One property of a track.
#[derive(Clone, PartialEq, Debug)]
pub enum TrackProperty {
    Name(String),
    ShortName(String),
    Color([u8; 3]),
    Instrument(Instrument),
    /// The drum grid's lanes; `None` takes them back to the default.
    DrumLanes(Option<DrumLanes>),
    /// Which notation the track shows (issue #141).
    Notation(Notation),
    /// How much the track's player humanizes (#606).
    Humanize(Humanize),
}

/// A track to add: its staves start empty.
#[derive(Clone, PartialEq, Debug)]
pub struct NewTrack {
    pub name: String,
    pub short_name: String,
    pub color: [u8; 3],
    pub instrument: Instrument,
    pub staves: Vec<NewStaff>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NewStaff {
    /// MIDI pitch of each open string, lowest first.
    pub tuning: Vec<u8>,
    pub capo_fret: u8,
    /// The clef of every bar of the staff, also of bars that others insert later.
    pub clef: Clef,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Op {
    /// Changes what a note plays: another fret or string, pitch or drum piece.
    SetPitch {
        note: NoteRef,
        pitch: NotePitch,
    },
    /// Adds a note to a beat. Creates the note.
    AddNote {
        beat: BeatRef,
        pitch: NotePitch,
    },
    /// Removes a note from its beat; a beat without notes is a rest.
    RemoveNote {
        note: NoteRef,
    },
    SetDuration {
        beat: BeatRef,
        duration: Duration,
    },
    /// Inserts a rest in front of the beat `before`, or at the end of the voice. Creates the
    /// beat.
    InsertBeat {
        voice: VoiceRef,
        before: Option<Id>,
        duration: Duration,
    },
    DeleteBeat {
        beat: BeatRef,
    },
    /// Replaces the content of a voice (pasting over it). The beats and notes get new IDs:
    /// pasted content is a copy, never the same objects twice.
    SetVoice {
        voice: VoiceRef,
        beats: Vec<Beat>,
    },
    /// Inserts an empty bar for all tracks in front of the master bar `before`, or at the
    /// end. It takes over the key signature of the bar in front of it. Creates the master
    /// bar.
    InsertMasterBar {
        before: Option<Id>,
        time_signature: TimeSignature,
    },
    /// Removes a bar from all tracks. Its content stays in the store, so undo brings back
    /// everything, including what others wrote into the bar in the meantime.
    DeleteMasterBar {
        bar: Id,
    },
    /// Moves a bar, for all tracks, in front of the master bar `before`, or to the end.
    MoveMasterBar {
        bar: Id,
        before: Option<Id>,
    },
    SetTimeSignature {
        bar: Id,
        time_signature: TimeSignature,
    },
    /// Polymeter: gives a staff its own bars, one per entry of `time_signatures`, in place
    /// of the master bars `first_bar` to `last_bar`. Creates the region; its local bars are
    /// empty and appear in the read model with their IDs.
    AddMeterRegion {
        staff: Id,
        first_bar: Id,
        last_bar: Id,
        time_signatures: Vec<TimeSignature>,
    },
    /// Removes a meter region; the staff shows its master-grid bars again. The content of
    /// the local bars stays in the store for undo.
    RemoveMeterRegion {
        staff: Id,
        region: Id,
    },
    /// Replaces the effects of a note. (The pitch and the tie have their own operations.)
    SetNoteEffects {
        note: NoteRef,
        effects: NoteEffects,
    },
    SetTie {
        note: NoteRef,
        tied: bool,
    },
    /// Moves a note to another beat (of the same voice or another), or to another string
    /// within its own beat, and gives it `pitch` there. The note keeps its ID, so what is
    /// anchored to it (comments) follows. If the target beat has a note on that string,
    /// pitch or drum piece already, the operation fails with [`Error::Occupied`] and
    /// changes nothing.
    MoveNote {
        note: NoteRef,
        to: BeatRef,
        pitch: NotePitch,
    },
    /// Removes all notes of a beat: it becomes a rest.
    ClearNotes {
        beat: BeatRef,
    },
    /// Sets duration, grace, dynamic, stroke and marks of a beat at once.
    SetBeatProperties {
        beat: BeatRef,
        properties: BeatProperties,
    },
    /// Inserts beats in front of the beat `before`, or at the end of the voice. The beats
    /// and their notes get fresh IDs (like [`Op::SetVoice`]); the IDs are listed by
    /// [`Document::created`], all beats first, then all notes.
    InsertBeats {
        voice: VoiceRef,
        before: Option<Id>,
        beats: Vec<Beat>,
    },
    /// Sets everything about a master bar except its section.
    SetMasterBarProperties {
        bar: Id,
        properties: MasterBarProperties,
    },
    /// Inserts empty bars with these properties for all tracks in front of the master bar
    /// `before`, or at the end, in one write. The clefs come from the neighbouring bar.
    /// Creates the master bars ([`Document::created`] lists them in order).
    InsertMasterBars {
        before: Option<Id>,
        bars: Vec<MasterBarProperties>,
    },
    /// Sets or removes the section that starts at a master bar. An existing section keeps its
    /// ID.
    SetSection {
        bar: Id,
        section: Option<SectionText>,
    },
    /// Sets or removes the groove of the section that starts at a master bar. The bar must have
    /// a section ([`Error::NotFound`] otherwise), and the groove must be valid
    /// ([`model::Groove::is_valid`]).
    SetSectionGroove {
        bar: Id,
        groove: Option<Groove>,
    },
    /// Adds a tempo change at `offset` (whole notes from the start) of a master bar.
    /// Creates the change.
    AddTempoChange {
        bar: Id,
        offset: timing::Rational,
        tempo: Tempo,
    },
    SetTempoChange {
        change: Id,
        bar: Id,
        offset: timing::Rational,
        tempo: Tempo,
    },
    RemoveTempoChange {
        change: Id,
    },
    /// Adds the automation lane of `target` with these points (ADR 0008). Creates the lane,
    /// and the points that come without an ID. The target's track must exist
    /// ([`Error::NotFound`]), the target must not have a lane yet ([`Error::AlreadyExists`]),
    /// and the points must be valid (bar exists, value in range, offset not negative:
    /// [`Error::InvalidScore`]).
    AddAutomationLane {
        target: AutomationTarget,
        points: Vec<PointAt>,
    },
    /// Removes a lane with its points; undo puts it back as it was.
    RemoveAutomationLane {
        lane: Id,
    },
    /// Replaces the points of a lane. Points that keep their ID keep their identity; those
    /// without get a fresh one. Points of bars that are deleted at the moment stay with the
    /// lane, hidden, and come back with their bar. Last writer wins per lane.
    SetAutomationPoints {
        lane: Id,
        points: Vec<PointAt>,
    },
    /// Sets a field of the song information; an empty text removes it.
    SetMeta {
        field: MetaField,
        text: String,
    },
    /// Adds a track in front of the track `before`, or at the end. Creates the track and
    /// its staves ([`Document::created`]: the track, then the staves).
    AddTrack {
        before: Option<Id>,
        track: NewTrack,
    },
    /// Removes a track from the list of tracks. Its staves and notes stay in the store,
    /// invisible, so that undo (and what others wrote into it meanwhile) brings back
    /// everything.
    RemoveTrack {
        track: Id,
    },
    MoveTrack {
        track: Id,
        before: Option<Id>,
    },
    SetTrackProperty {
        track: Id,
        property: TrackProperty,
    },
    /// Adds an empty staff at the end of a track's staves (a grand staff's second staff,
    /// issue #141). Creates the staff.
    AddStaff {
        track: Id,
        staff: NewStaff,
    },
    /// Removes a staff from its track's list of staves. Like a removed track, its content
    /// stays in the store, invisible, and undo brings it back. A track keeps at least one
    /// staff.
    RemoveStaff {
        track: Id,
        staff: Id,
    },
    SetTuning {
        staff: Id,
        tuning: Vec<u8>,
    },
    SetCapo {
        staff: Id,
        fret: u8,
    },
    /// Gives every bar of a staff the clef `clef` (and the bars that others insert later):
    /// the track's instrument changed (#523). The bars of meter regions keep theirs.
    SetClef {
        staff: Id,
        clef: Clef,
    },
    /// Gives one bar of a staff, a master bar or one of a meter region, the clef `clef` (#177).
    SetBarClef {
        staff: Id,
        bar: Id,
        clef: BarClef,
    },
    /// Gives a bar of a staff a simile sign, or takes it away (#179). It counts only while the
    /// bar has no beats, see [`model::Score::simile`].
    SetSimile {
        staff: Id,
        bar: Id,
        simile: Option<Simile>,
    },
    /// Adds a chord to a staff's list. Creates the chord; the `id` of `chord` is ignored.
    AddChord {
        staff: Id,
        chord: Chord,
    },
    /// Replaces name, diagram and visibility of the chord `chord.id`. Beats that refer to it
    /// show the new one.
    SetChord {
        staff: Id,
        chord: Chord,
    },
    /// Removes a chord from a staff's list. Beats that still refer to it show nothing; undo
    /// brings the chord back with its ID.
    RemoveChord {
        staff: Id,
        chord: Id,
    },
    /// Sets a channel of the mixer: a track's, or the master's (`None`; only the volume
    /// counts). Written with [`Document::apply_untracked`].
    SetChannel {
        track: Option<Id>,
        mix: ChannelMix,
    },
    /// Sets a channel's volume, pan or both and leaves its mute and solo alone: what undo and
    /// redo of a fader do (#863, [`Document::record_levels`]). A channel that isn't in the
    /// mixer is left alone.
    SetLevels {
        track: Option<Id>,
        volume_db: Option<f32>,
        pan: Option<f32>,
    },
    /// Sets the plugin inserts of a channel, in processing order. Written with
    /// [`Document::apply_untracked`].
    SetChain {
        track: Option<Id>,
        inserts: Vec<InsertSpec>,
    },
    /// Sets settings of the routing (`model::Mixer::routing`) by their keys; `None` removes one.
    /// Written with [`Document::apply_untracked`].
    SetRouting {
        entries: Vec<(String, Option<String>)>,
    },
    /// Sets what a track plays on; `None` leaves it to the player. Written with
    /// [`Document::apply_untracked`].
    SetSound {
        track: Id,
        sound: Option<SoundSpec>,
    },
    /// Puts an insert into a channel's chain, in front of the insert `before` (or at the end).
    PutInsert {
        track: Option<Id>,
        insert: Box<InsertSpec>,
        before: Option<u64>,
    },
    RemoveInsert {
        track: Option<Id>,
        insert: u64,
    },
    /// Moves an insert within its chain, in front of the insert `before` (or to the end).
    MoveInsert {
        track: Option<Id>,
        insert: u64,
        before: Option<u64>,
    },
    SetBypass {
        track: Option<Id>,
        insert: u64,
        bypass: bool,
    },
    /// Sets the knobs of a built-in amp of a channel's chain (`None` is the master) and leaves
    /// the rest of the chain alone (#382). A chain without that amp is left alone.
    SetAmp {
        track: Option<Id>,
        insert: u64,
        settings: AmpSpec,
    },
    /// Sets knobs of a plugin, an insert or (`None`) the track's sound, that were turned in its
    /// own window (#923). The song has them only in the plugin's state, which the player tells;
    /// so this changes nothing here and is for the player to do ([`Document::take_set_knobs`]).
    /// Made by [`Document::record_knobs`].
    SetKnobs {
        track: Option<Id>,
        insert: Option<u64>,
        knobs: Vec<Knob>,
    },
    /// Sets a setting of the stylesheet; `None` takes it back to its default. The value
    /// must suit the field (`model::Stylesheet::set`).
    SetStyle {
        field: StyleField,
        value: Option<StyleValue>,
    },
}

/// A knob of a plugin, by the number and the name the plugin gives it, with the value it goes to
/// and the one it comes from.
#[derive(Clone, PartialEq, Debug)]
pub struct Knob {
    pub param: u32,
    pub name: String,
    pub from: f64,
    pub to: f64,
}

/// What undo and redo set in a running plugin: the parameter of an insert or (`None`) of the
/// track's sound, and its value.
#[derive(Clone, PartialEq, Debug)]
pub struct SetKnob {
    pub track: Option<Id>,
    pub insert: Option<u64>,
    /// The catalog key of the plugin: the track can have another sound by now.
    pub plugin: String,
    pub param: u32,
    pub value: f64,
}

impl Op {
    /// Whether this is a mixer setting, which [`Document::apply_untracked`] takes.
    pub fn is_mixer(&self) -> bool {
        matches!(
            self,
            Op::SetChannel { .. }
                | Op::SetChain { .. }
                | Op::SetRouting { .. }
                | Op::SetSound { .. }
                | Op::PutInsert { .. }
                | Op::RemoveInsert { .. }
                | Op::MoveInsert { .. }
                | Op::SetBypass { .. }
                | Op::SetAmp { .. }
                | Op::SetKnobs { .. }
        )
    }
}

/// Everything [`Document::perform`] can do: the public operations, and the actions that put
/// something back exactly as it was, with its IDs, which only undo and redo use.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Action {
    Op(Op),
    /// Puts a removed note back into its beat, at the position it had.
    PutNote {
        beat: BeatRef,
        note: Note,
        position: usize,
    },
    /// Puts a deleted beat back in front of the beat `before`, or at the end of the voice
    /// if that beat is gone.
    PutBeat {
        voice: VoiceRef,
        beat: Beat,
        before: Option<Id>,
    },
    /// Replaces the content of a voice with exactly these beats.
    PutVoice {
        voice: VoiceRef,
        beats: Vec<Beat>,
    },
    /// Puts a deleted master bar back, as it was stored (with its section mark), in front
    /// of the bar `before`, or at the end if that bar is gone.
    PutMasterBar {
        bar: Id,
        stored: Vec<u8>,
        before: Option<Id>,
    },
    /// Puts a removed chord back as it was.
    PutChord {
        staff: Id,
        chord: Chord,
    },
    /// Puts a removed meter region back.
    PutRegion {
        staff: Id,
        region: MeterRegion,
    },
    /// Puts cleared notes back into their beat, each at the position it had (ascending);
    /// notes that are there already are skipped.
    PutNotes {
        beat: BeatRef,
        notes: Vec<(usize, Note)>,
    },
    /// Takes a note out of the beat it was moved to and puts it back into the one it came
    /// from, with the pitch and the position it had. `note.beat` is where it is now.
    MoveNoteBack {
        note: NoteRef,
        to: BeatRef,
        pitch: NotePitch,
        position: usize,
    },
    /// Sets the section mark of a master bar exactly, with its ID, or removes it.
    PutSection {
        bar: Id,
        mark: Option<SectionMark>,
    },
    /// Puts a removed tempo change back as it was stored.
    PutTempo {
        change: Id,
        stored: Vec<u8>,
    },
    /// Sets a lane's stored value exactly (`None`: removes the lane). The inverse is the same
    /// action with the value it replaced.
    PutAutomation {
        lane: Id,
        stored: Option<Vec<u8>>,
    },
    /// Puts a removed track back into the list of tracks in front of the track `before`, or
    /// at the end if that track is gone. The track's own maps were never removed.
    PutTrack {
        track: Id,
        before: Option<Id>,
    },
    /// Puts a removed staff back into its track's list of staves, at `position` (or at the
    /// end if the list is shorter now).
    PutStaff {
        track: Id,
        staff: Id,
        position: usize,
    },
    /// Sets the clefs of a staff exactly: the one bars without an entry of their own and
    /// bars inserted later start from (`default`) and the clef of each listed bar. The
    /// inverse is the same action with what it replaced (#523).
    PutClefs {
        staff: Id,
        default: BarClef,
        bars: Vec<(Id, BarClef)>,
    },
    /// Sets the effects of a note, the properties of a beat or a master bar that differ between
    /// the two sides of the patch, and leaves the others as they are (#865).
    PatchNote {
        note: NoteRef,
        patch: Box<Patch<NoteEffects>>,
    },
    PatchBeat {
        beat: BeatRef,
        patch: Box<Patch<BeatProperties>>,
    },
    PatchMasterBar {
        bar: Id,
        patch: Box<Patch<MasterBarProperties>>,
    },
    /// Moves a bar or a track back to where it was: performs `back`, after which the list is in
    /// that `arrangement` again ([`crate::order`]).
    MoveBack {
        back: Op,
        arrangement: u32,
    },
    /// Several actions in one: each is performed, those whose target no longer exists are
    /// skipped, and the inverse is the several inverses in the opposite order.
    Several(Vec<Action>),
}

impl Document {
    /// Writes an action into the store, without committing, and returns the ID of the
    /// object it created (if any) and the action that takes it back.
    ///
    /// Everything that can fail is checked before the first write, so a failed action
    /// leaves nothing behind.
    pub(crate) fn perform(&mut self, action: Action) -> Result<(Option<Id>, Action), Error> {
        match action {
            Action::Op(op) => self.perform_op(op),
            Action::PutNote {
                beat: target,
                note,
                position,
            } => {
                let (list, index, mut beat) = self.find_beat(target)?;
                if beat.notes.iter().any(|known| known.id == note.id) {
                    return Err(Error::AlreadyExists("note", note.id));
                }
                check_note_count(beat.notes.len() + 1)?;
                let undo = Action::Op(Op::RemoveNote {
                    note: NoteRef {
                        beat: target,
                        note: note.id,
                    },
                });
                beat.notes.insert(position.min(beat.notes.len()), note);
                list.set(index, codec::encode_beat(&beat))?;
                Ok((None, undo))
            }
            Action::PutBeat {
                voice,
                beat,
                before,
            } => {
                self.check_voice(voice)?;
                let list = self.voice_list(voice);
                if schema::find_beat(&list, beat.id)?.is_some() {
                    return Err(Error::AlreadyExists("beat", beat.id));
                }
                let now = ids_in(&list, schema::beat_id_at)?;
                let index = self.place_in(List::Voice(voice), beat.id, &now, before);
                self.mark_voice(voice)?;
                list.insert(index, codec::encode_beat(&beat))?;
                let undo = Action::Op(Op::DeleteBeat {
                    beat: BeatRef {
                        voice,
                        beat: beat.id,
                    },
                });
                Ok((None, undo))
            }
            Action::PutVoice { voice, beats } => {
                self.check_voice(voice)?;
                for beat in &beats {
                    check_note_count(beat.notes.len())?;
                    crate::check_lyrics(&beat.lyrics)?;
                }
                let previous =
                    schema::read_voice(&self.store, voice.staff, voice.bar, voice.voice)?;
                let list = self.voice_list(voice);
                self.mark_voice(voice)?;
                list.clear()?;
                for beat in &beats {
                    list.push(codec::encode_beat(beat))?;
                }
                Ok((
                    None,
                    Action::PutVoice {
                        voice,
                        beats: previous,
                    },
                ))
            }
            Action::PutMasterBar {
                bar,
                stored,
                before,
            } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                if schema::find_master_bar(&list, bar)?.is_some() {
                    return Err(Error::AlreadyExists("master bar", bar));
                }
                let now = ids_in(&list, schema::master_bar_id_at)?;
                let index = self.place_in(List::MasterBars, bar, &now, before);
                list.insert(index, stored)?;
                Ok((None, Action::Op(Op::DeleteMasterBar { bar })))
            }
            Action::PutChord { staff, chord } => {
                let known = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .chords
                    .iter()
                    .any(|candidate| candidate.id == chord.id);
                if known {
                    return Err(Error::AlreadyExists("chord", chord.id));
                }
                crate::check_chord(&chord)?;
                self.staff_map(staff)
                    .insert(&schema::chord_key(chord.id), codec::encode_chord(&chord))?;
                let undo = Action::Op(Op::RemoveChord {
                    staff,
                    chord: chord.id,
                });
                Ok((None, undo))
            }
            Action::PutRegion { staff, region } => {
                let known = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .regions
                    .iter()
                    .any(|candidate| candidate.id == region.id);
                if known {
                    return Err(Error::AlreadyExists("meter region", region.id));
                }
                self.staff_map(staff).insert(
                    &schema::region_key(region.id),
                    codec::encode_region(&region),
                )?;
                let undo = Action::Op(Op::RemoveMeterRegion {
                    staff,
                    region: region.id,
                });
                Ok((None, undo))
            }
            Action::PutNotes {
                beat: target,
                notes,
            } => {
                let (list, index, mut beat) = self.find_beat(target)?;
                let mut put = Vec::new();
                for (position, note) in notes {
                    if beat.notes.iter().any(|known| known.id == note.id) {
                        continue;
                    }
                    put.push(note.id);
                    beat.notes.insert(position.min(beat.notes.len()), note);
                }
                check_note_count(beat.notes.len())?;
                if !put.is_empty() {
                    list.set(index, codec::encode_beat(&beat))?;
                }
                let undo = put
                    .into_iter()
                    .map(|note| {
                        Action::Op(Op::RemoveNote {
                            note: NoteRef { beat: target, note },
                        })
                    })
                    .collect();
                Ok((None, Action::Several(undo)))
            }
            Action::MoveNoteBack {
                note,
                to,
                pitch,
                position,
            } => self.move_note(note, to, pitch, Some(position)),
            Action::PutSection { bar, mark } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let stored = schema::stored_master_bar(&list, index)?;
                let (master, old) = codec::decode_master_bar(&stored)?;
                if old != mark {
                    list.set(index, codec::encode_master_bar(&master, mark.as_ref()))?;
                }
                Ok((None, Action::PutSection { bar, mark: old }))
            }
            Action::PutTempo { change, stored } => {
                if schema::stored_tempo(&self.store, change)?.is_some() {
                    return Err(Error::AlreadyExists("tempo change", change));
                }
                self.store
                    .get_map(schema::TEMPO)
                    .insert(&change.to_string(), stored)?;
                Ok((None, Action::Op(Op::RemoveTempoChange { change })))
            }
            Action::PutAutomation { lane, stored } => {
                let old = schema::stored_automation(&self.store, lane)?;
                let map = self.store.get_map(schema::AUTOMATION);
                match stored {
                    Some(bytes) => map.insert(&lane.to_string(), bytes)?,
                    None => {
                        if old.is_some() {
                            map.delete(&lane.to_string())?;
                        }
                    }
                }
                Ok((None, Action::PutAutomation { lane, stored: old }))
            }
            Action::PutTrack { track, before } => {
                let list = self.store.get_movable_list(schema::TRACKS);
                if schema::find_track(&list, track)?.is_some() {
                    return Err(Error::AlreadyExists("track", track));
                }
                let now = ids_in(&list, schema::track_id_at)?;
                let index = self.place_in(List::Tracks, track, &now, before);
                list.insert(index, codec::encode_id(track))?;
                Ok((None, Action::Op(Op::RemoveTrack { track })))
            }
            Action::PutStaff {
                track,
                staff,
                position,
            } => {
                let mut staves = self.staff_list(track)?;
                if staves.contains(&staff) {
                    return Err(Error::AlreadyExists("staff", staff));
                }
                staves.insert(position.min(staves.len()), staff);
                self.store
                    .get_map(schema::track_name(track))
                    .insert("staves", codec::encode_ids(&staves))?;
                Ok((None, Action::Op(Op::RemoveStaff { track, staff })))
            }
            Action::PutClefs {
                staff,
                default,
                bars,
            } => {
                self.staff(staff).ok_or(Error::NotFound("staff", staff))?;
                let map = self.staff_map(staff);
                let undo = Action::PutClefs {
                    staff,
                    default: schema::read_default_clef(&map)?,
                    bars: bars
                        .iter()
                        .map(|&(bar, _)| {
                            let stored = schema::read_bar_properties(&self.store, staff, bar)?;
                            Ok((bar, stored.clef))
                        })
                        .collect::<Result<_, Error>>()?,
                };
                map.insert(schema::CLEF_KEY, codec::encode_bar_properties(default))?;
                for (bar, clef) in bars {
                    let old = schema::read_bar_properties(&self.store, staff, bar)?;
                    let new = codec::BarProperties { clef, ..old };
                    map.insert(&schema::bar_key(bar), codec::encode_bar_properties(new))?;
                }
                Ok((None, undo))
            }
            Action::PatchNote { note, patch } => {
                let (list, index, mut beat) = self.find_beat(note.beat)?;
                let target = beat
                    .notes
                    .iter_mut()
                    .find(|candidate| candidate.id == note.note)
                    .ok_or(Error::NotFound("note", note.note))?;
                let patch = Box::new(patch.apply(&mut target.effects));
                list.set(index, codec::encode_beat(&beat))?;
                Ok((None, Action::PatchNote { note, patch }))
            }
            Action::PatchBeat {
                beat: target,
                patch,
            } => {
                let (list, index, mut beat) = self.find_beat(target)?;
                let mut properties = beat.properties();
                let patch = Box::new(patch.apply(&mut properties));
                beat.set_properties(properties);
                list.set(index, codec::encode_beat(&beat))?;
                Ok((
                    None,
                    Action::PatchBeat {
                        beat: target,
                        patch,
                    },
                ))
            }
            Action::PatchMasterBar { bar, patch } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let stored = schema::stored_master_bar(&list, index)?;
                let (mut master, section) = codec::decode_master_bar(&stored)?;
                let mut properties = master.properties();
                let patch = Box::new(patch.apply(&mut properties));
                master.set_properties(properties);
                list.set(index, codec::encode_master_bar(&master, section.as_ref()))?;
                Ok((None, Action::PatchMasterBar { bar, patch }))
            }
            Action::MoveBack { back, arrangement } => {
                let list = match back {
                    Op::MoveTrack { .. } => List::Tracks,
                    Op::MoveInsert { track, .. } => List::Chain(track),
                    _ => List::MasterBars,
                };
                let done = self.perform_op(back)?;
                self.orders.rearrange(list, Some(arrangement));
                Ok(done)
            }
            Action::Several(actions) => {
                let mut inverse = Vec::with_capacity(actions.len());
                for action in actions {
                    match self.perform(action) {
                        Ok((_, undo)) => inverse.push(undo),
                        // Somebody else's change got there first: nothing to do for it.
                        Err(Error::NotFound(..) | Error::AlreadyExists(..)) => {}
                        Err(error) => return Err(error),
                    }
                }
                inverse.reverse();
                Ok((None, Action::Several(inverse)))
            }
        }
    }

    fn perform_op(&mut self, op: Op) -> Result<(Option<Id>, Action), Error> {
        match op {
            op @ (Op::SetPitch { .. }
            | Op::AddNote { .. }
            | Op::RemoveNote { .. }
            | Op::SetDuration { .. }
            | Op::SetNoteEffects { .. }
            | Op::SetTie { .. }
            | Op::MoveNote { .. }
            | Op::ClearNotes { .. }) => self.perform_notes(op),
            op @ (Op::InsertBeat { .. }
            | Op::DeleteBeat { .. }
            | Op::SetVoice { .. }
            | Op::SetBeatProperties { .. }
            | Op::InsertBeats { .. }) => self.perform_beats(op),
            op @ (Op::InsertMasterBar { .. }
            | Op::InsertMasterBars { .. }
            | Op::DeleteMasterBar { .. }
            | Op::MoveMasterBar { .. }
            | Op::SetTimeSignature { .. }
            | Op::SetMasterBarProperties { .. }
            | Op::AddMeterRegion { .. }
            | Op::RemoveMeterRegion { .. }) => self.perform_bars(op),
            op @ (Op::SetSection { .. } | Op::SetSectionGroove { .. }) => self.perform_sections(op),
            op @ (Op::AddTempoChange { .. }
            | Op::SetTempoChange { .. }
            | Op::RemoveTempoChange { .. }
            | Op::AddAutomationLane { .. }
            | Op::RemoveAutomationLane { .. }
            | Op::SetAutomationPoints { .. }) => self.perform_tempo(op),
            op @ (Op::SetChannel { .. }
            | Op::SetLevels { .. }
            | Op::SetChain { .. }
            | Op::SetRouting { .. }
            | Op::SetSound { .. }
            | Op::PutInsert { .. }
            | Op::RemoveInsert { .. }
            | Op::MoveInsert { .. }
            | Op::SetBypass { .. }
            | Op::SetAmp { .. }
            | Op::SetKnobs { .. }) => self.perform_sound(op),
            op @ (Op::SetStyle { .. } | Op::SetMeta { .. }) => self.perform_info(op),
            op @ (Op::AddTrack { .. }
            | Op::RemoveTrack { .. }
            | Op::MoveTrack { .. }
            | Op::SetTrackProperty { .. }) => self.perform_tracks(op),
            op @ (Op::AddStaff { .. }
            | Op::RemoveStaff { .. }
            | Op::SetTuning { .. }
            | Op::SetCapo { .. }
            | Op::SetClef { .. }
            | Op::SetBarClef { .. }
            | Op::SetSimile { .. }
            | Op::AddChord { .. }
            | Op::SetChord { .. }
            | Op::RemoveChord { .. }) => self.perform_staves(op),
        }
    }

    /// Where something that was in a list goes back to, among what it has `now`: where it was,
    /// also if its neighbours went or came meanwhile; in front of `before` (or at the end) if
    /// that isn't known.
    pub(crate) fn place_in(&mut self, list: List, id: Id, now: &[Id], before: Option<Id>) -> usize {
        self.orders.note(list, now);
        let next = self.orders.next(list, id, now).unwrap_or(before);
        next.and_then(|next| now.iter().position(|n| *n == next))
            .unwrap_or(now.len())
    }

    /// A fresh ID, noted in the list of what the current operation created.
    fn new_id(&mut self) -> Id {
        let id = self.ids.next_id();
        self.last_created.push(id);
        id
    }
}

/// The IDs of what a list has, in order.
fn ids_in(
    list: &LoroMovableList,
    id_at: impl Fn(&LoroMovableList, usize) -> Result<Option<Id>, Error>,
) -> Result<Vec<Id>, Error> {
    (0..list.len())
        .filter_map(|index| id_at(list, index).transpose())
        .collect()
}
