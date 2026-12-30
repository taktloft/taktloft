// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What runs on the audio thread: anything that turns events and audio into audio.

use std::any::Any;

/// The action table a sequence can carry for its instrument ([`EventKind::Action`]).
pub type Actions = dyn Any + Send + Sync;

/// How far a [`EventKind::PitchBend`] can bend a note, in semitones, either way. Instruments
/// set their bend range to this.
pub const BEND_RANGE: f32 = 12.0;

/// An event for an instrument, `frame` frames into the current block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub frame: u32,
    pub kind: EventKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventKind {
    /// `velocity` is 0.0–1.0.
    NoteOn {
        channel: u8,
        key: u8,
        velocity: f32,
    },
    NoteOff {
        channel: u8,
        key: u8,
    },
    /// Release every sounding note (transport stopped). Pitch bend and expression go back to
    /// their rest values on every channel, and the sustain pedal comes up.
    AllNotesOff,
    /// Bends every note sounding on `channel` (and those that start there next) by
    /// `semitones`, up or down; at most [`BEND_RANGE`] either way. It stays until the next
    /// pitch bend on the channel.
    PitchBend {
        channel: u8,
        semitones: f32,
    },
    /// The loudness of `channel`'s notes as a factor from 0.0 to 1.0 (MIDI expression, CC 11):
    /// fades and swells. It stays until the next one.
    Expression {
        channel: u8,
        value: f32,
    },
    /// The sustain pedal of `channel` goes down or comes up (MIDI CC 64, #238): notes that end
    /// while it is down ring until it comes up.
    Sustain {
        channel: u8,
        on: bool,
    },
    /// An instrument's own kind of event: entry `index` of the action table its sequence
    /// carries (e.g. a string of the guitar engine plucked, bent or damped). Instruments that
    /// don't know the table ignore it.
    Action {
        index: u32,
    },
    /// A General MIDI instrument switches to another sound on every channel it plays (bank
    /// select and program change; #487): notes that sound keep theirs and end as they would,
    /// the next ones play the new one, so the switch doesn't click. On the drum channel
    /// `bank` is 128 and `program` the kit. Other instruments ignore it.
    Preset {
        bank: u8,
        program: u8,
    },
}

/// A processing node: a built-in instrument, a plugin, an effect.
///
/// Processing is in place on a stereo block: `left` and `right` hold the input (silence for
/// an instrument) and receive the output. Every method except [`Processor::into_any`] runs on
/// the audio thread and must not allocate, lock or block.
pub trait Processor: Send + 'static {
    fn name(&self) -> &str;

    /// Called once before the first [`Processor::process`] (CLAP `start_processing`, VST3
    /// `setProcessing(true)`).
    fn start(&mut self) {}

    /// `events` are sorted by frame; every frame is less than `left.len()`, and `left` and
    /// `right` have the same length, at most [`crate::MAX_BLOCK`].
    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]);

    /// Like [`Processor::process`], with the action table of the track's sequence (if it has
    /// one) that [`EventKind::Action`] events refer to. The default ignores the table.
    fn process_actions(
        &mut self,
        events: &[Event],
        actions: Option<&Actions>,
        left: &mut [f32],
        right: &mut [f32],
    ) {
        let _ = actions;
        self.process(events, left, right);
    }

    /// Called once after the last [`Processor::process`].
    fn stop(&mut self) {}

    /// Hands the processor back to its owner on the main thread, which downcasts it (a
    /// plugin host deactivates the plugin there).
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send>;
}
