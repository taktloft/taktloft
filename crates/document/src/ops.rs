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

use loro::{LoroMap, LoroMovableList};
use model::{
    AmpSpec, ChannelMix, InsertSpec, KeySignature, SoundSpec, StyleField, StyleValue, TripletFeel,
};
use model::{AutomationTarget, CurveShape};
use model::{
    Bar, Beat, BeatProperties, Chord, Clef, DrumLanes, Duration, Dynamic, Groove, Id, Instrument,
    LocalBar, MasterBar, MasterBarProperties, MetaField, MeterRegion, Notation, Note, NoteEffects,
    NotePitch, Tempo,
};
use timing::TimeSignature;

use crate::codec::{self, SectionMark};
use crate::{Document, Error};
use crate::{mixer, schema, style};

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
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
    /// Sets the plugin inserts of a channel, in processing order. Written with
    /// [`Document::apply_untracked`].
    SetChain {
        track: Option<Id>,
        inserts: Vec<InsertSpec>,
    },
    /// Sets what a track plays on; `None` leaves it to the player. Written with
    /// [`Document::apply_untracked`].
    SetSound {
        track: Id,
        sound: Option<SoundSpec>,
    },
    /// Sets the knobs of the `amp`-th built-in amp of a channel's chain (counting only the
    /// amps; `None` is the master). Unlike the other mixer settings this is an undo step
    /// (issue #382), and it changes only that amp's settings, whatever else happened to the
    /// chain since. A chain without that amp is left alone.
    SetAmp {
        track: Option<Id>,
        amp: u16,
        settings: AmpSpec,
    },
    /// Sets a setting of the stylesheet; `None` takes it back to its default. The value
    /// must suit the field (`model::Stylesheet::set`).
    SetStyle {
        field: StyleField,
        value: Option<StyleValue>,
    },
}

impl Op {
    /// Whether this is a mixer setting, which [`Document::apply_untracked`] takes.
    pub fn is_mixer(&self) -> bool {
        matches!(
            self,
            Op::SetChannel { .. } | Op::SetChain { .. } | Op::SetSound { .. }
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
    /// Several actions in one: each is performed, those whose target no longer exists are
    /// skipped, and the inverse is the several inverses in the opposite order.
    Several(Vec<Action>),
}

impl Document {
    /// The IDs of a track's staves as the store has them.
    fn staff_list(&self, track: Id) -> Result<Vec<Id>, Error> {
        if !self.score.tracks.iter().any(|t| t.id == track) {
            return Err(Error::NotFound("track", track));
        }
        Ok(schema::read_track_properties(&self.store, track)?.1)
    }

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
                let index = match before {
                    Some(before) => schema::find_beat(&list, before)?.map(|found| found.0),
                    None => None,
                };
                self.mark_voice(voice)?;
                list.insert(index.unwrap_or(list.len()), codec::encode_beat(&beat))?;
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
                let index = match before {
                    Some(before) => schema::find_master_bar(&list, before)?,
                    None => None,
                };
                list.insert(index.unwrap_or(list.len()), stored)?;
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
                let index = match before {
                    Some(before) => schema::find_track(&list, before)?,
                    None => None,
                };
                list.insert(index.unwrap_or(list.len()), codec::encode_id(track))?;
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
            Op::SetPitch { note, pitch } => {
                let (list, index, mut beat) = self.find_beat(note.beat)?;
                let target = beat
                    .notes
                    .iter_mut()
                    .find(|candidate| candidate.id == note.note)
                    .ok_or(Error::NotFound("note", note.note))?;
                let undo = Action::Op(Op::SetPitch {
                    note,
                    pitch: target.pitch,
                });
                target.pitch = pitch;
                list.set(index, codec::encode_beat(&beat))?;
                Ok((None, undo))
            }
            Op::AddNote {
                beat: target,
                pitch,
            } => {
                let (list, index, mut beat) = self.find_beat(target)?;
                check_note_count(beat.notes.len() + 1)?;
                let id = self.new_id();
                beat.notes.push(Note {
                    id,
                    pitch,
                    tied: false,
                    effects: NoteEffects::default(),
                });
                list.set(index, codec::encode_beat(&beat))?;
                let undo = Action::Op(Op::RemoveNote {
                    note: NoteRef {
                        beat: target,
                        note: id,
                    },
                });
                Ok((Some(id), undo))
            }
            Op::RemoveNote { note } => {
                let (list, index, mut beat) = self.find_beat(note.beat)?;
                let position = beat
                    .notes
                    .iter()
                    .position(|candidate| candidate.id == note.note)
                    .ok_or(Error::NotFound("note", note.note))?;
                let removed = beat.notes.remove(position);
                list.set(index, codec::encode_beat(&beat))?;
                let undo = Action::PutNote {
                    beat: note.beat,
                    note: removed,
                    position,
                };
                Ok((None, undo))
            }
            Op::SetDuration {
                beat: target,
                duration,
            } => {
                let (list, index, mut beat) = self.find_beat(target)?;
                let undo = Action::Op(Op::SetDuration {
                    beat: target,
                    duration: beat.duration,
                });
                beat.duration = duration;
                list.set(index, codec::encode_beat(&beat))?;
                Ok((None, undo))
            }
            Op::InsertBeat {
                voice,
                before,
                duration,
            } => {
                self.check_voice(voice)?;
                let list = self.voice_list(voice);
                let index = match before {
                    Some(before) => {
                        schema::find_beat(&list, before)?
                            .ok_or(Error::NotFound("beat", before))?
                            .0
                    }
                    None => list.len(),
                };
                let id = self.new_id();
                let rest = Beat {
                    id,
                    duration,
                    grace: None,
                    dynamic: Dynamic::default(),
                    stroke: None,
                    marks: Default::default(),
                    chord: None,
                    lyrics: Vec::new(),
                    notes: Vec::new(),
                };
                self.mark_voice(voice)?;
                list.insert(index, codec::encode_beat(&rest))?;
                let undo = Action::Op(Op::DeleteBeat {
                    beat: BeatRef { voice, beat: id },
                });
                Ok((Some(id), undo))
            }
            Op::DeleteBeat { beat } => {
                let (list, index, content) = self.find_beat(beat)?;
                let undo = Action::PutBeat {
                    voice: beat.voice,
                    beat: content,
                    before: schema::beat_id_at(&list, index + 1)?,
                };
                list.delete(index, 1)?;
                Ok((None, undo))
            }
            Op::SetVoice { voice, mut beats } => {
                // Not listed in `created`: a paste makes thousands of them.
                for beat in &mut beats {
                    beat.id = self.ids.next_id();
                    for note in &mut beat.notes {
                        note.id = self.ids.next_id();
                    }
                }
                self.perform(Action::PutVoice { voice, beats })
            }
            Op::InsertMasterBar {
                before,
                time_signature,
            } => {
                let bar = self.insert_master_bar(before, time_signature)?;
                Ok((Some(bar), Action::Op(Op::DeleteMasterBar { bar })))
            }
            Op::InsertMasterBars { before, bars } => {
                let ids = self.insert_master_bars(before, bars)?;
                let undo = ids
                    .iter()
                    .map(|&bar| Action::Op(Op::DeleteMasterBar { bar }))
                    .collect();
                Ok((ids.first().copied(), Action::Several(undo)))
            }
            Op::DeleteMasterBar { bar } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let undo = Action::PutMasterBar {
                    bar,
                    stored: schema::stored_master_bar(&list, index)?,
                    before: schema::master_bar_id_at(&list, index + 1)?,
                };
                list.delete(index, 1)?;
                Ok((None, undo))
            }
            Op::MoveMasterBar { bar, before } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let from = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let target = match before {
                    Some(before) => schema::find_master_bar(&list, before)?
                        .ok_or(Error::NotFound("master bar", before))?,
                    None => list.len(),
                };
                let undo = Action::Op(Op::MoveMasterBar {
                    bar,
                    before: schema::master_bar_id_at(&list, from + 1)?,
                });
                // `mov` takes the position the bar has afterwards; taking it out first shifts
                // everything behind it one to the left.
                let to = if from < target { target - 1 } else { target };
                if from != to {
                    list.mov(from, to)?;
                }
                Ok((None, undo))
            }
            Op::SetTimeSignature {
                bar,
                time_signature,
            } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                // The stored value keeps the section mark, which the read model holds
                // separately.
                let stored = schema::stored_master_bar(&list, index)?;
                let (mut master, section) = codec::decode_master_bar(&stored)?;
                let undo = Action::Op(Op::SetTimeSignature {
                    bar,
                    time_signature: master.time_signature,
                });
                master.time_signature = time_signature;
                list.set(index, codec::encode_master_bar(&master, section.as_ref()))?;
                Ok((None, undo))
            }
            Op::SetNoteEffects { note, effects } => {
                let (list, index, mut beat) = self.find_beat(note.beat)?;
                let target = beat
                    .notes
                    .iter_mut()
                    .find(|candidate| candidate.id == note.note)
                    .ok_or(Error::NotFound("note", note.note))?;
                let old = std::mem::replace(&mut target.effects, effects);
                list.set(index, codec::encode_beat(&beat))?;
                Ok((None, Action::Op(Op::SetNoteEffects { note, effects: old })))
            }
            Op::SetTie { note, tied } => {
                let (list, index, mut beat) = self.find_beat(note.beat)?;
                let target = beat
                    .notes
                    .iter_mut()
                    .find(|candidate| candidate.id == note.note)
                    .ok_or(Error::NotFound("note", note.note))?;
                let old = std::mem::replace(&mut target.tied, tied);
                list.set(index, codec::encode_beat(&beat))?;
                Ok((None, Action::Op(Op::SetTie { note, tied: old })))
            }
            Op::MoveNote { note, to, pitch } => self.move_note(note, to, pitch, None),
            Op::ClearNotes { beat: target } => {
                let (list, index, mut beat) = self.find_beat(target)?;
                let notes: Vec<(usize, Note)> = std::mem::take(&mut beat.notes)
                    .into_iter()
                    .enumerate()
                    .collect();
                if !notes.is_empty() {
                    list.set(index, codec::encode_beat(&beat))?;
                }
                Ok((
                    None,
                    Action::PutNotes {
                        beat: target,
                        notes,
                    },
                ))
            }
            Op::SetBeatProperties {
                beat: target,
                properties,
            } => {
                crate::check_lyrics(&properties.lyrics)?;
                let (list, index, mut beat) = self.find_beat(target)?;
                let old = beat.properties();
                beat.set_properties(properties);
                list.set(index, codec::encode_beat(&beat))?;
                Ok((
                    None,
                    Action::Op(Op::SetBeatProperties {
                        beat: target,
                        properties: old,
                    }),
                ))
            }
            Op::InsertBeats {
                voice,
                before,
                mut beats,
            } => {
                self.check_voice(voice)?;
                for beat in &beats {
                    check_note_count(beat.notes.len())?;
                    crate::check_lyrics(&beat.lyrics)?;
                }
                let list = self.voice_list(voice);
                let index = match before {
                    Some(before) => {
                        schema::find_beat(&list, before)?
                            .ok_or(Error::NotFound("beat", before))?
                            .0
                    }
                    None => list.len(),
                };
                for beat in &mut beats {
                    beat.id = self.new_id();
                }
                for beat in &mut beats {
                    for note in &mut beat.notes {
                        note.id = self.new_id();
                    }
                }
                self.mark_voice(voice)?;
                let mut undo = Vec::with_capacity(beats.len());
                for (offset, beat) in beats.iter().enumerate() {
                    list.insert(index + offset, codec::encode_beat(beat))?;
                    undo.push(Action::Op(Op::DeleteBeat {
                        beat: BeatRef {
                            voice,
                            beat: beat.id,
                        },
                    }));
                }
                undo.reverse();
                Ok((beats.first().map(|beat| beat.id), Action::Several(undo)))
            }
            Op::SetMasterBarProperties { bar, properties } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let stored = schema::stored_master_bar(&list, index)?;
                let (mut master, section) = codec::decode_master_bar(&stored)?;
                let old = master.properties();
                master.set_properties(properties);
                list.set(index, codec::encode_master_bar(&master, section.as_ref()))?;
                Ok((
                    None,
                    Action::Op(Op::SetMasterBarProperties {
                        bar,
                        properties: old,
                    }),
                ))
            }
            Op::SetSection { bar, section } => {
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let stored = schema::stored_master_bar(&list, index)?;
                let (master, old) = codec::decode_master_bar(&stored)?;
                let mark = match section {
                    Some(text) => Some(SectionMark {
                        id: match &old {
                            Some(old) => old.id,
                            None => self.new_id(),
                        },
                        letter: text.letter,
                        name: text.name,
                        // Renaming a section keeps its groove.
                        groove: old.as_ref().and_then(|old| old.groove),
                    }),
                    None => None,
                };
                list.set(index, codec::encode_master_bar(&master, mark.as_ref()))?;
                Ok((
                    mark.as_ref().map(|mark| mark.id),
                    Action::PutSection { bar, mark: old },
                ))
            }
            Op::SetSectionGroove { bar, groove } => {
                if groove.is_some_and(|g| !g.is_valid()) {
                    return Err(Error::InvalidScore(
                        "a groove swings between 50 and 75 percent and has an amount up to 100"
                            .into(),
                    ));
                }
                let list = self.store.get_movable_list(schema::MASTER_BARS);
                let index = schema::find_master_bar(&list, bar)?
                    .ok_or(Error::NotFound("master bar", bar))?;
                let stored = schema::stored_master_bar(&list, index)?;
                let (master, old) = codec::decode_master_bar(&stored)?;
                let Some(old) = old else {
                    return Err(Error::NotFound("section", bar));
                };
                let mark = SectionMark {
                    groove,
                    ..old.clone()
                };
                list.set(index, codec::encode_master_bar(&master, Some(&mark)))?;
                Ok((
                    None,
                    Action::PutSection {
                        bar,
                        mark: Some(old),
                    },
                ))
            }
            Op::AddTempoChange { bar, offset, tempo } => {
                if !self.bar_index.contains_key(&bar) {
                    return Err(Error::NotFound("master bar", bar));
                }
                let id = self.new_id();
                let change = tempo_change(id, offset, tempo);
                self.store
                    .get_map(schema::TEMPO)
                    .insert(&id.to_string(), codec::encode_tempo(&change, bar))?;
                Ok((Some(id), Action::Op(Op::RemoveTempoChange { change: id })))
            }
            Op::SetTempoChange {
                change,
                bar,
                offset,
                tempo,
            } => {
                let old = schema::stored_tempo(&self.store, change)?
                    .ok_or(Error::NotFound("tempo change", change))?;
                if !self.bar_index.contains_key(&bar) {
                    return Err(Error::NotFound("master bar", bar));
                }
                let stored = codec::decode_tempo(&old)?;
                let undo = Action::Op(Op::SetTempoChange {
                    change,
                    bar: stored.bar,
                    offset: stored.change.offset,
                    tempo: stored.change.tempo(),
                });
                let new = tempo_change(change, offset, tempo);
                self.store
                    .get_map(schema::TEMPO)
                    .insert(&change.to_string(), codec::encode_tempo(&new, bar))?;
                Ok((None, undo))
            }
            Op::RemoveTempoChange { change } => {
                let stored = schema::stored_tempo(&self.store, change)?
                    .ok_or(Error::NotFound("tempo change", change))?;
                self.store
                    .get_map(schema::TEMPO)
                    .delete(&change.to_string())?;
                Ok((None, Action::PutTempo { change, stored }))
            }
            Op::AddAutomationLane { target, points } => {
                if let Some(track) = target.track()
                    && !self.score.tracks.iter().any(|t| t.id == track)
                {
                    return Err(Error::NotFound("track", track));
                }
                if let Some(lane) = self.score.automation.iter().find(|l| l.target == target) {
                    return Err(Error::AlreadyExists("automation lane", lane.id));
                }
                let id = self.new_id();
                let points = self.stored_points(target, &points)?;
                let stored = codec::StoredLane { id, target, points };
                self.store
                    .get_map(schema::AUTOMATION)
                    .insert(&id.to_string(), codec::encode_automation(&stored))?;
                Ok((
                    Some(id),
                    Action::PutAutomation {
                        lane: id,
                        stored: None,
                    },
                ))
            }
            Op::RemoveAutomationLane { lane } => {
                let stored = schema::stored_automation(&self.store, lane)?
                    .ok_or(Error::NotFound("automation lane", lane))?;
                self.store
                    .get_map(schema::AUTOMATION)
                    .delete(&lane.to_string())?;
                Ok((
                    None,
                    Action::PutAutomation {
                        lane,
                        stored: Some(stored),
                    },
                ))
            }
            Op::SetAutomationPoints { lane, points } => {
                let old = schema::stored_automation(&self.store, lane)?
                    .ok_or(Error::NotFound("automation lane", lane))?;
                let mut stored = codec::decode_automation(&old)?;
                let mut points = self.stored_points(stored.target, &points)?;
                // What sits in a deleted bar stays, hidden.
                for hidden in &stored.points {
                    if !self.bar_index.contains_key(&hidden.bar)
                        && !points.iter().any(|p| p.id == hidden.id)
                    {
                        points.push(*hidden);
                    }
                }
                stored.points = points;
                self.store
                    .get_map(schema::AUTOMATION)
                    .insert(&lane.to_string(), codec::encode_automation(&stored))?;
                Ok((
                    None,
                    Action::PutAutomation {
                        lane,
                        stored: Some(old),
                    },
                ))
            }
            Op::SetChannel { track, mix } => {
                mixer::write_channel(&self.store, track, &mix)?;
                Ok((None, Action::Op(Op::SetChannel { track, mix })))
            }
            Op::SetChain { track, inserts } => {
                mixer::write_chain(&self.store, track, &inserts)?;
                Ok((None, Action::Op(Op::SetChain { track, inserts })))
            }
            Op::SetSound { track, sound } => {
                mixer::write_sound(&self.store, track, sound.as_ref())?;
                Ok((None, Action::Op(Op::SetSound { track, sound })))
            }
            Op::SetAmp {
                track,
                amp,
                settings,
            } => {
                let mut chain = mixer::read_chain(&self.store, track);
                let old = mixer::set_amp(&mut chain, usize::from(amp), settings.clone());
                let undo = match old {
                    Some(old) => {
                        mixer::write_chain(&self.store, track, &chain)?;
                        old
                    }
                    // No such amp (any more): nothing to change or to take back.
                    None => settings,
                };
                Ok((
                    None,
                    Action::Op(Op::SetAmp {
                        track,
                        amp,
                        settings: undo,
                    }),
                ))
            }
            Op::SetStyle { field, value } => {
                if let Some(value) = &value
                    && !model::Stylesheet::default().set(field, value.clone())
                {
                    return Err(Error::InvalidScore(format!(
                        "{value:?} is not a value for the stylesheet's {}",
                        field.key()
                    )));
                }
                let old = style::stored(&self.store, field);
                style::write_field(&self.store, field, value.as_ref())?;
                Ok((None, Action::Op(Op::SetStyle { field, value: old })))
            }
            Op::SetMeta { field, text } => {
                let map = self.store.get_map(schema::META);
                let key = schema::meta_key(field);
                let old = match map.get(key) {
                    Some(value) => schema::text_value(&value, "song information")?,
                    None => String::new(),
                };
                if text.is_empty() {
                    if map.get(key).is_some() {
                        map.delete(key)?;
                    }
                } else {
                    map.insert(key, text.as_str())?;
                }
                Ok((None, Action::Op(Op::SetMeta { field, text: old })))
            }
            Op::AddTrack { before, track } => {
                let list = self.store.get_movable_list(schema::TRACKS);
                let index = match before {
                    Some(before) => schema::find_track(&list, before)?
                        .ok_or(Error::NotFound("track", before))?,
                    None => list.len(),
                };
                let id = self.new_id();
                let staves: Vec<Id> = track.staves.iter().map(|_| self.new_id()).collect();
                let map = self.store.get_map(schema::track_name(id));
                map.insert("name", track.name.as_str())?;
                map.insert("short_name", track.short_name.as_str())?;
                map.insert("color", codec::encode_color(track.color))?;
                map.insert("instrument", codec::encode_instrument(&track.instrument))?;
                map.insert("staves", codec::encode_ids(&staves))?;
                for (staff, new) in staves.iter().zip(&track.staves) {
                    let map = self.staff_map(*staff);
                    map.insert("tuning", codec::encode_tuning(&new.tuning))?;
                    map.insert("capo", i64::from(new.capo_fret))?;
                    // One entry instead of one per bar: O(1), and bars that others insert
                    // at the same time get the clef as well.
                    map.insert(schema::CLEF_KEY, codec::encode_bar_properties(new.clef))?;
                }
                list.insert(index, codec::encode_id(id))?;
                Ok((Some(id), Action::Op(Op::RemoveTrack { track: id })))
            }
            Op::RemoveTrack { track } => {
                let list = self.store.get_movable_list(schema::TRACKS);
                let index =
                    schema::find_track(&list, track)?.ok_or(Error::NotFound("track", track))?;
                let undo = Action::PutTrack {
                    track,
                    before: schema::track_id_at(&list, index + 1)?,
                };
                list.delete(index, 1)?;
                Ok((None, undo))
            }
            Op::MoveTrack { track, before } => {
                let list = self.store.get_movable_list(schema::TRACKS);
                let from =
                    schema::find_track(&list, track)?.ok_or(Error::NotFound("track", track))?;
                let target = match before {
                    Some(before) => schema::find_track(&list, before)?
                        .ok_or(Error::NotFound("track", before))?,
                    None => list.len(),
                };
                let undo = Action::Op(Op::MoveTrack {
                    track,
                    before: schema::track_id_at(&list, from + 1)?,
                });
                let to = if from < target { target - 1 } else { target };
                if from != to {
                    list.mov(from, to)?;
                }
                Ok((None, undo))
            }
            Op::SetTrackProperty { track, property } => {
                if !self
                    .score
                    .tracks
                    .iter()
                    .any(|candidate| candidate.id == track)
                {
                    return Err(Error::NotFound("track", track));
                }
                let (old, _) = schema::read_track_properties(&self.store, track)?;
                let map = self.store.get_map(schema::track_name(track));
                let undo = match property {
                    TrackProperty::Name(name) => {
                        map.insert("name", name.as_str())?;
                        TrackProperty::Name(old.name)
                    }
                    TrackProperty::ShortName(name) => {
                        map.insert("short_name", name.as_str())?;
                        TrackProperty::ShortName(old.short_name)
                    }
                    TrackProperty::Color(color) => {
                        map.insert("color", codec::encode_color(color))?;
                        TrackProperty::Color(old.color)
                    }
                    TrackProperty::Instrument(instrument) => {
                        map.insert("instrument", codec::encode_instrument(&instrument))?;
                        TrackProperty::Instrument(old.instrument)
                    }
                    TrackProperty::Notation(notation) => {
                        if notation == Notation::default() {
                            if map.get(schema::NOTATION_KEY).is_some() {
                                map.delete(schema::NOTATION_KEY)?;
                            }
                        } else {
                            map.insert(schema::NOTATION_KEY, schema::encode_notation(notation))?;
                        }
                        TrackProperty::Notation(old.notation)
                    }
                    TrackProperty::DrumLanes(lanes) => {
                        match &lanes {
                            Some(lanes) => {
                                map.insert(
                                    schema::DRUM_LANES_KEY,
                                    codec::encode_drum_lanes(&lanes.lanes),
                                )?;
                                if !lanes.collapsed.is_empty() {
                                    map.insert(
                                        schema::DRUM_COLLAPSED_KEY,
                                        codec::encode_drum_groups(&lanes.collapsed),
                                    )?;
                                } else if map.get(schema::DRUM_COLLAPSED_KEY).is_some() {
                                    map.delete(schema::DRUM_COLLAPSED_KEY)?;
                                }
                            }
                            None => {
                                for key in [schema::DRUM_LANES_KEY, schema::DRUM_COLLAPSED_KEY] {
                                    if map.get(key).is_some() {
                                        map.delete(key)?;
                                    }
                                }
                            }
                        }
                        TrackProperty::DrumLanes(old.drum_lanes)
                    }
                };
                Ok((
                    None,
                    Action::Op(Op::SetTrackProperty {
                        track,
                        property: undo,
                    }),
                ))
            }
            Op::AddStaff { track, staff: new } => {
                let mut staves = self.staff_list(track)?;
                let id = self.new_id();
                let map = self.staff_map(id);
                map.insert("tuning", codec::encode_tuning(&new.tuning))?;
                map.insert("capo", i64::from(new.capo_fret))?;
                map.insert(schema::CLEF_KEY, codec::encode_bar_properties(new.clef))?;
                staves.push(id);
                self.store
                    .get_map(schema::track_name(track))
                    .insert("staves", codec::encode_ids(&staves))?;
                Ok((Some(id), Action::Op(Op::RemoveStaff { track, staff: id })))
            }
            Op::RemoveStaff { track, staff } => {
                let mut staves = self.staff_list(track)?;
                let position = staves
                    .iter()
                    .position(|&s| s == staff)
                    .ok_or(Error::NotFound("staff", staff))?;
                if staves.len() == 1 {
                    return Err(Error::LastStaff);
                }
                staves.remove(position);
                self.store
                    .get_map(schema::track_name(track))
                    .insert("staves", codec::encode_ids(&staves))?;
                Ok((
                    None,
                    Action::PutStaff {
                        track,
                        staff,
                        position,
                    },
                ))
            }
            Op::SetTuning { staff, tuning } => {
                let old = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .tuning
                    .clone();
                self.staff_map(staff)
                    .insert("tuning", codec::encode_tuning(&tuning))?;
                Ok((None, Action::Op(Op::SetTuning { staff, tuning: old })))
            }
            Op::SetCapo { staff, fret } => {
                let old = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .capo_fret;
                self.staff_map(staff).insert("capo", i64::from(fret))?;
                Ok((None, Action::Op(Op::SetCapo { staff, fret: old })))
            }
            Op::AddChord { staff, mut chord } => {
                self.staff(staff).ok_or(Error::NotFound("staff", staff))?;
                crate::check_chord(&chord)?;
                chord.id = self.new_id();
                self.staff_map(staff)
                    .insert(&schema::chord_key(chord.id), codec::encode_chord(&chord))?;
                let undo = Action::Op(Op::RemoveChord {
                    staff,
                    chord: chord.id,
                });
                Ok((Some(chord.id), undo))
            }
            Op::SetChord { staff, chord } => {
                let old = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .chords
                    .iter()
                    .find(|candidate| candidate.id == chord.id)
                    .ok_or(Error::NotFound("chord", chord.id))?
                    .clone();
                crate::check_chord(&chord)?;
                self.staff_map(staff)
                    .insert(&schema::chord_key(chord.id), codec::encode_chord(&chord))?;
                Ok((None, Action::Op(Op::SetChord { staff, chord: old })))
            }
            Op::RemoveChord { staff, chord } => {
                let removed = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .chords
                    .iter()
                    .find(|candidate| candidate.id == chord)
                    .ok_or(Error::NotFound("chord", chord))?
                    .clone();
                self.staff_map(staff).delete(&schema::chord_key(chord))?;
                Ok((
                    None,
                    Action::PutChord {
                        staff,
                        chord: removed,
                    },
                ))
            }
            Op::AddMeterRegion {
                staff,
                first_bar,
                last_bar,
                time_signatures,
            } => {
                let first_index = *self
                    .bar_index
                    .get(&first_bar)
                    .ok_or(Error::NotFound("master bar", first_bar))?;
                if !self.bar_index.contains_key(&last_bar) {
                    return Err(Error::NotFound("master bar", last_bar));
                }
                if time_signatures.len() > usize::from(u16::MAX) {
                    return Err(Error::InvalidScore(
                        "a meter region can't have more than 65,535 bars".to_string(),
                    ));
                }
                // The local bars start with the clef the staff has where the region begins.
                let clef = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .bars
                    .get(first_index)
                    .map(|bar| bar.clef)
                    .unwrap_or_default();
                let id = self.new_id();
                let bars = time_signatures
                    .into_iter()
                    .map(|time_signature| LocalBar {
                        id: self.new_id(),
                        time_signature,
                        bar: Bar {
                            clef,
                            voices: Vec::new(),
                        },
                    })
                    .collect();
                let region = MeterRegion {
                    id,
                    first_bar,
                    last_bar,
                    bars,
                };
                self.staff_map(staff)
                    .insert(&schema::region_key(id), codec::encode_region(&region))?;
                let undo = Action::Op(Op::RemoveMeterRegion { staff, region: id });
                Ok((Some(id), undo))
            }
            Op::RemoveMeterRegion { staff, region } => {
                let mut removed = self
                    .staff(staff)
                    .ok_or(Error::NotFound("staff", staff))?
                    .regions
                    .iter()
                    .find(|candidate| candidate.id == region)
                    .ok_or(Error::NotFound("meter region", region))?
                    .clone();
                // The notes of the local bars stay in their voice lists; only the region
                // itself has to be remembered.
                for local in &mut removed.bars {
                    local.bar.voices.clear();
                }
                self.staff_map(staff).delete(&schema::region_key(region))?;
                Ok((
                    None,
                    Action::PutRegion {
                        staff,
                        region: removed,
                    },
                ))
            }
        }
    }

    fn insert_master_bar(
        &mut self,
        before: Option<Id>,
        time_signature: TimeSignature,
    ) -> Result<Id, Error> {
        // The new bar takes over the key signature of the bar in front of it.
        let list = self.store.get_movable_list(schema::MASTER_BARS);
        let index = match before {
            Some(before) => schema::find_master_bar(&list, before)?
                .ok_or(Error::NotFound("master bar", before))?,
            None => list.len(),
        };
        let key_signature = if index > 0 {
            let stored = schema::stored_master_bar(&list, index - 1)?;
            codec::decode_master_bar(&stored)?.0.key_signature
        } else {
            KeySignature::default()
        };
        let properties = MasterBarProperties {
            time_signature,
            key_signature,
            repeat_start: false,
            repeat_end: None,
            alternate_endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel: TripletFeel::None,
            double_bar: false,
            free_time: false,
        };
        Ok(self.insert_master_bars(before, vec![properties])?[0])
    }

    /// Inserts master bars in front of `before` (or at the end), in order, with a clef
    /// entry for every staff. Returns their IDs.
    fn insert_master_bars(
        &mut self,
        before: Option<Id>,
        bars: Vec<MasterBarProperties>,
    ) -> Result<Vec<Id>, Error> {
        let list = self.store.get_movable_list(schema::MASTER_BARS);
        let index = match before {
            Some(before) => schema::find_master_bar(&list, before)?
                .ok_or(Error::NotFound("master bar", before))?,
            None => list.len(),
        };
        // Every staff gets bars with the clef of its neighbour: the bar in front of the new
        // ones, or the one behind them at the very beginning. Found through `before`,
        // because positions in the stored list aren't always positions in the read model.
        let neighbour = match before.and_then(|before| self.bar_index.get(&before).copied()) {
            Some(0) => Some(0),
            Some(next) => Some(next - 1),
            None => self.score.master_bars.len().checked_sub(1),
        };
        let clefs: Vec<(Id, Clef)> = self
            .score
            .tracks
            .iter()
            .flat_map(|track| track.staves.iter())
            .map(|staff| {
                let clef = neighbour
                    .and_then(|index| staff.bars.get(index))
                    .map(|bar| bar.clef)
                    .unwrap_or_default();
                (staff.id, clef)
            })
            .collect();
        let mut ids = Vec::with_capacity(bars.len());
        for (offset, properties) in bars.into_iter().enumerate() {
            let id = self.new_id();
            ids.push(id);
            for &(staff, clef) in &clefs {
                self.staff_map(staff)
                    .insert(&schema::bar_key(id), codec::encode_bar_properties(clef))?;
            }
            let master = MasterBar::with_properties(id, properties);
            list.insert(index + offset, codec::encode_master_bar(&master, None))?;
        }
        Ok(ids)
    }

    /// Moves a note to another beat, or to another string within its beat (`to` is the beat
    /// it is in then). `position` is where it goes in the target beat (the end if `None`).
    fn move_note(
        &mut self,
        note: NoteRef,
        to: BeatRef,
        pitch: NotePitch,
        position: Option<usize>,
    ) -> Result<(Option<Id>, Action), Error> {
        let (source_list, source_index, mut source) = self.find_beat(note.beat)?;
        let old_position = source
            .notes
            .iter()
            .position(|candidate| candidate.id == note.note)
            .ok_or(Error::NotFound("note", note.note))?;
        let old_pitch = source.notes[old_position].pitch;
        let undo = |position| Action::MoveNoteBack {
            note: NoteRef {
                beat: to,
                note: note.note,
            },
            to: note.beat,
            pitch: old_pitch,
            position,
        };
        if note.beat == to {
            if source
                .notes
                .iter()
                .any(|other| other.id != note.note && same_place(other.pitch, pitch))
            {
                return Err(Error::Occupied);
            }
            let mut moved = source.notes.remove(old_position);
            moved.pitch = pitch;
            let target = position.unwrap_or(old_position).min(source.notes.len());
            source.notes.insert(target, moved);
            source_list.set(source_index, codec::encode_beat(&source))?;
            return Ok((None, undo(old_position)));
        }
        let (target_list, target_index, mut target) = self.find_beat(to)?;
        if target
            .notes
            .iter()
            .any(|other| same_place(other.pitch, pitch))
        {
            return Err(Error::Occupied);
        }
        check_note_count(target.notes.len() + 1)?;
        let mut moved = source.notes.remove(old_position);
        moved.pitch = pitch;
        let at = position
            .unwrap_or(target.notes.len())
            .min(target.notes.len());
        target.notes.insert(at, moved);
        source_list.set(source_index, codec::encode_beat(&source))?;
        target_list.set(target_index, codec::encode_beat(&target))?;
        Ok((None, undo(old_position)))
    }

    /// A fresh ID, noted in the list of what the current operation created.
    fn new_id(&mut self) -> Id {
        let id = self.ids.next_id();
        self.last_created.push(id);
        id
    }

    /// Checks the points of an automation operation and turns them into stored ones: IDs for
    /// the new ones, ordered by position.
    fn stored_points(
        &mut self,
        target: AutomationTarget,
        points: &[PointAt],
    ) -> Result<Vec<codec::StoredPoint>, Error> {
        let mut out: Vec<codec::StoredPoint> = Vec::with_capacity(points.len());
        for point in points {
            if !self.bar_index.contains_key(&point.bar) {
                return Err(Error::NotFound("master bar", point.bar));
            }
            if !target.accepts(point.value) {
                return Err(Error::InvalidScore(format!(
                    "{} is not a value of this automation lane",
                    point.value
                )));
            }
            if point.offset < timing::Rational::ZERO {
                return Err(Error::InvalidScore(
                    "an automation point can't be before its bar".to_string(),
                ));
            }
            if let Some(id) = point.id
                && out.iter().any(|p| p.id == id)
            {
                return Err(Error::InvalidScore(
                    "two automation points have the same ID".to_string(),
                ));
            }
            let id = match point.id {
                Some(id) => id,
                None => self.new_id(),
            };
            out.push(codec::StoredPoint {
                id,
                bar: point.bar,
                offset: point.offset,
                value: point.value,
                shape: point.shape,
            });
        }
        out.sort_by_key(|p| (self.bar_index[&p.bar], p.offset, p.id));
        Ok(out)
    }

    /// The staff and the bar must exist; the voice number must be valid.
    fn check_voice(&self, voice: VoiceRef) -> Result<(), Error> {
        if voice.voice >= schema::VOICES_PER_BAR {
            return Err(Error::InvalidVoice(voice.voice));
        }
        let staff = self
            .staff(voice.staff)
            .ok_or(Error::NotFound("staff", voice.staff))?;
        let is_master_bar = self.bar_index.contains_key(&voice.bar);
        let is_local_bar = staff
            .regions
            .iter()
            .flat_map(|region| region.bars.iter())
            .any(|local| local.id == voice.bar);
        if is_master_bar || is_local_bar {
            Ok(())
        } else {
            Err(Error::NotFound("bar", voice.bar))
        }
    }

    fn staff_map(&self, staff: Id) -> LoroMap {
        self.store.get_map(schema::staff_name(staff))
    }

    fn voice_list(&self, voice: VoiceRef) -> LoroMovableList {
        self.store
            .get_movable_list(schema::voice_name(voice.staff, voice.bar, voice.voice))
    }

    /// Notes in the staff's map that this voice has a list, so that reading the staff finds
    /// it. Every replica writes the same value, so doing it twice at once is harmless.
    ///
    /// The marker is never removed, also not by undoing the operation that wrote it:
    /// somebody else may have put beats into the same voice in the meantime, and without
    /// the marker they would be invisible.
    fn mark_voice(&self, voice: VoiceRef) -> Result<(), Error> {
        let map = self.staff_map(voice.staff);
        let key = schema::voice_key(voice.bar, voice.voice);
        if map.get(&key).is_none() {
            map.insert(&key, true)?;
        }
        Ok(())
    }

    /// The voice list a beat is in, its position there and its content.
    fn find_beat(&self, beat: BeatRef) -> Result<(LoroMovableList, usize, Beat), Error> {
        self.check_voice(beat.voice)?;
        let list = self.voice_list(beat.voice);
        let (index, content) =
            schema::find_beat(&list, beat.beat)?.ok_or(Error::NotFound("beat", beat.beat))?;
        Ok((list, index, content))
    }
}

/// Two pitches that can't sound in one beat: the same string, the same MIDI note, the same
/// drum piece.
fn same_place(a: NotePitch, b: NotePitch) -> bool {
    match (a, b) {
        (NotePitch::Fretted { string: a, .. }, NotePitch::Fretted { string: b, .. }) => a == b,
        (NotePitch::Pitched { midi: a }, NotePitch::Pitched { midi: b }) => a == b,
        (NotePitch::Drum { piece: a }, NotePitch::Drum { piece: b }) => a == b,
        _ => false,
    }
}

fn tempo_change(id: Id, offset: timing::Rational, tempo: Tempo) -> model::TempoChange {
    model::TempoChange {
        id,
        bar: 0,
        offset,
        quarters_per_minute: tempo.quarters_per_minute,
        beats_per_minute: tempo.beats_per_minute,
        beat_unit: tempo.beat_unit,
        ramp_to_next: tempo.ramp_to_next,
        text: tempo.text,
    }
}

/// The codec stores the number of notes of a beat in one byte.
fn check_note_count(count: usize) -> Result<(), Error> {
    if count > 255 {
        Err(Error::InvalidScore(
            "a beat can't have more than 255 notes".to_string(),
        ))
    } else {
        Ok(())
    }
}
