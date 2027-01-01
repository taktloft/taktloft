// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undo steps: what they are called, and what taking one back (or making it again) touched,
//! so that the app can go there (#863).

use model::{Beat, Id};

use crate::codec::{self, StoredLane};
use crate::footprint::Footprint;
use crate::ops::{Action, BeatRef, Op, TrackProperty, VoiceRef};

/// What an undo step changed, for its name. A step of several operations is called after the
/// weightiest of them, so the order matters: typing a note at the end of a bar inserts a beat
/// and adds a note, and is called after the note.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum StepKind {
    BeatProperties,
    Duration,
    InsertBeats,
    NoteEffects,
    Tie,
    Pitch,
    MoveNote,
    RemoveNotes,
    DeleteBeats,
    AddNotes,
    Chord,
    Simile,
    Clef,
    Tempo,
    Automation,
    Pan,
    Volume,
    Strip,
    InputGain,
    Polarity,
    Send,
    Output,
    Bypass,
    Amp,
    Knobs,
    MoveInsert,
    Inserts,
    Bus,
    Sound,
    SongInfo,
    Style,
    Groove,
    Section,
    BarProperties,
    TimeSignature,
    Meter,
    MoveBars,
    InsertBars,
    DeleteBars,
    Capo,
    Tuning,
    DrumLanes,
    TrackProperty,
    Staves,
    Instrument,
    MoveTrack,
    AddTrack,
    RemoveTrack,
}

impl StepKind {
    pub const ALL: [StepKind; 48] = [
        StepKind::BeatProperties,
        StepKind::Duration,
        StepKind::InsertBeats,
        StepKind::NoteEffects,
        StepKind::Tie,
        StepKind::Pitch,
        StepKind::MoveNote,
        StepKind::RemoveNotes,
        StepKind::DeleteBeats,
        StepKind::AddNotes,
        StepKind::Chord,
        StepKind::Simile,
        StepKind::Clef,
        StepKind::Tempo,
        StepKind::Automation,
        StepKind::Pan,
        StepKind::Volume,
        StepKind::Strip,
        StepKind::InputGain,
        StepKind::Polarity,
        StepKind::Send,
        StepKind::Output,
        StepKind::Bypass,
        StepKind::Amp,
        StepKind::Knobs,
        StepKind::MoveInsert,
        StepKind::Inserts,
        StepKind::Bus,
        StepKind::Sound,
        StepKind::SongInfo,
        StepKind::Style,
        StepKind::Groove,
        StepKind::Section,
        StepKind::BarProperties,
        StepKind::TimeSignature,
        StepKind::Meter,
        StepKind::MoveBars,
        StepKind::InsertBars,
        StepKind::DeleteBars,
        StepKind::Capo,
        StepKind::Tuning,
        StepKind::DrumLanes,
        StepKind::TrackProperty,
        StepKind::Staves,
        StepKind::Instrument,
        StepKind::MoveTrack,
        StepKind::AddTrack,
        StepKind::RemoveTrack,
    ];

    /// The name the UI knows the kind by.
    pub fn name(self) -> &'static str {
        match self {
            StepKind::BeatProperties => "beatProperties",
            StepKind::Duration => "duration",
            StepKind::InsertBeats => "insertBeats",
            StepKind::NoteEffects => "noteEffects",
            StepKind::Tie => "tie",
            StepKind::Pitch => "pitch",
            StepKind::MoveNote => "moveNote",
            StepKind::RemoveNotes => "removeNotes",
            StepKind::DeleteBeats => "deleteBeats",
            StepKind::AddNotes => "addNotes",
            StepKind::Chord => "chord",
            StepKind::Simile => "simile",
            StepKind::Clef => "clef",
            StepKind::Tempo => "tempo",
            StepKind::Automation => "automation",
            StepKind::Pan => "pan",
            StepKind::Volume => "volume",
            StepKind::Strip => "strip",
            StepKind::InputGain => "inputGain",
            StepKind::Polarity => "polarity",
            StepKind::Send => "send",
            StepKind::Output => "output",
            StepKind::Bypass => "bypass",
            StepKind::Amp => "amp",
            StepKind::Knobs => "knobs",
            StepKind::MoveInsert => "moveInsert",
            StepKind::Inserts => "inserts",
            StepKind::Bus => "bus",
            StepKind::Sound => "sound",
            StepKind::SongInfo => "songInfo",
            StepKind::Style => "style",
            StepKind::Groove => "groove",
            StepKind::Section => "section",
            StepKind::BarProperties => "barProperties",
            StepKind::TimeSignature => "timeSignature",
            StepKind::Meter => "meter",
            StepKind::MoveBars => "moveBars",
            StepKind::InsertBars => "insertBars",
            StepKind::DeleteBars => "deleteBars",
            StepKind::Capo => "capo",
            StepKind::Tuning => "tuning",
            StepKind::DrumLanes => "drumLanes",
            StepKind::TrackProperty => "trackProperty",
            StepKind::Staves => "staves",
            StepKind::Instrument => "instrument",
            StepKind::MoveTrack => "moveTrack",
            StepKind::AddTrack => "addTrack",
            StepKind::RemoveTrack => "removeTrack",
        }
    }

    pub(crate) fn of(op: &Op) -> StepKind {
        match op {
            Op::SetPitch { .. } => StepKind::Pitch,
            // Pasting over a voice, too.
            Op::AddNote { .. } | Op::SetVoice { .. } => StepKind::AddNotes,
            Op::RemoveNote { .. } | Op::ClearNotes { .. } => StepKind::RemoveNotes,
            Op::SetDuration { .. } => StepKind::Duration,
            Op::InsertBeats { beats, .. } if beats.iter().any(|b| !b.notes.is_empty()) => {
                StepKind::AddNotes
            }
            Op::InsertBeat { .. } | Op::InsertBeats { .. } => StepKind::InsertBeats,
            Op::DeleteBeat { .. } => StepKind::DeleteBeats,
            Op::InsertMasterBar { .. } | Op::InsertMasterBars { .. } => StepKind::InsertBars,
            Op::DeleteMasterBar { .. } => StepKind::DeleteBars,
            Op::MoveMasterBar { .. } => StepKind::MoveBars,
            Op::SetTimeSignature { .. } => StepKind::TimeSignature,
            Op::AddMeterRegion { .. } | Op::RemoveMeterRegion { .. } => StepKind::Meter,
            Op::SetNoteEffects { .. } => StepKind::NoteEffects,
            Op::SetTie { .. } => StepKind::Tie,
            Op::MoveNote { .. } => StepKind::MoveNote,
            Op::SetBeatProperties { .. } => StepKind::BeatProperties,
            Op::SetMasterBarProperties { .. } => StepKind::BarProperties,
            Op::SetSection { .. } => StepKind::Section,
            Op::SetSectionGroove { .. } => StepKind::Groove,
            Op::AddTempoChange { .. }
            | Op::SetTempoChange { .. }
            | Op::RemoveTempoChange { .. } => StepKind::Tempo,
            Op::AddAutomationLane { .. }
            | Op::RemoveAutomationLane { .. }
            | Op::SetAutomationPoints { .. } => StepKind::Automation,
            Op::SetMeta { .. } => StepKind::SongInfo,
            Op::AddTrack { .. } => StepKind::AddTrack,
            Op::RemoveTrack { .. } => StepKind::RemoveTrack,
            Op::MoveTrack { .. } => StepKind::MoveTrack,
            Op::SetTrackProperty { property, .. } => match property {
                TrackProperty::Instrument(_) => StepKind::Instrument,
                TrackProperty::DrumLanes(_) => StepKind::DrumLanes,
                _ => StepKind::TrackProperty,
            },
            Op::AddStaff { .. } | Op::RemoveStaff { .. } => StepKind::Staves,
            Op::SetTuning { .. } => StepKind::Tuning,
            Op::SetCapo { .. } => StepKind::Capo,
            Op::SetClef { .. } | Op::SetBarClef { .. } => StepKind::Clef,
            Op::SetSimile { .. } => StepKind::Simile,
            Op::AddChord { .. } | Op::SetChord { .. } | Op::RemoveChord { .. } => StepKind::Chord,
            Op::SetChannel { .. } => StepKind::Volume,
            Op::SetLevels { volume_db, .. } if volume_db.is_none() => StepKind::Pan,
            Op::SetLevels { .. } => StepKind::Volume,
            Op::SetChain { .. } | Op::PutInsert { .. } | Op::RemoveInsert { .. } => {
                StepKind::Inserts
            }
            Op::MoveInsert { .. } => StepKind::MoveInsert,
            Op::SetBypass { .. } => StepKind::Bypass,
            Op::SetRouting { entries } => crate::mixsteps::kind_of(entries),
            Op::SetSound { .. } => StepKind::Sound,
            Op::SetAmp { .. } => StepKind::Amp,
            Op::SetKnobs { .. } => StepKind::Knobs,
            Op::SetStyle { .. } => StepKind::Style,
        }
    }
}

/// One operation or group, as undo and redo take it.
#[derive(Debug)]
pub(crate) struct Step {
    /// Its number; it keeps it when it is undone and made again.
    pub id: u64,
    pub kind: StepKind,
    /// What to perform, in this order.
    pub actions: Vec<Action>,
    /// What it changed and relies on.
    pub footprint: Footprint,
    /// The step whose undo or redo last took this one along (or that one itself).
    pub with: Option<u64>,
}

/// What an undo or redo did, for the app to go there and say it.
#[derive(Clone, PartialEq, Debug)]
pub struct Replay {
    /// The step's number ([`crate::Document::latest_step`] after it was made).
    pub step: u64,
    /// Taken back (undo) or made again (redo).
    pub undone: bool,
    pub kind: StepKind,
    /// The value before and after, where the step is one value: a volume in dB, a pan (-1 to
    /// 1), a fret, a capo.
    pub values: Option<(f64, f64)>,
    pub touched: Touched,
    /// How many other steps went with it.
    pub also: usize,
}

/// The objects an undo or redo changed, by ID. Some can be gone now: a note that the undo
/// took away is here with the beat it was in.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Touched {
    pub notes: Vec<(BeatRef, Id)>,
    pub beats: Vec<BeatRef>,
    /// Voices where only the place is known: a beat went away, in front of the beat named.
    pub voices: Vec<(VoiceRef, Option<Id>)>,
    /// Voices that were replaced as a whole, with what they had before.
    pub replaced: Vec<(VoiceRef, Vec<Beat>)>,
    /// Bars, with the staff if it is about one staff.
    pub bars: Vec<(Option<Id>, Id)>,
    /// Bars that only name a place: bars came or went in front of them.
    pub next_bars: Vec<Id>,
    /// Automation lanes, as they were and as they are.
    pub lanes: Vec<StoredLane>,
    pub staves: Vec<Id>,
    pub tracks: Vec<Id>,
    /// The master's channel.
    pub master: bool,
    /// Inserts that came, went, moved or were changed.
    pub inserts: Vec<u64>,
    /// Buses (the player's numbers) that an insert came to.
    pub buses: Vec<usize>,
    /// The names of the plugin's knobs that were set.
    pub knobs: Vec<String>,
    /// The strips whose routing changed, as `model::Mixer::routing` names them.
    pub routed: Vec<String>,
}

impl Touched {
    pub(crate) fn append(&mut self, other: Touched) {
        self.notes.extend(other.notes);
        self.beats.extend(other.beats);
        self.voices.extend(other.voices);
        self.replaced.extend(other.replaced);
        self.bars.extend(other.bars);
        self.next_bars.extend(other.next_bars);
        self.lanes.extend(other.lanes);
        self.staves.extend(other.staves);
        self.tracks.extend(other.tracks);
        self.master |= other.master;
        self.inserts.extend(other.inserts);
        self.buses.extend(other.buses);
        for name in other.knobs {
            self.knob(name);
        }
        self.routed.extend(other.routed);
    }

    /// Notes what `action` names. Called with each action performed and with its inverse, so
    /// what appeared is there as well as what went.
    pub(crate) fn add(&mut self, action: &Action) {
        match action {
            Action::Op(op) | Action::MoveBack { back: op, .. } => self.add_op(op),
            Action::PutNote { beat, note, .. } => self.notes.push((*beat, note.id)),
            Action::PutNotes { beat, notes } => {
                self.beats.push(*beat);
                self.notes.extend(notes.iter().map(|(_, n)| (*beat, n.id)));
            }
            Action::MoveNoteBack { note, to, .. } => {
                self.notes.push((note.beat, note.note));
                self.notes.push((*to, note.note));
            }
            Action::PutBeat {
                voice,
                beat,
                before,
            } => {
                self.beats.push(BeatRef {
                    voice: *voice,
                    beat: beat.id,
                });
                self.voices.push((*voice, *before));
            }
            // The voice's content before comes from the inverse (`add_replaced`).
            Action::PutVoice { voice, .. } => self.voices.push((*voice, None)),
            Action::PutMasterBar { bar, before, .. } => {
                self.bars.push((None, *bar));
                self.next_bars.extend(*before);
            }
            Action::PatchNote { note, .. } => self.notes.push((note.beat, note.note)),
            Action::PatchBeat { beat, .. } => self.beats.push(*beat),
            Action::PutSection { bar, .. } | Action::PatchMasterBar { bar, .. } => {
                self.bars.push((None, *bar))
            }
            Action::PutChord { staff, .. } | Action::PutClefs { staff, .. } => {
                self.staves.push(*staff);
            }
            Action::PutRegion { staff, region } => {
                self.staves.push(*staff);
                self.bars.push((Some(*staff), region.first_bar));
                self.bars.push((Some(*staff), region.last_bar));
            }
            Action::PutTempo { stored, .. } => {
                if let Ok(tempo) = codec::decode_tempo(stored) {
                    self.bars.push((None, tempo.bar));
                }
            }
            Action::PutAutomation { stored, .. } => {
                let lane = stored.as_deref().map(codec::decode_automation);
                self.lanes.extend(lane.and_then(Result::ok));
            }
            Action::PutTrack { track, .. } => self.tracks.push(*track),
            Action::PutStaff { track, staff, .. } => {
                self.tracks.push(*track);
                self.staves.push(*staff);
            }
            Action::Several(actions) => {
                for action in actions {
                    self.add(action);
                }
            }
        }
    }

    /// Notes what the voices had that the inverse of an action would put back.
    pub(crate) fn add_replaced(&mut self, inverse: &Action) {
        if let Action::PutVoice { voice, beats } = inverse {
            self.replaced.push((*voice, beats.clone()));
        }
    }

    fn knob(&mut self, name: String) {
        if !self.knobs.contains(&name) {
            self.knobs.push(name);
        }
    }

    fn channel(&mut self, track: Option<Id>) {
        match track {
            Some(track) => self.tracks.push(track),
            None => self.master = true,
        }
    }

    fn add_op(&mut self, op: &Op) {
        match op {
            Op::SetPitch { note, .. }
            | Op::RemoveNote { note }
            | Op::SetNoteEffects { note, .. }
            | Op::SetTie { note, .. } => self.notes.push((note.beat, note.note)),
            Op::MoveNote { note, to, .. } => {
                self.notes.push((note.beat, note.note));
                self.notes.push((*to, note.note));
            }
            Op::AddNote { beat, .. }
            | Op::SetDuration { beat, .. }
            | Op::DeleteBeat { beat }
            | Op::ClearNotes { beat }
            | Op::SetBeatProperties { beat, .. } => self.beats.push(*beat),
            Op::InsertBeat { voice, before, .. } | Op::InsertBeats { voice, before, .. } => {
                self.voices.push((*voice, *before));
            }
            Op::SetVoice { voice, .. } => self.voices.push((*voice, None)),
            Op::InsertMasterBar { before, .. } | Op::InsertMasterBars { before, .. } => {
                self.next_bars.extend(*before);
            }
            Op::DeleteMasterBar { bar }
            | Op::MoveMasterBar { bar, .. }
            | Op::SetTimeSignature { bar, .. }
            | Op::SetMasterBarProperties { bar, .. }
            | Op::SetSection { bar, .. }
            | Op::SetSectionGroove { bar, .. }
            | Op::AddTempoChange { bar, .. }
            | Op::SetTempoChange { bar, .. } => self.bars.push((None, *bar)),
            Op::AddMeterRegion {
                staff,
                first_bar,
                last_bar,
                ..
            } => {
                self.staves.push(*staff);
                self.bars.push((Some(*staff), *first_bar));
                self.bars.push((Some(*staff), *last_bar));
            }
            Op::SetBarClef { staff, bar, .. } | Op::SetSimile { staff, bar, .. } => {
                self.bars.push((Some(*staff), *bar));
            }
            Op::RemoveMeterRegion { staff, .. }
            | Op::SetTuning { staff, .. }
            | Op::SetCapo { staff, .. }
            | Op::SetClef { staff, .. }
            | Op::AddChord { staff, .. }
            | Op::SetChord { staff, .. }
            | Op::RemoveChord { staff, .. } => self.staves.push(*staff),
            Op::AddTrack { before, .. } => self.tracks.extend(*before),
            Op::RemoveTrack { track }
            | Op::MoveTrack { track, .. }
            | Op::SetTrackProperty { track, .. }
            | Op::AddStaff { track, .. }
            | Op::RemoveStaff { track, .. }
            | Op::SetSound { track, .. } => self.tracks.push(*track),
            Op::SetChannel { track, .. }
            | Op::SetLevels { track, .. }
            | Op::SetChain { track, .. } => self.channel(*track),
            Op::PutInsert { track, insert, .. } => {
                self.inserts.push(insert.id);
                match insert.bus() {
                    Some(bus) => self.buses.push(bus),
                    None => self.channel(*track),
                }
            }
            Op::RemoveInsert { track, insert }
            | Op::MoveInsert { track, insert, .. }
            | Op::SetBypass { track, insert, .. }
            | Op::SetAmp { track, insert, .. } => {
                self.inserts.push(*insert);
                // The master's chain has the inserts of the buses too.
                if track.is_some() {
                    self.channel(*track);
                }
            }
            Op::SetKnobs {
                track,
                insert,
                knobs,
            } => {
                self.inserts.extend(insert);
                if track.is_some() {
                    self.channel(*track);
                }
                knobs.iter().for_each(|k| self.knob(k.name.clone()));
            }
            Op::SetRouting { entries } => self.routed.extend(crate::mixsteps::about(entries)),
            Op::RemoveTempoChange { .. }
            | Op::AddAutomationLane { .. }
            | Op::RemoveAutomationLane { .. }
            | Op::SetAutomationPoints { .. }
            | Op::SetMeta { .. }
            | Op::SetStyle { .. } => {}
        }
    }
}

/// The one value an action sets, if it sets one.
pub(crate) fn value_of(action: &Action) -> Option<f64> {
    match action {
        Action::Op(Op::SetLevels {
            volume_db: Some(v),
            pan: None,
            ..
        })
        | Action::Op(Op::SetLevels {
            volume_db: None,
            pan: Some(v),
            ..
        }) => Some(f64::from(*v)),
        Action::Op(Op::SetRouting { entries }) => match entries.as_slice() {
            [(_, value)] => value.as_deref().map_or(Some(0.0), |v| v.parse().ok()),
            _ => None,
        },
        Action::Op(Op::SetCapo { fret, .. }) => Some(f64::from(*fret)),
        Action::Op(Op::SetPitch {
            pitch: model::NotePitch::Fretted { fret, .. },
            ..
        }) => Some(f64::from(*fret)),
        _ => None,
    }
}
