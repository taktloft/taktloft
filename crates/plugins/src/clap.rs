// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! CLAP hosting through `clack-host` (MIT OR Apache-2.0).
//!
//! clack wraps the C API safely, so this module needs `unsafe` only to load a library and to
//! hand a window handle to the plugin.

#![allow(unsafe_code)]

use std::any::Any;
use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::{CStr, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, atomic::AtomicU32};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use audio::{Event, EventKind, Processor};
use clack_extensions::audio_ports::{
    AudioPortFlags, AudioPortInfoBuffer, AudioPortRescanFlags, HostAudioPorts, HostAudioPortsImpl,
    PluginAudioPorts,
};
use clack_extensions::gui::{
    GuiApiType, GuiConfiguration, GuiSize, HostGui, HostGuiImpl, PluginGui, Window as ClapWindow,
};
use clack_extensions::latency::{HostLatency, HostLatencyImpl, PluginLatency};
use clack_extensions::log::{HostLog, HostLogImpl, LogSeverity};
use clack_extensions::note_ports::{
    HostNotePorts, HostNotePortsImpl, NoteDialect, NoteDialects, NotePortInfoBuffer,
    NotePortRescanFlags, PluginNotePorts,
};
use clack_extensions::params::{
    HostParams, HostParamsImplMainThread, HostParamsImplShared, ParamClearFlags, ParamRescanFlags,
};
use clack_extensions::state::{HostState, HostStateImpl, PluginState};
use clack_extensions::thread_check::{HostThreadCheck, HostThreadCheckImpl};
use clack_extensions::timer::{HostTimer, HostTimerImpl, PluginTimer, TimerId};
use clack_host::events::Match;
use clack_host::events::event_types::{
    MidiEvent, NoteOffEvent, NoteOnEvent, TransportEvent, TransportFlags,
};
use clack_host::prelude::*;

use crate::midi;
use crate::window::{WindowId, Windows, no_editor};
use crate::{AudioSetup, Error, HostInfo as OurHostInfo, Kind, PluginInfo};

#[cfg(unix)]
use clack_extensions::posix_fd::{FdFlags, HostPosixFd, HostPosixFdImpl, PluginPosixFd};

fn err(e: impl std::fmt::Display) -> Error {
    Error::Plugin(format!("CLAP: {e}"))
}

fn cstr(s: Option<&CStr>) -> String {
    s.map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Loads a `.clap` file. The library stays loaded while the returned entry lives.
fn load_entry(path: &Path) -> Result<PluginEntry, Error> {
    // SAFETY: loading a library runs its initialisers and the CLAP entry's `init`. That is
    // inherent to hosting plugins: we trust the file the user chose to load.
    unsafe { PluginEntry::load(path) }.map_err(|e| Error::Load {
        path: path.to_path_buf(),
        message: e.to_string(),
    })
}

/// Lists the plugins in a `.clap` file.
pub(crate) fn scan(path: &Path) -> Result<Vec<PluginInfo>, Error> {
    let entry = load_entry(path)?;
    let factory = entry
        .get_plugin_factory()
        .ok_or_else(|| err("no plugin factory"))?;
    Ok(factory
        .plugin_descriptors()
        .map(|d| {
            let features: Vec<String> = d
                .features()
                .map(|f| f.to_string_lossy().into_owned())
                .collect();
            let kind = if features.iter().any(|f| f == "instrument") {
                Kind::Instrument
            } else if features.iter().any(|f| f == "audio-effect") {
                Kind::Effect
            } else {
                Kind::Other
            };
            PluginInfo {
                format: crate::Format::Clap,
                path: path.to_path_buf(),
                id: cstr(d.id()),
                name: cstr(d.name()),
                vendor: cstr(d.vendor()),
                version: cstr(d.version()),
                kind,
                categories: features.join(", "),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------------------
// Host callbacks

struct Host;

impl HostHandlers for Host {
    type Shared<'a> = Shared;
    type MainThread<'a> = MainThread<'a>;
    type AudioProcessor<'a> = ();

    fn declare_extensions(builder: &mut HostExtensions<Self>, _shared: &Self::Shared<'_>) {
        builder
            .register::<HostLog>()
            .register::<HostGui>()
            .register::<HostTimer>()
            .register::<HostParams>()
            .register::<HostLatency>()
            .register::<HostAudioPorts>()
            .register::<HostNotePorts>()
            .register::<HostState>()
            .register::<HostThreadCheck>();
        #[cfg(unix)]
        builder.register::<HostPosixFd>();
    }
}

/// Host data any plugin thread may use.
struct Shared {
    name: String,
    main_thread: ThreadId,
    callback_requested: AtomicBool,
    gui_closed: AtomicBool,
    gui_resize: Mutex<Option<GuiSize>>,
}

impl<'a> SharedHandler<'a> for Shared {
    fn request_restart(&self) {
        // Needs deactivate + activate with the audio engine stopped; not in the spike.
    }

    fn request_process(&self) {
        // We process continuously while the engine runs.
    }

    fn request_callback(&self) {
        self.callback_requested.store(true, Ordering::Release);
    }
}

impl HostLogImpl for Shared {
    fn log(&self, severity: LogSeverity, message: &str) {
        // Not real-time safe, but plugins rarely log from the audio thread, and the spike
        // wants to see these messages.
        if severity >= LogSeverity::Warning {
            eprintln!("[{}] {severity}: {message}", self.name);
        }
    }
}

impl HostGuiImpl for Shared {
    fn resize_hints_changed(&self) {}

    fn request_resize(&self, new_size: GuiSize) -> Result<(), HostError> {
        *self.gui_resize.lock().unwrap() = Some(new_size);
        Ok(())
    }

    fn request_show(&self) -> Result<(), HostError> {
        Ok(())
    }

    fn request_hide(&self) -> Result<(), HostError> {
        Ok(())
    }

    fn closed(&self, _was_destroyed: bool) {
        self.gui_closed.store(true, Ordering::Release);
    }
}

impl HostParamsImplShared for Shared {
    fn request_flush(&self) {
        // We never stop processing while a plugin is loaded, so its next process call flushes.
    }
}

impl HostThreadCheckImpl for Shared {
    fn is_main_thread(&self) -> bool {
        std::thread::current().id() == self.main_thread
    }

    fn is_audio_thread(&self) -> bool {
        audio::is_audio_thread()
    }
}

struct Timer {
    id: TimerId,
    period: Duration,
    due: Instant,
}

/// Host data used on the main thread only.
struct MainThread<'a> {
    #[allow(dead_code)]
    shared: &'a Shared,
    plugin: OnceCell<InitializedPluginHandle<'a>>,
    timers: RefCell<Vec<Timer>>,
    next_timer_id: Cell<u32>,
    #[cfg(unix)]
    fds: RefCell<Vec<(i32, FdFlags)>>,
    latency_changed: Cell<bool>,
}

impl<'a> MainThreadHandler<'a> for MainThread<'a> {
    fn initialized(&self, instance: InitializedPluginHandle<'a>) {
        let _ = self.plugin.set(instance);
    }
}

impl HostTimerImpl for MainThread<'_> {
    fn register_timer(&self, period_ms: u32) -> Result<TimerId, HostError> {
        let id = TimerId(self.next_timer_id.get());
        self.next_timer_id.set(id.0 + 1);
        // CLAP lets the host pick a coarser period; 10 ms keeps busy plugins in check.
        let period = Duration::from_millis(u64::from(period_ms.max(10)));
        self.timers.borrow_mut().push(Timer {
            id,
            period,
            due: Instant::now() + period,
        });
        Ok(id)
    }

    fn unregister_timer(&self, timer_id: TimerId) -> Result<(), HostError> {
        self.timers.borrow_mut().retain(|t| t.id != timer_id);
        Ok(())
    }
}

#[cfg(unix)]
impl HostPosixFdImpl for MainThread<'_> {
    fn register_fd(&self, fd: i32, flags: FdFlags) -> Result<(), HostError> {
        let mut fds = self.fds.borrow_mut();
        fds.retain(|(f, _)| *f != fd);
        fds.push((fd, flags));
        Ok(())
    }

    fn modify_fd(&self, fd: i32, flags: FdFlags) -> Result<(), HostError> {
        let mut fds = self.fds.borrow_mut();
        match fds.iter_mut().find(|(f, _)| *f == fd) {
            Some(entry) => {
                entry.1 = flags;
                Ok(())
            }
            None => Err(HostError::Message("unknown file descriptor")),
        }
    }

    fn unregister_fd(&self, fd: i32) -> Result<(), HostError> {
        self.fds.borrow_mut().retain(|(f, _)| *f != fd);
        Ok(())
    }
}

impl HostLatencyImpl for MainThread<'_> {
    fn changed(&self) {
        self.latency_changed.set(true);
    }
}

impl HostAudioPortsImpl for MainThread<'_> {
    fn is_rescan_flag_supported(&self, _flag: AudioPortRescanFlags) -> bool {
        false
    }

    fn rescan(&self, _flags: AudioPortRescanFlags) {}
}

impl HostNotePortsImpl for MainThread<'_> {
    fn supported_dialects(&self) -> NoteDialects {
        NoteDialects::CLAP | NoteDialects::MIDI
    }

    fn rescan(&self, _flags: NotePortRescanFlags) {}
}

impl HostParamsImplMainThread for MainThread<'_> {
    fn rescan(&self, _flags: ParamRescanFlags) {}

    fn clear(&self, _param_id: ClapId, _flags: ParamClearFlags) {}
}

impl HostStateImpl for MainThread<'_> {
    fn mark_dirty(&self) {}
}

// ---------------------------------------------------------------------------------------
// Main-thread side of a loaded plugin

struct Editor {
    window: Option<WindowId>,
    can_resize: bool,
}

pub(crate) struct ClapPlugin {
    // Field order matters: the instance must be dropped before the entry (library).
    instance: PluginInstance<Host>,
    _entry: PluginEntry,
    name: String,
    gui: Option<PluginGui>,
    timer: Option<PluginTimer>,
    state: Option<PluginState>,
    #[cfg(unix)]
    posix_fd: Option<PluginPosixFd>,
    editor: Option<Editor>,
    ports: String,
    latency: Arc<AtomicU32>,
}

/// Audio port layout: channel count per port and which port is the main one.
struct Ports {
    names: Vec<String>,
    channels: Vec<usize>,
    main: Option<usize>,
}

fn audio_ports(instance: &mut PluginInstance<Host>, is_input: bool) -> Ports {
    let ext: Option<PluginAudioPorts> =
        instance.access_handler(|h| h.plugin.get().and_then(|p| p.get_extension()));
    let mut ports = Ports {
        names: Vec::new(),
        channels: Vec::new(),
        main: None,
    };
    let Some(ext) = ext else {
        // No audio-ports extension: assume one stereo port each way, as most hosts do.
        ports.channels.push(2);
        ports.main = Some(0);
        return ports;
    };
    let handle = instance.plugin_handle();
    let mut buffer = AudioPortInfoBuffer::new();
    for i in 0..ext.count(&handle, is_input) {
        if let Some(info) = ext.get(&handle, i, is_input, &mut buffer) {
            if ports.main.is_none() && info.flags.contains(AudioPortFlags::IS_MAIN) {
                ports.main = Some(ports.channels.len());
            }
            ports
                .names
                .push(String::from_utf8_lossy(info.name).into_owned());
            ports.channels.push(info.channel_count as usize);
        }
    }
    if ports.main.is_none() && !ports.channels.is_empty() {
        ports.main = Some(0);
    }
    ports
}

/// The note input port, whether it takes CLAP note events (else MIDI), and whether it takes
/// MIDI (pitch bend and expression go as MIDI).
fn note_port(instance: &mut PluginInstance<Host>) -> Option<(u16, bool, bool)> {
    let ext: Option<PluginNotePorts> =
        instance.access_handler(|h| h.plugin.get().and_then(|p| p.get_extension()));
    let ext = ext?;
    let handle = instance.plugin_handle();
    let mut buffer = NotePortInfoBuffer::new();
    if ext.count(&handle, true) == 0 {
        return None;
    }
    let info = ext.get(&handle, 0, true, &mut buffer)?;
    let clap = info.supported_dialects.supports(NoteDialect::Clap);
    let midi = info.supported_dialects.supports(NoteDialect::Midi);
    Some((0, clap, midi))
}

impl ClapPlugin {
    pub(crate) fn load(
        info: &PluginInfo,
        host: &OurHostInfo,
        setup: AudioSetup,
    ) -> Result<(ClapPlugin, Box<dyn Processor>), Error> {
        let entry = load_entry(&info.path)?;
        let host_info =
            HostInfo::new(&host.name, &host.vendor, &host.url, &host.version).map_err(err)?;
        let id = CString::new(info.id.as_str()).map_err(err)?;
        let name = info.name.clone();
        let main_thread = std::thread::current().id();
        let mut instance = PluginInstance::<Host>::new(
            |_| Shared {
                name: name.clone(),
                main_thread,
                callback_requested: AtomicBool::new(false),
                gui_closed: AtomicBool::new(false),
                gui_resize: Mutex::new(None),
            },
            |shared| MainThread {
                shared,
                plugin: OnceCell::new(),
                timers: RefCell::new(Vec::new()),
                next_timer_id: Cell::new(1),
                #[cfg(unix)]
                fds: RefCell::new(Vec::new()),
                latency_changed: Cell::new(false),
            },
            &entry,
            &id,
            &host_info,
        )
        .map_err(err)?;

        let ext = |instance: &mut PluginInstance<Host>| {
            instance.access_handler(|h| {
                let p = h.plugin.get()?;
                Some((
                    p.get_extension::<PluginGui>(),
                    p.get_extension::<PluginTimer>(),
                    p.get_extension::<PluginLatency>(),
                    p.get_extension::<PluginState>(),
                ))
            })
        };
        let (gui, timer, latency_ext, state) =
            ext(&mut instance).unwrap_or((None, None, None, None));
        #[cfg(unix)]
        let posix_fd: Option<PluginPosixFd> =
            instance.access_handler(|h| h.plugin.get().and_then(|p| p.get_extension()));

        let inputs = audio_ports(&mut instance, true);
        let outputs = audio_ports(&mut instance, false);
        let mut pairs = crate::OutputPairs::default();
        if info.kind == crate::Kind::Instrument {
            for (i, &count) in outputs.channels.iter().enumerate() {
                pairs.add(
                    i,
                    count,
                    outputs.main,
                    outputs.names.get(i).map_or("", String::as_str),
                );
            }
        }
        let notes = note_port(&mut instance);
        let ports = format!(
            "audio in {:?}, out {:?} (main {:?}), notes {}",
            inputs.channels,
            outputs.channels,
            outputs.main,
            match notes {
                Some((_, true, _)) => "CLAP",
                Some((_, false, _)) => "MIDI",
                None => "none",
            }
        );

        let stopped = instance
            .activate(
                |_, _| (),
                PluginAudioConfiguration {
                    sample_rate: setup.sample_rate,
                    min_frames_count: 1,
                    max_frames_count: setup.max_frames,
                },
            )
            .map_err(err)?;
        let latency = latency_ext.map_or(0, |l| l.get(&instance.plugin_handle()));

        let max = setup.max_frames as usize;
        let alloc = |channels: &[usize]| -> Vec<Vec<Vec<f32>>> {
            channels.iter().map(|&n| vec![vec![0.0; max]; n]).collect()
        };
        let latency = Arc::new(AtomicU32::new(latency));
        let processor = ClapProcessor {
            latency: latency.clone(),
            name: info.name.clone(),
            processor: stopped.into(),
            input_ports: AudioPorts::with_capacity(
                inputs.channels.iter().sum(),
                inputs.channels.len(),
            ),
            output_ports: AudioPorts::with_capacity(
                outputs.channels.iter().sum(),
                outputs.channels.len(),
            ),
            inputs: alloc(&inputs.channels),
            pairs,
            outputs: alloc(&outputs.channels),
            main_in: inputs.main,
            aux: inputs
                .channels
                .iter()
                .enumerate()
                .position(|(idx, n)| Some(idx) != inputs.main && (1..=2).contains(n)),
            keyed: false,
            main_out: outputs.main,
            events: EventBuffer::with_capacity(1024),
            notes: notes.map(|(port, clap, _)| (port, clap)),
            midi: notes.is_some_and(|(_, _, midi)| midi),
            ranged: 0,
            bent: 0,
            pedal: 0,
            rest: midi::Rest::default(),
            held: [0; 16],
            steady_time: 0,
            transport: None,
        };
        let plugin = ClapPlugin {
            instance,
            _entry: entry,
            name: info.name.clone(),
            gui,
            timer,
            state,
            #[cfg(unix)]
            posix_fd,
            editor: None,
            ports,
            latency,
        };
        Ok((plugin, Box::new(processor)))
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn ports(&self) -> &str {
        &self.ports
    }

    pub(crate) fn latency(&self) -> u32 {
        self.latency.load(Ordering::Relaxed)
    }

    pub(crate) fn has_editor(&self) -> bool {
        self.gui.is_some()
    }

    /// The plugin's state (CLAP state extension), `None` if it has none or can't save it.
    pub(crate) fn save_state(&mut self) -> Option<Vec<u8>> {
        let state = self.state?;
        let mut bytes = Vec::new();
        state
            .save(&self.instance.plugin_handle(), &mut bytes)
            .ok()?;
        Some(bytes)
    }

    /// Restores a state from [`ClapPlugin::save_state`]; false if the plugin refuses it.
    pub(crate) fn load_state(&mut self, bytes: &[u8]) -> bool {
        let Some(state) = self.state else {
            return false;
        };
        let mut reader = bytes;
        state
            .load(&self.instance.plugin_handle(), &mut reader)
            .is_ok()
    }

    pub(crate) fn editor_window(&self) -> Option<WindowId> {
        self.editor.as_ref().and_then(|e| e.window)
    }

    pub(crate) fn editor_is_open(&self) -> bool {
        self.editor.is_some()
    }

    pub(crate) fn owns(&self, processor: &(dyn Any + Send)) -> bool {
        processor
            .downcast_ref::<ClapProcessor>()
            .is_some_and(|p| p.processor.matches(&self.instance))
    }

    pub(crate) fn open_editor(&mut self, windows: &mut Windows) -> Result<(), Error> {
        if let Some(editor) = &self.editor {
            // Open already, perhaps behind other windows: to the front.
            if let Some(window) = editor.window {
                windows.raise(window);
            }
            return Ok(());
        }
        let gui = self.gui.ok_or_else(|| no_editor(&self.name))?;
        let api =
            GuiApiType::default_for_current_platform().ok_or_else(|| no_editor(&self.name))?;
        self.instance
            .access_shared_handler(|s| s.gui_closed.store(false, Ordering::Release));
        let plugin = &self.instance.plugin_handle();
        let embedded = GuiConfiguration {
            api_type: api,
            is_floating: false,
        };
        if gui.is_api_supported(plugin, embedded) {
            gui.create(plugin, embedded).map_err(err)?;
            let size = gui.get_size(plugin).unwrap_or(GuiSize {
                width: 640,
                height: 480,
            });
            let can_resize = gui.can_resize(plugin);
            let window = match windows.create(&self.name, size.width, size.height, can_resize) {
                Ok(window) => window,
                Err(e) => {
                    gui.destroy(plugin);
                    return Err(e);
                }
            };
            #[cfg(target_os = "linux")]
            let parent = ClapWindow::from_x11_handle(window.0 as std::ffi::c_ulong);
            // SAFETY: the HWND is a live window of ours.
            #[cfg(windows)]
            let parent = unsafe { ClapWindow::from_win32_hwnd(window.0 as usize as *mut _) };
            #[cfg(not(any(target_os = "linux", windows)))]
            let parent = ClapWindow::from_generic_ptr(api, window.0 as usize as *mut _);
            // SAFETY: the window stays alive until `close_editor` has destroyed the GUI.
            if let Err(e) = unsafe { gui.set_parent(plugin, parent) } {
                gui.destroy(plugin);
                windows.destroy(window);
                return Err(err(e));
            }
            let _ = gui.show(plugin);
            windows.raise(window);
            self.editor = Some(Editor {
                window: Some(window),
                can_resize,
            });
            return Ok(());
        }
        let floating = GuiConfiguration {
            api_type: api,
            is_floating: true,
        };
        if gui.is_api_supported(plugin, floating) {
            gui.create(plugin, floating).map_err(err)?;
            let title = CString::new(self.name.as_str()).unwrap_or_default();
            gui.suggest_title(plugin, &title);
            gui.show(plugin).map_err(err)?;
            self.editor = Some(Editor {
                window: None,
                can_resize: false,
            });
            return Ok(());
        }
        Err(no_editor(&self.name))
    }

    pub(crate) fn close_editor(&mut self, windows: &mut Windows) {
        let Some(editor) = self.editor.take() else {
            return;
        };
        if let Some(gui) = self.gui {
            gui.destroy(&self.instance.plugin_handle());
        }
        if let Some(window) = editor.window {
            windows.destroy(window);
        }
    }

    /// The user resized the editor window to `width` × `height`.
    pub(crate) fn window_resized(&mut self, windows: &mut Windows, width: u32, height: u32) {
        let (Some(gui), Some(editor)) = (self.gui, self.editor.as_ref()) else {
            return;
        };
        let Some(window) = editor.window else { return };
        let can_resize = editor.can_resize;
        let plugin = &self.instance.plugin_handle();
        let wanted = GuiSize { width, height };
        if can_resize {
            let size = gui.adjust_size(plugin, wanted).unwrap_or(wanted);
            let _ = gui.set_size(plugin, size);
            if size != wanted {
                windows.resize(window, size.width, size.height);
            }
        } else if let Some(size) = gui.get_size(plugin)
            && size != wanted
        {
            windows.resize(window, size.width, size.height);
        }
    }

    /// Main-thread housekeeping: callbacks, timers, resize and close requests.
    pub(crate) fn idle(&mut self, windows: &mut Windows) {
        if self
            .instance
            .access_handler(|h| h.latency_changed.replace(false))
        {
            let ext: Option<PluginLatency> = self
                .instance
                .access_handler(|h| h.plugin.get().and_then(|p| p.get_extension()));
            if let Some(ext) = ext {
                self.latency
                    .store(ext.get(&self.instance.plugin_handle()), Ordering::Relaxed);
            }
        }
        let callback = self
            .instance
            .access_shared_handler(|s| s.callback_requested.swap(false, Ordering::AcqRel));
        if callback {
            self.instance.call_on_main_thread_callback();
        }
        self.tick_timers();
        let resize = self
            .instance
            .access_shared_handler(|s| s.gui_resize.lock().unwrap().take());
        if let (Some(size), Some(gui)) = (resize, self.gui)
            && let Some(window) = self.editor.as_ref().and_then(|e| e.window)
        {
            windows.resize(window, size.width, size.height);
            let _ = gui.set_size(&self.instance.plugin_handle(), size);
        }
        let closed = self
            .instance
            .access_shared_handler(|s| s.gui_closed.swap(false, Ordering::AcqRel));
        if closed && self.editor.as_ref().is_some_and(|e| e.window.is_none()) {
            self.close_editor(windows);
        }
    }

    fn tick_timers(&mut self) {
        let Some(timer) = self.timer else { return };
        let now = Instant::now();
        let due: Vec<TimerId> = self.instance.access_handler(|h| {
            let mut timers = h.timers.borrow_mut();
            timers
                .iter_mut()
                .filter(|t| t.due <= now)
                .map(|t| {
                    t.due = now + t.period;
                    t.id
                })
                .collect()
        });
        // Called after the borrow ends: the plugin may (un)register timers from on_timer.
        for id in due {
            timer.on_timer(&self.instance.plugin_handle(), id);
        }
    }

    pub(crate) fn next_timer(&self) -> Option<Instant> {
        self.timer?;
        self.instance
            .access_handler(|h| h.timers.borrow().iter().map(|t| t.due).min())
    }

    #[cfg(unix)]
    pub(crate) fn fds(&self) -> Vec<(i32, FdFlags)> {
        self.instance.access_handler(|h| h.fds.borrow().clone())
    }

    #[cfg(unix)]
    pub(crate) fn on_fd(&mut self, fd: i32, flags: FdFlags) {
        if let Some(ext) = self.posix_fd {
            ext.on_fd(&self.instance.plugin_handle(), fd, flags);
        }
    }

    /// Deactivates the plugin with its processor (back from the audio thread), if given.
    pub(crate) fn shutdown(
        mut self,
        windows: &mut Windows,
        processor: Option<Box<dyn Any + Send>>,
    ) {
        self.close_editor(windows);
        if let Some(p) = processor.and_then(|p| p.downcast::<ClapProcessor>().ok()) {
            let stopped = p.processor.into_stopped();
            self.instance.deactivate(stopped);
        }
        // Otherwise `PluginInstance`'s drop deactivates and destroys the plugin.
    }
}

// ---------------------------------------------------------------------------------------
// Audio-thread side

struct ClapProcessor {
    latency: Arc<AtomicU32>,
    name: String,
    processor: PluginAudioProcessor<Host>,
    input_ports: AudioPorts,
    output_ports: AudioPorts,
    /// Port → channel → samples, each `max_frames` long.
    inputs: Vec<Vec<Vec<f32>>>,
    pairs: crate::OutputPairs,
    outputs: Vec<Vec<Vec<f32>>>,
    main_in: Option<usize>,
    aux: Option<usize>,
    keyed: bool,
    main_out: Option<usize>,
    events: EventBuffer,
    notes: Option<(u16, bool)>,
    /// The note port takes MIDI, which pitch bend, expression and the pedal are sent as.
    midi: bool,
    /// Channels whose pitch-bend range was set (RPN 0) already.
    ranged: u16,
    /// Channels with a bend or expression other than the rest value.
    bent: u16,
    /// Channels whose sustain pedal is down.
    pedal: u16,
    rest: midi::Rest,
    /// Held keys per channel, for all-notes-off.
    held: [u128; 16],
    steady_time: u64,
    transport: Option<TransportEvent>,
}

impl ClapProcessor {
    fn push_event(&mut self, event: &Event) {
        let Some((port, clap)) = self.notes else {
            return;
        };
        let time = event.frame;
        if self.midi {
            for channel in self.rest.before(&event.kind) {
                let m = midi::expression_message(channel, 1.0);
                self.events.push(&MidiEvent::new(time, port, m));
            }
        }
        match event.kind {
            EventKind::NoteOn {
                channel,
                key,
                velocity,
            } => {
                self.held[usize::from(channel & 15)] |= 1 << (key & 127);
                if clap {
                    let pckn = Pckn::new(port, u16::from(channel), u16::from(key), Match::All);
                    self.events
                        .push(&NoteOnEvent::new(time, pckn, f64::from(velocity)));
                } else {
                    let v = (velocity * 127.0).round().clamp(1.0, 127.0) as u8;
                    self.events
                        .push(&MidiEvent::new(time, port, [0x90 | (channel & 15), key, v]));
                }
            }
            EventKind::NoteOff { channel, key } => {
                self.held[usize::from(channel & 15)] &= !(1 << (key & 127));
                self.note_off(time, port, clap, channel, key);
            }
            EventKind::AllNotesOff => {
                for channel in 0..16u8 {
                    let mut keys = std::mem::take(&mut self.held[usize::from(channel)]);
                    while keys != 0 {
                        let key = keys.trailing_zeros() as u8;
                        keys &= keys - 1;
                        self.note_off(time, port, clap, channel, key);
                    }
                }
                // Notes stopped while bent or faded must not leave the channel that way.
                if self.midi {
                    let pedal = std::mem::take(&mut self.pedal);
                    for channel in (0..16u8).filter(|c| pedal & (1 << c) != 0) {
                        let m = midi::sustain_message(channel, false);
                        self.events.push(&MidiEvent::new(time, port, m));
                    }
                    let bent = std::mem::take(&mut self.bent);
                    for channel in (0..16u8).filter(|c| bent & (1 << c) != 0) {
                        for m in [
                            midi::bend_message(channel, 0.0),
                            midi::expression_message(channel, 1.0),
                        ] {
                            self.events.push(&MidiEvent::new(time, port, m));
                        }
                    }
                }
            }
            EventKind::PitchBend { channel, semitones } => {
                if !self.midi {
                    return;
                }
                let bit = 1 << (channel & 15);
                if self.ranged & bit == 0 {
                    // The plugin bends over its own default range until told ours.
                    self.ranged |= bit;
                    for m in midi::bend_range_messages(channel) {
                        self.events.push(&MidiEvent::new(time, port, m));
                    }
                }
                self.bent |= bit;
                self.events.push(&MidiEvent::new(
                    time,
                    port,
                    midi::bend_message(channel, semitones),
                ));
            }
            EventKind::Expression { channel, value } => {
                if self.midi {
                    self.bent |= 1 << (channel & 15);
                    self.events.push(&MidiEvent::new(
                        time,
                        port,
                        midi::expression_message(channel, value),
                    ));
                }
            }
            EventKind::Sustain { channel, on } => {
                if self.midi {
                    let bit = 1 << (channel & 15);
                    self.pedal = if on {
                        self.pedal | bit
                    } else {
                        self.pedal & !bit
                    };
                    let m = midi::sustain_message(channel, on);
                    self.events.push(&MidiEvent::new(time, port, m));
                }
            }
            // Built-in instruments' own events.
            EventKind::Action { .. } | EventKind::Preset { .. } => {}
        }
    }

    fn note_off(&mut self, time: u32, port: u16, clap: bool, channel: u8, key: u8) {
        if clap {
            let pckn = Pckn::new(port, u16::from(channel), u16::from(key), Match::All);
            self.events.push(&NoteOffEvent::new(time, pckn, 0.0));
        } else {
            self.events
                .push(&MidiEvent::new(time, port, [0x80 | (channel & 15), key, 0]));
        }
    }
}

impl Processor for ClapProcessor {
    fn mono_outputs(&self) -> u64 {
        self.pairs.mono_outputs(self.main_out, &self.outputs)
    }
    fn output_names(&self) -> &[String] {
        &self.pairs.names
    }
    fn output(&self, i: usize) -> Option<(&[f32], &[f32])> {
        self.pairs.read(i, &self.outputs)
    }
    fn has_sidechain(&self) -> bool {
        self.aux.is_some()
    }
    fn sidechain(&mut self, l: &[f32], r: &[f32]) {
        if let Some(port) = self.aux.and_then(|i| self.inputs.get_mut(i)) {
            if port.len() == 1 {
                for ((dst, a), b) in port[0].iter_mut().zip(l).zip(r) {
                    *dst = (*a + *b) * 0.5;
                }
            } else if port.len() == 2 {
                port[0][..l.len()].copy_from_slice(l);
                port[1][..r.len()].copy_from_slice(r);
            }
            self.keyed = true;
        }
    }
    fn set_transport(&mut self, t: audio::Transport) {
        use TransportFlags as F;
        let mut flags =
            F::HAS_TEMPO | F::HAS_BEATS_TIMELINE | F::HAS_SECONDS_TIMELINE | F::HAS_TIME_SIGNATURE;
        flags.set(F::IS_PLAYING, t.playing);
        flags.set(F::IS_LOOP_ACTIVE, t.loop_beats[1] > t.loop_beats[0]);
        self.transport = Some(TransportEvent {
            header: Default::default(),
            flags,
            tempo: t.bpm,
            tempo_inc: 0.,
            song_pos_beats: t.beats.into(),
            song_pos_seconds: t.seconds.into(),
            loop_start_beats: t.loop_beats[0].into(),
            loop_end_beats: t.loop_beats[1].into(),
            loop_start_seconds: t.loop_seconds[0].into(),
            loop_end_seconds: t.loop_seconds[1].into(),
            bar_start: t.bar_start.into(),
            bar_number: t.bar,
            time_signature_numerator: t.numerator.into(),
            time_signature_denominator: t.denominator.into(),
        });
    }
    fn latency_frames(&self) -> Option<u32> {
        Some(self.latency.load(Ordering::Relaxed))
    }
    fn name(&self) -> &str {
        &self.name
    }

    fn start(&mut self) {
        let _ = self.processor.ensure_processing_started();
    }

    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        self.pairs.clear(&mut self.outputs, n);
        let keyed = std::mem::take(&mut self.keyed);
        for (p, port) in self.inputs.iter_mut().enumerate() {
            if keyed && Some(p) == self.aux {
                continue;
            }
            for (c, channel) in port.iter_mut().enumerate() {
                let buf = &mut channel[..n];
                match (Some(p) == self.main_in, c) {
                    (true, 0) => buf.copy_from_slice(left),
                    (true, 1) => buf.copy_from_slice(right),
                    _ => buf.fill(0.0),
                }
            }
        }
        self.events.clear();
        for event in events {
            self.push_event(event);
        }
        let Ok(started) = self.processor.ensure_processing_started() else {
            return;
        };
        let ins = self
            .input_ports
            .with_input_buffers(self.inputs.iter_mut().map(|port| AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_input_only(port.iter_mut().map(|c| {
                    InputChannel {
                        buffer: &mut c[..n],
                        is_constant: false,
                    }
                })),
            }));
        let mut outs = self
            .output_ports
            .with_output_buffers(self.outputs.iter_mut().map(|port| AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_output_only(
                    port.iter_mut().map(|c| &mut c[..n]),
                ),
            }));
        let result = started.process(
            &ins,
            &mut outs,
            &InputEvents::from_buffer(&self.events),
            &mut OutputEvents::void(),
            Some(self.steady_time),
            self.transport.as_ref(),
        );
        self.pairs.valid = result.is_ok();
        self.steady_time += n as u64;
        let Some(main) = self.main_out.and_then(|m| self.outputs.get(m)) else {
            left.fill(0.0);
            right.fill(0.0);
            return;
        };
        if result.is_err() || main.is_empty() {
            left.fill(0.0);
            right.fill(0.0);
            return;
        }
        left.copy_from_slice(&main[0][..n]);
        right.copy_from_slice(&main[main.len().min(2) - 1][..n]);
    }

    fn stop(&mut self) {
        let _ = self.processor.stop_processing();
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}
