// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! One disposable process per scanner and per live external instance (#293).
//! The desktop enters here before starting Tauri or its single-instance plugin.
mod child;
mod mapping;
mod wire;

use crate::exchange::{self, Step};
use crate::{AudioSetup, Error, Format, HostInfo, Inner, Plugin, PluginInfo, Turn};
use mapping::Mapping;
use serde::{Deserialize, Serialize};
use std::{
    any::Any,
    hash::{BuildHasher, RandomState},
    io::Read,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{
            AtomicBool,
            Ordering::{Acquire, Relaxed, Release},
        },
    },
    time::{Duration, Instant},
};
use wire::Proxy;

static HOST: AtomicBool = AtomicBool::new(false);
pub fn enabled() -> bool {
    HOST.load(Relaxed)
}
const ARG: &str = "--taktloft-plugin-worker";
const SCAN: u32 = 1;
const LOAD: u32 = 2;
const OPEN: u32 = 3;
const CLOSE: u32 = 4;
const PARAMETERS: u32 = 8;
const SAVE: u32 = 5;
const RESTORE: u32 = 6;
const STOP: u32 = 7;
const PART: u32 = 9;
const MORE: u32 = 10;
const TURNS: u32 = 11;
const SET: u32 = 12;
/// What [`mapping::Page::turned`] says: a movement is over, or one is still going on.
const TURNED: u32 = 1;
const TURNING: u32 = 2;
const OK: u32 = 100;
const FAILED: u32 = 101;

#[derive(Serialize, Deserialize)]
struct Setup {
    info: PluginInfo,
    host: HostInfo,
    setup: AudioSetup,
    owner: u64,
}
#[derive(Serialize, Deserialize)]
struct Details {
    name: String,
    ports: String,
    editor: bool,
    sidechain: bool,
    outputs: Vec<String>,
    mono_outputs: u64,
}

pub fn desktop_host() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new(ARG)) {
        let Some(id) = args.next().and_then(|v| v.into_string().ok()) else {
            std::process::exit(2)
        };
        if !id.starts_with("Taktloft-")
            || id.len() > 64
            || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            std::process::exit(2);
        }
        // Parent owns stdin. A terminated parent must not leave active helpers.
        std::thread::spawn(|| {
            let _ = std::io::stdin().read_exact(&mut [0]);
            std::process::exit(0)
        });
        if child::run(&id).is_err() {
            std::process::exit(1);
        }
        std::process::exit(0);
    }
    HOST.store(true, Relaxed);
}

fn error(e: impl ToString) -> Error {
    Error::Plugin(e.to_string())
}
struct Process {
    page: Arc<Mapping>,
    child: Child,
    fault: Arc<AtomicBool>,
}
impl Process {
    fn spawn() -> Result<Self, Error> {
        use std::os::windows::process::CommandExt;
        let id = format!(
            "Taktloft-{}-{:016x}",
            std::process::id(),
            RandomState::new().hash_one(0u64)
        );
        let page = Arc::new(Mapping::open(&id, true).map_err(error)?);
        let child = Command::new(std::env::current_exe().map_err(error)?)
            .arg(ARG)
            .arg(&id)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x08000000)
            .spawn()
            .map_err(error)?;
        Ok(Self {
            page,
            child,
            fault: Arc::new(AtomicBool::new(false)),
        })
    }
    fn failed(&mut self) -> bool {
        if self.fault.load(Acquire) || !matches!(self.child.try_wait(), Ok(None)) {
            self.fault.store(true, Release);
            return true;
        }
        false
    }
    /// Has the worker do `cmd` with `bytes`, in as many parts as they and the answer take.
    fn call(&mut self, cmd: u32, bytes: &[u8]) -> Result<Vec<u8>, Error> {
        exchange::call(bytes, mapping::PART, |step, part| {
            let cmd = match step {
                Step::Part => PART,
                Step::Request => cmd,
                Step::More => MORE,
            };
            let data = self.exchange(cmd, part)?;
            Ok((data, self.page.more.load(Relaxed) != 0))
        })
    }
    fn exchange(&mut self, cmd: u32, bytes: &[u8]) -> Result<Vec<u8>, Error> {
        if self.failed() {
            return Err(error("Plugin crashed"));
        }
        self.page.put(bytes).map_err(error)?;
        self.page.control.store(cmd, Release);
        let start = Instant::now();
        let limit = Duration::from_millis(match cmd {
            SCAN => 5000,
            LOAD => 12000,
            STOP => 500,
            // A sampler reads its samples again, an editor may first build its window: only
            // one that hangs is given up.
            SAVE | RESTORE | OPEN => 30000,
            _ => 3000,
        });
        loop {
            let code = self.page.control.load(Acquire);
            if code == OK || code == FAILED {
                let data = self.page.get();
                self.page.control.store(0, Release);
                return if code == OK {
                    Ok(data)
                } else {
                    Err(error(String::from_utf8_lossy(&data)))
                };
            }
            if self.failed() {
                if matches!(self.page.control.load(Acquire), OK | FAILED) {
                    continue;
                }
                return Err(error("Plugin crashed"));
            }
            if start.elapsed() > limit {
                self.fault.store(true, Release);
                let _ = self.child.kill();
                return Err(error("Plugin did not respond"));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

pub(super) fn scan(path: &Path, format: Format) -> Result<Vec<PluginInfo>, Error> {
    let mut process = Process::spawn()?;
    let request = serde_json::to_vec(&(path, format)).map_err(error)?;
    let bytes = process.call(SCAN, &request)?;
    let mut infos: Vec<PluginInfo> = serde_json::from_slice(&bytes).map_err(error)?;
    for item in &mut infos {
        item.path = path.into();
        item.format = format;
    }
    Ok(infos)
}
pub(super) struct Worker {
    process: Process,
    pub fault: Arc<AtomicBool>,
    details: Details,
    state: Option<Vec<u8>>,
    terminated: bool,
}
pub(super) fn load(
    info: &PluginInfo,
    host: &HostInfo,
    setup: AudioSetup,
) -> Result<(Plugin, Box<dyn audio::Processor>), Error> {
    let mut process = Process::spawn()?;
    let req = Setup {
        info: info.clone(),
        host: host.clone(),
        setup,
        owner: crate::window::owner().map_or(0, |v| v.0),
    };
    let bytes = process.call(LOAD, &serde_json::to_vec(&req).map_err(error)?)?;
    let details: Details = serde_json::from_slice(&bytes).map_err(error)?;
    let fault = process.fault.clone();
    let proxy = Proxy::new(
        process.page.clone(),
        fault.clone(),
        details.name.clone(),
        details.sidechain,
        details.outputs.clone(),
        details.mono_outputs,
        mapping::Returns::open(&process.page, details.outputs.len(), false).map_err(error)?,
    );
    let worker = Worker {
        process,
        fault,
        details,
        state: None,
        terminated: false,
    };
    Ok((
        Plugin {
            inner: Inner::Worker(Box::new(worker)),
        },
        Box::new(proxy),
    ))
}
impl Worker {
    pub fn name(&self) -> &str {
        &self.details.name
    }
    pub fn ports(&self) -> &str {
        &self.details.ports
    }
    pub fn has_editor(&self) -> bool {
        self.details.editor && !self.fault.load(Acquire)
    }
    pub fn latency(&self) -> u32 {
        if self.fault.load(Acquire) {
            0
        } else {
            self.process
                .page
                .latency
                .load(Relaxed)
                .saturating_add(wire::PIPE)
        }
    }
    pub fn editor_is_open(&self) -> bool {
        self.has_editor() && self.process.page.editor.load(Acquire) != 0
    }
    pub fn open_editor(&mut self) -> Result<(), Error> {
        self.process.call(OPEN, &[]).map(|_| ())
    }
    pub fn close_editor(&mut self) {
        let _ = self.process.call(CLOSE, &[]);
    }
    pub fn parameters(&mut self) -> Vec<(u32, String, f64, bool)> {
        self.process
            .call(PARAMETERS, &[])
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default()
    }
    pub fn turning(&self) -> bool {
        self.process.page.turned.load(Acquire) == TURNING && !self.fault.load(Acquire)
    }
    pub fn take_turns(&mut self, at_once: bool) -> Vec<Vec<Turn>> {
        let turned = self.process.page.turned.load(Acquire);
        if !(turned == TURNED || at_once && turned == TURNING) || self.fault.load(Acquire) {
            return Vec::new();
        }
        let answer = self.process.call(TURNS, &[at_once.into()]).ok();
        let turns = answer.and_then(|d| serde_json::from_slice(&d).ok());
        turns.unwrap_or_default()
    }
    pub fn set_parameter(&mut self, id: u32, value: f64) {
        if let Ok(data) = serde_json::to_vec(&(id, value)) {
            let _ = self.process.call(SET, &data);
        }
    }
    pub fn save_state(&mut self) -> Option<Vec<u8>> {
        if let Ok(data) = self.process.call(SAVE, &[])
            && !data.is_empty()
        {
            self.state = Some(data);
        }
        self.state.clone()
    }
    pub fn load_state(&mut self, data: &[u8]) -> bool {
        let ok = self.process.call(RESTORE, data).is_ok();
        if ok || self.fault.load(Acquire) {
            self.state = Some(data.to_vec());
        }
        ok
    }
    pub fn owns(&self, p: &(dyn Any + Send)) -> bool {
        p.downcast_ref::<Proxy>()
            .is_some_and(|p| Arc::ptr_eq(&p.page, &self.process.page))
    }
    pub fn idle(&mut self) {
        if !self.terminated && self.process.failed() {
            let _ = self.process.child.kill();
            self.terminated = true;
        }
    }
    pub fn shutdown(mut self) {
        let _ = self.process.call(STOP, &[]);
    }
}
