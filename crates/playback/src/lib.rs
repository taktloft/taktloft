// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The playback compiler (plan §12.2): turns a score into the notes each track plays, in
//! seconds.
//!
//! ```text
//!  master bars ──unroll──▶ bar occurrences ──tempo changes──▶ tempo map
//!                              │                                 │
//!  tracks ─────────────────────┴──▶ notes in whole notes ──────▶ notes in seconds
//! ```
//!
//! 1. [`unroll`] expands repeats, alternate endings and jumps (D.C., D.S., Coda, Fine) into
//!    the order bars are played in: the *performance* timeline of plan §10.1.
//! 2. [`tempo`] builds the tempo map on that timeline, with ramps and fermatas.
//! 3. [`compile`](Performance::compile) walks every track through the occurrences and
//!    performs the notes: ties, triplet feel, grace notes, dynamics and hairpins ([`hairpin`]),
//!    accents, staccato, palm mutes, dead and ghost notes, let ring. A staff with meter regions plays their local
//!    bars where they start ([`staff`]).
//!
//! Techniques: trills and tremolo picking become many notes ([`repeat`]), harmonics sound
//! their partial ([`harmonic`]), and bends, the whammy bar, slides, vibrato and fades become
//! a [`curve::NoteCurve`] per note, which the player turns into pitch-bend and expression
//! events.
//!
//! A marked strum or arpeggio strikes its strings one after the other ([`strum`]), and so does
//! each stroke of a rasgueado. Knocks on the guitar's top are notes of their own
//! ([`Part::knocks`]).
//!
//! Automation lanes of volume and pan become curves in seconds on the same timeline
//! ([`automation`]).
//!
//! Not yet: compiling per bar with a cache so an edit recompiles one bar, articulation maps
//! for third-party instruments.

pub mod automation;
mod beats;
mod compile;
pub mod drums;
pub mod groove;
pub mod hairpin;
pub mod humanize;
mod once;
mod pedal;
mod spans;
pub mod staff;
pub mod strum;
pub mod swing;
pub mod tempo;
pub mod unroll;

pub use beats::{Around, BeatTime, beat_times};
pub use compile::{
    BarTimes, Click, Cursor, GOLPE_FINGER, GOLPE_THUMB, Part, Performance, PlayedNote, velocity,
};
pub use curve::NoteCurve;
pub use groove::BarFeel;
pub use humanize::{Humanizer, Variation};
pub use once::{Once, bars_once};
pub use pedal::{PEDAL_CHANGE, PedalMove, pedal_down_before};
pub use tempo::{Held, TempoMap, TempoPoint};
pub use unroll::{Occurrence, play_order, unroll};
// Moved to `technique` (#465), which the guitar engine shares; kept here for the callers.
pub use technique::{curve, harmonic, repeat};
