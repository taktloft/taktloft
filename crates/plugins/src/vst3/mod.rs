// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! VST3 hosting on the raw `vst3` bindings (MIT OR Apache-2.0, generated from the SDK
//! headers). The bindings give us the interfaces; the host side (module loading, buses,
//! process data, the objects in [`com`]) is ours, so this module is mostly `unsafe` calls.
//! Each call follows the lifecycle in the VST3 documentation ("Audio Processor Call
//! Sequence", "Edit Controller Call Sequence").

#![allow(unsafe_code)]
// The SDK's enums are `int` on Windows and `unsigned int` elsewhere, so a cast to the
// field's type is needed on one platform and redundant on the other.
#![allow(clippy::unnecessary_cast)]

mod com;
mod handler;
mod module;
mod processor;

use std::any::Any;
use std::ffi::{c_char, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use audio::Processor;
use vst3::Steinberg::Vst::BusDirections_::{kInput, kOutput};
use vst3::Steinberg::Vst::BusTypes_::kMain;
use vst3::Steinberg::Vst::MediaTypes_::{kAudio, kEvent};
use vst3::Steinberg::Vst::ProcessModes_::kRealtime;
use vst3::Steinberg::Vst::SpeakerArr::kStereo;
use vst3::Steinberg::Vst::SymbolicSampleSizes_::kSample32;
use vst3::Steinberg::Vst::{
    BusInfo, IAudioProcessor, IAudioProcessorTrait, IComponent, IComponentHandler, IComponentTrait,
    IConnectionPoint, IConnectionPointTrait, IEditController, IEditControllerTrait, IMidiMapping,
    IMidiMappingTrait, ParamID, ProcessSetup, SpeakerArrangement,
};
use vst3::Steinberg::{
    FUnknown, IBStream, IPlugFrame, IPlugView, IPlugViewTrait, IPluginBaseTrait, IPluginFactory3,
    IPluginFactory3Trait, IPluginFactoryTrait, TUID, ViewRect, kResultOk, kResultTrue,
};
use vst3::{ComPtr, ComWrapper, Interface};

use crate::midi::MidiMap;
use crate::turns::{Knob, Turn};
use crate::window::{WindowId, Windows, no_editor};
use crate::{AudioSetup, Error, HostInfo, PluginInfo};

use com::{HostApplication, MemoryStream, PlugFrame};
use handler::ComponentHandler;

#[cfg(target_os = "linux")]
pub(crate) use com::run_loop;

pub(crate) use module::scan;
use module::{Module, hex_to_cid};
use processor::Vst3Processor;

fn err(message: impl std::fmt::Display) -> Error {
    Error::Plugin(format!("VST3: {message}"))
}

#[cfg(target_os = "linux")]
const PLATFORM_TYPE: &std::ffi::CStr = c"X11EmbedWindowID";
#[cfg(windows)]
const PLATFORM_TYPE: &std::ffi::CStr = c"HWND";
#[cfg(not(any(target_os = "linux", windows)))]
const PLATFORM_TYPE: &std::ffi::CStr = c"NSView";

// ---------------------------------------------------------------------------------------
// Main-thread side of a loaded plugin

struct Editor {
    view: ComPtr<IPlugView>,
    frame: ComWrapper<PlugFrame>,
    window: WindowId,
    can_resize: bool,
}

pub(crate) struct Vst3Plugin {
    name: String,
    ports: String,
    latency: Arc<AtomicU32>,
    #[cfg(windows)]
    aux: Option<usize>,
    component: ComPtr<IComponent>,
    controller: Option<ComPtr<IEditController>>,
    separate_controller: bool,
    connections: Option<(ComPtr<IConnectionPoint>, ComPtr<IConnectionPoint>)>,
    audio_processor: ComPtr<IAudioProcessor>,
    handler: ComWrapper<ComponentHandler>,
    /// The plugin has other values than its knobs are known to have.
    values_changed: bool,
    editor: Option<Editor>,
    _host: ComWrapper<HostApplication>,
    _module: Arc<Module>,
}

/// Channel count of a speaker arrangement (one bit per speaker).
fn channels(arrangement: SpeakerArrangement) -> usize {
    arrangement.count_ones() as usize
}

/// Bus layout in one direction: arrangement per bus and the main bus.
struct Buses {
    names: Vec<String>,
    aux: Option<usize>,
    arrangements: Vec<SpeakerArrangement>,
    main: Option<usize>,
}

/// # Safety
/// `component` and `processor` must be the live, initialised component of one plugin.
unsafe fn audio_buses(
    component: &ComPtr<IComponent>,
    processor: &ComPtr<IAudioProcessor>,
    dir: i32,
) -> Buses {
    let mut buses = Buses {
        aux: None,
        names: Vec::new(),
        arrangements: Vec::new(),
        main: None,
    };
    // SAFETY: queries with out-structs we own.
    unsafe {
        for i in 0..component.getBusCount(kAudio as i32, dir) {
            let mut info: BusInfo = std::mem::zeroed();
            component.getBusInfo(kAudio as i32, dir, i, &mut info);
            let mut arrangement: SpeakerArrangement = 0;
            if processor.getBusArrangement(dir, i, &mut arrangement) != kResultOk {
                // Fall back to "first n speakers" for the bus's channel count.
                arrangement = (1u64 << info.channelCount.clamp(0, 63)) - 1;
            }
            if buses.main.is_none() && info.busType == kMain as i32 {
                buses.main = Some(buses.arrangements.len());
            }
            if buses.aux.is_none()
                && info.busType == vst3::Steinberg::Vst::BusTypes_::kAux as i32
                && (1..=2).contains(&info.channelCount)
            {
                buses.aux = Some(i as usize);
                if arrangement == 0 {
                    arrangement = if info.channelCount == 1 {
                        1 << 2
                    } else {
                        kStereo
                    };
                }
            }
            let n = info
                .name
                .iter()
                .position(|&x| x == 0)
                .unwrap_or(info.name.len());
            buses.names.push(String::from_utf16_lossy(&info.name[..n]));
            if dir == kOutput as i32 && arrangement == 0 && (1..=2).contains(&info.channelCount) {
                arrangement = if info.channelCount == 1 {
                    1 << 2
                } else {
                    kStereo
                };
            }
            buses.arrangements.push(arrangement);
        }
    }
    buses
}

impl Vst3Plugin {
    #[cfg(windows)]
    pub(crate) fn activate_key(&self, enabled: bool) -> bool {
        let Some(index) = self.aux else { return false };
        // SAFETY: the isolated DSP thread called setProcessing(false) and is
        // parked until this main-thread bus transition finishes.
        unsafe {
            if self.component.setActive(0) != kResultOk {
                return false;
            }
            let result = self.component.activateBus(
                kAudio as i32,
                kInput as i32,
                index as i32,
                enabled.into(),
            );
            self.component.setActive(1) == kResultOk && result == kResultOk
        }
    }
    pub(crate) fn load(
        info: &PluginInfo,
        host: &HostInfo,
        setup: AudioSetup,
    ) -> Result<(Vst3Plugin, Box<dyn Processor>), Error> {
        let module = Arc::new(Module::load(&info.path)?);
        let cid = hex_to_cid(&info.id).ok_or_else(|| err("bad class id"))?;
        let host_app = ComWrapper::new(HostApplication::new(&host.name));
        let host_ptr = host_app
            .as_com_ref::<FUnknown>()
            .ok_or_else(|| err("host context"))?
            .as_ptr();

        // SAFETY: the call sequence of the VST3 documentation: create and initialise the
        // component, find and initialise the controller, connect them, sync state, set up
        // buses and processing, activate. Every pointer passed is alive for the call.
        unsafe {
            let factory = &module.factory;
            if let Some(f3) = factory.cast::<IPluginFactory3>() {
                f3.setHostContext(host_ptr);
            }
            let create = |cid: &TUID, iid: &[u8; 16]| -> Option<*mut c_void> {
                let mut obj = std::ptr::null_mut();
                let result =
                    factory.createInstance(cid.as_ptr(), iid.as_ptr() as *const c_char, &mut obj);
                (result == kResultOk && !obj.is_null()).then_some(obj)
            };
            let component = create(&cid, &IComponent::IID)
                .and_then(|p| ComPtr::from_raw(p as *mut IComponent))
                .ok_or_else(|| err("createInstance(IComponent) failed"))?;
            if component.initialize(host_ptr) != kResultOk {
                return Err(err("component initialize failed"));
            }

            let (controller, separate_controller) = match component.cast::<IEditController>() {
                Some(c) => (Some(c), false),
                None => {
                    let mut controller_cid: TUID = [0; 16];
                    let controller = (component.getControllerClassId(&mut controller_cid)
                        == kResultOk)
                        .then(|| create(&controller_cid, &IEditController::IID))
                        .flatten()
                        .and_then(|p| ComPtr::from_raw(p as *mut IEditController));
                    match controller {
                        Some(c) if c.initialize(host_ptr) == kResultOk => (Some(c), true),
                        _ => (None, false),
                    }
                }
            };

            let mut connections = None;
            if let Some(controller) = controller.as_ref().filter(|_| separate_controller) {
                if let (Some(a), Some(b)) = (
                    component.cast::<IConnectionPoint>(),
                    controller.cast::<IConnectionPoint>(),
                ) {
                    a.connect(b.as_ptr());
                    b.connect(a.as_ptr());
                    connections = Some((a, b));
                }
                let stream = ComWrapper::new(MemoryStream::default());
                if let Some(s) = stream.as_com_ref::<IBStream>()
                    && component.getState(s.as_ptr()) == kResultOk
                {
                    stream.rewind();
                    controller.setComponentState(s.as_ptr());
                }
            }

            let (edits_tx, edits_rx) = rtrb::RingBuffer::new(1024);
            let handler = ComWrapper::new(ComponentHandler::new(edits_tx));
            if let (Some(c), Some(h)) = (&controller, handler.as_com_ref::<IComponentHandler>()) {
                c.setComponentHandler(h.as_ptr());
            }

            let processor = component
                .cast::<IAudioProcessor>()
                .ok_or_else(|| err("no IAudioProcessor"))?;

            let mut inputs = audio_buses(&component, &processor, kInput as i32);
            let mut outputs = audio_buses(&component, &processor, kOutput as i32);
            for buses in [&mut inputs, &mut outputs] {
                if let Some(m) = buses.main {
                    buses.arrangements[m] = kStereo;
                }
            }
            if processor.setBusArrangements(
                inputs.arrangements.as_mut_ptr(),
                inputs.arrangements.len() as i32,
                outputs.arrangements.as_mut_ptr(),
                outputs.arrangements.len() as i32,
            ) != kResultTrue
            {
                // The plugin keeps (or picks) its own layout; use what it reports.
                inputs = audio_buses(&component, &processor, kInput as i32);
                outputs = audio_buses(&component, &processor, kOutput as i32);
            }
            if let Some(m) = inputs.main {
                component.activateBus(kAudio as i32, kInput as i32, m as i32, 1);
            }
            if outputs.main.is_none() && !outputs.arrangements.is_empty() {
                outputs.main = Some(0);
            }
            let mut pairs = crate::OutputPairs::default();
            if info.kind == crate::Kind::Instrument {
                let active =
                    crate::activate_outputs(outputs.arrangements.len(), outputs.main, |i, on| {
                        component.activateBus(kAudio as i32, kOutput as i32, i as i32, on.into())
                            == kResultOk
                    });
                for i in active {
                    let count = channels(outputs.arrangements[i]);
                    pairs.add(i, count, outputs.main, &outputs.names[i]);
                }
            } else if let Some(m) = outputs.main {
                component.activateBus(kAudio as i32, kOutput as i32, m as i32, 1);
            }
            let event_inputs = component.getBusCount(kEvent as i32, kInput as i32);
            if event_inputs > 0 {
                component.activateBus(kEvent as i32, kInput as i32, 0, 1);
            }

            let mut process_setup = ProcessSetup {
                processMode: kRealtime as i32,
                symbolicSampleSize: kSample32 as i32,
                maxSamplesPerBlock: setup.max_frames as i32,
                sampleRate: setup.sample_rate,
            };
            if processor.setupProcessing(&mut process_setup) != kResultOk {
                return Err(err("setupProcessing failed"));
            }
            if component.setActive(1) != kResultOk {
                return Err(err("setActive failed"));
            }
            let latency = Arc::new(AtomicU32::new(processor.getLatencySamples()));

            let in_channels: Vec<usize> =
                inputs.arrangements.iter().map(|&a| channels(a)).collect();
            let out_channels: Vec<usize> =
                outputs.arrangements.iter().map(|&a| channels(a)).collect();
            let ports = format!(
                "audio in {in_channels:?}, out {out_channels:?} (main {:?}), event inputs {event_inputs}, {} controller",
                outputs.main,
                match (&controller, separate_controller) {
                    (None, _) => "no",
                    (Some(_), true) => "separate",
                    (Some(_), false) => "single-component",
                }
            );
            // Pitch bend and expression reach a VST3 plugin as parameters, which its
            // IMidiMapping names (only asked of an instrument that takes events).
            let midi_map = match controller.as_ref().and_then(|c| c.cast::<IMidiMapping>()) {
                Some(mapping) if event_inputs > 0 => MidiMap::resolve(|channel, controller| {
                    let mut id: ParamID = 0;
                    (mapping.getMidiControllerAssignment(0, channel, controller, &mut id)
                        == kResultOk)
                        .then_some(id)
                }),
                _ => MidiMap::default(),
            };
            let mut vst_processor = Vst3Processor::new(
                info.name.clone(),
                processor.clone(),
                &in_channels,
                &out_channels,
                inputs.main,
                inputs.aux,
                outputs.main,
                event_inputs > 0,
                midi_map,
                edits_rx,
                latency.clone(),
                setup,
            );
            vst_processor.pairs = pairs;
            let plugin = Vst3Plugin {
                name: info.name.clone(),
                ports,
                latency,
                #[cfg(windows)]
                aux: inputs.aux,
                component,
                controller,
                separate_controller,
                connections,
                audio_processor: processor,
                handler,
                values_changed: false,
                editor: None,
                _host: host_app,
                _module: module,
            };
            Ok((plugin, Box::new(vst_processor)))
        }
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
        self.controller.is_some()
    }

    /// The parameters that can be automated and are shown.
    pub(crate) fn parameters(&self) -> Vec<(u32, String, f64, bool)> {
        let Some(c) = &self.controller else {
            return vec![];
        };
        let list = handler::parameters(c, |flags| flags & 1 != 0 && flags & 0x12 == 0);
        list.into_iter()
            .map(|((id, name, value), switch)| (id, name, value, switch))
            .collect()
    }

    /// What a hand can turn in the editor: all but what is read-only or hidden.
    fn knobs(&self) -> Vec<Knob> {
        let list = self.controller.as_ref();
        let list = list.map(|c| handler::parameters(c, |flags| flags & 0x12 == 0));
        let list = list.unwrap_or_default().into_iter();
        list.map(|(knob, _)| knob).collect()
    }

    /// The knobs turned in the editor that rest now.
    pub(crate) fn take_turns(&mut self, at_once: bool) -> Vec<Turn> {
        self.handler.watch().take(Instant::now(), at_once)
    }

    pub(crate) fn turning(&self) -> bool {
        !self.handler.watch().rests()
    }

    pub(crate) fn set_parameter(&mut self, id: u32, value: f64) {
        if let Some(controller) = &self.controller {
            self.handler.set(controller, id, value);
        }
    }

    pub(crate) fn save_state(&mut self) -> Option<Vec<u8>> {
        let stream = ComWrapper::new(MemoryStream::default());
        let s = stream.as_com_ref::<IBStream>()?;
        // SAFETY: the stream is alive for the call; main thread.
        let ok = unsafe { self.component.getState(s.as_ptr()) } == kResultOk;
        ok.then(|| stream.bytes()).filter(|b| !b.is_empty())
    }

    /// Restores a state from [`Vst3Plugin::save_state`] into the component and tells the
    /// controller; false if the component refuses it.
    pub(crate) fn load_state(&mut self, bytes: &[u8]) -> bool {
        let stream = ComWrapper::new(MemoryStream::with_bytes(bytes.to_vec()));
        let Some(s) = stream.as_com_ref::<IBStream>() else {
            return false;
        };
        self.handler.watch().host_sets(None, 0.0, Instant::now());
        self.values_changed = true;
        // SAFETY: as in `save_state`.
        unsafe {
            if self.component.setState(s.as_ptr()) != kResultOk {
                return false;
            }
            if let Some(controller) = &self.controller {
                stream.rewind();
                controller.setComponentState(s.as_ptr());
            }
        }
        true
    }

    pub(crate) fn editor_window(&self) -> Option<WindowId> {
        self.editor.as_ref().map(|e| e.window)
    }

    pub(crate) fn editor_is_open(&self) -> bool {
        self.editor.is_some()
    }

    pub(crate) fn owns(&self, processor: &(dyn Any + Send)) -> bool {
        processor
            .downcast_ref::<Vst3Processor>()
            .is_some_and(|p| p.processor.as_ptr() == self.audio_processor.as_ptr())
    }

    pub(crate) fn open_editor(&mut self, windows: &mut Windows) -> Result<(), Error> {
        if let Some(editor) = &self.editor {
            // Open already, perhaps behind other windows: to the front.
            windows.raise(editor.window);
            return Ok(());
        }
        let controller = self
            .controller
            .as_ref()
            .ok_or_else(|| no_editor(&self.name))?;
        // SAFETY: editor lifecycle per the IPlugView documentation: create, check the
        // platform, set the frame, size the parent window, attach. The frame object and the
        // window outlive the view's use of them (`close_editor` detaches first).
        unsafe {
            let view = ComPtr::from_raw(controller.createView(c"editor".as_ptr()))
                .ok_or_else(|| no_editor(&self.name))?;
            if view.isPlatformTypeSupported(PLATFORM_TYPE.as_ptr()) != kResultTrue {
                return Err(no_editor(&self.name));
            }
            let frame = ComWrapper::new(PlugFrame::new());
            let frame_ptr = frame
                .as_com_ref::<IPlugFrame>()
                .map_or(std::ptr::null_mut(), |f| f.as_ptr());
            view.setFrame(frame_ptr);
            let mut rect: ViewRect = std::mem::zeroed();
            let (mut width, mut height) = (640, 480);
            if view.getSize(&mut rect) == kResultOk && rect.right > rect.left {
                width = (rect.right - rect.left) as u32;
                height = (rect.bottom - rect.top) as u32;
            }
            let can_resize = view.canResize() == kResultTrue;
            let window = match windows.create(&self.name, width, height, can_resize) {
                Ok(w) => w,
                Err(e) => {
                    view.setFrame(std::ptr::null_mut());
                    return Err(e);
                }
            };
            let parent = window.0 as usize as *mut c_void;
            if view.attached(parent, PLATFORM_TYPE.as_ptr()) != kResultOk {
                view.setFrame(std::ptr::null_mut());
                windows.destroy(window);
                return Err(err(format!("{}: attaching the editor failed", self.name)));
            }
            // Some editors only know their real size once attached.
            let mut after: ViewRect = std::mem::zeroed();
            if view.getSize(&mut after) == kResultOk
                && after.right > after.left
                && (after.right - after.left, after.bottom - after.top)
                    != (width as i32, height as i32)
            {
                windows.resize(
                    window,
                    (after.right - after.left) as u32,
                    (after.bottom - after.top) as u32,
                );
            }
            windows.raise(window);
            self.editor = Some(Editor {
                view,
                frame,
                window,
                can_resize,
            });
        }
        let knobs = self.knobs();
        self.handler.watch().open(knobs);
        Ok(())
    }

    pub(crate) fn close_editor(&mut self, windows: &mut Windows) {
        let Some(editor) = self.editor.take() else {
            return;
        };
        self.handler.watch().close();
        // SAFETY: detach while the window still exists, then drop our references.
        unsafe {
            editor.view.removed();
            editor.view.setFrame(std::ptr::null_mut());
        }
        drop(editor.view);
        drop(editor.frame);
        windows.destroy(editor.window);
    }

    pub(crate) fn window_resized(&mut self, windows: &mut Windows, width: u32, height: u32) {
        let Some(editor) = &self.editor else { return };
        // SAFETY: the view is attached; rects are ours.
        unsafe {
            let mut rect = ViewRect {
                left: 0,
                top: 0,
                right: width as i32,
                bottom: height as i32,
            };
            if editor.can_resize {
                editor.view.checkSizeConstraint(&mut rect);
                editor.view.onSize(&mut rect);
            } else {
                editor.view.getSize(&mut rect);
            }
            let size = (
                (rect.right - rect.left) as u32,
                (rect.bottom - rect.top) as u32,
            );
            if size != (width, height) && size.0 > 0 && size.1 > 0 {
                windows.resize(editor.window, size.0, size.1);
            }
        }
    }

    pub(crate) fn idle(&mut self, windows: &mut Windows) {
        let flags = self.handler.take_restart_flags();
        if flags & vst3::Steinberg::Vst::RestartFlags_::kLatencyChanged as i32 != 0 {
            // SAFETY: the main thread owns the live component and its audio processor.
            let frames = unsafe { self.audio_processor.getLatencySamples() };
            self.latency.store(frames, Ordering::Relaxed);
        }
        let values = vst3::Steinberg::Vst::RestartFlags_::kParamValuesChanged as i32;
        self.values_changed |= flags & values != 0;
        self.handler.edits().send_late();
        let Some(editor) = &self.editor else { return };
        // Not while a knob moves, whose value before is still needed.
        if self.values_changed && self.handler.watch().rests() {
            self.values_changed = false;
            let knobs = self.knobs();
            self.handler.watch().know(knobs);
        }
        let requested = editor.frame.requested.lock().unwrap().take();
        if let Some((w, h)) = requested.filter(|&(w, h)| w > 0 && h > 0) {
            windows.resize(editor.window, w as u32, h as u32);
            let mut rect = ViewRect {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            };
            // SAFETY: attached view, our rect.
            unsafe { editor.view.onSize(&mut rect) };
        }
    }

    /// Deactivates and terminates the plugin; `processor` (back from the audio thread, where
    /// processing was already switched off) is released first.
    pub(crate) fn shutdown(
        mut self,
        windows: &mut Windows,
        processor: Option<Box<dyn Any + Send>>,
    ) {
        self.close_editor(windows);
        drop(processor);
        // SAFETY: the termination sequence of the VST3 documentation.
        unsafe {
            self.component.setActive(0);
            if let Some((a, b)) = &self.connections {
                a.disconnect(b.as_ptr());
                b.disconnect(a.as_ptr());
            }
            if let Some(c) = &self.controller {
                c.setComponentHandler(std::ptr::null_mut());
                if self.separate_controller {
                    c.terminate();
                }
            }
            self.component.terminate();
        }
        // Release the secondary interfaces before the objects they belong to: some
        // frameworks (DPF) count references per interface and warn, or worse, when the
        // component goes away while its processor or connection point is still held.
        let Vst3Plugin {
            component,
            controller,
            connections,
            audio_processor,
            handler,
            _host,
            _module,
            ..
        } = self;
        drop(connections);
        drop(audio_processor);
        drop(controller);
        drop(component);
        drop(handler);
        drop(_host);
        drop(_module);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_has_two_channels() {
        assert_eq!(channels(kStereo), 2);
    }
}
