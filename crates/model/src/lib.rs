// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Domain types of a score (plan §9).
//!
//! These are plain structs. Importers fill them, and the `document` crate keeps one `Score`
//! up to date as the **read model** of the CRDT store (plan §9, rule 6; ADR 0003): layout and
//! playback read it, edits go through the document's operations. Fields are added when an
//! importer or a feature needs them; every new field also needs its encoding in
//! `document::codec`.
//!
//! Shape (simplified from plan §9):
//!
//! ```text
//! Score
//! ├─ meta, sections, tempo changes, automation lanes (volume, pan), stylesheet
//! ├─ master_bars        shared by all tracks: time and key signature, repeats, endings
//! └─ tracks
//!    └─ staves          a piano has two; tuning and capo are per staff
//!       ├─ bars         bars[i] belongs to master_bars[i]
//!       │  └─ voices    up to 4
//!       │     └─ beats  duration, grace, dynamic, stroke; a beat without notes is a rest
//!       │        └─ notes   string + fret, pitch, or drum piece; tie; effects
//!       ├─ regions      polymeter: own bars for a range of master bars (module `meter`)
//!       └─ chords       name and diagram; beats refer to them by ID (module `chord`)
//! ```
//!
//! Master bars, sections, tempo changes, tracks, staves, meter regions and their local bars,
//! beats and notes each have their own [`Id`]. A bar has none: it is addressed by its staff
//! and its master bar (or local bar), a voice by its bar and its slot. Content that Guitar Pro
//! stores once and references from many places (identical beats and notes) is expanded into
//! separate objects with separate IDs, so editing one copy never changes another (plan §6,
//! finding 2).

mod automation;
mod beat;
mod chord;
mod duration;
mod export;
mod fermata;
mod groove;
mod ids;
mod import;
pub mod instruments;
mod lyrics;
mod master;
mod meta;
mod meter;
mod mix;
mod note;
mod octave;
mod pedal;
mod pickup;
mod place;
mod playing;
mod range;
mod simile;
mod spelling;
mod stylesheet;
mod track;
mod tuplets;

pub use automation::{
    AutomationLane, AutomationPoint, AutomationTarget, CurveShape, EXPONENTIAL_STEEPNESS,
    VOLUME_MAX_DB, VOLUME_MIN_DB, db_from_gp_fader, gp_fader_from_db,
};
pub use chord::{
    Chord, ChordDiagram, Finger, chord_from_notes, chord_qualities, diagram_from_notes,
    name_from_pitches,
};
pub use export::ExportIssue;
pub use fermata::{Fermata, FermataKind, Hold, set_fermata};
pub use groove::{Groove, GrooveTemplate, SwingGrid, TemplateStep, TemplateTable};
pub use import::{ImportIssue, ImportReport};
pub use lyrics::{MAX_LYRIC_LINES, apply_lyrics_text, lyric_line, set_lyric_line, split_lyrics};
pub use meter::{LocalBar, MeterRegion, RegionProblem, TimelineBar};
pub use octave::{BarClef, OctaveSign};
pub use pedal::{Pedal, add_pedal, write_pedal};
pub use place::BeatPlace;
pub use playing::{Golpe, Rasgueado, Vibrato};
pub use range::can_play;
pub use simile::Simile;
pub use spelling::{Diatonic, Spelled, spell};
pub use stylesheet::{
    Align, Amount, Choice, MAX_LINE_CHARS, MAX_MARGIN_MM, Paper, STAFF_SIZE_MM, StyleField,
    StyleValue, Stylesheet, Switch, TEXT_FIELDS, TextStyle, fill_in,
};

pub use beat::{
    Bar, Beat, BeatMarks, BeatProperties, Clef, Fade, Hairpin, MAX_STRUM_EARLY, Slap, Staff,
    Stroke, StrokeDirection, StrokeKind, Voice, one_line,
};
pub use duration::{Duration, NoteValue, Ratio, Tuplet};
pub use ids::{Id, IdGen};
pub use master::{
    DirectionJump, DirectionTarget, KeySignature, MasterBar, MasterBarProperties, Section, Tempo,
    TempoChange, TripletFeel,
};
pub use meta::{Meta, MetaField};
pub use mix::{
    AmpSpec, BUS_BASE, BUS_KEY, BlobHash, ChannelMix, InsertSpec, MAX_INSERTS, Mixer, SoundSpec,
};
pub use note::{
    Bend, Dynamic, Grace, Harmonic, Note, NoteEffects, NotePitch, articulation, drums, slide,
};
pub use track::{
    DrumGroup, DrumLane, DrumLanes, DrumPiece, GpSound, Humanize, Instrument, InstrumentKind,
    Notation, Pickup, Track,
};
pub use tuplets::{TupletGroup, tuplet_groups};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub meta: Meta,
    pub master_bars: Vec<MasterBar>,
    /// Ordered by `first_bar`. A section lasts until the next one starts.
    pub sections: Vec<Section>,
    /// Ordered by position.
    pub tempo_changes: Vec<TempoChange>,
    /// Volume and pan lanes (module `automation`), at most one per target, ordered by ID.
    /// Lanes of tracks that don't exist are not listed.
    pub automation: Vec<AutomationLane>,
    pub tracks: Vec<Track>,
    /// What the song says about how it sounds: mixer, plugin inserts, sound choices.
    pub mixer: Mixer,
    /// How it looks on paper and which notation it shows (module `stylesheet`).
    pub stylesheet: Stylesheet,
}
