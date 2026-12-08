// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Loading a `.vst3` bundle and listing the audio classes in it.

use std::ffi::c_char;
use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};

use vst3::ComPtr;
use vst3::Steinberg::{
    IPluginFactory, IPluginFactory2, IPluginFactory2Trait, IPluginFactoryTrait, PClassInfo,
    PClassInfo2, PFactoryInfo, TUID, kResultOk,
};

use crate::{Error, Format, Kind, PluginInfo};

use super::com::from_c_chars;

/// The category of audio processor classes in a VST3 factory.
const AUDIO_MODULE_CLASS: &str = "Audio Module Class";

// ---------------------------------------------------------------------------------------
// Module (the shared library inside a .vst3 bundle)

pub(super) struct Module {
    pub(super) factory: ComPtr<IPluginFactory>,
    /// Never unloaded: plugins commonly leave threads or atexit handlers behind, and
    /// unloading them is a classic source of crashes at exit.
    pub(super) _library: ManuallyDrop<libloading::Library>,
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
    pub(super) fn load(bundle: &Path) -> Result<Module, Error> {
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
                    lib.get::<unsafe extern "C" fn(*mut std::ffi::c_void) -> bool>(b"ModuleEntry\0")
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

pub(super) fn hex_to_cid(hex: &str) -> Option<TUID> {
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
}
