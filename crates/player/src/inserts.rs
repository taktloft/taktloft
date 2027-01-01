// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plugin inserts (VST3 and CLAP effects) on tracks and on the master.
//!
//! ```text
//!  main thread (Player) ──requests──▶ plugin host thread: owns every `plugins::Plugin`,
//!        │                             loads/unloads them, opens editors, runs the
//!        │ Insert (processor)          plugins' main loop (windows, timers, callbacks)
//!        ▼
//!  audio thread: the processors, in `Track::inserts`
//! ```
//!
//! A plugin has a main-thread half (editor, parameters, life cycle) and a processor that
//! runs on the audio thread (ADR 0002). The halves live on different threads, so the player
//! keeps a thread for the first: the *plugin host thread*. It is the "main thread" the
//! plugins see: it loads them, runs [`plugins::MainLoop`] while any plugin is loaded, opens
//! and closes editor windows, and deactivates plugins when their inserts are removed. The
//! host thread idles (blocked, no polling) while nothing is loaded.
//!
//! The inserts of the open song belong to the [`Inserts`] of the player and survive every
//! play, re-compile and graph rebuild, like the mixer ([`crate::MixState`]). While no engine
//! runs their processors are parked here; the next graph takes them. While one runs they
//! are in the graph, and changes reach it as [`audio::InsertChange`]s without the audio
//! thread allocating or freeing anything.
//!
//! A track's *instrument* can be a plugin too (ADR 0006): [`Inserts::load_instrument`]. It
//! lives on the same host thread and in the same id space, so editor and state requests work
//! the same; it is parked here while no graph runs, and the graph that stops hands it back
//! ([`audio::Graph::take_instruments`]).
//!
//! Plugin state is saved with the song's other settings ([`crate::saved`]): the host thread
//! asks each plugin for its state ([`Inserts::export`]) and hands it back to a plugin loaded
//! again ([`Inserts::load_state`]).
//!
//! The built-in amp ("Taktloft Amp", [`crate::ampinsert`]) is an insert too: it has no plugin
//! on the host thread, its processor is made here, and its settings are structured values
//! that are saved with the song rather than a state blob (issue #382). Its latency is
//! compensated by the guitar sequences ([`Inserts::latency`]); on a bus, where no sequence
//! can start early, the graph delays the other channels instead.
//!
//! The Windows desktop isolates external plugins. A shared fault flag lets the UI report a failed worker.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use audio::{Insert, MASTER, MAX_BLOCK, MAX_INSERTS, Processor, is_bus};
use plugins::{AudioSetup, Format, HostInfo, MainLoop, Plugin, PluginInfo};

use crate::SoundChoice;
use crate::ampinsert::{AMP_FORMAT, AMP_KEY, AMP_NAME, AmpHandle, AmpSettings};
use crate::saved::{SavedInsert, SavedSound};

/// IDs of built-in amps have this bit, those of plugins don't; all are below 2^53, which a
/// number in the UI holds exactly. Songs keep them (#922), so they are drawn at random: no two
/// inserts of a song get the same, whenever they were added.
const FIRST_AMP_ID: u64 = 1 << 52;

/// A new ID for an insert: the built-in amp or a plugin.
pub(crate) fn new_id(amp: bool) -> u64 {
    use std::hash::{BuildHasher, RandomState};
    let random = RandomState::new().hash_one(0u64) % FIRST_AMP_ID;
    if amp { random | FIRST_AMP_ID } else { random }
}

/// What the plugin host thread is asked to do.
enum Request {
    Load {
        id: u64,
        info: PluginInfo,
        rate: f64,
        reply: Sender<Result<Loaded, String>>,
    },
    /// Deactivates plugin `id`, with its processor back from the audio side if there is one.
    Unload {
        id: u64,
        processor: Option<Box<dyn Any + Send>>,
    },
    OpenEditor {
        id: u64,
        reply: Sender<Result<(), String>>,
    },
    CloseEditor {
        id: u64,
    },
    /// The ids of the plugins whose editor is open.
    OpenEditors {
        reply: Sender<Vec<u64>>,
    },
    /// The state of plugin `id` (none if it has none).
    Parameters {
        id: u64,
        reply: Sender<Vec<(u32, String, f64, bool)>>,
    },
    SaveState {
        id: u64,
        reply: Sender<Option<Vec<u8>>>,
    },
    /// Restores a state into plugin `id`; whether the plugin took it.
    LoadState {
        id: u64,
        state: Vec<u8>,
        reply: Sender<bool>,
    },
}

/// A plugin the host thread has loaded: its processor goes to the audio side.
struct Loaded {
    id: u64,
    processor: Box<dyn Processor>,
    name: String,
    latency: u32,
    has_editor: bool,
    sidechain: bool,
    fault: Option<Arc<AtomicBool>>,
}

/// The plugin host thread.
struct Host {
    requests: Option<Sender<Request>>,
    thread: Option<JoinHandle<()>>,
}

fn host_info() -> HostInfo {
    HostInfo {
        name: "Taktloft".into(),
        vendor: "Taktloft".into(),
        url: "https://github.com/taktloft/taktloft".into(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}

impl Host {
    fn start() -> Host {
        let (requests, receiver) = channel();
        let thread = std::thread::Builder::new()
            .name("plugin host".into())
            .spawn(move || host_thread(receiver))
            .expect("the plugin host thread starts");
        Host {
            requests: Some(requests),
            thread: Some(thread),
        }
    }

    fn send(&self, request: Request) -> bool {
        self.requests
            .as_ref()
            .is_some_and(|requests| requests.send(request).is_ok())
    }

    fn load(&self, id: u64, info: &PluginInfo, rate: f64) -> Result<Loaded, String> {
        let (reply, answer) = channel();
        let sent = self.send(Request::Load {
            id,
            info: info.clone(),
            rate,
            reply,
        });
        if !sent {
            return Err("the plugin host stopped".into());
        }
        answer
            .recv()
            .unwrap_or_else(|_| Err("the plugin host stopped".into()))
    }

    fn unload(&self, id: u64, processor: Option<Box<dyn Processor>>) {
        self.send(Request::Unload {
            id,
            processor: processor.map(|p| p.into_any()),
        });
    }

    fn open_editor(&self, id: u64) -> Result<(), String> {
        let (reply, answer) = channel();
        if !self.send(Request::OpenEditor { id, reply }) {
            return Err("the plugin host stopped".into());
        }
        answer
            .recv()
            .unwrap_or_else(|_| Err("the plugin host stopped".into()))
    }

    fn save_state(&self, id: u64) -> Option<Vec<u8>> {
        let (reply, answer) = channel();
        if !self.send(Request::SaveState { id, reply }) {
            return None;
        }
        answer.recv().ok().flatten()
    }

    fn load_state(&self, id: u64, state: Vec<u8>) -> bool {
        let (reply, answer) = channel();
        if !self.send(Request::LoadState { id, state, reply }) {
            return false;
        }
        answer.recv().unwrap_or(false)
    }

    fn open_editors(&self) -> Vec<u64> {
        let (reply, answer) = channel();
        if self.send(Request::OpenEditors { reply }) {
            answer.recv().unwrap_or_default()
        } else {
            Vec::new()
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // Closing the channel ends the thread's loop, which shuts down what is left.
        self.requests = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// How often the host thread services editors and plugin timers while plugins are loaded.
const TICK: Duration = Duration::from_millis(10);

/// What the host thread owns: the plugins, in the order of `ids`.
struct HostState {
    main_loop: MainLoop,
    ids: Vec<u64>,
    plugins: Vec<Plugin>,
}

impl HostState {
    fn index(&self, id: u64) -> Option<usize> {
        self.ids.iter().position(|&x| x == id)
    }

    fn handle(&mut self, request: Request) {
        match request {
            Request::Load {
                id,
                info,
                rate,
                reply,
            } => {
                let setup = AudioSetup {
                    sample_rate: rate,
                    max_frames: MAX_BLOCK as u32,
                };
                let result = Plugin::load(&info, &host_info(), setup)
                    .map(|(plugin, processor)| {
                        let loaded = Loaded {
                            sidechain: processor.has_sidechain(),
                            id,
                            processor,
                            name: plugin.name().to_string(),
                            latency: plugin.latency(),
                            has_editor: plugin.has_editor(),
                            fault: plugin.fault_flag(),
                        };
                        self.ids.push(id);
                        self.plugins.push(plugin);
                        loaded
                    })
                    .map_err(|e| e.to_string());
                let _ = reply.send(result);
            }
            Request::Parameters { id, reply } => {
                let params = self
                    .index(id)
                    .map(|i| self.plugins[i].parameters())
                    .unwrap_or_default();
                let _ = reply.send(params);
            }
            Request::Unload { id, processor } => {
                if let Some(i) = self.index(id) {
                    self.ids.remove(i);
                    self.plugins
                        .remove(i)
                        .shutdown(&mut self.main_loop, processor);
                }
            }
            Request::OpenEditor { id, reply } => {
                let result = match self.index(id) {
                    Some(i) if self.plugins[i].editor_is_open() => Ok(()),
                    Some(i) => self
                        .main_loop
                        .open_editor(&mut self.plugins[i])
                        .map_err(|e| e.to_string()),
                    None => Err("no such plugin".into()),
                };
                let _ = reply.send(result);
            }
            Request::CloseEditor { id } => {
                if let Some(i) = self.index(id) {
                    self.main_loop.close_editor(&mut self.plugins[i]);
                }
            }
            Request::SaveState { id, reply } => {
                let state = self.index(id).and_then(|i| self.plugins[i].save_state());
                let _ = reply.send(state);
            }
            Request::LoadState { id, state, reply } => {
                let taken = self
                    .index(id)
                    .is_some_and(|i| self.plugins[i].load_state(&state));
                let _ = reply.send(taken);
            }
            Request::OpenEditors { reply } => {
                let open = self
                    .ids
                    .iter()
                    .zip(&self.plugins)
                    .filter(|(_, p)| p.editor_is_open())
                    .map(|(id, _)| *id)
                    .collect();
                let _ = reply.send(open);
            }
        }
    }
}

fn host_thread(receiver: Receiver<Request>) {
    let mut state = HostState {
        main_loop: MainLoop::new(),
        ids: Vec::new(),
        plugins: Vec::new(),
    };
    loop {
        if state.plugins.is_empty() {
            // Nothing to service: sleep until asked.
            match receiver.recv() {
                Ok(request) => state.handle(request),
                Err(_) => break,
            }
        }
        loop {
            match receiver.try_recv() {
                Ok(request) => state.handle(request),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    state.shutdown();
                    return;
                }
            }
        }
        if !state.plugins.is_empty() {
            state.main_loop.run_once(&mut state.plugins, TICK);
        }
    }
    state.shutdown();
}

impl HostState {
    /// The player went away: its processors are gone with the engine, so plugins shut down
    /// without them.
    fn shutdown(self) {
        let HostState {
            mut main_loop,
            plugins,
            ..
        } = self;
        for plugin in plugins {
            plugin.shutdown(&mut main_loop, None);
        }
    }
}

/// One insert as the UI sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertView {
    pub id: u64,
    pub name: String,
    /// `VST3`, `CLAP` or `built-in`.
    pub format: &'static str,
    /// The built-in amp's settings (none for a plugin).
    pub amp: Option<AmpSettings>,
    pub bypass: bool,
    /// The plugin's reported latency in frames.
    pub latency: u32,
    pub has_editor: bool,
    pub crashed: bool,
    pub sidechain: bool,
    pub editor_open: bool,
}

/// An instrument plugin as the UI sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct InstrumentView {
    pub id: u64,
    pub name: String,
    pub format: Format,
    /// The plugin's catalog key.
    pub key: String,
    pub has_editor: bool,
    pub crashed: bool,
    pub editor_open: bool,
}

/// What an insert is.
enum Source {
    Plugin(PluginInfo),
    Amp(AmpHandle),
}

/// An insert of the song, or a track's instrument plugin.
struct Entry {
    mono_outputs: u64,
    outputs: Vec<String>,
    id: u64,
    name: String,
    format: Format,
    source: Source,
    bypass: Arc<AtomicBool>,
    latency: u32,
    has_editor: bool,
    sidechain: bool,
    fault: Option<Arc<AtomicBool>>,
    /// The processor while no graph holds it.
    parked: Option<Box<dyn Processor>>,
}

/// The inserts of the open song: per track (and [`MASTER`]) a chain, in processing order.
pub struct Inserts {
    host: Host,
    chains: BTreeMap<usize, Vec<Entry>>,
    /// The instrument plugins, by track.
    instruments: BTreeMap<usize, Entry>,
    /// Sample rate the plugins were activated for.
    rate: Option<u32>,
    /// Inserts removed from the running graph that haven't come back yet.
    leaving: Vec<u64>,
}

impl Default for Inserts {
    fn default() -> Inserts {
        Inserts::new()
    }
}

impl Inserts {
    /// No inserts; the plugin host thread starts when the first plugin is loaded.
    pub fn new() -> Inserts {
        Inserts {
            host: Host {
                requests: None,
                thread: None,
            },
            chains: BTreeMap::new(),
            instruments: BTreeMap::new(),
            rate: None,
            leaving: Vec::new(),
        }
    }

    fn host(&mut self) -> &Host {
        if self.host.requests.is_none() {
            self.host = Host::start();
        }
        &self.host
    }

    pub fn is_empty(&self) -> bool {
        self.chains.values().all(Vec::is_empty) && self.instruments.is_empty()
    }

    pub fn len(&self, track: usize) -> usize {
        self.chains.get(&track).map_or(0, Vec::len)
    }

    /// The sample rate the loaded plugins are activated for.
    pub fn rate(&self) -> Option<u32> {
        self.rate
    }

    /// The chain of `track` ([`MASTER`] for the master), for the UI.
    pub fn view(&self, track: usize, open: &[u64]) -> Vec<InsertView> {
        self.chains.get(&track).map_or_else(Vec::new, |chain| {
            chain
                .iter()
                .map(|e| InsertView {
                    id: e.id,
                    name: e.name.clone(),
                    format: match &e.source {
                        Source::Plugin(_) => e.format.name(),
                        Source::Amp(_) => AMP_FORMAT,
                    },
                    amp: e.amp_settings(),
                    bypass: e.crashed() || e.bypass.load(Relaxed),
                    latency: if e.crashed() { 0 } else { e.latency },
                    has_editor: e.has_editor && !e.crashed(),
                    crashed: e.crashed(),
                    sidechain: e.sidechain,
                    editor_open: !e.crashed() && open.contains(&e.id),
                })
                .collect()
        })
    }

    /// Every insert with its plugin's state, for saving with the song: chains in track order
    /// (the master last), each in processing order.
    pub fn export(&self) -> Vec<SavedInsert> {
        self.export_tracks(None)
    }

    pub(crate) fn export_tracks(&self, selected: Option<usize>) -> Vec<SavedInsert> {
        self.export_selected(selected, None)
    }
    pub(crate) fn export_selected(
        &self,
        selected: Option<usize>,
        only: Option<u64>,
    ) -> Vec<SavedInsert> {
        let mut tracks: Vec<usize> = self
            .chains
            .keys()
            .copied()
            .filter(|t| selected.is_none_or(|id| id == *t))
            .collect();
        // The master chain's key is the largest number; keep it last.
        tracks.sort_unstable();
        tracks
            .into_iter()
            .flat_map(|track| self.chains[&track].iter().map(move |e| (track, e)))
            .filter(|(_, e)| only.is_none_or(|id| e.id == id))
            .map(|(track, e)| SavedInsert {
                id: e.id,
                track,
                name: e.name.clone(),
                key: e.key(),
                bypass: e.bypass.load(Relaxed),
                state: match e.source {
                    Source::Plugin(_) => self.host.save_state(e.id),
                    Source::Amp(_) => None,
                },
                amp: e.amp_settings(),
            })
            .collect()
    }

    /// List automatable parameters. An id of zero selects the instrument.
    pub fn parameters(&self, track: usize, id: u64) -> Vec<(u32, String, f64, bool)> {
        let Some(id) = (if id == 0 {
            self.instruments.get(&track).map(|e| e.id)
        } else {
            self.find(id).filter(|(t, _)| *t == track).map(|_| id)
        }) else {
            return vec![];
        };
        let (reply, answer) = channel();
        if !self.host.send(Request::Parameters { id, reply }) {
            return vec![];
        }
        answer.recv().unwrap_or_default()
    }
    /// Restore state saved by the plugin.
    pub fn load_state(&self, id: u64, state: &[u8]) -> bool {
        self.has(id) && self.host.load_state(id, state.to_vec())
    }

    /// Whether `id` is an insert or an instrument of the song.
    fn has(&self, id: u64) -> bool {
        self.find(id).is_some() || self.instruments.values().any(|e| e.id == id)
    }

    pub(crate) fn mono(&self, id: usize, source: Option<(usize, usize)>, default: bool) -> bool {
        if let Some(last) = self.chains.get(&id).and_then(|chain| {
            chain
                .iter()
                .rev()
                .find(|e| !e.bypass.load(Relaxed) && !e.crashed())
        }) {
            return last.mono_outputs & 1 != 0;
        }
        let Some((track, bit)) = source else {
            return default;
        };
        self.instruments
            .get(&track)
            .map_or(default, |e| bit < 64 && e.mono_outputs & (1 << bit) != 0)
    }

    pub(crate) fn outputs(&self, track: usize) -> &[String] {
        self.instruments.get(&track).map_or(&[], |e| &e.outputs)
    }
    /// The tracks that have an instrument plugin.
    pub fn instrument_tracks(&self) -> Vec<usize> {
        self.instruments.keys().copied().collect()
    }

    /// The instrument plugin of `track`, for the UI; `open` are the ids of the open editors.
    pub fn instrument(&self, track: usize, open: &[u64]) -> Option<InstrumentView> {
        self.instruments.get(&track).map(|e| InstrumentView {
            id: e.id,
            name: e.name.clone(),
            format: e.format,
            key: e.key(),
            has_editor: e.has_editor && !e.crashed(),
            crashed: e.crashed(),
            editor_open: !e.crashed() && open.contains(&e.id),
        })
    }

    /// Every instrument plugin with its state, for saving with the song, by track.
    pub fn export_instruments(&self) -> Vec<SavedSound> {
        self.instruments
            .iter()
            .map(|(&track, e)| SavedSound {
                track,
                choice: SoundChoice::Plugin(e.key()),
                name: e.name.clone(),
                state: self.host.save_state(e.id),
            })
            .collect()
    }

    /// Loads `info` as the instrument of `track` for `rate`, replacing the one it has, and
    /// parks it until a graph takes it ([`Inserts::take_instrument`]). Returns its id.
    pub(crate) fn load_instrument(
        &mut self,
        track: usize,
        info: &PluginInfo,
        rate: u32,
    ) -> Result<u64, String> {
        self.remove_instrument(track);
        self.rate = Some(rate);
        let id = self.free_id(0, false);
        let loaded = self.host().load(id, info, f64::from(rate))?;
        self.instruments.insert(
            track,
            Entry {
                id: loaded.id,
                name: loaded.name,
                format: info.format,
                source: Source::Plugin(info.clone()),
                bypass: Arc::new(AtomicBool::new(false)),
                latency: loaded.latency,
                has_editor: loaded.has_editor,
                mono_outputs: loaded.processor.mono_outputs(),
                outputs: loaded.processor.output_names().to_vec(),
                sidechain: loaded.sidechain,
                fault: loaded.fault,
                parked: Some(loaded.processor),
            },
        );
        Ok(loaded.id)
    }

    /// For tests: an instrument plugin entry without a plugin, parking a silent processor.
    #[cfg(test)]
    pub(crate) fn park_test_instrument(&mut self, track: usize, name: &str) {
        self.instruments.insert(
            track,
            Entry {
                id: u64::MAX - track as u64,
                name: name.into(),
                format: Format::Clap,
                source: Source::Plugin(PluginInfo {
                    format: Format::Clap,
                    path: "test.clap".into(),
                    id: "test".into(),
                    name: name.into(),
                    vendor: String::new(),
                    version: String::new(),
                    kind: plugins::Kind::Instrument,
                    categories: String::new(),
                }),
                bypass: Arc::new(AtomicBool::new(false)),
                latency: 0,
                has_editor: false,
                mono_outputs: 0,
                outputs: vec![],
                sidechain: false,
                fault: None,
                parked: Some(Box::new(audio::Silence)),
            },
        );
    }

    /// Takes the parked instrument of `track` for a new graph.
    pub(crate) fn take_instrument(&mut self, track: usize) -> Option<Box<dyn Processor>> {
        self.instruments.get_mut(&track)?.parked.take()
    }

    /// Keeps the instrument of `track`, back from a graph, until the next graph takes it. If
    /// the track has no instrument plugin any more, the processor is dropped.
    pub(crate) fn park_instrument(&mut self, track: usize, processor: Box<dyn Processor>) {
        if let Some(entry) = self.instruments.get_mut(&track) {
            entry.parked = Some(processor);
        }
    }

    /// Removes the instrument plugin of `track`, shutting it down; true if there was one. Its
    /// processor must be parked (the engine stopped first).
    pub(crate) fn remove_instrument(&mut self, track: usize) -> bool {
        let Some(entry) = self.instruments.remove(&track) else {
            return false;
        };
        self.host.unload(entry.id, entry.parked);
        true
    }

    /// The ids of the inserts whose editor is open.
    pub fn open_editors(&self) -> Vec<u64> {
        self.host.open_editors()
    }

    /// Where insert `id` is: its track and position in the chain.
    /// `wanted` if it is an ID of its kind (an amp's or a plugin's) and not taken, else a new one.
    fn free_id(&self, wanted: u64, amp: bool) -> u64 {
        let free = |id: u64| {
            id != 0 && id < 2 * FIRST_AMP_ID && (id >= FIRST_AMP_ID) == amp && !self.has(id)
        };
        let mut id = wanted;
        while !free(id) {
            id = new_id(amp);
        }
        id
    }

    pub fn find(&self, id: u64) -> Option<(usize, usize)> {
        self.chains
            .iter()
            .find_map(|(&track, chain)| chain.iter().position(|e| e.id == id).map(|i| (track, i)))
    }

    /// Loads `info` for `rate` and returns the insert (still to be put in a graph, or parked
    /// by [`Inserts::park_new`]) and its place at `index` in the chain of `track`. `id` is the
    /// one the song knows it by, 0 for a new insert.
    pub(crate) fn load(
        &mut self,
        track: usize,
        index: usize,
        info: &PluginInfo,
        rate: u32,
        id: u64,
    ) -> Result<Insert, String> {
        if self.len(track) >= MAX_INSERTS {
            return Err(format!("at most {MAX_INSERTS} inserts per track"));
        }
        self.rate = Some(rate);
        let id = self.free_id(id, false);
        let loaded = self.host().load(id, info, f64::from(rate))?;
        let mono_outputs = loaded.processor.mono_outputs();
        let mut insert = Insert::new(loaded.id, loaded.processor);
        insert.latency = loaded.latency;
        let chain = self.chains.entry(track).or_default();
        chain.insert(
            index.min(chain.len()),
            Entry {
                id: loaded.id,
                name: loaded.name,
                format: info.format,
                source: Source::Plugin(info.clone()),
                bypass: insert.bypass.clone(),
                latency: loaded.latency,
                has_editor: loaded.has_editor,
                mono_outputs,
                outputs: vec![],
                sidechain: loaded.sidechain,
                fault: loaded.fault,
                parked: None,
            },
        );
        Ok(insert)
    }

    /// Makes a built-in amp with `settings` for `rate` and returns the insert (still to be put
    /// in a graph, or parked) at `index` in the chain of `track`; `id` as in [`Inserts::load`].
    pub(crate) fn load_amp(
        &mut self,
        track: usize,
        index: usize,
        settings: AmpSettings,
        rate: u32,
        id: u64,
    ) -> Result<Insert, String> {
        if self.len(track) >= MAX_INSERTS {
            return Err(format!("at most {MAX_INSERTS} inserts per track"));
        }
        self.rate = Some(rate);
        let (handle, processor) = AmpHandle::new(settings, rate, is_bus(track) || track == MASTER)?;
        let id = self.free_id(id, true);
        let mut insert = Insert::new(id, Box::new(processor));
        insert.latency = handle.latency() as u32;
        let chain = self.chains.entry(track).or_default();
        chain.insert(
            index.min(chain.len()),
            Entry {
                id,
                name: AMP_NAME.into(),
                format: Format::Clap,
                source: Source::Amp(handle),
                bypass: insert.bypass.clone(),
                latency: insert.latency,
                // The amp's "editor" is Taktloft's own panel, in the UI.
                has_editor: true,
                mono_outputs: 1,
                outputs: vec![],
                sidechain: false,
                fault: None,
                parked: None,
            },
        );
        Ok(insert)
    }

    /// The settings of built-in amp `id` (none if it is no amp of the song).
    pub fn amp(&self, id: u64) -> Option<AmpSettings> {
        self.chains
            .values()
            .flatten()
            .find(|e| e.id == id)
            .and_then(Entry::amp_settings)
    }

    /// Gives built-in amp `id` new settings, heard at once (smoothed) also while it plays.
    pub fn set_amp(&mut self, id: u64, settings: AmpSettings) -> Result<(), String> {
        let entry = self
            .chains
            .values_mut()
            .flatten()
            .find(|e| e.id == id)
            .ok_or("no such insert")?;
        let Source::Amp(handle) = &mut entry.source else {
            return Err("that insert is not the amp".into());
        };
        handle.set(settings)?;
        entry.latency = handle.latency() as u32;
        Ok(())
    }

    /// The built-in amps of `track`, in chain order: their ids and settings.
    pub fn amps(&self, track: usize) -> Vec<(u64, AmpSettings)> {
        self.chains.get(&track).map_or_else(Vec::new, |chain| {
            chain
                .iter()
                .filter_map(|e| e.amp_settings().map(|s| (e.id, s)))
                .collect()
        })
    }

    /// The frames the built-in amps on `track` that aren't bypassed delay its sound by: what
    /// the guitar sequence starts early to cancel.
    pub fn latency(&self, track: usize) -> usize {
        self.chains.get(&track).map_or(0, |chain| {
            chain
                .iter()
                .filter(|e| !e.bypass.load(Relaxed))
                .map(|e| match &e.source {
                    Source::Amp(handle) => handle.latency(),
                    Source::Plugin(_) => 0,
                })
                .sum()
        })
    }

    /// Lets go of an insert's processor: a plugin's goes back to its host to be shut down, an
    /// amp's is simply freed.
    fn release(&self, id: u64, processor: Option<Box<dyn Processor>>) {
        if id >= FIRST_AMP_ID {
            drop(processor);
        } else {
            self.host.unload(id, processor);
        }
    }

    /// Keeps a loaded insert's processor here until a graph takes it.
    pub(crate) fn park(&mut self, insert: Insert) {
        for entry in self.chains.values_mut().flatten() {
            if entry.id == insert.id {
                entry.parked = Some(insert.processor);
                return;
            }
        }
        // Not (or no longer) an insert of the song.
        self.release(insert.id, Some(insert.processor));
    }

    /// Takes the parked inserts of `track`, in order, for a new graph.
    pub(crate) fn take_parked(&mut self, track: usize) -> Vec<Insert> {
        self.chains
            .get_mut(&track)
            .map(|chain| {
                chain
                    .iter_mut()
                    .filter_map(|e| {
                        e.parked.take().map(|processor| {
                            let mut insert = Insert::new(e.id, processor);
                            insert.bypass = e.bypass.clone();
                            insert.latency = e.latency;
                            insert
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Removes insert `id` from the song. If its processor is parked it is shut down at
    /// once; otherwise the caller has taken it out of the graph and gets it back later
    /// ([`Inserts::returned`]). Returns where it was.
    pub(crate) fn remove(&mut self, id: u64) -> Option<(usize, bool)> {
        let (track, index) = self.find(id)?;
        let entry = self.chains.get_mut(&track)?.remove(index);
        let parked = entry.parked.is_some();
        if parked {
            self.release(id, entry.parked);
        } else {
            self.leaving.push(id);
        }
        Some((track, parked))
    }

    /// An insert that came back from the audio thread: shut its plugin down if it was
    /// removed, keep it parked otherwise.
    pub(crate) fn returned(&mut self, insert: Insert) {
        if let Some(i) = self.leaving.iter().position(|&id| id == insert.id) {
            self.leaving.swap_remove(i);
            self.release(insert.id, Some(insert.processor));
        } else {
            self.park(insert);
        }
    }

    /// The processor of insert `id` (already removed from the song) is gone: shut the plugin
    /// down without it.
    pub(crate) fn returned_lost(&mut self, id: u64) {
        if let Some(i) = self.leaving.iter().position(|&x| x == id) {
            self.leaving.swap_remove(i);
        }
        self.release(id, None);
    }

    /// Moves insert `id` to position `to` of its chain (in the song's list only).
    pub(crate) fn reorder(&mut self, id: u64, to: usize) -> Option<usize> {
        let (track, from) = self.find(id)?;
        let chain = self.chains.get_mut(&track)?;
        let to = to.min(chain.len() - 1);
        let entry = chain.remove(from);
        chain.insert(to, entry);
        Some(track)
    }

    pub fn set_bypass(&mut self, id: u64, bypass: bool) -> bool {
        match self.chains.values().flatten().find(|e| e.id == id) {
            Some(entry) => {
                entry.bypass.store(bypass, Relaxed);
                true
            }
            None => false,
        }
    }

    pub fn open_editor(&mut self, id: u64) -> Result<(), String> {
        if !self.has(id) {
            return Err("no such insert".into());
        }
        if id >= FIRST_AMP_ID {
            return Err("the amp's settings are in Taktloft's own panel".into());
        }
        self.host.open_editor(id)
    }

    pub fn close_editor(&mut self, id: u64) {
        self.host.send(Request::CloseEditor { id });
    }

    /// The tracks changed places (a track was added above, moved or removed, #579): track `i`
    /// of the song is track `map[i]` now, or gone (`None`; its inserts and instrument plugin
    /// shut down). The master stays. Everything must be parked, as after
    /// [`crate::Player::release_engine`].
    pub(crate) fn remap_tracks(&mut self, map: &[Option<usize>]) {
        let target = |track: usize| {
            if track == MASTER || audio::is_bus(track) {
                Some(track)
            } else {
                map.get(track).copied().flatten()
            }
        };
        for (track, chain) in std::mem::take(&mut self.chains) {
            match target(track) {
                Some(to) => {
                    self.chains.insert(to, chain);
                }
                None => {
                    for entry in chain {
                        self.release(entry.id, entry.parked);
                    }
                }
            }
        }
        for (track, entry) in std::mem::take(&mut self.instruments) {
            match target(track) {
                Some(to) => {
                    self.instruments.insert(to, entry);
                }
                None => self.host.unload(entry.id, entry.parked),
            }
        }
    }

    /// Every insert whose plugin can't stay: those on tracks `0..tracks` (and the master) stay.
    pub(crate) fn drop_beyond(&mut self, tracks: usize) {
        let gone: Vec<u64> = self
            .chains
            .iter()
            .filter(|(track, _)| **track != MASTER && !audio::is_bus(**track) && **track >= tracks)
            .flat_map(|(_, chain)| chain.iter().map(|e| e.id))
            .collect();
        for id in gone {
            self.remove(id);
        }
        let gone: Vec<usize> = self
            .instruments
            .keys()
            .copied()
            .filter(|&track| track >= tracks)
            .collect();
        for track in gone {
            self.remove_instrument(track);
        }
    }

    /// Shuts every plugin down; the processors still in a graph must have been taken out
    /// and parked first (a graph that is gone for good takes its processors with it, and the
    /// plugins then shut down without them).
    pub fn clear(&mut self) {
        let ids: Vec<u64> = self.chains.values().flatten().map(|e| e.id).collect();
        for id in ids {
            self.remove(id);
        }
        self.chains.clear();
        for (_, entry) in std::mem::take(&mut self.instruments) {
            self.host.unload(entry.id, entry.parked);
        }
        self.leaving.clear();
    }

    /// Loads every insert again for `rate` (the device changed its sample rate). Plugin
    /// settings are lost; the amps keep theirs. Everything must be parked.
    pub(crate) fn reload(&mut self, rate: u32) {
        let instruments = std::mem::take(&mut self.instruments);
        for (track, entry) in instruments {
            self.host.unload(entry.id, entry.parked);
            // A plugin that can't be loaded again is gone from the song.
            if let Source::Plugin(info) = &entry.source {
                let _ = self.load_instrument(track, info, rate);
            }
        }
        let old: Vec<(usize, Vec<Entry>)> = std::mem::take(&mut self.chains).into_iter().collect();
        for (track, chain) in old {
            for entry in chain {
                self.release(entry.id, entry.parked);
                let bypass = entry.bypass.load(Relaxed);
                let loaded = match &entry.source {
                    Source::Plugin(info) => self.load(track, usize::MAX, info, rate, entry.id),
                    Source::Amp(handle) => {
                        self.load_amp(track, usize::MAX, handle.settings(), rate, entry.id)
                    }
                };
                if let Ok(insert) = loaded {
                    if let Some(new) = self.chains.get(&track).and_then(|c| c.last()) {
                        new.bypass.store(bypass, Relaxed);
                    }
                    self.park(insert);
                }
            }
        }
    }
}

impl Entry {
    fn crashed(&self) -> bool {
        self.fault.as_ref().is_some_and(|f| f.load(Relaxed))
    }
    fn amp_settings(&self) -> Option<AmpSettings> {
        match &self.source {
            Source::Amp(handle) => Some(handle.settings()),
            Source::Plugin(_) => None,
        }
    }

    /// The catalog key the song saves.
    fn key(&self) -> String {
        match &self.source {
            Source::Plugin(info) => crate::catalog::key(info),
            Source::Amp(_) => AMP_KEY.to_string(),
        }
    }
}

impl Drop for Inserts {
    fn drop(&mut self) {
        // Whatever is still parked is shut down properly; processors in a graph are the
        // engine's business (the player stops it first).
        self.clear();
    }
}
