// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `IComponentHandler`: what the user does in the plugin's editor, and the values the host sets.

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use vst3::Class;
use vst3::ComPtr;
use vst3::Steinberg::Vst::{
    IComponentHandler, IComponentHandlerTrait, IEditController, IEditControllerTrait, ParamID,
    ParamValue, ParameterInfo,
};
use vst3::Steinberg::{int32, kResultOk, tresult};

use crate::turns::{Edits, Knob, Watch};

pub(crate) struct ComponentHandler {
    /// Edits for the audio thread, which hands them to the processor.
    edits: Mutex<Edits>,
    watch: Mutex<Watch>,
    restart_flags: AtomicI32,
}

impl ComponentHandler {
    pub(crate) fn new(edits: rtrb::Producer<(ParamID, ParamValue)>) -> ComponentHandler {
        ComponentHandler {
            edits: Mutex::new(Edits::new(edits)),
            watch: Mutex::default(),
            restart_flags: AtomicI32::new(0),
        }
    }

    pub(crate) fn take_restart_flags(&self) -> i32 {
        self.restart_flags.swap(0, Ordering::AcqRel)
    }

    pub(crate) fn edits(&self) -> MutexGuard<'_, Edits> {
        self.edits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The knobs under the user's hand. Not to be held while the plugin is called: it can call
    /// back at once.
    pub(crate) fn watch(&self) -> MutexGuard<'_, Watch> {
        self.watch.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets a parameter in the controller (which shows it) and in the processor.
    pub(crate) fn set(&self, controller: &ComPtr<IEditController>, id: ParamID, value: f64) {
        let value = value.clamp(0.0, 1.0);
        self.watch().host_sets(Some(id), value, Instant::now());
        // SAFETY: host main thread, live controller.
        unsafe { controller.setParamNormalized(id, value) };
        self.edits().send(id, value);
    }
}

impl Class for ComponentHandler {
    type Interfaces = (IComponentHandler,);
}

impl IComponentHandlerTrait for ComponentHandler {
    unsafe fn beginEdit(&self, id: ParamID) -> tresult {
        self.watch().begin(id, Instant::now());
        kResultOk
    }

    unsafe fn performEdit(&self, id: ParamID, value: ParamValue) -> tresult {
        self.watch().change(id, value, Instant::now());
        self.edits().send(id, value);
        kResultOk
    }

    unsafe fn endEdit(&self, id: ParamID) -> tresult {
        self.watch().end(id, Instant::now());
        kResultOk
    }

    unsafe fn restartComponent(&self, flags: int32) -> tresult {
        self.restart_flags.fetch_or(flags, Ordering::AcqRel);
        kResultOk
    }
}

/// The parameters whose flags `wanted` takes, each with whether it has exactly two states (VST3
/// counts intervals, so that is one step).
pub(crate) fn parameters(
    controller: &ComPtr<IEditController>,
    wanted: impl Fn(i32) -> bool,
) -> Vec<(Knob, bool)> {
    // SAFETY: host main thread, live controller, output structure owned by us.
    unsafe {
        (0..controller.getParameterCount().clamp(0, 65536))
            .filter_map(|index| {
                let mut p: ParameterInfo = std::mem::zeroed();
                if controller.getParameterInfo(index, &mut p) != kResultOk || !wanted(p.flags) {
                    return None;
                }
                let end = p.title.iter().position(|v| *v == 0);
                let name = String::from_utf16_lossy(&p.title[..end.unwrap_or(p.title.len())]);
                let v = controller.getParamNormalized(p.id);
                let v = if v.is_finite() { v.clamp(0., 1.) } else { 0. };
                Some(((p.id, name, v), p.stepCount == 1))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    use vst3::ComWrapper;
    use vst3::Steinberg::Vst::{ParameterInfo_::ParameterFlags_, String128, TChar};
    use vst3::Steinberg::{
        FIDString, FUnknown, IBStream, IPlugView, IPluginBaseTrait, kResultFalse,
    };

    /// A controller with "Cutoff", "Meter" (read-only) and "Mode" (two states), whose editor is
    /// the test.
    struct Controller {
        values: Mutex<[f64; 3]>,
    }

    impl Class for Controller {
        type Interfaces = (IEditController,);
    }

    impl IPluginBaseTrait for Controller {
        unsafe fn initialize(&self, _: *mut FUnknown) -> tresult {
            kResultOk
        }
        unsafe fn terminate(&self) -> tresult {
            kResultOk
        }
    }

    impl IEditControllerTrait for Controller {
        unsafe fn setComponentState(&self, _: *mut IBStream) -> tresult {
            kResultOk
        }
        unsafe fn setState(&self, _: *mut IBStream) -> tresult {
            kResultOk
        }
        unsafe fn getState(&self, _: *mut IBStream) -> tresult {
            kResultOk
        }
        unsafe fn getParameterCount(&self) -> int32 {
            3
        }
        unsafe fn getParameterInfo(&self, index: int32, info: *mut ParameterInfo) -> tresult {
            let (title, flags, steps) = match index {
                0 => ("Cutoff", ParameterFlags_::kCanAutomate, 0),
                1 => ("Meter", ParameterFlags_::kIsReadOnly, 0),
                2 => ("Mode", ParameterFlags_::kCanAutomate, 1),
                _ => return kResultFalse,
            };
            // SAFETY: the host gives a structure of its own.
            let info = unsafe { &mut *info };
            (info.id, info.stepCount) = (index as u32 + 10, steps);
            info.flags = flags as i32;
            for (to, from) in info.title.iter_mut().zip(title.encode_utf16()) {
                *to = from as TChar;
            }
            kResultOk
        }
        unsafe fn getParamStringByValue(
            &self,
            _: ParamID,
            _: ParamValue,
            _: *mut String128,
        ) -> tresult {
            kResultFalse
        }
        unsafe fn getParamValueByString(
            &self,
            _: ParamID,
            _: *mut TChar,
            _: *mut ParamValue,
        ) -> tresult {
            kResultFalse
        }
        unsafe fn normalizedParamToPlain(&self, _: ParamID, value: ParamValue) -> ParamValue {
            value
        }
        unsafe fn plainParamToNormalized(&self, _: ParamID, value: ParamValue) -> ParamValue {
            value
        }
        unsafe fn getParamNormalized(&self, id: ParamID) -> ParamValue {
            self.values.lock().unwrap()[id as usize - 10]
        }
        unsafe fn setParamNormalized(&self, id: ParamID, value: ParamValue) -> tresult {
            self.values.lock().unwrap()[id as usize - 10] = value;
            kResultOk
        }
        unsafe fn setComponentHandler(&self, _: *mut IComponentHandler) -> tresult {
            kResultOk
        }
        unsafe fn createView(&self, _: FIDString) -> *mut IPlugView {
            std::ptr::null_mut()
        }
    }

    #[test]
    fn a_knob_of_the_editor_is_a_turn_and_is_set_back() {
        let values = Mutex::new([0.5, 0.0, 1.0]);
        let plugin = ComWrapper::new(Controller { values });
        let controller = plugin.to_com_ptr::<IEditController>().unwrap();
        let knobs = |flags| parameters(&controller, move |f| f & flags == 0);
        assert_eq!(
            knobs(0x12),
            [
                ((10, "Cutoff".to_string(), 0.5), false),
                ((12, "Mode".to_string(), 1.0), true)
            ]
        );
        let (tx, mut rx) = rtrb::RingBuffer::new(8);
        let handler = ComWrapper::new(ComponentHandler::new(tx));
        let open = knobs(0x12).into_iter().map(|(knob, _)| knob).collect();
        handler.watch().open(open);
        // The plugin calls through the interface, as its editor does.
        let host = handler.to_com_ptr::<IComponentHandler>().unwrap();
        // SAFETY: live objects of this test.
        unsafe {
            host.beginEdit(10);
            for value in [0.6, 0.9] {
                controller.setParamNormalized(10, value);
                host.performEdit(10, value);
            }
            host.endEdit(10);
        }
        let later = Instant::now() + Duration::from_secs(1);
        let turns = handler.watch().take(later, false);
        let [turn] = turns.as_slice() else {
            panic!("{turns:?}");
        };
        assert_eq!(
            (turn.name.as_str(), turn.from, turn.to),
            ("Cutoff", 0.5, 0.9)
        );
        assert_eq!((rx.pop(), rx.pop()), (Ok((10, 0.6)), Ok((10, 0.9))));
        // Undo: the editor shows it, the processor gets it, the other knob stays.
        handler.set(&controller, 10, turn.from);
        assert_eq!(*plugin.values.lock().unwrap(), [0.5, 0.0, 1.0]);
        assert_eq!(rx.pop(), Ok((10, 0.5)));
        assert!(handler.watch().take(later, false).is_empty());
    }
}
