// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plugin host thread: the "main thread" the plugins see (see [`super`]).

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use audio::{MAX_BLOCK, Processor};
use plugins::{AudioSetup, HostInfo, MainLoop, Plugin, PluginInfo, Turn};

/// What the plugin host thread is asked to do.
pub(super) enum Request {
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
    SetParameter {
        id: u64,
        param: u32,
        value: f64,
    },
    /// Tells of the knobs that moved just now without waiting until they rest.
    Turns {
        reply: Sender<()>,
    },
}

/// Knobs that were turned in the window of plugin `.0`, in one movement.
pub(super) type Turned = (u64, Vec<Turn>);

/// A plugin the host thread has loaded: its processor goes to the audio side.
pub(super) struct Loaded {
    pub(super) id: u64,
    pub(super) processor: Box<dyn Processor>,
    pub(super) name: String,
    pub(super) latency: u32,
    pub(super) has_editor: bool,
    pub(super) sidechain: bool,
    pub(super) fault: Option<Arc<AtomicBool>>,
}

/// The plugin host thread.
pub(super) struct Host {
    pub(super) requests: Option<Sender<Request>>,
    pub(super) turned: Option<Receiver<Turned>>,
    /// Whether a knob moved just now that `turned` doesn't have yet.
    pub(super) turning: Arc<AtomicBool>,
    pub(super) thread: Option<JoinHandle<()>>,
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
    pub(super) fn start() -> Host {
        let (requests, receiver) = channel();
        let (turns, turned) = channel();
        let turning = Arc::new(AtomicBool::new(false));
        let moving = turning.clone();
        #[expect(
            clippy::expect_used,
            reason = "without this thread there is no plugin at all"
        )]
        let thread = std::thread::Builder::new()
            .name("plugin host".into())
            .spawn(move || host_thread(receiver, turns, moving))
            .expect("the plugin host thread starts");
        Host {
            requests: Some(requests),
            turned: Some(turned),
            turning,
            thread: Some(thread),
        }
    }

    pub(super) fn send(&self, request: Request) -> bool {
        self.requests
            .as_ref()
            .is_some_and(|requests| requests.send(request).is_ok())
    }

    pub(super) fn load(&self, id: u64, info: &PluginInfo, rate: f64) -> Result<Loaded, String> {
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

    pub(super) fn unload(&self, id: u64, processor: Option<Box<dyn Processor>>) {
        self.send(Request::Unload {
            id,
            processor: processor.map(|p| p.into_any()),
        });
    }

    pub(super) fn open_editor(&self, id: u64) -> Result<(), String> {
        let (reply, answer) = channel();
        if !self.send(Request::OpenEditor { id, reply }) {
            return Err("the plugin host stopped".into());
        }
        answer
            .recv()
            .unwrap_or_else(|_| Err("the plugin host stopped".into()))
    }

    /// Has the knobs that moved just now told. Waits for the thread only if there are some, or
    /// with `ask` if there can be, and only for a moment: a plugin can keep it busy.
    pub(super) fn rest(&self, ask: bool) {
        let (reply, answer) = channel();
        if (ask || self.turning.load(Relaxed)) && self.send(Request::Turns { reply }) {
            let _ = answer.recv_timeout(5 * TICK);
        }
    }

    /// Waits until the thread has done what it was asked so far, but not for a plugin that hangs.
    pub(super) fn settle(&self) {
        let (reply, answer) = channel();
        if self.send(Request::OpenEditors { reply }) {
            let _ = answer.recv_timeout(Duration::from_secs(1));
        }
    }

    pub(super) fn save_state(&self, id: u64) -> Option<Vec<u8>> {
        let (reply, answer) = channel();
        if !self.send(Request::SaveState { id, reply }) {
            return None;
        }
        answer.recv().ok().flatten()
    }

    pub(super) fn load_state(&self, id: u64, state: Vec<u8>) -> bool {
        let (reply, answer) = channel();
        if !self.send(Request::LoadState { id, state, reply }) {
            return false;
        }
        answer.recv().unwrap_or(false)
    }

    pub(super) fn open_editors(&self) -> Vec<u64> {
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
    turned: Sender<Turned>,
}

impl HostState {
    fn tell_turns(&mut self, at_once: bool) {
        for (id, plugin) in self.ids.iter().zip(&mut self.plugins) {
            for turns in plugin.take_turns(at_once) {
                let _ = self.turned.send((*id, turns));
            }
        }
    }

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
            Request::SetParameter { id, param, value } => {
                if let Some(i) = self.index(id) {
                    self.plugins[i].set_parameter(param, value);
                }
            }
            Request::Turns { reply } => {
                // What the audio side has just handed over counts too.
                self.main_loop.run_once(&mut self.plugins, Duration::ZERO);
                self.tell_turns(true);
                let _ = reply.send(());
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

fn host_thread(receiver: Receiver<Request>, turned: Sender<Turned>, turning: Arc<AtomicBool>) {
    let mut state = HostState {
        main_loop: MainLoop::new(),
        ids: Vec::new(),
        plugins: Vec::new(),
        turned,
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
            state.tell_turns(false);
        }
        turning.store(state.plugins.iter().any(Plugin::turning), Relaxed);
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
