// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hosting of CLAP and VST3 plugins: scanning, loading, processing and editor windows.
//!
//! **Status: spike S3** (plan §17, ADR 0002). One of the two crates allowed `unsafe` (plan
//! §8); each `unsafe` block says why it is sound.
//!
//! Threads: a [`Plugin`] lives on the main thread (the thread that loaded it), which must
//! also run [`MainLoop::run_once`] regularly: plugin editors, timers and callbacks are
//! serviced there. The [`audio::Processor`] returned by [`Plugin::load`] goes to the audio
//! engine and comes back through [`Plugin::shutdown`].
//!
//! The Windows desktop calls [`desktop_host`] before starting its UI. It runs external
//! plugins in child processes. Other hosts use the native in-process backend.

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[cfg(any(windows, test, kani))]
mod exchange;
#[cfg(windows)]
mod isolated;
#[cfg(windows)]
pub use isolated::desktop_host;
#[cfg(not(windows))]
pub fn desktop_host() {}
mod clap;
mod midi;
mod scan;
mod turns;
mod vst3;
mod window;

pub use scan::{default_paths, find_bundles, scan};
pub use turns::Turn;
pub use window::{WindowId, set_owner as set_editor_owner};

use window::{WindowEvent, Windows};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot load {path}: {message}")]
    Load { path: PathBuf, message: String },
    #[error("{0}")]
    Plugin(String),
    #[error("{0}")]
    Window(String),
}

/// Held while a plugin library is loaded and set up. Plugins expect that from one thread at a
/// time: loading them from two threads at once corrupts the process's heap (#433).
static LOADING: Mutex<()> = Mutex::new(());

/// The turn to load a plugin library: one at a time in the whole process.
fn loading() -> MutexGuard<'static, ()> {
    LOADING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How the host introduces itself to plugins.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct HostInfo {
    pub name: String,
    pub vendor: String,
    pub url: String,
    pub version: String,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Format {
    Clap,
    Vst3,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Clap => "CLAP",
            Format::Vst3 => "VST3",
        }
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Kind {
    Instrument,
    Effect,
    Other,
}

/// A plugin found by [`scan`].
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PluginInfo {
    pub format: Format,
    /// The `.clap` file or `.vst3` bundle.
    pub path: PathBuf,
    /// CLAP plugin id, or the VST3 class id as 32 hex digits.
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub kind: Kind,
    /// CLAP features or VST3 sub-categories, as the plugin states them.
    pub categories: String,
}

/// What a plugin is activated for.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct AudioSetup {
    pub sample_rate: f64,
    /// The most frames per process call (the engine uses [`audio::MAX_BLOCK`]).
    pub max_frames: u32,
}

enum Inner {
    #[cfg(windows)]
    Worker(Box<isolated::Worker>),
    Clap(Box<clap::ClapPlugin>),
    Vst3(Box<vst3::Vst3Plugin>),
}

/// A loaded, active plugin (main-thread side).
pub struct Plugin {
    inner: Inner,
}

impl Plugin {
    pub fn fault_flag(&self) -> Option<std::sync::Arc<std::sync::atomic::AtomicBool>> {
        #[cfg(windows)]
        if let Inner::Worker(p) = &self.inner {
            return Some(p.fault.clone());
        }
        None
    }
    /// Loads, instantiates and activates `info`'s plugin. The returned processor goes to the
    /// audio engine; hand it back to [`Plugin::shutdown`] when the engine stops.
    pub fn load(
        info: &PluginInfo,
        host: &HostInfo,
        setup: AudioSetup,
    ) -> Result<(Plugin, Box<dyn audio::Processor>), Error> {
        #[cfg(windows)]
        if isolated::enabled() {
            return isolated::load(info, host, setup);
        }
        // A scan may be running on another thread.
        let _turn = loading();
        Ok(match info.format {
            Format::Clap => {
                let (p, processor) = clap::ClapPlugin::load(info, host, setup)?;
                (
                    Plugin {
                        inner: Inner::Clap(Box::new(p)),
                    },
                    processor,
                )
            }
            Format::Vst3 => {
                let (p, processor) = vst3::Vst3Plugin::load(info, host, setup)?;
                (
                    Plugin {
                        inner: Inner::Vst3(Box::new(p)),
                    },
                    processor,
                )
            }
        })
    }

    pub fn name(&self) -> &str {
        match &self.inner {
            Inner::Clap(p) => p.name(),
            Inner::Vst3(p) => p.name(),
            #[cfg(windows)]
            Inner::Worker(p) => p.name(),
        }
    }

    /// Audio ports or buses, as one line.
    pub fn ports(&self) -> &str {
        match &self.inner {
            Inner::Clap(p) => p.ports(),
            Inner::Vst3(p) => p.ports(),
            #[cfg(windows)]
            Inner::Worker(p) => p.ports(),
        }
    }

    /// Reported latency in frames.
    pub fn latency(&self) -> u32 {
        match &self.inner {
            Inner::Clap(p) => p.latency(),
            Inner::Vst3(p) => p.latency(),
            #[cfg(windows)]
            Inner::Worker(p) => p.latency(),
        }
    }

    pub fn has_editor(&self) -> bool {
        match &self.inner {
            Inner::Clap(p) => p.has_editor(),
            Inner::Vst3(p) => p.has_editor(),
            #[cfg(windows)]
            Inner::Worker(p) => p.has_editor(),
        }
    }

    /// Automatable parameters as (id, name, normalized value, two-state switch). Main thread.
    pub fn parameters(&mut self) -> Vec<(u32, String, f64, bool)> {
        match &mut self.inner {
            Inner::Vst3(p) => p.parameters(),
            Inner::Clap(_) => vec![],
            #[cfg(windows)]
            Inner::Worker(p) => p.parameters(),
        }
    }
    /// The knobs turned in the plugin's own window since the last call (#923): each entry is what
    /// one movement of the hand turned. A movement is over when the knob rests for a moment;
    /// with `at_once` as soon as nobody holds it. Main thread, after [`MainLoop::run_once`].
    pub fn take_turns(&mut self, at_once: bool) -> Vec<Vec<Turn>> {
        let turns = match &mut self.inner {
            Inner::Vst3(p) => p.take_turns(at_once),
            Inner::Clap(p) => p.take_turns(at_once),
            #[cfg(windows)]
            Inner::Worker(p) => return p.take_turns(at_once),
        };
        if turns.is_empty() {
            return Vec::new();
        }
        vec![turns]
    }

    /// Whether [`Plugin::take_turns`] holds something back that moved just now.
    pub fn turning(&self) -> bool {
        match &self.inner {
            Inner::Vst3(p) => p.turning(),
            Inner::Clap(p) => p.turning(),
            #[cfg(windows)]
            Inner::Worker(p) => p.turning(),
        }
    }

    /// Sets a parameter to a value of a [`Turn`]; the window, if it is open, shows it. Main
    /// thread.
    pub fn set_parameter(&mut self, id: u32, value: f64) {
        if !value.is_finite() {
            return;
        }
        match &mut self.inner {
            Inner::Vst3(p) => p.set_parameter(id, value),
            Inner::Clap(p) => p.set_parameter(id, value),
            #[cfg(windows)]
            Inner::Worker(p) => p.set_parameter(id, value),
        }
    }

    /// The plugin's state to save with a song, `None` if it has none to save. Main thread.
    pub fn save_state(&mut self) -> Option<Vec<u8>> {
        match &mut self.inner {
            Inner::Clap(p) => p.save_state(),
            Inner::Vst3(p) => p.save_state(),
            #[cfg(windows)]
            Inner::Worker(p) => p.save_state(),
        }
    }

    /// Restores a state from [`Plugin::save_state`]; false if the plugin can't take it.
    pub fn load_state(&mut self, bytes: &[u8]) -> bool {
        match &mut self.inner {
            Inner::Clap(p) => p.load_state(bytes),
            Inner::Vst3(p) => p.load_state(bytes),
            #[cfg(windows)]
            Inner::Worker(p) => p.load_state(bytes),
        }
    }

    pub fn editor_is_open(&self) -> bool {
        match &self.inner {
            Inner::Clap(p) => p.editor_is_open(),
            Inner::Vst3(p) => p.editor_is_open(),
            #[cfg(windows)]
            Inner::Worker(p) => p.editor_is_open(),
        }
    }

    fn editor_window(&self) -> Option<WindowId> {
        match &self.inner {
            Inner::Clap(p) => p.editor_window(),
            Inner::Vst3(p) => p.editor_window(),
            #[cfg(windows)]
            Inner::Worker(_) => None,
        }
    }

    /// Whether `processor` (back from the audio engine) belongs to this plugin.
    pub fn owns(&self, processor: &(dyn Any + Send)) -> bool {
        match &self.inner {
            Inner::Clap(p) => p.owns(processor),
            Inner::Vst3(p) => p.owns(processor),
            #[cfg(windows)]
            Inner::Worker(p) => p.owns(processor),
        }
    }

    /// Closes the editor, deactivates and destroys the plugin. `processor` is the plugin's
    /// processor back from the engine (if the engine handed it back).
    pub fn shutdown(self, main_loop: &mut MainLoop, processor: Option<Box<dyn Any + Send>>) {
        match self.inner {
            Inner::Clap(p) => p.shutdown(&mut main_loop.windows, processor),
            Inner::Vst3(p) => p.shutdown(&mut main_loop.windows, processor),
            #[cfg(windows)]
            Inner::Worker(p) => p.shutdown(),
        }
    }
}

/// The main-thread loop for plugins: editor windows, plugin timers, file descriptors and
/// callbacks.
#[derive(Default)]
pub struct MainLoop {
    windows: Windows,
}

impl MainLoop {
    pub fn new() -> MainLoop {
        MainLoop::default()
    }

    pub fn open_editor(&mut self, plugin: &mut Plugin) -> Result<(), Error> {
        match &mut plugin.inner {
            Inner::Clap(p) => p.open_editor(&mut self.windows),
            Inner::Vst3(p) => p.open_editor(&mut self.windows),
            #[cfg(windows)]
            Inner::Worker(p) => p.open_editor(),
        }
    }

    pub fn close_editor(&mut self, plugin: &mut Plugin) {
        match &mut plugin.inner {
            Inner::Clap(p) => p.close_editor(&mut self.windows),
            Inner::Vst3(p) => p.close_editor(&mut self.windows),
            #[cfg(windows)]
            Inner::Worker(p) => p.close_editor(),
        }
    }

    /// Services windows and plugins, waiting at most `max_wait` for something to happen.
    pub fn run_once(&mut self, plugins: &mut [Plugin], max_wait: Duration) {
        let deadline = Instant::now() + max_wait;
        let next_timer = plugins
            .iter()
            .filter_map(|p| match &p.inner {
                Inner::Clap(c) => c.next_timer(),
                Inner::Vst3(_) => None,
                #[cfg(windows)]
                Inner::Worker(_) => None,
            })
            .chain(platform_next_timer())
            .min();
        let wake = next_timer.map_or(deadline, |t| t.min(deadline));
        let timeout = wake.saturating_duration_since(Instant::now());
        self.wait(plugins, timeout);

        for event in self.windows.events() {
            let (WindowEvent::CloseRequested(id) | WindowEvent::Resized(id, _, _)) = event;
            let Some(plugin) = plugins.iter_mut().find(|p| p.editor_window() == Some(id)) else {
                continue;
            };
            match (event, &mut plugin.inner) {
                #[cfg(windows)]
                (_, Inner::Worker(_)) => {}
                (WindowEvent::CloseRequested(_), Inner::Clap(p)) => {
                    p.close_editor(&mut self.windows)
                }
                (WindowEvent::CloseRequested(_), Inner::Vst3(p)) => {
                    p.close_editor(&mut self.windows)
                }
                (WindowEvent::Resized(_, w, h), Inner::Clap(p)) => {
                    p.window_resized(&mut self.windows, w, h)
                }
                (WindowEvent::Resized(_, w, h), Inner::Vst3(p)) => {
                    p.window_resized(&mut self.windows, w, h)
                }
            }
        }
        #[cfg(target_os = "linux")]
        vst3::run_loop::fire_timers(Instant::now());
        for plugin in plugins.iter_mut() {
            match &mut plugin.inner {
                Inner::Clap(p) => p.idle(&mut self.windows),
                Inner::Vst3(p) => p.idle(&mut self.windows),
                #[cfg(windows)]
                Inner::Worker(p) => p.idle(),
            }
        }
    }

    /// Linux: poll the X connection and the plugins' file descriptors.
    #[cfg(target_os = "linux")]
    #[allow(unsafe_code)]
    fn wait(&mut self, plugins: &mut [Plugin], timeout: Duration) {
        use clack_extensions::posix_fd::FdFlags;
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        use std::os::fd::BorrowedFd;

        // (fd, owner: Some(plugin index) for CLAP, None for X11 / the VST3 run loop)
        let mut watched: Vec<(i32, Option<usize>, bool, PollFlags)> = Vec::new();
        if let Some(fd) = self.windows.fd() {
            watched.push((fd, None, false, PollFlags::IN));
        }
        for fd in vst3::run_loop::fds() {
            watched.push((fd, None, true, PollFlags::IN));
        }
        for (i, plugin) in plugins.iter().enumerate() {
            if let Inner::Clap(p) = &plugin.inner {
                for (fd, flags) in p.fds() {
                    let mut events = PollFlags::empty();
                    if flags.contains(FdFlags::READ) {
                        events |= PollFlags::IN;
                    }
                    if flags.contains(FdFlags::WRITE) {
                        events |= PollFlags::OUT;
                    }
                    watched.push((fd, Some(i), false, events));
                }
            }
        }
        // A plugin may register a bad descriptor; -1 must never become a `BorrowedFd` (#631).
        watched.retain(|(fd, ..)| *fd >= 0);
        // SAFETY: the descriptors are open for the duration of this call: the X connection
        // is ours, and plugins unregister descriptors before closing them (CLAP posix-fd
        // and VST3 IRunLoop contracts). Nothing runs between building and polling.
        let borrowed: Vec<BorrowedFd<'_>> = watched
            .iter()
            .map(|(fd, ..)| unsafe { BorrowedFd::borrow_raw(*fd) })
            .collect();
        let mut fds: Vec<PollFd<'_>> = borrowed
            .iter()
            .zip(&watched)
            .map(|(fd, (_, _, _, events))| PollFd::from_borrowed_fd(*fd, *events))
            .collect();
        let timespec = Timespec {
            tv_sec: timeout.as_secs() as i64,
            tv_nsec: i64::from(timeout.subsec_nanos()),
        };
        if poll(&mut fds, Some(&timespec)).unwrap_or(0) == 0 {
            return;
        }
        let ready: Vec<(i32, Option<usize>, bool, PollFlags)> = fds
            .iter()
            .zip(&watched)
            .filter(|(p, _)| !p.revents().is_empty())
            .map(|(p, (fd, owner, vst3, _))| (*fd, *owner, *vst3, p.revents()))
            .collect();
        drop(fds);
        for (fd, owner, is_vst3, revents) in ready {
            if is_vst3 {
                vst3::run_loop::fd_ready(fd);
            } else if let Some(i) = owner
                && let Inner::Clap(p) = &mut plugins[i].inner
            {
                let mut flags = FdFlags::empty();
                if revents.contains(PollFlags::IN) {
                    flags |= FdFlags::READ;
                }
                if revents.contains(PollFlags::OUT) {
                    flags |= FdFlags::WRITE;
                }
                if revents.intersects(PollFlags::ERR | PollFlags::HUP) {
                    flags |= FdFlags::ERROR;
                }
                p.on_fd(fd, flags);
            }
        }
    }

    /// Windows: pump window messages (ours and the plugins' child windows).
    #[cfg(windows)]
    fn wait(&mut self, _plugins: &mut [Plugin], timeout: Duration) {
        self.windows.pump(timeout);
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    fn wait(&mut self, _plugins: &mut [Plugin], timeout: Duration) {
        std::thread::sleep(timeout);
    }
}

#[cfg(target_os = "linux")]
fn platform_next_timer() -> Option<Instant> {
    vst3::run_loop::next_timer()
}

#[cfg(not(target_os = "linux"))]
fn platform_next_timer() -> Option<Instant> {
    None
}

/// Finds plugins by a selector: a name (case-insensitive substring), optionally prefixed by
/// `clap:` or `vst3:`. Exact name matches win over substring matches.
pub fn select<'a>(plugins: &'a [PluginInfo], selector: &str) -> Vec<&'a PluginInfo> {
    let (format, name) = match selector.split_once(':') {
        Some((f, n)) if f.eq_ignore_ascii_case("clap") => (Some(Format::Clap), n),
        Some((f, n)) if f.eq_ignore_ascii_case("vst3") => (Some(Format::Vst3), n),
        _ => (None, selector),
    };
    let name = name.to_lowercase();
    let candidates: Vec<&PluginInfo> = plugins
        .iter()
        .filter(|p| format.is_none_or(|f| p.format == f))
        .collect();
    let exact: Vec<&PluginInfo> = candidates
        .iter()
        .copied()
        .filter(|p| p.name.to_lowercase() == name)
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    candidates
        .into_iter()
        .filter(|p| p.name.to_lowercase().contains(&name))
        .collect()
}

/// The file name of a plugin path, for messages.
pub fn short_path(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Switches on an instrument's outputs with `activate` (bus, on) and returns the buses that
/// are on, in order. The main one comes first, so that it is on whatever the plugin says about
/// the others. Many plugins (JUCE's wrapper asks them for every layout) only take some
/// combinations: Surge XT's two scene outputs work together, but not one alone. So an output
/// that was refused gets a second try when the others are on, and one that stays refused is
/// switched off again.
fn activate_outputs(
    count: usize,
    main: Option<usize>,
    mut activate: impl FnMut(usize, bool) -> bool,
) -> Vec<usize> {
    if let Some(main) = main {
        activate(main, true);
    }
    let extra: Vec<usize> = (0..count).filter(|&i| Some(i) != main).collect();
    let mut on: Vec<bool> = extra.iter().map(|&i| activate(i, true)).collect();
    for (&i, on) in extra.iter().zip(&mut on).filter(|(_, on)| !**on) {
        *on = activate(i, true);
        if !*on {
            activate(i, false);
        }
    }
    let on = extra.iter().zip(on).filter(|(_, on)| *on).map(|(&i, _)| i);
    let mut all: Vec<usize> = main.into_iter().chain(on).collect();
    all.sort_unstable();
    all
}

/// Physical output bus and first channel for each additional stereo strip.
#[derive(Default)]
struct OutputPairs {
    names: Vec<String>,
    ports: Vec<(usize, usize)>,
    valid: bool,
}
impl OutputPairs {
    fn mono_outputs(&self, main: Option<usize>, buffers: &[Vec<Vec<f32>>]) -> u64 {
        let mut mask = u64::from(
            main.and_then(|m| buffers.get(m))
                .is_some_and(|b| b.len() == 1),
        );
        for (i, &(bus, channel)) in self.ports.iter().enumerate() {
            if buffers[bus].len() == channel + 1 {
                mask |= 1 << (i + 1);
            }
        }
        mask
    }
    fn add(&mut self, bus: usize, channels: usize, main: Option<usize>, name: &str) {
        for c in (0..channels).step_by(2) {
            if Some(bus) == main && c == 0 {
                continue;
            }
            if self.ports.len() >= 63 {
                break;
            }
            let mut label = name.trim().to_owned();
            if label.is_empty() {
                label = format!("Out {}", bus + 1);
            }
            if channels > 2 {
                label.push_str(&format!(" {}–{}", c + 1, (c + 2).min(channels)));
            }
            self.names.push(label);
            self.ports.push((bus, c));
        }
    }
    fn clear(&mut self, buffers: &mut [Vec<Vec<f32>>], n: usize) {
        self.valid = false;
        for &(bus, c) in &self.ports {
            for part in buffers[bus].iter_mut().skip(c).take(2) {
                part[..n].fill(0.);
            }
        }
    }
    fn read<'a>(
        &self,
        index: usize,
        buffers: &'a [Vec<Vec<f32>>],
    ) -> Option<(&'a [f32], &'a [f32])> {
        if !self.valid {
            return None;
        }
        let &(bus, c) = self.ports.get(index)?;
        let b = buffers.get(bus)?;
        Some((b.get(c)?, b.get(c + 1).unwrap_or(&b[c])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_mask_follows_declared_main_and_aux_outputs_even_when_silent() {
        let mut pairs = OutputPairs::default();
        let buffers = vec![vec![vec![]; 1], vec![vec![]; 2], vec![vec![]; 3]];
        for (bus, channels) in buffers.iter().enumerate() {
            pairs.add(bus, channels.len(), Some(0), "Kit");
        }
        // Main mono, then stereo, stereo and the unpaired last output.
        assert_eq!(pairs.mono_outputs(Some(0), &buffers), 0b1001);
    }

    /// A plugin that takes its main output with both scenes or with none (as Surge XT), and
    /// ends up with the layout it accepted last.
    #[test]
    fn the_main_output_stays_on_when_a_plugin_refuses_single_extra_ones() {
        let (mut wanted, mut layout, mut first) = ([false; 3], [false; 3], None);
        let on = activate_outputs(3, Some(0), |i, on| {
            first.get_or_insert(i);
            wanted[i] = on;
            let accepted = wanted[1] == wanted[2];
            if accepted {
                layout = wanted;
            }
            accepted
        });
        assert_eq!(first, Some(0));
        assert_eq!(on, [0, 1, 2]);
        assert_eq!(layout, [true; 3]);
    }

    #[test]
    fn an_output_that_stays_refused_is_switched_off_again() {
        let mut calls = Vec::new();
        let on = activate_outputs(3, Some(1), |i, on| {
            calls.push((i, on));
            i != 2
        });
        assert_eq!(on, [0, 1]);
        assert_eq!(calls.last(), Some(&(2, false)));
        assert_eq!(activate_outputs(0, None, |_, _| true), Vec::<usize>::new());
    }

    fn info(format: Format, name: &str) -> PluginInfo {
        PluginInfo {
            format,
            path: PathBuf::from(name),
            id: String::new(),
            name: name.to_string(),
            vendor: String::new(),
            version: String::new(),
            kind: Kind::Effect,
            categories: String::new(),
        }
    }

    #[test]
    fn select_prefers_exact_names_and_honours_the_format() {
        let list = vec![
            info(Format::Clap, "Surge XT"),
            info(Format::Vst3, "Surge XT"),
            info(Format::Clap, "Surge XT Effects"),
        ];
        assert_eq!(select(&list, "surge xt").len(), 2);
        let vst3 = select(&list, "vst3:Surge XT");
        assert_eq!(vst3.len(), 1);
        assert_eq!(vst3[0].format, Format::Vst3);
        assert_eq!(select(&list, "clap:effects").len(), 1);
        assert!(select(&list, "dragonfly").is_empty());
    }
}
