// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! NAM's C++ core through our C bridge (`cpp/nam_bridge.cpp`, built by `build.rs`).
//!
//! The only `unsafe` in this crate: three foreign calls on a pointer this module owns. Plan §8
//! allows `unsafe` for foreign-function calls; ADR 0005 explains why the C++ core is used.

#![allow(unsafe_code)]

use std::ffi::{c_char, c_int, c_void};
use std::ptr::NonNull;

unsafe extern "C" {
    fn taktloft_nam_load(
        json: *const c_char,
        json_len: usize,
        sample_rate: f64,
        max_block: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> *mut c_void;
    fn taktloft_nam_process(handle: *mut c_void, io: *mut f32, frames: c_int);
    fn taktloft_nam_free(handle: *mut c_void);
}

/// A model loaded into NAM's C++ core.
pub struct CoreModel {
    handle: NonNull<c_void>,
    max_block: usize,
}

// SAFETY: the C++ object is owned by this value alone and only used through `&mut self`, so
// it is never touched by two threads at once; NAM core keeps no thread-bound state in it.
unsafe impl Send for CoreModel {}

impl CoreModel {
    /// Loads a model from the `.nam` file's JSON text, ready for blocks of up to `max_block`
    /// samples at `sample_rate`. Allocates; call it off the audio thread.
    pub fn load(json: &str, sample_rate: f64, max_block: usize) -> Result<CoreModel, String> {
        let mut error = vec![0u8; 512];
        let max_block = max_block.clamp(1, c_int::MAX as usize);
        // SAFETY: `json` is valid for `json.len()` bytes and only read; `error` is writable
        // for its length, and the bridge writes at most that many bytes including the NUL.
        let handle = unsafe {
            taktloft_nam_load(
                json.as_ptr().cast(),
                json.len(),
                sample_rate,
                max_block as c_int,
                error.as_mut_ptr().cast(),
                error.len(),
            )
        };
        match NonNull::new(handle) {
            Some(handle) => Ok(CoreModel { handle, max_block }),
            None => {
                let end = error.iter().position(|&b| b == 0).unwrap_or(error.len());
                Err(String::from_utf8_lossy(&error[..end]).into_owned())
            }
        }
    }

    /// Processes `io` in place, in pieces of at most the block size given at load.
    pub fn process(&mut self, io: &mut [f32]) {
        for chunk in io.chunks_mut(self.max_block) {
            // SAFETY: `handle` came from a successful load and is not freed until drop;
            // `chunk` is valid for reads and writes of its length, which is at most
            // `max_block` (fits in a c_int, checked at load), as the bridge requires.
            unsafe {
                taktloft_nam_process(
                    self.handle.as_ptr(),
                    chunk.as_mut_ptr(),
                    chunk.len() as c_int,
                )
            };
        }
    }
}

impl Drop for CoreModel {
    fn drop(&mut self) {
        // SAFETY: `handle` came from `taktloft_nam_load` and is freed exactly once, here.
        unsafe { taktloft_nam_free(self.handle.as_ptr()) };
    }
}
