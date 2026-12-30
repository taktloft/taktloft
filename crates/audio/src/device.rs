// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine that drives a [`Graph`] from the output device's callback (`output.rs`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use cpal::{FromSample, SizedSample};

use crate::automation::Automation;
use crate::graph::{Command, Cue, Discard, Graph, Insert, InsertChange, NewInstrument};
use crate::output::{Output, Render, Stream};
use crate::sequence::Sequence;
use crate::stats::Stats;
use crate::{Error, MAX_BLOCK, alloc};

/// A running output stream that plays a [`Graph`].
pub struct Engine {
    stream: Stream,
    commands: rtrb::Producer<Command>,
    returned: rtrb::Consumer<Box<Graph>>,
    /// Cues and insert changes the audio thread is done with, to be freed here.
    trash: rtrb::Consumer<Discard>,
    /// Inserts the audio thread took out of the graph, until [`Engine::take_removed`].
    removed: Vec<Insert>,
    transport: Arc<Transport>,
    stats: Arc<Stats>,
    error_kinds: Arc<std::sync::atomic::AtomicU32>,
    sample_rate: f64,
    /// Whether the device's callback thread runs at real-time priority (see
    /// [`Engine::realtime`]).
    realtime: Arc<std::sync::atomic::AtomicU8>,
    realtime_workers: usize,
}

/// [`Engine::realtime`]: not known yet, granted, refused.
const REALTIME_PENDING: u8 = 0;
const REALTIME_GRANTED: u8 = 1;
const REALTIME_REFUSED: u8 = 2;

/// Used cues the audio thread can hand back before the main thread frees them.
const TRASH: usize = 16;

/// Where the audio thread is, published after every callback.
struct Transport {
    /// Frames played since the last cue.
    position: AtomicU64,
    playing: AtomicBool,
    /// Time from the callback to the moment its first frame is heard, in microseconds, as
    /// the driver reports it (0 if it doesn't).
    latency_us: AtomicU64,
    /// Frames the graph delays the music by ([`Graph::delay`]).
    delay: AtomicU64,
    /// When the first block after the last [`Engine::play`] is heard, in nanoseconds since
    /// `epoch` ([`NOT_YET`] until then): the callback's start plus the driver's latency.
    first_sound_ns: AtomicU64,
    epoch: Instant,
}

/// [`Transport::first_sound_ns`] before the first block after a play has been rendered.
const NOT_YET: u64 = u64::MAX;

impl Transport {
    fn new() -> Transport {
        Transport {
            position: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            latency_us: AtomicU64::new(0),
            delay: AtomicU64::new(0),
            first_sound_ns: AtomicU64::new(NOT_YET),
            epoch: Instant::now(),
        }
    }

    fn first_sound(&self) -> Option<Instant> {
        match self.first_sound_ns.load(Ordering::Acquire) {
            NOT_YET => None,
            ns => Some(self.epoch + Duration::from_nanos(ns)),
        }
    }
}

/// Bits for the error kinds the driver reported (see [`Engine::reported_errors`]).
const ERROR_KIND_NAMES: [&str; 6] = [
    "xrun",
    "real-time scheduling refused",
    "device not available",
    "stream invalidated",
    "device changed",
    "other",
];

fn error_bit(kind: cpal::ErrorKind) -> u32 {
    let index = match kind {
        cpal::ErrorKind::Xrun => 0,
        cpal::ErrorKind::RealtimeDenied => 1,
        cpal::ErrorKind::DeviceNotAvailable => 2,
        cpal::ErrorKind::StreamInvalidated => 3,
        cpal::ErrorKind::DeviceChanged => 4,
        _ => 5,
    };
    1 << index
}

/// The output couldn't be started. The graph is still there, for another try.
pub struct StartError {
    pub error: Error,
    pub graph: Graph,
}

impl std::fmt::Debug for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}

impl From<Box<StartError>> for Error {
    fn from(failed: Box<StartError>) -> Error {
        failed.error
    }
}

impl Engine {
    /// Starts the stream. The graph is paused; call [`Engine::play`].
    pub fn start(output: &Output, mut graph: Graph) -> Result<Engine, Box<StartError>> {
        graph.promote_workers();
        let realtime_workers = graph.realtime_workers();
        let (mut commands, command_rx) = rtrb::RingBuffer::new(64);
        let (return_tx, returned) = rtrb::RingBuffer::new(1);
        let (trash_tx, trash) = rtrb::RingBuffer::new(TRASH);
        let transport = Arc::new(Transport::new());
        let stats = Arc::new(Stats::new());
        let error_kinds = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let callback = Callback {
            // The graph comes as the first command, once the device has taken the stream: a
            // device that refuses it would drop it with the callback.
            graph: None,
            commands: command_rx,
            returned: return_tx,
            trash: trash_tx,
            held: None,
            transport: transport.clone(),
            stats: stats.clone(),
            sample_rate: f64::from(output.sample_rate()),
            channels: usize::from(output.channels()),
            left: vec![0.0; MAX_BLOCK],
            right: vec![0.0; MAX_BLOCK],
            last_start: None,
            last_frames: 0,
            awaiting_sound: false,
            thread_id: Arc::new(std::sync::atomic::AtomicI32::new(0)),
        };
        let realtime = Arc::new(std::sync::atomic::AtomicU8::new(REALTIME_PENDING));
        promote_callback_thread(&callback.thread_id, &realtime, &error_kinds);
        let error_stats = stats.clone();
        let error_bits = error_kinds.clone();
        let on_error = move |kind: cpal::ErrorKind| {
            error_bits.fetch_or(error_bit(kind), Ordering::Relaxed);
            if kind == cpal::ErrorKind::Xrun {
                error_stats.record_xrun();
            } else {
                error_stats.record_error();
            }
        };
        let stream = match output.start(callback, on_error) {
            Ok(stream) => stream,
            Err(error) => return Err(Box::new(StartError { error, graph })),
        };
        // The queue is new: there is room.
        let _ = commands.push(Command::Graph(Box::new(graph)));
        Ok(Engine {
            stream,
            commands,
            returned,
            trash,
            removed: Vec::new(),
            transport,
            stats,
            error_kinds,
            sample_rate: f64::from(output.sample_rate()),
            realtime,
            realtime_workers,
        })
    }

    /// How many of the graph's helper threads run at real-time priority.
    pub fn realtime_workers(&self) -> usize {
        self.realtime_workers
    }

    /// Whether the device's callback thread runs at real-time priority: `None` until that is
    /// known (shortly after the first callback) and on systems where the driver sets it
    /// (Windows, macOS). A refusal is also reported as "real-time scheduling refused".
    pub fn realtime(&self) -> Option<bool> {
        match self.realtime.load(Ordering::Acquire) {
            REALTIME_GRANTED => Some(true),
            REALTIME_REFUSED => Some(false),
            _ => None,
        }
    }

    pub fn stats(&self) -> &Arc<Stats> {
        &self.stats
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn play(&mut self) {
        self.empty_trash();
        self.transport
            .first_sound_ns
            .store(NOT_YET, Ordering::Release);
        let _ = self.commands.push(Command::Play);
    }

    /// When the first block after the last [`Engine::play`] is heard: the start of the
    /// callback that rendered it plus the driver's output latency (none if the driver doesn't
    /// report it). `None` until that callback has run.
    pub fn first_sound(&self) -> Option<Instant> {
        self.transport.first_sound()
    }

    pub fn pause(&mut self) {
        self.empty_trash();
        let _ = self.commands.push(Command::Pause);
    }

    /// Gives every track a new sequence (in track order), with the automation that goes with them, and moves to `position` frames,
    /// between two blocks. Returns false if the command queue is full.
    pub fn cue(&mut self, sequences: Vec<Sequence>, automation: Automation, position: u64) -> bool {
        self.empty_trash();
        self.commands
            .push(Command::Cue(Box::new(Cue {
                sequences,
                automation,
                position,
                at: None,
                keep_notes: false,
                instruments: Vec::new(),
            })))
            .is_ok()
    }

    /// Swaps in new sequences while the music plays, when the position reaches frame `at`
    /// (see [`Cue::at`]), without gaps in the position. Returns false if the queue is full.
    pub fn cue_at(&mut self, sequences: Vec<Sequence>, automation: Automation, at: u64) -> bool {
        self.cue_with(sequences, automation, at, Vec::new()).is_ok()
    }

    /// Like [`Engine::cue_at`], for sequences that go on from the end of the loop that plays
    /// now: what sounds there rings on (see [`Cue::keep_notes`]).
    pub fn cue_seamless(
        &mut self,
        sequences: Vec<Sequence>,
        automation: Automation,
        at: u64,
    ) -> bool {
        self.empty_trash();
        self.commands
            .push(Command::Cue(Box::new(Cue {
                sequences,
                automation,
                position: 0,
                at: Some(at),
                keep_notes: true,
                instruments: Vec::new(),
            })))
            .is_ok()
    }

    /// Like [`Engine::cue_at`], and the tracks' new `instruments` take over at frame `at` too
    /// (see [`Cue::instruments`]). The instruments are given back if the queue is full.
    pub fn cue_with(
        &mut self,
        sequences: Vec<Sequence>,
        automation: Automation,
        at: u64,
        instruments: Vec<NewInstrument>,
    ) -> Result<(), Vec<NewInstrument>> {
        self.empty_trash();
        self.commands
            .push(Command::Cue(Box::new(Cue {
                sequences,
                automation,
                position: 0,
                at: Some(at),
                keep_notes: false,
                instruments,
            })))
            .map_err(|rtrb::PushError::Full(command)| match command {
                Command::Cue(cue) => cue.instruments,
                _ => Vec::new(),
            })
    }

    /// Changes a chain of inserts of track `track` ([`crate::MASTER`] for the master chain),
    /// between two blocks, without the audio thread allocating or freeing anything. The
    /// insert is given back if the queue is full.
    pub fn add_insert(&mut self, track: usize, index: usize, insert: Insert) -> Result<(), Insert> {
        self.empty_trash();
        let change = InsertChange::Add {
            track,
            index,
            insert: Some(insert),
        };
        match self.commands.push(Command::Inserts(Box::new(change))) {
            Ok(()) => Ok(()),
            Err(rtrb::PushError::Full(Command::Inserts(change))) => match *change {
                InsertChange::Add { insert, .. } => Err(insert.expect("put in above")),
                _ => unreachable!(),
            },
            Err(_) => unreachable!(),
        }
    }

    /// Takes insert `id` out of a chain; it arrives in [`Engine::take_removed`] once the audio
    /// thread has done it. False if the queue is full.
    pub fn remove_insert(&mut self, track: usize, id: u64) -> bool {
        self.empty_trash();
        let change = InsertChange::Remove {
            track,
            id,
            removed: None,
        };
        self.commands
            .push(Command::Inserts(Box::new(change)))
            .is_ok()
    }

    /// Moves insert `id` to position `to` of its chain. False if the queue is full.
    pub fn route(&mut self, plan: Option<Box<crate::RoutePlan>>) -> bool {
        self.empty_trash();
        self.commands
            .push(Command::Inserts(Box::new(InsertChange::Routing(plan))))
            .is_ok()
    }
    pub fn move_insert(&mut self, track: usize, id: u64, to: usize) -> bool {
        self.empty_trash();
        self.commands
            .push(Command::Inserts(Box::new(InsertChange::Move {
                track,
                id,
                to,
            })))
            .is_ok()
    }

    /// The inserts the audio thread has taken out of the graph since the last call (removed
    /// ones, and ones that didn't fit), for their owner to shut down on this thread.
    pub fn take_removed(&mut self) -> Vec<Insert> {
        self.empty_trash();
        std::mem::take(&mut self.removed)
    }

    /// Frames played since the last cue, as of the last callback.
    pub fn position(&self) -> u64 {
        self.transport.position.load(Ordering::Acquire)
    }

    /// Whether the graph was playing in the last callback.
    pub fn is_playing(&self) -> bool {
        self.transport.playing.load(Ordering::Acquire)
    }

    /// Frames the music is heard after [`Engine::position`], because of the effects' delays
    /// ([`Graph::delay`]).
    pub fn delay(&self) -> u64 {
        self.transport.delay.load(Ordering::Acquire)
    }

    /// Seconds between a callback and when its first frame is heard, if the driver says.
    pub fn output_latency(&self) -> f64 {
        self.transport.latency_us.load(Ordering::Relaxed) as f64 * 1e-6
    }

    /// Frees the cues the audio thread has handed back and keeps the inserts.
    fn empty_trash(&mut self) {
        drain_trash(&mut self.trash, &mut self.removed);
    }

    /// The kinds of errors the driver has reported so far.
    pub fn reported_errors(&self) -> Vec<&'static str> {
        let bits = self.error_kinds.load(std::sync::atomic::Ordering::Relaxed);
        ERROR_KIND_NAMES
            .iter()
            .enumerate()
            .filter(|(i, _)| bits & (1 << i) != 0)
            .map(|(_, name)| *name)
            .collect()
    }

    /// Whether the device is gone (unplugged, switched off) or its stream ended for good: the
    /// music needs a new engine. A device the system changes by itself isn't lost.
    pub fn lost(&self) -> bool {
        let gone = error_bit(cpal::ErrorKind::DeviceNotAvailable)
            | error_bit(cpal::ErrorKind::StreamInvalidated);
        self.error_kinds.load(Ordering::Relaxed) & gone != 0
    }

    /// Stops processing and returns the graph, so its processors can be released on this
    /// thread.
    pub fn stop(self) -> Result<Graph, Error> {
        self.stop_with_removed().map(|(graph, _)| graph)
    }

    /// Like [`Engine::stop`], with the inserts the audio thread had taken out of the graph
    /// that no one has collected yet.
    pub fn stop_with_removed(mut self) -> Result<(Graph, Vec<Insert>), Error> {
        const TIMEOUT_MS: u64 = 2000;
        let _ = self.commands.push(Command::Shutdown);
        let deadline = Instant::now() + Duration::from_millis(TIMEOUT_MS);
        let graph = loop {
            if let Ok(graph) = self.returned.pop() {
                break Some(graph);
            }
            // A device that is gone asks for nothing any more.
            if self.lost() || Instant::now() > deadline {
                break None;
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        // The stream is gone, so the audio thread is done: whatever it left is in the trash.
        let Engine {
            stream,
            mut returned,
            mut trash,
            mut removed,
            ..
        } = self;
        // A callback that ends with its stream leaves the graph too.
        drop(stream);
        let graph = graph.or_else(|| returned.pop().ok());
        drain_trash(&mut trash, &mut removed);
        graph
            .map(|g| (*g, removed))
            .ok_or(Error::ShutdownTimeout(TIMEOUT_MS))
    }
}

/// Frees the cues in `trash` and collects the inserts in it.
fn drain_trash(trash: &mut rtrb::Consumer<Discard>, removed: &mut Vec<Insert>) {
    while let Ok(discard) = trash.pop() {
        if let Discard::Change(change) = discard {
            match *change {
                InsertChange::Remove { removed: r, .. } => removed.extend(r),
                InsertChange::Add { insert, .. } => removed.extend(insert),
                InsertChange::Move { .. } | InsertChange::Routing(_) => {}
            }
        }
    }
}

/// State owned by the audio callback.
struct Callback {
    graph: Option<Box<Graph>>,
    commands: rtrb::Consumer<Command>,
    returned: rtrb::Producer<Box<Graph>>,
    trash: rtrb::Producer<Discard>,
    /// Something used that didn't fit into `trash`; sent on the next callback.
    held: Option<Discard>,
    transport: Arc<Transport>,
    stats: Arc<Stats>,
    sample_rate: f64,
    channels: usize,
    left: Vec<f32>,
    right: Vec<f32>,
    last_start: Option<Instant>,
    last_frames: usize,
    /// A play command came; the next block the graph plays is the first one heard.
    awaiting_sound: bool,
    /// The callback thread's kernel id, published by the first callback (0 until then) so
    /// that another thread can give it real-time priority.
    thread_id: Arc<std::sync::atomic::AtomicI32>,
}

/// Linux: cpal's callback thread runs at normal priority unless the user may use SCHED_FIFO
/// (cpal's `realtime` feature only tries that). A helper thread waits for the first callback
/// to publish its thread id and promotes it, through rtkit if need be (`realtime.rs`), so the
/// callback never waits on D-Bus. Elsewhere the driver gives its thread a high priority.
fn promote_callback_thread(
    thread_id: &Arc<std::sync::atomic::AtomicI32>,
    realtime: &Arc<std::sync::atomic::AtomicU8>,
    error_kinds: &Arc<std::sync::atomic::AtomicU32>,
) {
    #[cfg(target_os = "linux")]
    {
        let (thread_id, state, error_kinds) =
            (thread_id.clone(), realtime.clone(), error_kinds.clone());
        let spawned = std::thread::Builder::new()
            .name("audio priority".to_string())
            .spawn(move || {
                let started = Instant::now();
                let tid = loop {
                    let tid = thread_id.load(Ordering::Acquire);
                    if tid != 0 {
                        break tid;
                    }
                    if started.elapsed() > Duration::from_secs(5) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                };
                let granted = crate::realtime::promote_thread(tid);
                if !granted {
                    error_kinds.fetch_or(
                        error_bit(cpal::ErrorKind::RealtimeDenied),
                        Ordering::Relaxed,
                    );
                }
                let granted = if granted {
                    REALTIME_GRANTED
                } else {
                    REALTIME_REFUSED
                };
                state.store(granted, Ordering::Release);
            });
        if spawned.is_err() {
            realtime.store(REALTIME_REFUSED, Ordering::Release);
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (thread_id, realtime, error_kinds);
}

impl Render for Callback {
    fn render<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T], latency: Duration) {
        #[cfg(target_os = "linux")]
        if self.thread_id.load(Ordering::Relaxed) == 0 {
            self.thread_id
                .store(crate::realtime::current_thread_id(), Ordering::Release);
        }
        self.transport
            .latency_us
            .store(latency.as_micros() as u64, Ordering::Relaxed);
        self.run(data);
    }
}

impl Drop for Callback {
    /// The stream ended without a [`Command::Shutdown`] (its device is gone): the graph goes
    /// back to the main thread all the same, with the plugins in it.
    fn drop(&mut self) {
        while let Ok(command) = self.commands.pop() {
            if let Command::Graph(graph) = command {
                self.graph = Some(graph);
            }
        }
        if let Some(mut graph) = self.graph.take() {
            graph.stop();
            let _ = self.returned.push(graph);
        }
    }
}

impl Callback {
    fn run<T>(&mut self, data: &mut [T])
    where
        T: SizedSample + FromSample<f32>,
    {
        let start = Instant::now();
        alloc::set_audio_thread(true);
        let frames = data.len() / self.channels;

        if let Some(used) = self.held.take()
            && let Err(rtrb::PushError::Full(used)) = self.trash.push(used)
        {
            self.held = Some(used);
        }
        while let Ok(command) = self.commands.pop() {
            match command {
                Command::Play | Command::Pause => {
                    let play = matches!(command, Command::Play);
                    self.awaiting_sound = play;
                    if let Some(graph) = &mut self.graph {
                        graph.set_playing(play);
                    }
                }
                Command::Cue(mut cue) => {
                    if self.held.is_some() {
                        // The main thread hasn't emptied the trash for TRASH cues: keep
                        // the current sequences rather than free memory here. The cue is
                        // lost; forgetting it leaks its sequences instead of freeing them
                        // on this thread.
                        std::mem::forget(cue);
                        continue;
                    }
                    let discard = match &mut self.graph {
                        Some(graph) if cue.at.is_some() => graph.schedule(cue),
                        Some(graph) => {
                            graph.cue(&mut cue);
                            Some(cue)
                        }
                        None => Some(cue),
                    };
                    if let Some(cue) = discard
                        && let Err(rtrb::PushError::Full(used)) = self.trash.push(Discard::Cue(cue))
                    {
                        self.held = Some(used);
                    }
                }
                Command::Inserts(mut change) => {
                    if self.held.is_some() {
                        // As for cues: leaking beats freeing a plugin on this thread.
                        std::mem::forget(change);
                        continue;
                    }
                    if let Some(graph) = &mut self.graph {
                        graph.change_inserts(&mut change);
                    }
                    if let Err(rtrb::PushError::Full(used)) =
                        self.trash.push(Discard::Change(change))
                    {
                        self.held = Some(used);
                    }
                }
                Command::Graph(graph) => {
                    // Comes once, before anything else: there is none to free here.
                    if self.graph.is_none() {
                        self.graph = Some(graph);
                    }
                }
                Command::Shutdown => {
                    if let Some(mut graph) = self.graph.take() {
                        graph.stop();
                        // Moves a pointer; the queue's slot was allocated up front.
                        if let Err(rtrb::PushError::Full(graph)) = self.returned.push(graph) {
                            // Cannot happen (capacity 1, pushed once); keep it rather than
                            // freeing plugin memory on this thread.
                            self.graph = Some(graph);
                        }
                    }
                }
            }
        }

        match &mut self.graph {
            None => data.fill(T::EQUILIBRIUM),
            Some(graph) => {
                graph.start();
                let mut done = 0;
                while done < frames {
                    let n = (frames - done).min(MAX_BLOCK);
                    let (l, r) = (&mut self.left[..n], &mut self.right[..n]);
                    let dropped = graph.render(l, r);
                    self.stats.record_dropped_events(dropped);
                    let out = &mut data[done * self.channels..(done + n) * self.channels];
                    for (i, frame) in out.chunks_exact_mut(self.channels).enumerate() {
                        frame[0] = T::from_sample(l[i]);
                        if self.channels > 1 {
                            frame[1] = T::from_sample(r[i]);
                        }
                        for sample in frame.iter_mut().skip(2) {
                            *sample = T::EQUILIBRIUM;
                        }
                    }
                    done += n;
                }
            }
        }

        if let Some(graph) = &mut self.graph {
            if self.held.is_none()
                && let Some(cue) = graph.take_applied()
                && let Err(rtrb::PushError::Full(used)) = self.trash.push(Discard::Cue(cue))
            {
                self.held = Some(used);
            }
            self.transport
                .position
                .store(graph.position(), Ordering::Release);
            self.transport
                .delay
                .store(u64::from(graph.delay()), Ordering::Release);
            self.transport
                .playing
                .store(graph.is_playing(), Ordering::Release);
            if self.awaiting_sound && graph.is_playing() {
                self.awaiting_sound = false;
                let latency = self.transport.latency_us.load(Ordering::Relaxed);
                let heard =
                    start.duration_since(self.transport.epoch) + Duration::from_micros(latency);
                self.transport
                    .first_sound_ns
                    .store(heard.as_nanos() as u64, Ordering::Release);
            }
        }
        alloc::set_audio_thread(false);
        let late = self.last_start.is_some_and(|last| {
            let expected = self.last_frames as f64 / self.sample_rate;
            start.duration_since(last).as_secs_f64() > expected * 1.5 + 0.001
        });
        self.last_start = Some(start);
        self.last_frames = frames;
        let busy = start.elapsed().as_nanos() as u64;
        self.stats
            .record_callback(frames as u64, busy, self.sample_rate, late);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A callback with an empty graph, driven without a device.
    fn callback() -> (Callback, rtrb::Producer<Command>, Arc<Transport>) {
        let (commands, command_rx) = rtrb::RingBuffer::new(8);
        let (return_tx, _returned) = rtrb::RingBuffer::new(1);
        let (trash_tx, _trash) = rtrb::RingBuffer::new(TRASH);
        let transport = Arc::new(Transport::new());
        let callback = Callback {
            graph: Some(Box::new(Graph::with_workers(Vec::new(), Vec::new(), 0))),
            commands: command_rx,
            returned: return_tx,
            trash: trash_tx,
            held: None,
            transport: transport.clone(),
            stats: Arc::new(Stats::new()),
            sample_rate: 48_000.0,
            channels: 2,
            left: vec![0.0; MAX_BLOCK],
            right: vec![0.0; MAX_BLOCK],
            last_start: None,
            last_frames: 0,
            awaiting_sound: false,
            thread_id: Arc::new(std::sync::atomic::AtomicI32::new(0)),
        };
        (callback, commands, transport)
    }

    #[test]
    fn first_sound_is_the_first_block_played_after_play_plus_the_drivers_latency() {
        let (mut callback, mut commands, transport) = callback();
        let mut data = vec![0.0_f32; 256];
        // Paused: no sound yet.
        callback.run(&mut data);
        assert_eq!(transport.first_sound(), None);

        transport.latency_us.store(10_000, Ordering::Relaxed);
        let before = Instant::now();
        assert!(commands.push(Command::Play).is_ok());
        callback.run(&mut data);
        let heard = transport
            .first_sound()
            .expect("set by the first block played");
        assert!(heard >= before + Duration::from_millis(10));
        assert!(heard <= Instant::now() + Duration::from_millis(10));

        // Later blocks don't move it; a pause and the next play wait for a new first block.
        callback.run(&mut data);
        assert_eq!(transport.first_sound(), Some(heard));
        assert!(commands.push(Command::Pause).is_ok());
        callback.run(&mut data);
        assert_eq!(transport.first_sound(), Some(heard));
    }
}
