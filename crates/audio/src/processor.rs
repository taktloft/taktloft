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
    fn automate(&mut self, _id: u32, _value: f64) {}
    fn split_drums(&mut self, _mask: u128) {}
    fn drum_image(&mut self, _image: &[Option<bool>; 128]) {}
    fn drum_keys(&mut self, _keys: Option<&[u8; 128]>) {}
    /// Per-articulation mix, before the drum bus. Other instruments receive scaled MIDI hits.
    fn drum_gains(&mut self, _gains: Option<&[f32; 128]>) -> bool {
        false
    }
    /// How loud the strip of each split drum is (1.0: unity, 0.0: muted), for what the drums
    /// share inside the instrument, such as the room: a muted drum must not be heard there.
    fn drum_room(&mut self, _gains: &[f32; 128]) {}
    /// Per key: stereo peak and sum of squares in the just-rendered block.
    fn drum_levels(&self) -> Option<&crate::DrumLevels> {
        None
    }
    /// One bit per mono output: main at bit zero, then up to 63 extra pairs.
    fn mono_outputs(&self) -> u64 {
        0
    }
    /// Additional instrument pairs in mixer order. Pair one is returned by process itself.
    fn output_names(&self) -> &[String] {
        &[]
    }
    /// Last processed block, valid until the next process call. Mono appears on both sides.
    fn output(&self, _pair: usize) -> Option<(&[f32], &[f32])> {
        None
    }
    /// An independent mono/stereo detector input, valid for one block.
    fn has_sidechain(&self) -> bool {
        false
    }
    fn sidechain(&mut self, _left: &[f32], _right: &[f32]) {}
    /// Song time at the beginning of the next audio block.
    fn set_transport(&mut self, _time: Transport) {}
    fn name(&self) -> &str;

    /// Additional delay to align at the mix bus. None uses the insert's fixed
    /// value. Only read an atomic or cached value here, never query a plugin.
    fn latency_frames(&self) -> Option<u32> {
        None
    }

    /// Called once before the first [`Processor::process`] (CLAP `start_processing`, VST3
    /// `setProcessing(true)`).
    fn start(&mut self) {}

    /// Offline renderers need every result even when rendering faster than real time.
    fn set_offline(&mut self, _offline: bool) {}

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

    /// Instead of [`Processor::process`] while nothing is to be heard of it (it is bypassed, or no
    /// graph runs): takes over values that wait and tells what it has to tell, without sound.
    fn idle(&mut self) {}

    /// Called once after the last [`Processor::process`].
    fn stop(&mut self) {}

    /// Hands the processor back to its owner on the main thread, which downcasts it (a
    /// plugin host deactivates the plugin there).
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send>;
}

/// Musical time at a block boundary. All beat values are quarter notes.
/// An empty loop range means looping is disabled.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transport {
    pub bpm: f64,
    pub seconds: f64,
    pub beats: f64,
    pub bar_start: f64,
    pub bar: i32,
    pub numerator: u8,
    pub denominator: u8,
    pub loop_beats: [f64; 2],
    pub loop_seconds: [f64; 2],
    pub playing: bool,
}

/// Immutable per-cue timing data, prepared outside the audio thread.
pub trait PluginClock: Send + Sync + std::fmt::Debug {
    fn score_position(&self, t: Transport) -> f64 {
        t.beats / 4.
    }
    fn at(&self, local_frame: u64, playing: bool) -> Transport;
}
