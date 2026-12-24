// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Master bars, sections and tempo changes: what all tracks share.

use crate::{Fermata, Groove, Id, Score};
use timing::{Rational, TimeSignature};

/// A bar line-to-bar line slice of the song, shared by all tracks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MasterBar {
    pub id: Id,
    pub time_signature: TimeSignature,
    pub key_signature: KeySignature,
    pub repeat_start: bool,
    /// Set on the last bar of a repeated range: how many times the range is played in total.
    pub repeat_end: Option<u32>,
    /// Alternate ending: bit `n` set means "played on pass `n + 1`". 0 means no ending.
    pub alternate_endings: u32,
    /// Navigation marks (Segno, Coda, Fine) on this bar.
    pub targets: Vec<DirectionTarget>,
    /// Jumps (D.C., D.S., …) at the end of this bar.
    pub jumps: Vec<DirectionJump>,
    pub triplet_feel: TripletFeel,
    pub double_bar: bool,
    pub free_time: bool,
    /// On the first bar: the song starts with a pickup (anacrusis), a bar that is only as long
    /// as what its beats hold. Ask [`Score::is_pickup`]; on any other bar it means nothing.
    pub pickup: bool,
    /// Where the band holds, in order, one per position ([`crate::set_fermata`]).
    pub fermatas: Vec<Fermata>,
}

/// Everything about a master bar except its ID (its section and tempo changes live
/// elsewhere).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MasterBarProperties {
    pub time_signature: TimeSignature,
    pub key_signature: KeySignature,
    pub repeat_start: bool,
    pub repeat_end: Option<u32>,
    pub alternate_endings: u32,
    pub targets: Vec<DirectionTarget>,
    pub jumps: Vec<DirectionJump>,
    pub triplet_feel: TripletFeel,
    pub double_bar: bool,
    pub free_time: bool,
    pub pickup: bool,
    pub fermatas: Vec<Fermata>,
}

impl MasterBar {
    pub fn properties(&self) -> MasterBarProperties {
        MasterBarProperties {
            time_signature: self.time_signature,
            key_signature: self.key_signature,
            repeat_start: self.repeat_start,
            repeat_end: self.repeat_end,
            alternate_endings: self.alternate_endings,
            targets: self.targets.clone(),
            jumps: self.jumps.clone(),
            triplet_feel: self.triplet_feel,
            double_bar: self.double_bar,
            free_time: self.free_time,
            pickup: self.pickup,
            fermatas: self.fermatas.clone(),
        }
    }

    pub fn set_properties(&mut self, p: MasterBarProperties) {
        self.time_signature = p.time_signature;
        self.key_signature = p.key_signature;
        self.repeat_start = p.repeat_start;
        self.repeat_end = p.repeat_end;
        self.alternate_endings = p.alternate_endings;
        self.targets = p.targets;
        self.jumps = p.jumps;
        self.triplet_feel = p.triplet_feel;
        self.double_bar = p.double_bar;
        self.free_time = p.free_time;
        self.pickup = p.pickup;
        self.fermatas = p.fermatas;
    }

    /// A master bar with these properties.
    pub fn with_properties(id: Id, p: MasterBarProperties) -> MasterBar {
        MasterBar {
            id,
            time_signature: p.time_signature,
            key_signature: p.key_signature,
            repeat_start: p.repeat_start,
            repeat_end: p.repeat_end,
            alternate_endings: p.alternate_endings,
            targets: p.targets,
            jumps: p.jumps,
            triplet_feel: p.triplet_feel,
            double_bar: p.double_bar,
            free_time: p.free_time,
            pickup: p.pickup,
            fermatas: p.fermatas,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct KeySignature {
    /// Positive: number of sharps; negative: number of flats.
    pub accidentals: i8,
    pub minor: bool,
}

/// A navigation mark that a jump can go to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DirectionTarget {
    Coda,
    DoubleCoda,
    Segno,
    SegnoSegno,
    Fine,
}

/// A jump instruction, e.g. "D.S. al Coda".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DirectionJump {
    DaCapo,
    DaCapoAlCoda,
    DaCapoAlDoubleCoda,
    DaCapoAlFine,
    DalSegno,
    DalSegnoAlCoda,
    DalSegnoAlDoubleCoda,
    DalSegnoAlFine,
    DalSegnoSegno,
    DalSegnoSegnoAlCoda,
    DalSegnoSegnoAlDoubleCoda,
    DalSegnoSegnoAlFine,
    DaCoda,
    DaDoubleCoda,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TripletFeel {
    #[default]
    None,
    Triplet8th,
    Triplet16th,
    Dotted8th,
    Dotted16th,
    Scottish8th,
    Scottish16th,
}

/// A named block of the song (Verse, Chorus, …): the arranger works on these (plan §2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub id: Id,
    /// Index into [`Score::master_bars`].
    pub first_bar: usize,
    /// Short marker such as "A"; often empty.
    pub letter: String,
    pub name: String,
    /// Swing and groove template of the section's bars; it replaces their triplet feel in
    /// playback.
    pub groove: Option<Groove>,
}

impl Score {
    /// The section a master bar belongs to: the last one that starts at or before it.
    pub fn section_at(&self, bar: usize) -> Option<&Section> {
        let n = self.sections.partition_point(|s| s.first_bar <= bar);
        n.checked_sub(1).map(|i| &self.sections[i])
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct TempoChange {
    pub id: Id,
    /// Index into [`Score::master_bars`].
    pub bar: usize,
    /// Where in the bar the change happens, from the bar start, in whole notes.
    pub offset: Rational,
    /// Quarter notes per minute.
    pub quarters_per_minute: f64,
    /// Tempo as written: `beats_per_minute` beats of length `beat_unit` (e.g. 120 per dotted
    /// quarter). Playback only needs `quarters_per_minute`.
    pub beats_per_minute: f64,
    pub beat_unit: Rational,
    /// The tempo changes gradually (linearly) from here to the next tempo change.
    pub ramp_to_next: bool,
    /// Text written before the tempo mark ("Allegro", "Half time feel"); often empty.
    pub text: String,
}

/// A tempo without its place: what a tempo change says.
#[derive(Clone, Debug, PartialEq)]
pub struct Tempo {
    pub quarters_per_minute: f64,
    pub beats_per_minute: f64,
    pub beat_unit: Rational,
    pub ramp_to_next: bool,
    pub text: String,
}

impl TempoChange {
    pub fn tempo(&self) -> Tempo {
        Tempo {
            quarters_per_minute: self.quarters_per_minute,
            beats_per_minute: self.beats_per_minute,
            beat_unit: self.beat_unit,
            ramp_to_next: self.ramp_to_next,
            text: self.text.clone(),
        }
    }
}
