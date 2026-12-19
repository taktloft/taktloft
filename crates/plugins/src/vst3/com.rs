// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The host's side of the VST3 COM interfaces: objects we implement and hand to plugins.
//!
//! Every method here is called by plugin code through a C++ vtable. The `vst3` crate
//! generates the vtables from the traits; each method must uphold the VST3 contract for its
//! pointers (they come from the plugin and are only valid for the call).

use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};

use vst3::Steinberg::Vst::IAttributeList_::AttrID;
use vst3::Steinberg::Vst::{
    Event, IAttributeList, IAttributeListTrait, IComponentHandler, IComponentHandlerTrait,
    IEventList, IEventListTrait, IHostApplication, IHostApplicationTrait, IMessage, IMessageTrait,
    IParamValueQueue, IParamValueQueueTrait, IParameterChanges, IParameterChangesTrait, ParamID,
    ParamValue, String128, TChar,
};
use vst3::Steinberg::{
    FIDString, IBStream, IBStreamTrait, IPlugFrame, IPlugFrameTrait, IPlugView, TUID, ViewRect,
    int32, int64, kInvalidArgument, kResultFalse, kResultOk, kResultTrue, tresult, uint32,
};
use vst3::{Class, ComWrapper, Interface};

// ---------------------------------------------------------------------------------------
// String helpers

/// A NUL-terminated `char` array (as in `PClassInfo`) to a String.
pub(crate) fn from_c_chars(chars: &[c_char]) -> String {
    let bytes: Vec<u8> = chars
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// A NUL-terminated UTF-16 array (as in `String128`) to a String.
#[cfg(test)]
fn from_utf16(chars: &[TChar]) -> String {
    let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
    String::from_utf16_lossy(&chars[..end])
}

/// Writes `s` as NUL-terminated UTF-16 into `dst`, truncating if needed.
fn write_utf16(dst: &mut [TChar], s: &str) {
    write_units(dst, s.encode_utf16());
}

/// Writes `units` into `dst` and ends them with a NUL, truncating if needed
/// (`kani_write_units_ends_with_nul`, #631).
fn write_units(dst: &mut [TChar], units: impl Iterator<Item = TChar>) {
    let mut len = 0;
    for (d, c) in dst.iter_mut().zip(units) {
        *d = c;
        len += 1;
    }
    let end = len.min(dst.len().saturating_sub(1));
    if let Some(d) = dst.get_mut(end) {
        *d = 0;
    }
}

/// The 16 bytes of an interface or class id.
///
/// # Safety
/// `tuid` must be null or point to 16 readable bytes.
unsafe fn tuid_bytes(tuid: *const TUID) -> Option<[u8; 16]> {
    if tuid.is_null() {
        return None;
    }
    // SAFETY: the caller guarantees 16 readable bytes.
    let t = unsafe { &*tuid };
    Some(std::array::from_fn(|i| t[i] as u8))
}

/// # Safety
/// `id` must be null or a valid NUL-terminated string.
unsafe fn attr_key(id: AttrID) -> Option<String> {
    if id.is_null() {
        return None;
    }
    // SAFETY: the caller guarantees a valid C string.
    Some(unsafe { CStr::from_ptr(id) }.to_string_lossy().into_owned())
}

// ---------------------------------------------------------------------------------------
// IHostApplication (+ IRunLoop on Linux)

pub(crate) struct HostApplication {
    name: String,
}

impl HostApplication {
    pub(crate) fn new(name: &str) -> HostApplication {
        HostApplication {
            name: name.to_string(),
        }
    }
}

#[cfg(target_os = "linux")]
impl Class for HostApplication {
    // Some plugins look for the run loop on the host context instead of the plug frame.
    type Interfaces = (IHostApplication, vst3::Steinberg::Linux::IRunLoop);
}

#[cfg(not(target_os = "linux"))]
impl Class for HostApplication {
    type Interfaces = (IHostApplication,);
}

impl IHostApplicationTrait for HostApplication {
    unsafe fn getName(&self, name: *mut String128) -> tresult {
        if name.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: the plugin passes a String128 to fill.
        write_utf16(unsafe { &mut *name }, &self.name);
        kResultOk
    }

    unsafe fn createInstance(
        &self,
        cid: *mut TUID,
        iid: *mut TUID,
        obj: *mut *mut c_void,
    ) -> tresult {
        if obj.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: plugin-provided ids, 16 bytes each (or null).
        let (cid, iid) = unsafe { (tuid_bytes(cid), tuid_bytes(iid)) };
        let wants = |guid: &[u8; 16]| cid.as_ref() == Some(guid) && iid.as_ref() == Some(guid);
        let ptr = if wants(&IMessage::IID) {
            ComWrapper::new(HostMessage::new())
                .to_com_ptr::<IMessage>()
                .map(|p| p.into_raw() as *mut c_void)
        } else if wants(&IAttributeList::IID) {
            ComWrapper::new(HostAttributeList::default())
                .to_com_ptr::<IAttributeList>()
                .map(|p| p.into_raw() as *mut c_void)
        } else {
            None
        };
        // SAFETY: `obj` is a valid out-pointer (checked above).
        unsafe { *obj = ptr.unwrap_or(std::ptr::null_mut()) };
        if ptr.is_some() {
            kResultTrue
        } else {
            kResultFalse
        }
    }
}

// ---------------------------------------------------------------------------------------
// IMessage, IAttributeList: what plugins use to talk between their processor and controller

pub(crate) struct HostMessage {
    id: Mutex<Option<CString>>,
    attributes: ComWrapper<HostAttributeList>,
}

impl HostMessage {
    fn new() -> HostMessage {
        HostMessage {
            id: Mutex::new(None),
            attributes: ComWrapper::new(HostAttributeList::default()),
        }
    }
}

impl Class for HostMessage {
    type Interfaces = (IMessage,);
}

impl IMessageTrait for HostMessage {
    unsafe fn getMessageID(&self) -> FIDString {
        // The CString's buffer stays put until the id is replaced.
        self.id
            .lock()
            .unwrap()
            .as_ref()
            .map_or(std::ptr::null(), |id| id.as_ptr())
    }

    unsafe fn setMessageID(&self, id: FIDString) {
        let id = (!id.is_null())
            // SAFETY: a non-null id is a NUL-terminated string.
            .then(|| unsafe { CStr::from_ptr(id) }.to_owned());
        *self.id.lock().unwrap() = id;
    }

    unsafe fn getAttributes(&self) -> *mut IAttributeList {
        // Not add-ref'd: the message keeps the list alive, as in the SDK's host classes.
        self.attributes
            .as_com_ref::<IAttributeList>()
            .map_or(std::ptr::null_mut(), |r| r.as_ptr())
    }
}

enum AttrValue {
    Int(i64),
    Float(f64),
    String(Vec<TChar>),
    Binary(Vec<u8>),
}

#[derive(Default)]
pub(crate) struct HostAttributeList {
    values: Mutex<HashMap<String, AttrValue>>,
}

impl Class for HostAttributeList {
    type Interfaces = (IAttributeList,);
}

impl HostAttributeList {
    fn set(&self, id: AttrID, value: AttrValue) -> tresult {
        // SAFETY: the plugin passes a valid C string (or null).
        match unsafe { attr_key(id) } {
            Some(key) => {
                self.values.lock().unwrap().insert(key, value);
                kResultTrue
            }
            None => kInvalidArgument,
        }
    }
}

impl IAttributeListTrait for HostAttributeList {
    unsafe fn setInt(&self, id: AttrID, value: int64) -> tresult {
        self.set(id, AttrValue::Int(value))
    }

    unsafe fn getInt(&self, id: AttrID, value: *mut int64) -> tresult {
        // SAFETY: valid C string or null.
        let Some(key) = (unsafe { attr_key(id) }) else {
            return kInvalidArgument;
        };
        match self.values.lock().unwrap().get(&key) {
            Some(AttrValue::Int(v)) if !value.is_null() => {
                // SAFETY: non-null out-pointer from the plugin.
                unsafe { *value = *v };
                kResultTrue
            }
            _ => kResultFalse,
        }
    }

    unsafe fn setFloat(&self, id: AttrID, value: f64) -> tresult {
        self.set(id, AttrValue::Float(value))
    }

    unsafe fn getFloat(&self, id: AttrID, value: *mut f64) -> tresult {
        // SAFETY: valid C string or null.
        let Some(key) = (unsafe { attr_key(id) }) else {
            return kInvalidArgument;
        };
        match self.values.lock().unwrap().get(&key) {
            Some(AttrValue::Float(v)) if !value.is_null() => {
                // SAFETY: non-null out-pointer from the plugin.
                unsafe { *value = *v };
                kResultTrue
            }
            _ => kResultFalse,
        }
    }

    unsafe fn setString(&self, id: AttrID, string: *const TChar) -> tresult {
        if string.is_null() {
            return kInvalidArgument;
        }
        let mut chars = Vec::new();
        let mut p = string;
        // SAFETY: the plugin passes a NUL-terminated UTF-16 string.
        unsafe {
            while *p != 0 {
                chars.push(*p);
                p = p.add(1);
            }
        }
        chars.push(0);
        self.set(id, AttrValue::String(chars))
    }

    unsafe fn getString(&self, id: AttrID, string: *mut TChar, size_in_bytes: uint32) -> tresult {
        // SAFETY: valid C string or null.
        let Some(key) = (unsafe { attr_key(id) }) else {
            return kInvalidArgument;
        };
        let values = self.values.lock().unwrap();
        let Some(AttrValue::String(chars)) = values.get(&key) else {
            return kResultFalse;
        };
        let capacity = size_in_bytes as usize / 2;
        if string.is_null() || capacity == 0 {
            return kInvalidArgument;
        }
        // SAFETY: `size_in_bytes` aligned bytes from the plugin, maybe uninit: written only.
        let dst = unsafe { std::slice::from_raw_parts_mut(string.cast::<Uninit>(), capacity) };
        copy_terminated(chars, dst);
        kResultTrue
    }

    unsafe fn setBinary(&self, id: AttrID, data: *const c_void, size_in_bytes: uint32) -> tresult {
        let bytes = if data.is_null() || size_in_bytes == 0 {
            Vec::new()
        } else {
            // SAFETY: the plugin provides `size_in_bytes` readable bytes at `data`.
            unsafe { std::slice::from_raw_parts(data as *const u8, size_in_bytes as usize) }
                .to_vec()
        };
        self.set(id, AttrValue::Binary(bytes))
    }

    unsafe fn getBinary(
        &self,
        id: AttrID,
        data: *mut *const c_void,
        size_in_bytes: *mut uint32,
    ) -> tresult {
        // SAFETY: valid C string or null.
        let Some(key) = (unsafe { attr_key(id) }) else {
            return kInvalidArgument;
        };
        let values = self.values.lock().unwrap();
        match values.get(&key) {
            Some(AttrValue::Binary(bytes)) if !data.is_null() && !size_in_bytes.is_null() => {
                // The pointer stays valid while the list lives and the key isn't replaced,
                // which is the contract of IAttributeList::getBinary.
                // SAFETY: non-null out-pointers from the plugin.
                unsafe {
                    *data = bytes.as_ptr() as *const c_void;
                    *size_in_bytes = bytes.len() as u32;
                }
                kResultTrue
            }
            _ => kResultFalse,
        }
    }
}

type Uninit = std::mem::MaybeUninit<TChar>;

/// Copies `src` into `dst`, cut to fit, NUL-terminated (`kani_copy_terminated_stays_in_bounds`).
fn copy_terminated(src: &[TChar], dst: &mut [Uninit]) {
    let n = src.len().min(dst.len());
    for (to, &from) in dst.iter_mut().zip(src) {
        to.write(from);
    }
    if let Some(last) = dst.get_mut(n.saturating_sub(1)) {
        last.write(0);
    }
}

// ---------------------------------------------------------------------------------------
// IComponentHandler: parameter edits from the plugin's editor

pub(crate) struct ComponentHandler {
    /// Edits for the audio thread, which hands them to the processor.
    edits: Mutex<rtrb::Producer<(ParamID, ParamValue)>>,
    restart_flags: AtomicI32,
}

impl ComponentHandler {
    pub(crate) fn new(edits: rtrb::Producer<(ParamID, ParamValue)>) -> ComponentHandler {
        ComponentHandler {
            edits: Mutex::new(edits),
            restart_flags: AtomicI32::new(0),
        }
    }

    pub(crate) fn take_restart_flags(&self) -> i32 {
        self.restart_flags.swap(0, Ordering::AcqRel)
    }
}

impl Class for ComponentHandler {
    type Interfaces = (IComponentHandler,);
}

impl IComponentHandlerTrait for ComponentHandler {
    unsafe fn beginEdit(&self, _id: ParamID) -> tresult {
        kResultOk
    }

    unsafe fn performEdit(&self, id: ParamID, value: ParamValue) -> tresult {
        // A full queue drops the edit; the next one carries the newer value anyway.
        let _ = self.edits.lock().unwrap().push((id, value));
        kResultOk
    }

    unsafe fn endEdit(&self, _id: ParamID) -> tresult {
        kResultOk
    }

    unsafe fn restartComponent(&self, flags: int32) -> tresult {
        self.restart_flags.fetch_or(flags, Ordering::AcqRel);
        kResultOk
    }
}

// ---------------------------------------------------------------------------------------
// IPlugFrame (+ IRunLoop on Linux): the editor's view of its window

pub(crate) struct PlugFrame {
    /// Size the editor asked for; applied by the main loop.
    pub(crate) requested: Mutex<Option<(i32, i32)>>,
}

impl PlugFrame {
    pub(crate) fn new() -> PlugFrame {
        PlugFrame {
            requested: Mutex::new(None),
        }
    }
}

#[cfg(target_os = "linux")]
impl Class for PlugFrame {
    type Interfaces = (IPlugFrame, vst3::Steinberg::Linux::IRunLoop);
}

#[cfg(not(target_os = "linux"))]
impl Class for PlugFrame {
    type Interfaces = (IPlugFrame,);
}

impl IPlugFrameTrait for PlugFrame {
    unsafe fn resizeView(&self, _view: *mut IPlugView, new_size: *mut ViewRect) -> tresult {
        if new_size.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: non-null rect from the plugin.
        let r = unsafe { *new_size };
        *self.requested.lock().unwrap() = Some((r.right - r.left, r.bottom - r.top));
        kResultTrue
    }
}

#[cfg(target_os = "linux")]
pub(crate) mod run_loop {
    //! The Linux run loop that VST3 editors use for their X11 events and timers. One per
    //! process; the main loop polls its file descriptors and fires its timers.

    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use vst3::Steinberg::Linux::{
        FileDescriptor, IEventHandler, IEventHandlerTrait, IRunLoopTrait, ITimerHandler,
        ITimerHandlerTrait, TimerInterval,
    };
    use vst3::Steinberg::{kInvalidArgument, kResultFalse, kResultTrue, tresult};
    use vst3::{ComPtr, ComRef};

    use super::{HostApplication, PlugFrame};

    struct Timer {
        handler: ComPtr<ITimerHandler>,
        period: Duration,
        due: Instant,
    }

    struct Registry {
        handlers: Vec<(ComPtr<IEventHandler>, FileDescriptor)>,
        timers: Vec<Timer>,
    }

    static REGISTRY: Mutex<Registry> = Mutex::new(Registry {
        handlers: Vec::new(),
        timers: Vec::new(),
    });

    fn register_handler(handler: *mut IEventHandler, fd: FileDescriptor) -> tresult {
        // SAFETY: a live interface pointer from the plugin (or null); `to_com_ptr` takes our
        // own reference.
        let Some(handler) = (unsafe { ComRef::from_raw(handler) }).map(|r| r.to_com_ptr()) else {
            return kInvalidArgument;
        };
        REGISTRY.lock().unwrap().handlers.push((handler, fd));
        kResultTrue
    }

    fn unregister_handler(handler: *mut IEventHandler) -> tresult {
        let removed: Vec<_> = {
            let mut r = REGISTRY.lock().unwrap();
            let (gone, kept) = std::mem::take(&mut r.handlers)
                .into_iter()
                .partition(|(h, _)| h.as_ptr() == handler);
            r.handlers = kept;
            gone
        };
        // Released outside the lock: releasing calls into the plugin.
        if removed.is_empty() {
            kResultFalse
        } else {
            drop(removed);
            kResultTrue
        }
    }

    fn register_timer(handler: *mut ITimerHandler, ms: TimerInterval) -> tresult {
        // SAFETY: as in `register_handler`.
        let Some(handler) = (unsafe { ComRef::from_raw(handler) }).map(|r| r.to_com_ptr()) else {
            return kInvalidArgument;
        };
        let period = Duration::from_millis(ms.max(1));
        REGISTRY.lock().unwrap().timers.push(Timer {
            handler,
            period,
            due: Instant::now() + period,
        });
        kResultTrue
    }

    fn unregister_timer(handler: *mut ITimerHandler) -> tresult {
        let removed: Vec<_> = {
            let mut r = REGISTRY.lock().unwrap();
            let (gone, kept) = std::mem::take(&mut r.timers)
                .into_iter()
                .partition(|t| t.handler.as_ptr() == handler);
            r.timers = kept;
            gone
        };
        if removed.is_empty() {
            kResultFalse
        } else {
            drop(removed);
            kResultTrue
        }
    }

    // The same run loop is reachable from the host context and from each plug frame.
    impl IRunLoopTrait for HostApplication {
        unsafe fn registerEventHandler(
            &self,
            handler: *mut IEventHandler,
            fd: FileDescriptor,
        ) -> tresult {
            register_handler(handler, fd)
        }
        unsafe fn unregisterEventHandler(&self, handler: *mut IEventHandler) -> tresult {
            unregister_handler(handler)
        }
        unsafe fn registerTimer(&self, handler: *mut ITimerHandler, ms: TimerInterval) -> tresult {
            register_timer(handler, ms)
        }
        unsafe fn unregisterTimer(&self, handler: *mut ITimerHandler) -> tresult {
            unregister_timer(handler)
        }
    }

    impl IRunLoopTrait for PlugFrame {
        unsafe fn registerEventHandler(
            &self,
            handler: *mut IEventHandler,
            fd: FileDescriptor,
        ) -> tresult {
            register_handler(handler, fd)
        }
        unsafe fn unregisterEventHandler(&self, handler: *mut IEventHandler) -> tresult {
            unregister_handler(handler)
        }
        unsafe fn registerTimer(&self, handler: *mut ITimerHandler, ms: TimerInterval) -> tresult {
            register_timer(handler, ms)
        }
        unsafe fn unregisterTimer(&self, handler: *mut ITimerHandler) -> tresult {
            unregister_timer(handler)
        }
    }

    /// File descriptors the editors want to be told about.
    pub(crate) fn fds() -> Vec<i32> {
        REGISTRY
            .lock()
            .unwrap()
            .handlers
            .iter()
            .map(|(_, fd)| *fd)
            .collect()
    }

    /// Tells the handlers of `fd` that it is readable.
    pub(crate) fn fd_ready(fd: i32) {
        let handlers: Vec<ComPtr<IEventHandler>> = REGISTRY
            .lock()
            .unwrap()
            .handlers
            .iter()
            .filter(|(_, f)| *f == fd)
            .map(|(h, _)| h.clone())
            .collect();
        for h in handlers {
            // SAFETY: we hold a reference, so the handler is alive.
            unsafe { h.onFDIsSet(fd) };
        }
    }

    /// Fires the timers that are due.
    pub(crate) fn fire_timers(now: Instant) {
        let due: Vec<ComPtr<ITimerHandler>> = {
            let mut r = REGISTRY.lock().unwrap();
            r.timers
                .iter_mut()
                .filter(|t| t.due <= now)
                .map(|t| {
                    t.due = now + t.period;
                    t.handler.clone()
                })
                .collect()
        };
        for h in due {
            // SAFETY: as in `fd_ready`.
            unsafe { h.onTimer() };
        }
    }

    pub(crate) fn next_timer() -> Option<Instant> {
        REGISTRY.lock().unwrap().timers.iter().map(|t| t.due).min()
    }
}

// ---------------------------------------------------------------------------------------
// IBStream in memory: moves state from the component to the controller

#[derive(Default)]
pub(crate) struct MemoryStream {
    inner: Mutex<(Vec<u8>, usize)>,
}

impl MemoryStream {
    pub(crate) fn rewind(&self) {
        self.inner.lock().unwrap().1 = 0;
    }

    /// A stream to read `bytes` from.
    pub(crate) fn with_bytes(bytes: Vec<u8>) -> MemoryStream {
        MemoryStream {
            inner: Mutex::new((bytes, 0)),
        }
    }

    /// Everything written so far.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        self.inner.lock().unwrap().0.clone()
    }
}

impl Class for MemoryStream {
    type Interfaces = (IBStream,);
}

impl IBStreamTrait for MemoryStream {
    unsafe fn read(
        &self,
        buffer: *mut c_void,
        num_bytes: int32,
        num_bytes_read: *mut int32,
    ) -> tresult {
        if buffer.is_null() || num_bytes < 0 {
            return kInvalidArgument;
        }
        let mut inner = self.inner.lock().unwrap();
        let (data, pos) = &mut *inner;
        let span = read_span(data.len(), *pos, num_bytes as usize);
        let n = span.len();
        // SAFETY: the plugin provides `num_bytes` writable bytes at `buffer`, and n ≤ num_bytes.
        unsafe { std::ptr::copy_nonoverlapping(data[span].as_ptr(), buffer as *mut u8, n) };
        *pos += n;
        if !num_bytes_read.is_null() {
            // SAFETY: non-null out-pointer.
            unsafe { *num_bytes_read = n as int32 };
        }
        kResultOk
    }

    unsafe fn write(
        &self,
        buffer: *mut c_void,
        num_bytes: int32,
        num_bytes_written: *mut int32,
    ) -> tresult {
        if buffer.is_null() || num_bytes < 0 {
            return kInvalidArgument;
        }
        let mut inner = self.inner.lock().unwrap();
        let (data, pos) = &mut *inner;
        let n = num_bytes as usize;
        if data.len() < *pos + n {
            data.resize(*pos + n, 0);
        }
        // SAFETY: the plugin provides `num_bytes` readable bytes at `buffer`.
        unsafe { std::ptr::copy_nonoverlapping(buffer as *const u8, data[*pos..].as_mut_ptr(), n) };
        *pos += n;
        if !num_bytes_written.is_null() {
            // SAFETY: non-null out-pointer.
            unsafe { *num_bytes_written = n as int32 };
        }
        kResultOk
    }

    unsafe fn seek(&self, pos: int64, mode: int32, result: *mut int64) -> tresult {
        let mut inner = self.inner.lock().unwrap();
        let (data, current) = &mut *inner;
        let Some(new) = seek_target(data.len(), *current, pos, mode) else {
            return kInvalidArgument;
        };
        *current = new as usize;
        if !result.is_null() {
            // SAFETY: non-null out-pointer.
            unsafe { *result = new };
        }
        kResultOk
    }

    unsafe fn tell(&self, pos: *mut int64) -> tresult {
        if pos.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: non-null out-pointer.
        unsafe { *pos = self.inner.lock().unwrap().1 as int64 };
        kResultOk
    }
}

/// The bytes a read of `wanted` bytes at `pos` gets from a stream of `len` bytes: inside the
/// data, none past its end (a plugin may seek past it, #631), at most `wanted`
/// (`kani_read_span_stays_in_data`).
fn read_span(len: usize, pos: usize, wanted: usize) -> std::ops::Range<usize> {
    let start = pos.min(len);
    start..start + wanted.min(len - start)
}

/// Where `IBStream::seek` moves to: `offset` from the start (mode 0, kIBSeekSet), the current
/// position (1, kIBSeekCur) or the end (2, kIBSeekEnd). `None` for another mode, a position
/// before the start, or one past `i64` (`kani_seek_target_never_overflows`, #631).
fn seek_target(len: usize, current: usize, offset: int64, mode: int32) -> Option<int64> {
    let base = match mode {
        0 => 0,
        1 => i64::try_from(current).ok()?,
        2 => i64::try_from(len).ok()?,
        _ => return None,
    };
    base.checked_add(offset).filter(|&new| new >= 0)
}

// ---------------------------------------------------------------------------------------
// Audio-thread objects: event list and parameter changes. Preallocated, lock-free.

/// Note events for one process call.
pub(crate) struct EventList {
    events: UnsafeCell<Vec<Event>>,
}

// SAFETY: the list is filled and read only on the audio thread, during one process call at a
// time (the processor that owns it is never used from two threads at once).
unsafe impl Sync for EventList {}
// SAFETY: as above; the `Vec` itself is Send.
unsafe impl Send for EventList {}

impl EventList {
    pub(crate) fn with_capacity(capacity: usize) -> EventList {
        EventList {
            events: UnsafeCell::new(Vec::with_capacity(capacity)),
        }
    }

    /// Only from the audio thread, outside a plugin call.
    pub(crate) fn clear(&self) {
        // SAFETY: see the `Sync` impl: no other reference is live.
        unsafe { (*self.events.get()).clear() };
    }

    /// Adds an event if there is room (never allocates). Audio thread only.
    pub(crate) fn push(&self, event: Event) -> bool {
        // SAFETY: see the `Sync` impl.
        let events = unsafe { &mut *self.events.get() };
        if events.len() < events.capacity() {
            events.push(event);
            true
        } else {
            false
        }
    }
}

impl Class for EventList {
    type Interfaces = (IEventList,);
}

impl IEventListTrait for EventList {
    unsafe fn getEventCount(&self) -> int32 {
        // SAFETY: see the `Sync` impl.
        unsafe { (*self.events.get()).len() as int32 }
    }

    unsafe fn getEvent(&self, index: int32, e: *mut Event) -> tresult {
        // SAFETY: see the `Sync` impl.
        let events = unsafe { &*self.events.get() };
        match (
            usize::try_from(index).ok().and_then(|i| events.get(i)),
            e.is_null(),
        ) {
            (Some(event), false) => {
                // SAFETY: non-null out-pointer.
                unsafe { *e = *event };
                kResultOk
            }
            _ => kInvalidArgument,
        }
    }

    unsafe fn addEvent(&self, e: *mut Event) -> tresult {
        if e.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: non-null event from the plugin.
        if self.push(unsafe { *e }) {
            kResultOk
        } else {
            kResultFalse
        }
    }
}

/// One parameter's value for a block (a single point at offset 0), or a sink that accepts
/// and discards points (for the plugin's output changes).
pub(crate) struct ParamQueue {
    point: UnsafeCell<QueuePoints>,
    sink: bool,
}

/// Points per parameter and block: more are folded into the last one.
const QUEUE_POINTS: usize = 64;

/// One parameter's points in a block, sorted by sample offset.
struct QueuePoints {
    id: ParamID,
    len: usize,
    points: [(i32, ParamValue); QUEUE_POINTS],
}

impl QueuePoints {
    const EMPTY: QueuePoints = QueuePoints {
        id: 0,
        len: 0,
        points: [(0, 0.0); QUEUE_POINTS],
    };

    /// Appends a point; at the same offset as the last one, or with the queue full, the
    /// last point takes the value instead.
    fn add(&mut self, offset: i32, value: ParamValue) {
        match self.points[..self.len].last_mut() {
            Some(last) if last.0 == offset => last.1 = value,
            _ if self.len < QUEUE_POINTS => {
                self.points[self.len] = (offset, value);
                self.len += 1;
            }
            _ => self.points[QUEUE_POINTS - 1] = (offset, value),
        }
    }
}

// SAFETY: as for `EventList`: audio thread only, one process call at a time.
unsafe impl Sync for ParamQueue {}
// SAFETY: as above.
unsafe impl Send for ParamQueue {}

impl Class for ParamQueue {
    type Interfaces = (IParamValueQueue,);
}

impl IParamValueQueueTrait for ParamQueue {
    unsafe fn getParameterId(&self) -> ParamID {
        // SAFETY: see the `Sync` impl.
        unsafe { (*self.point.get()).id }
    }

    unsafe fn getPointCount(&self) -> int32 {
        if self.sink {
            return 0;
        }
        // SAFETY: see the `Sync` impl.
        unsafe { (*self.point.get()).len as int32 }
    }

    unsafe fn getPoint(
        &self,
        index: int32,
        sample_offset: *mut int32,
        value: *mut ParamValue,
    ) -> tresult {
        if self.sink || sample_offset.is_null() || value.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: non-null out-pointers; see the `Sync` impl for the cell.
        unsafe {
            let queue = &*self.point.get();
            match usize::try_from(index) {
                Ok(i) if i < queue.len => {
                    (*sample_offset, *value) = queue.points[i];
                    kResultOk
                }
                _ => kInvalidArgument,
            }
        }
    }

    unsafe fn addPoint(
        &self,
        _sample_offset: int32,
        _value: ParamValue,
        index: *mut int32,
    ) -> tresult {
        if !self.sink {
            return kResultFalse;
        }
        if !index.is_null() {
            // SAFETY: non-null out-pointer.
            unsafe { *index = 0 };
        }
        kResultOk
    }
}

/// Parameter changes for one process call: input (edits from the editor) or output
/// (discarded).
pub(crate) struct ParameterChanges {
    queues: Vec<ComWrapper<ParamQueue>>,
    count: UnsafeCell<usize>,
    output: bool,
}

// SAFETY: as for `EventList`.
unsafe impl Sync for ParameterChanges {}
// SAFETY: as above.
unsafe impl Send for ParameterChanges {}

impl ParameterChanges {
    pub(crate) fn input(capacity: usize) -> ParameterChanges {
        ParameterChanges {
            queues: (0..capacity)
                .map(|_| {
                    ComWrapper::new(ParamQueue {
                        point: UnsafeCell::new(QueuePoints::EMPTY),
                        sink: false,
                    })
                })
                .collect(),
            count: UnsafeCell::new(0),
            output: false,
        }
    }

    pub(crate) fn output() -> ParameterChanges {
        ParameterChanges {
            queues: vec![ComWrapper::new(ParamQueue {
                point: UnsafeCell::new(QueuePoints::EMPTY),
                sink: true,
            })],
            count: UnsafeCell::new(0),
            output: true,
        }
    }

    /// Audio thread only.
    pub(crate) fn clear(&self) {
        // SAFETY: see the `Sync` impl.
        unsafe { *self.count.get() = 0 };
    }

    /// Sets `id` to `value` from the start of this block (the latest value wins). Audio
    /// thread only.
    pub(crate) fn set(&self, id: ParamID, value: ParamValue) {
        self.add_point(id, 0, value);
    }

    /// Adds a point for `id` at `offset` frames into the block; points of one parameter must
    /// come in order of offset. Audio thread only.
    pub(crate) fn add_point(&self, id: ParamID, offset: i32, value: ParamValue) {
        // SAFETY: see the `Sync` impl; the queues' cells likewise.
        unsafe {
            let count = &mut *self.count.get();
            for q in &self.queues[..*count] {
                let queue = &mut *q.point.get();
                if queue.id == id {
                    queue.add(offset, value);
                    return;
                }
            }
            if *count < self.queues.len() {
                let queue = &mut *self.queues[*count].point.get();
                queue.id = id;
                queue.len = 0;
                queue.add(offset, value);
                *count += 1;
            }
        }
    }
}

impl Class for ParameterChanges {
    type Interfaces = (IParameterChanges,);
}

impl IParameterChangesTrait for ParameterChanges {
    unsafe fn getParameterCount(&self) -> int32 {
        // SAFETY: see the `Sync` impl.
        unsafe { *self.count.get() as int32 }
    }

    unsafe fn getParameterData(&self, index: int32) -> *mut IParamValueQueue {
        // SAFETY: see the `Sync` impl.
        let count = unsafe { *self.count.get() };
        match usize::try_from(index) {
            Ok(i) if i < count && !self.output => self.queues[i]
                .as_com_ref::<IParamValueQueue>()
                .map_or(std::ptr::null_mut(), |r| r.as_ptr()),
            _ => std::ptr::null_mut(),
        }
    }

    unsafe fn addParameterData(
        &self,
        _id: *const ParamID,
        index: *mut int32,
    ) -> *mut IParamValueQueue {
        if !self.output {
            return std::ptr::null_mut();
        }
        if !index.is_null() {
            // SAFETY: non-null out-pointer.
            unsafe { *index = 0 };
        }
        self.queues[0]
            .as_com_ref::<IParamValueQueue>()
            .map_or(std::ptr::null_mut(), |r| r.as_ptr())
    }
}

/// Kani proof harnesses (#631): `cargo kani -p plugins`. Small by design, for one review by
/// a person: each proves that a function behind the VST3 interface stays inside its buffers.
#[cfg(kani)]
mod proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(10)]
    fn kani_write_units_ends_with_nul() {
        let mut dst: [TChar; 4] = kani::any();
        let len: usize = kani::any_where(|&l| l <= 4);
        let units: [TChar; 4] = kani::any();
        let count: usize = kani::any_where(|&c| c <= 4);
        write_units(&mut dst[..len], units[..count].iter().copied());
        if len > 0 {
            let end = count.min(len - 1);
            assert_eq!(dst[end], 0);
            assert!(dst[..end] == units[..end]);
        }
    }

    #[kani::proof]
    #[kani::unwind(6)]
    fn kani_copy_terminated_stays_in_bounds() {
        let src: [TChar; 4] = kani::any();
        let src_len: usize = kani::any_where(|&l| l <= 4);
        let mut dst = kani::any::<[TChar; 4]>().map(Uninit::new);
        let dst_len: usize = kani::any_where(|&l| l <= 4);
        copy_terminated(&src[..src_len], &mut dst[..dst_len]);
        let n = src_len.min(dst_len);
        if dst_len > 0 {
            // SAFETY: all initialised.
            assert_eq!(unsafe { dst[n.max(1) - 1].assume_init() }, 0);
        }
    }

    #[kani::proof]
    fn kani_read_span_stays_in_data() {
        let (len, pos, wanted): (usize, usize, usize) = (kani::any(), kani::any(), kani::any());
        let span = read_span(len, pos, wanted);
        assert!(span.start <= span.end && span.end <= len);
        assert!(span.len() <= wanted);
        if pos <= len {
            assert_eq!(span.start, pos);
        } else {
            assert!(span.is_empty());
        }
    }

    #[kani::proof]
    fn kani_seek_target_never_overflows() {
        let (len, current): (usize, usize) = (kani::any(), kani::any());
        let (offset, mode): (int64, int32) = (kani::any(), kani::any());
        if let Some(new) = seek_target(len, current, offset, mode) {
            assert!(new >= 0);
            assert!((0..=2).contains(&mode));
        }
    }

    /// A parameter's points never grow past the array, whatever the plugin's host sends.
    #[kani::proof]
    fn kani_queue_points_stay_in_the_array() {
        let mut queue = QueuePoints::EMPTY;
        queue.len = kani::any_where(|&l| l <= QUEUE_POINTS);
        queue.points[QUEUE_POINTS - 1].0 = kani::any();
        if queue.len > 0 {
            queue.points[queue.len - 1].0 = kani::any();
        }
        queue.add(kani::any(), kani::any());
        assert!(queue.len >= 1 && queue.len <= QUEUE_POINTS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_round_trip_truncates_with_nul() {
        let mut buf = [0u16; 5];
        write_utf16(&mut buf, "Taktloft");
        assert_eq!(from_utf16(&buf), "Takt");
        let mut buf = [0u16; 128];
        write_utf16(&mut buf, "Host");
        assert_eq!(from_utf16(&buf), "Host");
    }

    #[test]
    fn parameter_changes_keep_the_latest_value_per_id() {
        let changes = ParameterChanges::input(2);
        changes.set(7, 0.1);
        changes.set(7, 0.5);
        changes.set(9, 1.0);
        changes.set(11, 1.0); // no room: dropped
        // SAFETY: test-only, single thread.
        unsafe {
            assert_eq!(changes.getParameterCount(), 2);
            let q = changes.getParameterData(0);
            assert!(!q.is_null());
            let queue = vst3::ComRef::from_raw(q).unwrap();
            assert_eq!(queue.getParameterId(), 7);
            let (mut offset, mut value) = (1, 0.0);
            assert_eq!(queue.getPoint(0, &mut offset, &mut value), kResultOk);
            assert_eq!((offset, value), (0, 0.5));
        }
    }

    #[test]
    fn memory_stream_reads_nothing_past_its_end() {
        // A plugin may seek past the end; reading there used to panic (#631), which aborts
        // the process inside a plugin call.
        let stream = MemoryStream::with_bytes(b"abc".to_vec());
        let (mut n, mut at) = (-1, 0);
        let mut out = [0u8; 4];
        // SAFETY: test-only, valid buffers.
        unsafe {
            assert_eq!(stream.seek(10, 0, &mut at), kResultOk);
            assert_eq!(at, 10);
            assert_eq!(
                stream.read(out.as_mut_ptr() as *mut c_void, 4, &mut n),
                kResultOk
            );
            assert_eq!(stream.seek(i64::MAX, 1, &mut at), kInvalidArgument);
            assert_eq!(stream.seek(-1, 0, &mut at), kInvalidArgument);
        }
        assert_eq!(n, 0);
    }

    #[test]
    fn get_string_cuts_to_the_buffer_and_ends_with_nul() {
        let list = HostAttributeList::default();
        let text: Vec<TChar> = "Taktloft\0".encode_utf16().collect();
        let mut out = [7u16; 5];
        // SAFETY: test-only, valid strings and buffers.
        unsafe {
            assert_eq!(list.setString(c"name".as_ptr(), text.as_ptr()), kResultTrue);
            let r = list.getString(c"name".as_ptr(), out.as_mut_ptr(), 10);
            assert_eq!(r, kResultTrue);
        }
        assert_eq!(from_utf16(&out), "Takt");
    }

    #[test]
    fn memory_stream_reads_back_what_was_written() {
        let stream = MemoryStream::default();
        let mut data = *b"state";
        let mut n = 0;
        // SAFETY: test-only, valid buffers.
        unsafe {
            stream.write(data.as_mut_ptr() as *mut c_void, 5, &mut n);
            assert_eq!(n, 5);
            stream.rewind();
            let mut out = [0u8; 8];
            stream.read(out.as_mut_ptr() as *mut c_void, 8, &mut n);
            assert_eq!((&out[..5], n), (&b"state"[..], 5));
        }
    }

    #[test]
    fn parameter_points_keep_their_sample_offsets() {
        let changes = ParameterChanges::input(4);
        changes.add_point(7, 0, 0.5);
        changes.add_point(9, 10, 0.1);
        changes.add_point(7, 32, 0.75);
        changes.add_point(7, 32, 0.8);
        // SAFETY: the queues are ours and nothing else touches them.
        unsafe {
            assert_eq!(changes.getParameterCount(), 2);
            let queue = &*changes.queues[0].point.get();
            assert_eq!(queue.id, 7);
            assert_eq!(&queue.points[..queue.len], &[(0, 0.5), (32, 0.8)]);
            let queue = &*changes.queues[1].point.get();
            assert_eq!(&queue.points[..queue.len], &[(10, 0.1)]);
        }
        changes.clear();
        changes.add_point(9, 3, 0.2);
        // SAFETY: as above.
        unsafe {
            assert_eq!(changes.getParameterCount(), 1);
            let queue = &*changes.queues[0].point.get();
            assert_eq!((queue.id, queue.len), (9, 1));
        }
    }
}
