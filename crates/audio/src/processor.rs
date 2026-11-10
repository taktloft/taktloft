// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What runs on the audio thread: anything that turns events and audio into audio.

use std::any::Any;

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
    /// Release every sounding note (transport stopped).
    AllNotesOff,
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

    /// Called once after the last [`Processor::process`].
    fn stop(&mut self) {}

    /// Hands the processor back to its owner on the main thread, which downcasts it (a
    /// plugin host deactivates the plugin there).
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send>;
}
