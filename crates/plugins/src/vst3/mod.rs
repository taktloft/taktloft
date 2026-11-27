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

use std::any::Any;
use std::ffi::{c_char, c_void};
use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use audio::{Event as AudioEvent, EventKind, Processor};
use vst3::Steinberg::Vst::BusDirections_::{kInput, kOutput};
use vst3::Steinberg::Vst::BusTypes_::kMain;
use vst3::Steinberg::Vst::Event_::EventTypes_::{kNoteOffEvent, kNoteOnEvent};
use vst3::Steinberg::Vst::MediaTypes_::{kAudio, kEvent};
use vst3::Steinberg::Vst::ProcessContext_::StatesAndFlags_::{
    kContTimeValid, kPlaying, kProjectTimeMusicValid, kTempoValid, kTimeSigValid,
};
use vst3::Steinberg::Vst::ProcessModes_::kRealtime;
use vst3::Steinberg::Vst::SpeakerArr::kStereo;
use vst3::Steinberg::Vst::SymbolicSampleSizes_::kSample32;
use vst3::Steinberg::Vst::{
    AudioBusBuffers, AudioBusBuffers__type0, BusInfo, Event as VstEvent, Event__type0,
    IAudioProcessor, IAudioProcessorTrait, IComponent, IComponentHandler, IComponentTrait,
    IConnectionPoint, IConnectionPointTrait, IEditController, IEditControllerTrait, IEventList,
    IMidiMapping, IMidiMappingTrait, IParameterChanges, NoteOffEvent, NoteOnEvent, ParamID,
    ParamValue, ProcessContext, ProcessData, ProcessSetup, SpeakerArrangement,
};
use vst3::Steinberg::{
    FUnknown, IBStream, IPlugFrame, IPlugView, IPlugViewTrait, IPluginBaseTrait, IPluginFactory,
    IPluginFactory2, IPluginFactory2Trait, IPluginFactory3, IPluginFactory3Trait,
    IPluginFactoryTrait, PClassInfo, PClassInfo2, PFactoryInfo, TUID, ViewRect, kResultOk,
    kResultTrue,
};
use vst3::{ComPtr, ComWrapper, Interface};

use crate::midi::MidiMap;
use crate::window::{WindowId, Windows, no_editor};
use crate::{AudioSetup, Error, Format, HostInfo, Kind, PluginInfo};

use com::{
    ComponentHandler, EventList, HostApplication, MemoryStream, ParameterChanges, PlugFrame,
    from_c_chars,
};

#[cfg(target_os = "linux")]
pub(crate) use com::run_loop;

fn err(message: impl std::fmt::Display) -> Error {
    Error::Plugin(format!("VST3: {message}"))
}

/// The category of audio processor classes in a VST3 factory.
const AUDIO_MODULE_CLASS: &str = "Audio Module Class";

#[cfg(target_os = "linux")]
const PLATFORM_TYPE: &std::ffi::CStr = c"X11EmbedWindowID";
#[cfg(windows)]
const PLATFORM_TYPE: &std::ffi::CStr = c"HWND";
#[cfg(not(any(target_os = "linux", windows)))]
const PLATFORM_TYPE: &std::ffi::CStr = c"NSView";

// ---------------------------------------------------------------------------------------
// Module (the shared library inside a .vst3 bundle)

struct Module {
    factory: ComPtr<IPluginFactory>,
    /// Never unloaded: plugins commonly leave threads or atexit handlers behind, and
    /// unloading them is a classic source of crashes at exit.
    _library: ManuallyDrop<libloading::Library>,
}

/// The shared library inside a bundle (or the file itself for a single-file `.vst3`).
fn binary_path(bundle: &Path) -> PathBuf {
    if bundle.is_file() {
        return bundle.to_path_buf();
    }
    let stem = bundle
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let contents = bundle.join("Contents");
    if cfg!(target_os = "linux") {
        contents
            .join(format!("{}-linux", std::env::consts::ARCH))
            .join(format!("{stem}.so"))
    } else if cfg!(windows) {
        let arch = if cfg!(target_arch = "aarch64") {
            "arm64-win"
        } else {
            "x86_64-win"
        };
        contents.join(arch).join(format!("{stem}.vst3"))
    } else {
        contents.join("MacOS").join(stem)
    }
}

impl Module {
    fn load(bundle: &Path) -> Result<Module, Error> {
        let binary = binary_path(bundle);
        let load_err = |message: String| Error::Load {
            path: bundle.to_path_buf(),
            message,
        };
        // SAFETY: loading a plugin library runs its initialisers; that is inherent to hosting
        // and limited to files the user chose. Symbol types follow the VST3 SDK's exports.
        unsafe {
            #[cfg(unix)]
            let library = {
                use libloading::os::unix::{Library, RTLD_LAZY, RTLD_LOCAL};
                let lib = Library::open(Some(&binary), RTLD_LAZY | RTLD_LOCAL)
                    .map_err(|e| load_err(e.to_string()))?;
                let handle = lib.into_raw();
                let lib = Library::from_raw(handle);
                // Linux modules must be initialised with their dlopen handle.
                if let Ok(entry) =
                    lib.get::<unsafe extern "C" fn(*mut c_void) -> bool>(b"ModuleEntry\0")
                    && !entry(handle)
                {
                    return Err(load_err("ModuleEntry failed".into()));
                }
                libloading::Library::from(lib)
            };
            #[cfg(windows)]
            let library = {
                let lib = libloading::Library::new(&binary).map_err(|e| load_err(e.to_string()))?;
                if let Ok(init) = lib.get::<unsafe extern "system" fn() -> bool>(b"InitDll\0")
                    && !init()
                {
                    return Err(load_err("InitDll failed".into()));
                }
                lib
            };
            let get_factory = library
                .get::<unsafe extern "system" fn() -> *mut IPluginFactory>(b"GetPluginFactory\0")
                .map_err(|e| load_err(e.to_string()))?;
            let factory = ComPtr::from_raw(get_factory())
                .ok_or_else(|| load_err("GetPluginFactory returned null".into()))?;
            Ok(Module {
                factory,
                _library: ManuallyDrop::new(library),
            })
        }
    }
}

fn cid_to_hex(cid: &TUID) -> String {
    cid.iter().map(|b| format!("{:02X}", *b as u8)).collect()
}

fn hex_to_cid(hex: &str) -> Option<TUID> {
    if hex.len() != 32 {
        return None;
    }
    let mut cid: TUID = [0; 16];
    for (i, c) in cid.iter_mut().enumerate() {
        *c = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()? as c_char;
    }
    Some(cid)
}

/// Lists the audio processors in a `.vst3` bundle.
pub(crate) fn scan(path: &Path) -> Result<Vec<PluginInfo>, Error> {
    let module = Module::load(path)?;
    let factory = &module.factory;
    let mut list = Vec::new();
    // SAFETY: plain factory queries with out-structs we own.
    unsafe {
        let mut factory_info: PFactoryInfo = std::mem::zeroed();
        factory.getFactoryInfo(&mut factory_info);
        let factory_vendor = from_c_chars(&factory_info.vendor);
        let factory2 = factory.cast::<IPluginFactory2>();
        for i in 0..factory.countClasses() {
            let mut info: PClassInfo = std::mem::zeroed();
            if factory.getClassInfo(i, &mut info) != kResultOk
                || from_c_chars(&info.category) != AUDIO_MODULE_CLASS
            {
                continue;
            }
            let (categories, vendor, version) = match &factory2 {
                Some(f2) => {
                    let mut info2: PClassInfo2 = std::mem::zeroed();
                    if f2.getClassInfo2(i, &mut info2) == kResultOk {
                        (
                            from_c_chars(&info2.subCategories),
                            from_c_chars(&info2.vendor),
                            from_c_chars(&info2.version),
                        )
                    } else {
                        Default::default()
                    }
                }
                None => Default::default(),
            };
            let kind = if categories.split('|').any(|c| c == "Instrument") {
                Kind::Instrument
            } else if categories.split('|').any(|c| c == "Fx") {
                Kind::Effect
            } else {
                Kind::Other
            };
            list.push(PluginInfo {
                format: Format::Vst3,
                path: path.to_path_buf(),
                id: cid_to_hex(&info.cid),
                name: from_c_chars(&info.name),
                vendor: if vendor.is_empty() {
                    factory_vendor.clone()
                } else {
                    vendor
                },
                version,
                kind,
                categories,
            });
        }
    }
    Ok(list)
}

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
    latency: u32,
    component: ComPtr<IComponent>,
    controller: Option<ComPtr<IEditController>>,
    separate_controller: bool,
    connections: Option<(ComPtr<IConnectionPoint>, ComPtr<IConnectionPoint>)>,
    audio_processor: ComPtr<IAudioProcessor>,
    handler: ComWrapper<ComponentHandler>,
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
            buses.arrangements.push(arrangement);
        }
    }
    buses
}

impl Vst3Plugin {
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
            if let Some(m) = outputs.main {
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
            let latency = processor.getLatencySamples();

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
            let vst_processor = Vst3Processor::new(
                info.name.clone(),
                processor.clone(),
                &in_channels,
                &out_channels,
                inputs.main,
                outputs.main,
                event_inputs > 0,
                midi_map,
                edits_rx,
                setup,
            );
            let plugin = Vst3Plugin {
                name: info.name.clone(),
                ports,
                latency,
                component,
                controller,
                separate_controller,
                connections,
                audio_processor: processor,
                handler,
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
        self.latency
    }

    pub(crate) fn has_editor(&self) -> bool {
        self.controller.is_some()
    }

    /// The component's state (what `IComponent::getState` writes), `None` if it has none.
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
        Ok(())
    }

    pub(crate) fn close_editor(&mut self, windows: &mut Windows) {
        let Some(editor) = self.editor.take() else {
            return;
        };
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
        // Latency changes etc. would need a restart of processing; recorded, not acted on.
        let _ = self.handler.take_restart_flags();
        let Some(editor) = &self.editor else { return };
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

// ---------------------------------------------------------------------------------------
// Audio-thread side

struct Vst3Processor {
    name: String,
    processor: ComPtr<IAudioProcessor>,
    /// Bus → channel → samples, each `max_frames` long.
    in_buffers: Vec<Vec<Vec<f32>>>,
    out_buffers: Vec<Vec<Vec<f32>>>,
    /// Bus → channel pointers into the buffers above (what AudioBusBuffers points to).
    _in_pointers: Vec<Vec<*mut f32>>,
    _out_pointers: Vec<Vec<*mut f32>>,
    in_buses: Vec<AudioBusBuffers>,
    out_buses: Vec<AudioBusBuffers>,
    main_in: Option<usize>,
    main_out: Option<usize>,
    events: Option<ComWrapper<EventList>>,
    param_in: ComWrapper<ParameterChanges>,
    param_out: ComWrapper<ParameterChanges>,
    edits: rtrb::Consumer<(ParamID, ParamValue)>,
    context: ProcessContext,
    held: [u128; 16],
    /// Where the plugin maps pitch bend and expression.
    midi_map: MidiMap,
    /// Channels with a bend or expression other than the rest value.
    bent: u16,
    processing: bool,
}

// SAFETY: the raw pointers point into the heap buffers this struct owns (they don't move when
// the struct moves), and the COM objects are only used by whichever single thread currently
// owns the processor.
unsafe impl Send for Vst3Processor {}

impl Vst3Processor {
    #[allow(clippy::too_many_arguments)]
    fn new(
        name: String,
        processor: ComPtr<IAudioProcessor>,
        in_channels: &[usize],
        out_channels: &[usize],
        main_in: Option<usize>,
        main_out: Option<usize>,
        has_event_input: bool,
        midi_map: MidiMap,
        edits: rtrb::Consumer<(ParamID, ParamValue)>,
        setup: AudioSetup,
    ) -> Vst3Processor {
        let max = setup.max_frames as usize;
        let alloc = |counts: &[usize]| -> Vec<Vec<Vec<f32>>> {
            counts.iter().map(|&n| vec![vec![0.0; max]; n]).collect()
        };
        let mut in_buffers = alloc(in_channels);
        let mut out_buffers = alloc(out_channels);
        let pointers = |buffers: &mut Vec<Vec<Vec<f32>>>| -> Vec<Vec<*mut f32>> {
            buffers
                .iter_mut()
                .map(|bus| bus.iter_mut().map(|c| c.as_mut_ptr()).collect())
                .collect()
        };
        let mut in_pointers = pointers(&mut in_buffers);
        let mut out_pointers = pointers(&mut out_buffers);
        let buses = |pointers: &mut Vec<Vec<*mut f32>>| -> Vec<AudioBusBuffers> {
            pointers
                .iter_mut()
                .map(|p| AudioBusBuffers {
                    numChannels: p.len() as i32,
                    silenceFlags: 0,
                    __field0: AudioBusBuffers__type0 {
                        channelBuffers32: p.as_mut_ptr(),
                    },
                })
                .collect()
        };
        let in_buses = buses(&mut in_pointers);
        let out_buses = buses(&mut out_pointers);
        // SAFETY: ProcessContext is plain data; all-zero is a valid (empty) value.
        let mut context: ProcessContext = unsafe { std::mem::zeroed() };
        context.sampleRate = setup.sample_rate;
        context.tempo = 120.0;
        context.timeSigNumerator = 4;
        context.timeSigDenominator = 4;
        context.state =
            (kPlaying | kTempoValid | kTimeSigValid | kProjectTimeMusicValid | kContTimeValid)
                as u32;
        Vst3Processor {
            name,
            processor,
            in_buffers,
            out_buffers,
            _in_pointers: in_pointers,
            _out_pointers: out_pointers,
            in_buses,
            out_buses,
            main_in,
            main_out,
            events: has_event_input.then(|| ComWrapper::new(EventList::with_capacity(1024))),
            param_in: ComWrapper::new(ParameterChanges::input(64)),
            param_out: ComWrapper::new(ParameterChanges::output()),
            edits,
            context,
            held: [0; 16],
            midi_map,
            bent: 0,
            processing: false,
        }
    }

    fn note_event(frame: u32, kind: i32, channel: u8, key: u8, velocity: f32) -> VstEvent {
        let body = if kind == kNoteOnEvent as i32 {
            Event__type0 {
                noteOn: NoteOnEvent {
                    channel: i16::from(channel),
                    pitch: i16::from(key),
                    tuning: 0.0,
                    velocity,
                    length: 0,
                    noteId: -1,
                },
            }
        } else {
            Event__type0 {
                noteOff: NoteOffEvent {
                    channel: i16::from(channel),
                    pitch: i16::from(key),
                    velocity,
                    noteId: -1,
                    tuning: 0.0,
                },
            }
        };
        VstEvent {
            busIndex: 0,
            sampleOffset: frame as i32,
            ppqPosition: 0.0,
            flags: 0,
            r#type: kind as u16,
            __field0: body,
        }
    }

    fn push_events(&mut self, events: &[AudioEvent]) {
        if let Some(list) = &self.events {
            list.clear();
        }
        for e in events {
            if let Some(list) = &self.events {
                Self::push_note(list, &mut self.held, e);
            }
            self.push_controls(e);
        }
    }

    /// Pitch bend and expression as parameter points, where the plugin maps them to a
    /// parameter (its `IMidiMapping`); otherwise they are dropped.
    fn push_controls(&mut self, e: &AudioEvent) {
        let frame = e.frame as i32;
        match e.kind {
            EventKind::PitchBend { channel, semitones } => {
                if let Some((id, v)) = self.midi_map.bend(channel, semitones) {
                    self.bent |= 1 << (channel & 15);
                    self.param_in.add_point(id, frame, v);
                }
            }
            EventKind::Expression { channel, value } => {
                if let Some((id, v)) = self.midi_map.expression(channel, value) {
                    self.bent |= 1 << (channel & 15);
                    self.param_in.add_point(id, frame, v);
                }
            }
            EventKind::AllNotesOff => {
                // Notes stopped while bent or faded must not leave the channel that way.
                let bent = std::mem::take(&mut self.bent);
                for channel in (0..16u8).filter(|c| bent & (1 << c) != 0) {
                    if let Some((id, v)) = self.midi_map.bend(channel, 0.0) {
                        self.param_in.add_point(id, frame, v);
                    }
                    if let Some((id, v)) = self.midi_map.expression(channel, 1.0) {
                        self.param_in.add_point(id, frame, v);
                    }
                }
            }
            _ => {}
        }
    }

    fn push_note(list: &ComWrapper<EventList>, held: &mut [u128; 16], e: &AudioEvent) {
        {
            match e.kind {
                EventKind::NoteOn {
                    channel,
                    key,
                    velocity,
                } => {
                    held[usize::from(channel & 15)] |= 1 << (key & 127);
                    list.push(Self::note_event(
                        e.frame,
                        kNoteOnEvent as i32,
                        channel,
                        key,
                        velocity,
                    ));
                }
                EventKind::NoteOff { channel, key } => {
                    held[usize::from(channel & 15)] &= !(1 << (key & 127));
                    list.push(Self::note_event(
                        e.frame,
                        kNoteOffEvent as i32,
                        channel,
                        key,
                        0.0,
                    ));
                }
                EventKind::AllNotesOff => {
                    for channel in 0..16u8 {
                        let mut keys = std::mem::take(&mut held[usize::from(channel)]);
                        while keys != 0 {
                            let key = keys.trailing_zeros() as u8;
                            keys &= keys - 1;
                            list.push(Self::note_event(
                                e.frame,
                                kNoteOffEvent as i32,
                                channel,
                                key,
                                0.0,
                            ));
                        }
                    }
                }
                // Built-in instruments' own events, and the controls (`push_controls`).
                EventKind::Action { .. }
                | EventKind::PitchBend { .. }
                | EventKind::Expression { .. } => {}
            }
        }
    }
}

impl Processor for Vst3Processor {
    fn name(&self) -> &str {
        &self.name
    }

    fn start(&mut self) {
        if !self.processing {
            // SAFETY: the component is active; called on the audio thread as documented.
            unsafe { self.processor.setProcessing(1) };
            self.processing = true;
        }
    }

    fn process(&mut self, events: &[AudioEvent], left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        for (b, bus) in self.in_buffers.iter_mut().enumerate() {
            for (c, channel) in bus.iter_mut().enumerate() {
                let buf = &mut channel[..n];
                match (Some(b) == self.main_in, c) {
                    (true, 0) => buf.copy_from_slice(left),
                    (true, 1) => buf.copy_from_slice(right),
                    _ => buf.fill(0.0),
                }
            }
        }
        self.param_in.clear();
        while let Ok((id, value)) = self.edits.pop() {
            self.param_in.set(id, value);
        }
        self.push_events(events);
        let events_ptr: *mut IEventList = self
            .events
            .as_ref()
            .and_then(|e| e.as_com_ref::<IEventList>())
            .map_or(std::ptr::null_mut(), |r| r.as_ptr());
        let param_in = self
            .param_in
            .as_com_ref::<IParameterChanges>()
            .map_or(std::ptr::null_mut(), |r| r.as_ptr());
        let param_out = self
            .param_out
            .as_com_ref::<IParameterChanges>()
            .map_or(std::ptr::null_mut(), |r| r.as_ptr());
        self.context.projectTimeMusic =
            self.context.projectTimeSamples as f64 / self.context.sampleRate * self.context.tempo
                / 60.0;
        let mut data = ProcessData {
            processMode: kRealtime as i32,
            symbolicSampleSize: kSample32 as i32,
            numSamples: n as i32,
            numInputs: self.in_buses.len() as i32,
            numOutputs: self.out_buses.len() as i32,
            inputs: self.in_buses.as_mut_ptr(),
            outputs: self.out_buses.as_mut_ptr(),
            inputParameterChanges: param_in,
            outputParameterChanges: param_out,
            inputEvents: events_ptr,
            outputEvents: std::ptr::null_mut(),
            processContext: &mut self.context,
        };
        // SAFETY: every pointer in `data` points into buffers and objects this struct owns,
        // sized for `max_frames` ≥ n.
        let result = unsafe { self.processor.process(&mut data) };
        self.context.projectTimeSamples += n as i64;
        self.context.continousTimeSamples += n as i64;
        let main = self.main_out.and_then(|m| self.out_buffers.get(m));
        match main {
            Some(bus) if result == kResultOk && !bus.is_empty() => {
                left.copy_from_slice(&bus[0][..n]);
                right.copy_from_slice(&bus[bus.len().min(2) - 1][..n]);
            }
            _ => {
                left.fill(0.0);
                right.fill(0.0);
            }
        }
    }

    fn stop(&mut self) {
        if self.processing {
            // SAFETY: as in `start`.
            unsafe { self.processor.setProcessing(0) };
            self.processing = false;
        }
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_ids_round_trip_through_hex() {
        let cid: TUID = std::array::from_fn(|i| (i as u8 * 17) as c_char);
        let hex = cid_to_hex(&cid);
        assert_eq!(hex.len(), 32);
        assert_eq!(hex_to_cid(&hex), Some(cid));
        assert_eq!(hex_to_cid("xyz"), None);
    }

    #[test]
    fn stereo_has_two_channels() {
        assert_eq!(channels(kStereo), 2);
    }
}
