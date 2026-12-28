// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The audio engine: device output, the processing graph and the transport.
//!
//! **Status: spike S3** (plan §17, ADR 0002). The pieces are the real design in miniature:
//!
//! - The audio callback is the clock (plan §10.3): each callback advances the transport by the
//!   number of frames the device asks for, and the [`Sequence`] of each track emits the events
//!   that fall into that window, sample-accurately.
//! - Nothing on the audio thread allocates, locks or does I/O (plan §12.1). The main thread
//!   talks to it through wait-free queues ([`Command`]); the graph travels back to the main
//!   thread on shutdown so plugins are deactivated there, not on the audio thread.
//! - [`Stats`] are updated with atomics from the callback, so the load can be watched live.
//!
//! - Tracks render in parallel on worker threads, summed in track order (M1; `pool.rs`).
//! - The mixer (`mixer.rs`): volume, pan, mute and solo per track and a master volume, shared
//!   with the main thread as atomics and smoothed on the audio thread.
//!
//! - Sound input (`input.rs`): what a device records, handed to another thread through a
//!   wait-free queue; the tuner listens to it (#202).
//!
//! - Automation (`automation.rs`): volume and pan curves per track and for the master, evaluated
//!   once per block and fed into the same smoothing (ADR 0008).
//!
//! The graph aligns plugin paths before mixing. Not yet: swapping the graph while playing. The playback
//! compiler (score → notes, plan §12.2) is `crates/playback`.

mod alloc;
mod automation;
mod device;
mod drumlanes;
#[cfg(windows)]
mod exclusive;
mod fake;
mod fake_input;
mod graph;
mod input;
mod mixer;
mod output;
#[cfg(any(windows, test))]
mod pcm;
mod pool;
mod processor;
mod realtime;
mod sequence;
mod stats;

pub use alloc::{CountingAllocator, audio_thread_allocations, is_audio_thread, set_audio_thread};
pub use automation::{Automation, Knot, Lane, Levels, Param};
pub use device::{Engine, StartError};
pub use drumlanes::{DRUM_PAIR, DrumLanes, DrumLevels};
pub use fake::{FakeDevice, FakeOutputs};
pub use fake_input::{FakeInput, FakeInputs, FakeString, strum};
pub use graph::{
    AudioSend, BUS_BASE, BUS_COUNT, Command, Cue, Discard, Graph, Insert, InsertChange,
    MAX_INSERTS, NewInstrument, PluginLane, RoutePlan, Routing, Silence, Track, is_bus,
};
pub use input::{Input, InputInfo, InputProblem, InputRequest, InputStream, input_choices};
pub use mixer::{DrumReading, MASTER, MIN_DB, Mixer, db_to_gain, gain_to_db, pan_gains};
pub use output::{DeviceInfo, Fallback, Output, OutputRequest, device_choices, list_devices};
pub use processor::{Actions, BEND_RANGE, Event, EventKind, PluginClock, Processor, Transport};
pub use sequence::{Control, ControlKind, Note, Sequence};
pub use stats::{Stats, StatsSnapshot};

/// The largest number of frames any processor is asked to process at once. Device buffers
/// larger than this are split. Plugins are activated with this as their maximum block size.
pub const MAX_BLOCK: usize = 1024;

/// Errors of the audio engine.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("audio device: {0}")]
    Device(#[from] cpal::Error),
    #[cfg(windows)]
    #[error("audio device: {0}")]
    Exclusive(#[from] wasapi::WasapiError),
    #[error("no audio host named {0:?} (available: {1})")]
    UnknownHost(String, String),
    #[error("no audio device matching {0:?}")]
    NoDevice(String),
    #[error("the music is playing")]
    Busy,
    #[error("the device offers no format we can use ({0})")]
    NoFormat(String),
    #[error("the audio thread did not hand back the graph within {0} ms")]
    ShutdownTimeout(u64),
}
