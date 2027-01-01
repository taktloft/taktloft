// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an undo step changed and what it relies on, to tell which later steps build on it
//! (#865): those can't stay when it is taken back.
//!
//! Two steps are independent if neither changed something the other one changed or relies on.
//! Taking them back, in either order, then gives the same song (`tests/any_order.rs`).

use std::collections::HashSet;

use model::{
    AutomationTarget, Bar, Beat, Id, Instrument, MetaField, MeterRegion, Note, NotePitch, Staff,
    StyleField,
};

use crate::codec::{self, StoredLane};
use crate::mixsteps::Route;
use crate::ops::{Action, BeatRef, NoteRef, Op, TrackProperty, VoiceRef};
use crate::order::List;
use crate::{Document, patch};

/// Something a step can change. An object's own key (`Track`, `Beat`, …) is for its coming and
/// going: whoever changes something in it relies on it.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Key {
    /// The order of the bars, and of the tracks.
    BarOrder,
    TrackOrder,
    Bar(Id),
    BarSetting(Id, u8),
    Section(Id),
    Track(Id),
    TrackProperty(Id, u8),
    /// What the notes of a track are: frets, pitches or drum pieces.
    InstrumentKind(Id),
    DrumPiece(Id, usize),
    /// Which staves a track has.
    Staves(Id),
    Staff(Id),
    Tuning(Id),
    /// How many strings a staff has.
    Strings(Id),
    Capo(Id),
    /// The clef a staff's new bars get.
    StaffClef(Id),
    BarClef(Id, Id),
    Simile(Id, Id),
    /// Which meter regions a staff has.
    Regions(Id),
    /// The frets of a staff, found anew for another tuning.
    Fingering(Id),
    Region(Id),
    Chord(Id),
    /// The content of a voice as a whole.
    Voice(VoiceRef),
    Beat(Id),
    BeatSetting(Id, u8),
    /// A string (or a pitch, a drum piece) of a beat: it takes one note.
    Place(Id, u16),
    Note(Id),
    Pitch(Id),
    Tie(Id),
    NoteSetting(Id, u8),
    Tempo(Id),
    TempoAt(Id, timing::Rational),
    Lane(Id),
    LaneOf(AutomationTarget),
    /// A channel of the mixer (`None`: the master's): volume, pan, chain, one amp of it, sound.
    Volume(Option<Id>),
    Pan(Option<Id>),
    Chain(Option<Id>),
    /// The order of a chain.
    ChainOrder(Option<Id>),
    Insert(u64),
    Bypass(u64),
    Amp(u64),
    /// A knob of a plugin: of an insert, or of a track's sound.
    Knob(Option<Id>, Option<u64>, u32),
    /// A bus of the mixer, or an output of an instrument, as the routing names it.
    Bus(String),
    /// Where a strip goes: it has one output.
    Output(String),
    /// A setting of the routing, by its key.
    Route(String),
    Sound(Id),
    Meta(MetaField),
    Style(StyleField),
}

#[derive(Default, Debug)]
pub(crate) struct Footprint {
    changes: HashSet<Key>,
    relies_on: HashSet<Key>,
    /// Whether meter regions come or go, and whether bars of the song do: a region is as long
    /// as the bars it covers, so the two build on each other, whichever staff it is.
    regions: bool,
    bars: bool,
}

impl Footprint {
    /// Whether one of the two builds on the other: whichever came later.
    pub fn meets(&self, other: &Footprint) -> bool {
        !(self.changes.is_disjoint(&other.changes)
            && self.changes.is_disjoint(&other.relies_on)
            && self.relies_on.is_disjoint(&other.changes))
            || self.regions && other.bars
            || self.bars && other.regions
    }

    pub fn append(&mut self, other: Footprint) {
        self.changes.extend(other.changes);
        self.relies_on.extend(other.relies_on);
        self.regions |= other.regions;
        self.bars |= other.bars;
    }

    /// Adds what `op` is about to do; `document` is as it is before it.
    pub fn before(&mut self, document: &Document, op: &Op) {
        self.op(document, op);
        // What only the state before tells.
        match op {
            Op::SetTrackProperty {
                track,
                property: TrackProperty::Instrument(new),
            } => {
                let old = document.score.tracks.iter().find(|t| t.id == *track);
                if let Some(old) = old {
                    self.instrument(*track, &old.instrument, new);
                }
            }
            Op::SetTuning { staff, tuning } => {
                let old = document.staff(*staff);
                if old.is_some_and(|old| old.tuning.len() != tuning.len()) {
                    self.change(Key::Strings(*staff));
                }
            }
            Op::RemoveNote { note } => {
                self.gone(note.beat.voice.staff);
                self.lost_ties(document, note.beat, |n| n.id == note.note);
            }
            Op::ClearNotes { beat } | Op::DeleteBeat { beat } => {
                self.gone(beat.voice.staff);
                self.lost_ties(document, *beat, |_| true);
            }
            Op::SetVoice { voice, beats } => {
                self.gone(voice.staff);
                self.ties(document, *voice, Some(0), beats);
                self.ties(document, *voice, Some(0), document.voice_beats(*voice));
            }
            Op::RemoveMeterRegion { staff, region } => {
                let regions = document.staff(*staff).map(|s| &s.regions);
                for region in regions.into_iter().flatten().filter(|r| r.id == *region) {
                    self.region_content(document, *staff, region);
                }
            }
            Op::RemoveStaff { staff, .. } => {
                if let Some(staff) = document.staff(*staff) {
                    self.staff_content(document, staff);
                }
            }
            Op::SetTie { note, tied: true } => {
                let of = |n: &Note| n.id == note.note;
                self.note_ties(document, note.beat, of);
            }
            Op::InsertBeats {
                voice,
                before,
                beats,
            } => {
                let there = document.voice_beats(*voice);
                let index = there.iter().position(|b| Some(b.id) == *before);
                self.ties(document, *voice, index, beats);
            }
            // A song keeps a bar and a track: what goes leans on one that stays.
            Op::DeleteMasterBar { bar } => {
                let bars = document.score.master_bars.iter().map(|b| b.id);
                if let Some(stays) = bars.filter(|b| b != bar).min() {
                    self.rely(Key::Bar(stays));
                }
                // Its notes come back with it.
                if let Some(&index) = document.bar_index.get(bar) {
                    for staff in document.score.tracks.iter().flat_map(|t| &t.staves) {
                        self.bar_content(document, staff.id, staff.bars.get(index));
                        self.bar_ties(document, staff.id, *bar, staff.bars.get(index));
                    }
                }
            }
            Op::RemoveTrack { track } => {
                let tracks = document.score.tracks.iter().map(|t| t.id);
                if let Some(stays) = tracks.filter(|t| t != track).min() {
                    self.rely(Key::Track(stays));
                }
                let track = document.score.tracks.iter().find(|t| t.id == *track);
                for staff in track.iter().flat_map(|t| &t.staves) {
                    self.staff_content(document, staff);
                }
            }
            _ => {}
        }
    }

    fn change(&mut self, key: Key) {
        self.changes.insert(key);
    }

    fn rely(&mut self, key: Key) {
        self.relies_on.insert(key);
    }

    /// Notes that were there keep their meaning only with the same kind of instrument, and drum
    /// notes only with their piece.
    fn instrument(&mut self, track: Id, old: &Instrument, new: &Instrument) {
        if old.kind != new.kind {
            self.change(Key::InstrumentKind(track));
        }
        let pieces = old.drum_pieces.len().max(new.drum_pieces.len());
        for index in 0..pieces {
            if old.drum_pieces.get(index) != new.drum_pieces.get(index) {
                self.change(Key::DrumPiece(track, index));
            }
        }
    }

    fn staff(&mut self, document: &Document, staff: Id) {
        self.rely(Key::Staff(staff));
        if let Some(track) = document.track_of(staff) {
            self.rely(Key::Track(track));
        }
    }

    /// A bar of the song, or one of a staff's meter region.
    fn bar(&mut self, document: &Document, staff: Id, bar: Id) {
        if document.bar_index.contains_key(&bar) {
            self.rely(Key::Bar(bar));
        } else if let Some(staff) = document.staff(staff) {
            let has = |r: &&model::MeterRegion| r.bars.iter().any(|b| b.id == bar);
            if let Some(region) = staff.regions.iter().find(has) {
                self.rely(Key::Region(region.id));
            }
        }
    }

    fn voice(&mut self, document: &Document, voice: VoiceRef) {
        self.staff(document, voice.staff);
        self.bar(document, voice.staff, voice.bar);
        self.rely(Key::Voice(voice));
    }

    fn beat(&mut self, document: &Document, beat: BeatRef) {
        self.voice(document, beat.voice);
        self.rely(Key::Beat(beat.beat));
    }

    fn note(&mut self, document: &Document, note: NoteRef) {
        self.beat(document, note.beat);
        self.rely(Key::Note(note.note));
    }

    /// What a beat's content needs to mean something.
    fn content(&mut self, document: &Document, staff: Id, beat: &Beat) {
        for note in &beat.notes {
            self.pitch(document, staff, note.pitch);
        }
        if let Some(chord) = beat.chord {
            self.rely(Key::Chord(chord));
        }
    }

    /// A bar that goes, with its notes.
    fn bar_content(&mut self, document: &Document, staff: Id, bar: Option<&Bar>) {
        self.gone(staff);
        for beat in bar.iter().flat_map(|b| &b.voices).flat_map(|v| &v.beats) {
            self.content(document, staff, beat);
        }
    }

    /// A staff that goes, with its notes and meter regions.
    fn staff_content(&mut self, document: &Document, staff: &Staff) {
        for bar in &staff.bars {
            self.bar_content(document, staff.id, Some(bar));
        }
        for region in &staff.regions {
            self.regions = true;
            self.region_content(document, staff.id, region);
            self.covers(document, region.first_bar, region.last_bar);
        }
    }

    fn region_content(&mut self, document: &Document, staff: Id, region: &MeterRegion) {
        for local in &region.bars {
            self.bar_content(document, staff, Some(&local.bar));
            self.bar_ties(document, staff, local.id, Some(&local.bar));
        }
    }

    /// Notes of the staff go: they would come back with the frets they had.
    fn gone(&mut self, staff: Id) {
        self.rely(Key::Fingering(staff));
    }

    /// The step is complete: notes it fingered anew for another tuning leave those behind that
    /// were not there.
    pub fn complete(&mut self) {
        let fingered = |key: &Key| matches!(key, Key::Pitch(_) | Key::Voice(_));
        if self.changes.iter().any(fingered) {
            let tuned = self.changes.iter().filter_map(|key| match key {
                Key::Tuning(staff) | Key::Capo(staff) => Some(Key::Fingering(*staff)),
                _ => None,
            });
            let tuned: Vec<Key> = tuned.collect();
            self.changes.extend(tuned);
        }
    }

    /// The notes that some notes of a beat continue.
    fn note_ties(&mut self, document: &Document, at: BeatRef, which: impl Fn(&Note) -> bool) {
        let beats = document.voice_beats(at.voice);
        let Some(index) = beats.iter().position(|beat| beat.id == at.beat) else {
            return;
        };
        let notes = beats.get(index).map_or(&[][..], |beat| &beat.notes);
        for note in notes.iter().filter(|note| which(note)) {
            self.tie(document, at.voice, Some(index), note.pitch);
        }
    }

    /// Tied notes that go would come back to the notes they continued.
    fn lost_ties(&mut self, document: &Document, at: BeatRef, which: impl Fn(&Note) -> bool) {
        self.note_ties(document, at, |note| note.tied && which(note));
    }

    fn bar_ties(&mut self, document: &Document, staff: Id, id: Id, bar: Option<&Bar>) {
        for voice in bar.iter().flat_map(|bar| &bar.voices) {
            let at = VoiceRef {
                staff,
                bar: id,
                voice: voice.slot,
            };
            self.ties(document, at, Some(0), &voice.beats);
        }
    }

    /// Beats that come into a voice, in front of its beat `index` (`None`: at the end): the
    /// notes that the tied ones of the first continue.
    fn ties(&mut self, document: &Document, voice: VoiceRef, index: Option<usize>, beats: &[Beat]) {
        let notes = beats.first().map_or(&[][..], |beat| &beat.notes);
        for note in notes.iter().filter(|note| note.tied) {
            self.tie(document, voice, index, note.pitch);
        }
    }

    /// A tie at beat `index` of a voice continues the note at the same place of the beat
    /// before, which may be in the bar before.
    fn tie(
        &mut self,
        document: &Document,
        voice: VoiceRef,
        index: Option<usize>,
        pitch: NotePitch,
    ) {
        let beats = document.voice_beats(voice);
        let index = index.unwrap_or(beats.len());
        let found = match index.checked_sub(1) {
            Some(before) => beats.get(before).map(|beat| (voice, beat)),
            None => document
                .bar_before(voice.staff, voice.bar)
                .map(|bar| VoiceRef { bar, ..voice })
                .and_then(|voice| Some((voice, document.voice_beats(voice).last()?))),
        };
        let Some((voice, beat)) = found else { return };
        let same = |n: &&Note| place(n.pitch) == place(pitch);
        if let Some(note) = beat.notes.iter().find(same) {
            let beat = BeatRef {
                voice,
                beat: beat.id,
            };
            let note = note.id;
            self.note(document, NoteRef { beat, note });
            self.rely(Key::Pitch(note));
        }
    }

    fn pitch(&mut self, document: &Document, staff: Id, pitch: NotePitch) {
        if let NotePitch::Fretted { .. } = pitch {
            self.rely(Key::Strings(staff));
        }
        if let Some(track) = document.track_of(staff) {
            self.rely(Key::InstrumentKind(track));
            if let NotePitch::Drum { piece } = pitch {
                self.rely(Key::DrumPiece(track, usize::from(piece)));
            }
        }
    }

    /// A note comes to, or goes from, its place in a beat.
    fn place(&mut self, document: &Document, beat: BeatRef, pitch: NotePitch) {
        self.change(Key::Place(beat.beat, place(pitch)));
        self.pitch(document, beat.voice.staff, pitch);
    }

    fn channel(&mut self, track: Option<Id>) {
        if let Some(track) = track {
            self.rely(Key::Track(track));
        }
    }

    fn chain(&mut self, track: Option<Id>) {
        self.channel(track);
        self.rely(Key::Chain(track));
        self.rely(Key::ChainOrder(track));
    }

    /// Setting `key` of the routing to `value`, or removing it.
    fn route(&mut self, key: &str, value: Option<&str>) {
        self.change(Key::Route(key.to_string()));
        for track in model::Mixer::route_tracks(key) {
            self.rely(Key::Track(track));
        }
        let Some(route) = Route::parse(key) else {
            return;
        };
        for strip in route.strips() {
            self.rely(Key::Bus(strip.to_string()));
        }
        if let Some(insert) = route.insert() {
            self.rely(Key::Insert(insert));
        }
        match (route.item, route.field, value) {
            // It comes or goes: whichever way, one of the two ways is this.
            ("bus", "name", None) => self.change(Key::Bus(route.strip.to_string())),
            ("send", "group", Some("true")) => {
                self.change(Key::Output(route.strip.to_string()));
            }
            _ => {}
        }
    }

    fn region(&mut self, document: &Document, staff: Id, first_bar: Id, last_bar: Id) {
        self.staff(document, staff);
        self.change(Key::Regions(staff));
        self.regions = true;
        self.covers(document, first_bar, last_bar);
    }

    /// A meter region is as long as the bars it covers. Those deleted in between would come
    /// back into it.
    fn covers(&mut self, document: &Document, first_bar: Id, last_bar: Id) {
        self.rely(Key::BarOrder);
        let bars: Vec<Id> = document.score.master_bars.iter().map(|b| b.id).collect();
        let known = document
            .orders
            .between(List::MasterBars, first_bar, last_bar, &bars);
        for bar in known.into_iter().chain([first_bar, last_bar]) {
            self.rely(Key::Bar(bar));
            self.rely(Key::BarSetting(bar, patch::FIRST));
            self.rely(Key::BarSetting(bar, patch::PICKUP));
        }
    }

    fn tempo(&mut self, bar: Id, offset: timing::Rational) {
        self.rely(Key::Bar(bar));
        self.change(Key::TempoAt(bar, offset));
    }

    fn lane(&mut self, lane: &StoredLane) {
        self.change(Key::LaneOf(lane.target));
        self.channel(lane.target.track());
        for point in &lane.points {
            self.rely(Key::Bar(point.bar));
        }
    }

    /// A bar comes or goes.
    fn master_bar(&mut self, bar: Id) {
        self.change(Key::Bar(bar));
        self.rely(Key::BarOrder);
        self.bars = true;
    }

    fn track(&mut self, track: Id) {
        self.change(Key::Track(track));
        self.rely(Key::TrackOrder);
    }

    /// Adds what `undo` takes back, which was just done.
    pub fn add(&mut self, document: &Document, undo: &Action) {
        match undo {
            Action::Op(op) | Action::MoveBack { back: op, .. } => self.op(document, op),
            Action::PutNote { beat, note, .. } => {
                self.beat(document, *beat);
                self.change(Key::Note(note.id));
                self.place(document, *beat, note.pitch);
            }
            Action::PutNotes { beat, notes } => {
                self.beat(document, *beat);
                for (_, note) in notes {
                    self.change(Key::Note(note.id));
                    self.place(document, *beat, note.pitch);
                }
            }
            Action::MoveNoteBack {
                note, to, pitch, ..
            } => {
                self.beat(document, note.beat);
                self.beat(document, *to);
                self.change(Key::Note(note.note));
                self.place(document, *to, *pitch);
            }
            Action::PatchNote { note, patch } => {
                self.note(document, *note);
                for setting in patch.settings() {
                    self.change(Key::NoteSetting(note.note, setting));
                }
            }
            Action::PatchBeat { beat, patch } => {
                self.beat(document, *beat);
                for setting in patch.settings() {
                    self.change(Key::BeatSetting(beat.beat, setting));
                }
                for chord in [patch.from.chord, patch.to.chord].into_iter().flatten() {
                    self.rely(Key::Chord(chord));
                }
            }
            Action::PatchMasterBar { bar, patch } => {
                self.rely(Key::Bar(*bar));
                for setting in patch.settings() {
                    self.change(Key::BarSetting(*bar, setting));
                }
            }
            Action::PutBeat { voice, beat, .. } => {
                self.voice(document, *voice);
                self.change(Key::Beat(beat.id));
                self.content(document, voice.staff, beat);
            }
            Action::PutVoice { voice, beats } => {
                self.voice(document, *voice);
                self.change(Key::Voice(*voice));
                for beat in beats {
                    self.content(document, voice.staff, beat);
                }
            }
            Action::PutMasterBar { bar, .. } => self.master_bar(*bar),
            Action::PutSection { bar, .. } => {
                self.rely(Key::Bar(*bar));
                self.change(Key::Section(*bar));
            }
            Action::PutChord { staff, chord } => {
                self.staff(document, *staff);
                self.change(Key::Chord(chord.id));
            }
            Action::PutRegion { staff, region } => {
                self.region(document, *staff, region.first_bar, region.last_bar);
                self.change(Key::Region(region.id));
            }
            Action::PutTempo { change, stored } => {
                self.change(Key::Tempo(*change));
                if let Ok(tempo) = codec::decode_tempo(stored) {
                    self.tempo(tempo.bar, tempo.change.offset);
                }
            }
            Action::PutAutomation { lane, stored } => {
                self.change(Key::Lane(*lane));
                if let Some(Ok(lane)) = stored.as_deref().map(codec::decode_automation) {
                    self.lane(&lane);
                }
            }
            Action::PutTrack { track, .. } => self.track(*track),
            Action::PutStaff { track, staff, .. } => {
                self.rely(Key::Track(*track));
                self.change(Key::Staves(*track));
                self.change(Key::Staff(*staff));
            }
            Action::PutClefs { staff, bars, .. } => {
                self.staff(document, *staff);
                self.change(Key::StaffClef(*staff));
                for (bar, _) in bars {
                    self.change(Key::BarClef(*staff, *bar));
                }
            }
            Action::Several(actions) => {
                for action in actions {
                    self.add(document, action);
                }
            }
        }
    }

    fn op(&mut self, document: &Document, op: &Op) {
        match op {
            Op::SetPitch { note, pitch } => {
                self.note(document, *note);
                self.change(Key::Pitch(note.note));
                self.place(document, note.beat, *pitch);
            }
            Op::AddNote { beat, pitch } => {
                self.beat(document, *beat);
                self.place(document, *beat, *pitch);
            }
            Op::RemoveNote { note } => {
                self.beat(document, note.beat);
                self.change(Key::Note(note.note));
            }
            Op::SetDuration { beat, .. } => {
                self.beat(document, *beat);
                self.change(Key::BeatSetting(beat.beat, patch::FIRST));
            }
            Op::DeleteBeat { beat } => {
                self.voice(document, beat.voice);
                self.change(Key::Beat(beat.beat));
            }
            // Which beats come: their removal, which takes it back, says it.
            Op::InsertBeat { voice, .. } => self.voice(document, *voice),
            Op::InsertBeats { voice, beats, .. } => {
                self.voice(document, *voice);
                for beat in beats {
                    self.content(document, voice.staff, beat);
                }
            }
            Op::SetVoice { voice, beats } => {
                self.voice(document, *voice);
                self.change(Key::Voice(*voice));
                for beat in beats {
                    self.content(document, voice.staff, beat);
                }
            }
            Op::DeleteMasterBar { bar } => self.master_bar(*bar),
            Op::MoveMasterBar { bar, .. } => {
                self.rely(Key::Bar(*bar));
                self.change(Key::BarOrder);
            }
            Op::SetTimeSignature { bar, .. } => {
                self.rely(Key::Bar(*bar));
                self.change(Key::BarSetting(*bar, patch::FIRST));
            }
            Op::AddMeterRegion {
                staff,
                first_bar,
                last_bar,
                ..
            } => self.region(document, *staff, *first_bar, *last_bar),
            Op::RemoveMeterRegion { staff, region } => {
                self.staff(document, *staff);
                self.change(Key::Regions(*staff));
                self.change(Key::Region(*region));
                self.regions = true;
            }
            Op::SetTie { note, .. } => {
                self.note(document, *note);
                self.change(Key::Tie(note.note));
            }
            Op::MoveNote { note, to, pitch } => {
                self.beat(document, note.beat);
                self.beat(document, *to);
                self.change(Key::Note(note.note));
                self.place(document, *to, *pitch);
            }
            Op::ClearNotes { beat } | Op::SetBeatProperties { beat, .. } => {
                self.beat(document, *beat);
            }
            Op::SetSection { bar, .. } | Op::SetSectionGroove { bar, .. } => {
                self.rely(Key::Bar(*bar));
                self.change(Key::Section(*bar));
            }
            Op::AddTempoChange { bar, offset, .. } => self.tempo(*bar, *offset),
            Op::SetTempoChange {
                change,
                bar,
                offset,
                ..
            } => {
                self.change(Key::Tempo(*change));
                self.tempo(*bar, *offset);
            }
            Op::RemoveTempoChange { change } => self.change(Key::Tempo(*change)),
            Op::AddAutomationLane { target, points } => {
                self.change(Key::LaneOf(*target));
                self.channel(target.track());
                for point in points {
                    self.rely(Key::Bar(point.bar));
                }
            }
            Op::SetAutomationPoints { points, .. } => {
                for point in points {
                    self.rely(Key::Bar(point.bar));
                }
            }
            Op::SetMeta { field, .. } => self.change(Key::Meta(*field)),
            Op::RemoveTrack { track } => self.track(*track),
            Op::MoveTrack { track, .. } => {
                self.rely(Key::Track(*track));
                self.change(Key::TrackOrder);
            }
            Op::SetTrackProperty { track, property } => {
                let number = match property {
                    TrackProperty::Name(_) => 0,
                    TrackProperty::ShortName(_) => 1,
                    TrackProperty::Color(_) => 2,
                    TrackProperty::Instrument(_) => 3,
                    TrackProperty::DrumLanes(_) => 4,
                    TrackProperty::Notation(_) => 5,
                    TrackProperty::Humanize(_) => 6,
                };
                self.rely(Key::Track(*track));
                self.change(Key::TrackProperty(*track, number));
            }
            Op::AddStaff { track, .. } => {
                self.rely(Key::Track(*track));
                self.change(Key::Staves(*track));
            }
            Op::RemoveStaff { track, staff } => {
                self.rely(Key::Track(*track));
                self.change(Key::Staves(*track));
                self.change(Key::Staff(*staff));
            }
            Op::SetTuning { staff, .. } => {
                self.staff(document, *staff);
                self.change(Key::Tuning(*staff));
            }
            Op::SetCapo { staff, .. } => {
                self.staff(document, *staff);
                self.change(Key::Capo(*staff));
            }
            Op::SetBarClef { staff, bar, .. } => {
                self.staff(document, *staff);
                self.bar(document, *staff, *bar);
                self.change(Key::BarClef(*staff, *bar));
            }
            Op::SetSimile { staff, bar, .. } => {
                self.staff(document, *staff);
                self.bar(document, *staff, *bar);
                self.change(Key::Simile(*staff, *bar));
            }
            Op::SetChord { staff, chord } => {
                self.staff(document, *staff);
                self.change(Key::Chord(chord.id));
            }
            Op::RemoveChord { staff, chord } => {
                self.staff(document, *staff);
                self.change(Key::Chord(*chord));
            }
            Op::SetChannel { track, .. } => {
                self.channel(*track);
                self.change(Key::Volume(*track));
                self.change(Key::Pan(*track));
            }
            Op::SetLevels {
                track,
                volume_db,
                pan,
            } => {
                self.channel(*track);
                if volume_db.is_some() {
                    self.change(Key::Volume(*track));
                }
                if pan.is_some() {
                    self.change(Key::Pan(*track));
                }
            }
            Op::SetChain { track, .. } => {
                self.channel(*track);
                self.change(Key::Chain(*track));
            }
            Op::SetRouting { entries } => {
                for (key, value) in entries {
                    self.route(key, value.as_deref());
                }
            }
            Op::SetSound { track, .. } => {
                self.rely(Key::Track(*track));
                self.change(Key::Sound(*track));
            }
            Op::PutInsert { track, insert, .. } => {
                self.chain(*track);
                self.change(Key::Insert(insert.id));
                if let Some(slot) = insert
                    .bus()
                    .and_then(|bus| bus.checked_sub(model::BUS_BASE))
                {
                    self.rely(Key::Bus(format!("b:{slot}")));
                }
            }
            Op::RemoveInsert { track, insert } => {
                self.chain(*track);
                self.change(Key::Insert(*insert));
            }
            Op::MoveInsert { track, insert, .. } => {
                self.chain(*track);
                self.rely(Key::Insert(*insert));
                self.change(Key::ChainOrder(*track));
            }
            Op::SetBypass { track, insert, .. } => {
                self.chain(*track);
                self.rely(Key::Insert(*insert));
                self.change(Key::Bypass(*insert));
            }
            Op::SetAmp { track, insert, .. } => {
                self.chain(*track);
                self.rely(Key::Insert(*insert));
                self.change(Key::Amp(*insert));
            }
            Op::SetKnobs {
                track,
                insert,
                knobs,
            } => {
                match insert {
                    Some(insert) => {
                        self.chain(*track);
                        self.rely(Key::Insert(*insert));
                    }
                    None => {
                        self.channel(*track);
                        if let Some(track) = track {
                            self.rely(Key::Sound(*track));
                        }
                    }
                }
                for knob in knobs {
                    self.change(Key::Knob(*track, *insert, knob.param));
                }
            }
            Op::SetStyle { field, .. } => self.change(Key::Style(*field)),
            // What takes these back names all there is: what came, or what was replaced.
            Op::InsertMasterBar { .. }
            | Op::InsertMasterBars { .. }
            | Op::AddTrack { .. }
            | Op::AddChord { .. }
            | Op::SetNoteEffects { .. }
            | Op::SetMasterBarProperties { .. }
            | Op::RemoveAutomationLane { .. }
            | Op::SetClef { .. } => {}
        }
    }
}

/// The string of a note, its pitch or its drum piece: a beat has one note at each.
fn place(pitch: NotePitch) -> u16 {
    match pitch {
        NotePitch::Fretted { string, .. } => u16::from(string),
        NotePitch::Pitched { midi } => u16::from(midi),
        NotePitch::Drum { piece } => piece,
    }
}
