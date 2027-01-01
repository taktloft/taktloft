// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Main-thread plugin lifecycle and editor pump in the child process.
use super::*;
use crate::exchange::Parts;
use crate::{MainLoop, WindowId};
use std::path::PathBuf;

fn reply(page: &Mapping, result: Result<Vec<u8>, Error>) {
    respond(page, result.map(|data| (data, false)));
}
/// Puts one part of an answer into the page, with whether there is more of it.
fn respond(page: &Mapping, result: Result<(Vec<u8>, bool), Error>) {
    let result = result.and_then(|(data, more)| {
        page.more.store(u32::from(more), Relaxed);
        page.put(&data).map_err(error)
    });
    let state = if let Err(err) = result {
        let text = err.to_string();
        let _ = page.put(&text.as_bytes()[..text.len().min(4096)]);
        FAILED
    } else {
        OK
    };
    page.control.store(state, Release);
}
fn scan(page: &Mapping) -> Result<Vec<u8>, Error> {
    let (path, format): (PathBuf, Format) = serde_json::from_slice(&page.get()).map_err(error)?;
    let list = match format {
        Format::Clap => crate::clap::scan(&path)?,
        Format::Vst3 => crate::vst3::scan(&path)?,
    };
    serde_json::to_vec(&list).map_err(error)
}

pub fn run(id: &str) -> Result<(), Error> {
    let page = Arc::new(Mapping::open(id, false).map_err(error)?);
    let deadline = Instant::now() + Duration::from_secs(10);
    while page.control.load(Acquire) == 0 {
        if Instant::now() >= deadline {
            return Err(error("No worker request"));
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let initial = page.control.load(Acquire);
    mapping::worker_setup(initial == SCAN, id);
    if initial == SCAN {
        reply(&page, scan(&page));
        return Ok(());
    }
    if initial != LOAD {
        return Err(error("Invalid request"));
    }
    let setup: Setup = serde_json::from_slice(&page.get()).map_err(error)?;
    if setup.owner != 0 {
        crate::set_editor_owner(Some(WindowId(setup.owner)))
    }
    let mut pump = MainLoop::new();
    let (mut plugin, proc) = match Plugin::load(&setup.info, &setup.host, setup.setup) {
        Ok(x) => x,
        Err(e) => {
            reply(&page, Err(e));
            return Ok(());
        }
    };
    let quit = Arc::new(AtomicBool::new(false));
    let sidechain = proc.has_sidechain();
    let mono_outputs = proc.mono_outputs();
    let outputs = proc.output_names().to_vec();
    let returns = mapping::Returns::open(&page, outputs.len(), true).map_err(error)?;
    let dsp = {
        let p = page.clone();
        let end = quit.clone();
        std::thread::spawn(move || wire::run(p, proc, end, returns))
    };
    let details = Details {
        name: plugin.name().into(),
        ports: plugin.ports().into(),
        editor: plugin.has_editor(),
        sidechain,
        outputs,
        mono_outputs,
    };
    page.latency.store(plugin.latency(), Relaxed);
    reply(&page, serde_json::to_vec(&details).map_err(error));
    let mut parts = Parts::default();
    let mut turns: Vec<Vec<Turn>> = Vec::new();
    loop {
        pump.run_once(std::slice::from_mut(&mut plugin), Duration::from_millis(5));
        if dsp.is_finished() {
            return Err(error("DSP thread exited"));
        }
        let switch = page.switch_key.load(Acquire);
        if switch != 0 {
            if let Inner::Vst3(native) = &plugin.inner
                && !native.activate_key(switch == 2)
            {
                return Err(error("Cannot activate sidechain bus"));
            }
            page.switch_key.store(0, Release);
        }
        page.latency.store(plugin.latency(), Relaxed);
        page.editor.store(plugin.editor_is_open() as u32, Release);
        turns.extend(plugin.take_turns(false));
        let turned = match (turns.is_empty(), plugin.turning()) {
            (false, _) => TURNED,
            (true, true) => TURNING,
            (true, false) => 0,
        };
        page.turned.store(turned, Release);
        let result = match page.control.load(Acquire) {
            OPEN => pump.open_editor(&mut plugin).map(|_| vec![]),
            CLOSE => {
                pump.close_editor(&mut plugin);
                Ok(vec![])
            }
            PARAMETERS => serde_json::to_vec(&plugin.parameters()).map_err(error),
            TURNS => {
                page.turned.store(0, Release);
                turns.extend(plugin.take_turns(page.get() == [1]));
                serde_json::to_vec(&std::mem::take(&mut turns)).map_err(error)
            }
            SET => serde_json::from_slice(&parts.request(page.get()))
                .map(|(id, value): (u32, f64)| {
                    plugin.set_parameter(id, value);
                    // The DSP thread takes it also while nothing is to be played.
                    page.wake();
                    vec![]
                })
                .map_err(error),
            SAVE => Ok(plugin.save_state().unwrap_or_default()),
            PART => {
                parts.add(&page.get());
                Ok(vec![])
            }
            MORE => {
                respond(&page, Ok(parts.more(mapping::PART)));
                continue;
            }
            RESTORE => {
                if plugin.load_state(&parts.request(page.get())) {
                    Ok(vec![])
                } else {
                    Err(error("Plugin rejected state"))
                }
            }
            STOP => break,
            _ => continue,
        };
        page.editor.store(plugin.editor_is_open() as u32, Release);
        respond(&page, result.map(|data| parts.answer(data, mapping::PART)));
    }
    quit.store(true, Release);
    page.wake();
    let processor = dsp.join().map_err(|_| error("DSP thread failed"))?;
    plugin.shutdown(&mut pump, Some(processor.into_any()));
    reply(&page, Ok(vec![]));
    Ok(())
}
