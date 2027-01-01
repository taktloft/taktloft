// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows page-file mapping. No persistent audio or state files. Only atomic
//! words cross the process boundary, never addresses, handles or Rust enums.
#![allow(unsafe_code)]
use super::wire::Packet;
pub use crate::exchange::COUNT;
use crate::exchange::{MAX_PAIRS, first_block};
use std::{
    io,
    mem::size_of,
    ptr,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, INVALID_HANDLE_VALUE},
    System::{
        Memory::*,
        Threading::{CreateEventW, EVENT_ALL_ACCESS, OpenEventW, SetEvent, WaitForSingleObject},
    },
};
const WORDS: usize = 2 * 1024 * 1024;
/// Bytes that fit into the page at once; more goes in parts ([`crate::exchange`]).
pub const PART: usize = WORDS * 4;
#[repr(C)]
pub struct Page {
    pub control: AtomicU32,
    pub length: AtomicU32,
    pub editor: AtomicU32,
    pub latency: AtomicU32,
    pub switch_key: AtomicU32,
    pub submitted: AtomicU32,
    pub completed: AtomicU32,
    /// Whether the answer in the page has more parts to come.
    pub more: AtomicU32,
    /// Whether knobs were turned in the plugin's window ([`super::TURNS`] gets them): 0,
    /// [`super::TURNED`] or [`super::TURNING`].
    pub turned: AtomicU32,
    pub packets: [Packet; COUNT],
    payload: [AtomicU32; WORDS],
}
impl Page {
    pub fn put(&self, data: &[u8]) -> Result<(), String> {
        if data.len() > PART {
            return Err("More than fits into the shared page".into());
        }
        for (dst, part) in self.payload.iter().zip(data.chunks(4)) {
            let mut word = [0; 4];
            word[..part.len()].copy_from_slice(part);
            dst.store(u32::from_ne_bytes(word), Relaxed);
        }
        self.length.store(data.len() as u32, Relaxed);
        Ok(())
    }
    pub fn get(&self) -> Vec<u8> {
        let n = (self.length.load(Relaxed) as usize).min(PART);
        self.payload
            .iter()
            .flat_map(|x| x.load(Relaxed).to_ne_bytes())
            .take(n)
            .collect()
    }
}
pub struct Mapping {
    id: String,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
    event: HANDLE,
    file: HANDLE,
}
// SAFETY: handles are process-wide. The mapping is shared only through atomic
// words, and unmapped only after the last owner releases it.
unsafe impl Send for Mapping {}
unsafe impl Sync for Mapping {}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
impl Mapping {
    pub fn open(id: &str, create: bool) -> io::Result<Self> {
        Self::open_bytes(id, create, size_of::<Page>())
    }
    fn open_bytes(id: &str, create: bool, size: usize) -> io::Result<Self> {
        assert!(size >= size_of::<Page>() && size <= u32::MAX as usize);
        let name = wide(id);
        let signal = wide(&format!("{id}-wake"));

        // SAFETY: names live through the calls. The new mapping is zero-filled,
        // page aligned and exactly the size requested by both processes.
        unsafe {
            let file = if create {
                CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    ptr::null(),
                    PAGE_READWRITE,
                    0,
                    size as u32,
                    name.as_ptr(),
                )
            } else {
                OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, name.as_ptr())
            };
            if file.is_null() {
                return Err(io::Error::last_os_error());
            }
            if create && GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(file);
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            let event = if create {
                CreateEventW(ptr::null(), 0, 0, signal.as_ptr())
            } else {
                OpenEventW(EVENT_ALL_ACCESS, 0, signal.as_ptr())
            };
            if event.is_null() {
                let e = io::Error::last_os_error();
                CloseHandle(file);
                return Err(e);
            }
            let view = MapViewOfFile(file, FILE_MAP_ALL_ACCESS, 0, 0, size);
            if view.Value.is_null() {
                let e = io::Error::last_os_error();
                CloseHandle(event);
                CloseHandle(file);
                return Err(e);
            }
            Ok(Self {
                id: id.to_owned(),
                view,
                event,
                file,
            })
        }
    }
    pub fn wake(&self) {
        // SAFETY: the auto-reset event lives as long as self.
        unsafe {
            SetEvent(self.event);
        }
    }
    pub fn wait(&self) {
        // SAFETY: child DSP thread only, never on the host audio thread.
        unsafe {
            WaitForSingleObject(self.event, 100);
        }
    }
}
impl std::ops::Deref for Mapping {
    type Target = Page;
    fn deref(&self) -> &Page {
        // SAFETY: the view is live, aligned and contains only AtomicU32s.
        // Every bit pattern is valid and both processes use atomic accesses.
        unsafe { &*self.view.Value.cast::<Page>() }
    }
}
impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: uniquely owned handles and no remaining borrows of the view.
        unsafe {
            UnmapViewOfFile(self.view);
            CloseHandle(self.event);
            CloseHandle(self.file);
        }
    }
}
pub fn worker_setup(scan: bool, id: &str) {
    use windows_sys::Win32::System::{Diagnostics::Debug::*, StationsAndDesktops::*};
    // SAFETY: only this disposable worker is affected. For a scan keep any
    // modal error boxes on a private non-interactive desktop until timeout.
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
        if scan {
            let desktop = CreateDesktopW(
                wide(id).as_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                0x01ff,
                ptr::null(),
            );
            if !desktop.is_null() {
                SetThreadDesktop(desktop);
            }
        }
    }
}

/// Separate allocation only for multi-output instruments. Ownership follows
/// submitted/completed on the matching packet, including after a restart.
type PairBlock = [[AtomicU32; 2]; audio::MAX_BLOCK];
pub(super) struct Returns {
    mapping: Mapping,
    pairs: usize,
}
impl Returns {
    pub fn open(page: &Mapping, pairs: usize, create: bool) -> io::Result<Option<Self>> {
        if pairs == 0 {
            return Ok(None);
        }
        if pairs > MAX_PAIRS {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let size = (pairs * COUNT * size_of::<PairBlock>()).max(size_of::<Page>());
        let mapping = Mapping::open_bytes(&format!("{}-returns", page.id), create, size)?;
        Ok(Some(Self { mapping, pairs }))
    }
    pub fn block(&self, seq: u32) -> &[PairBlock] {
        let start = first_block(seq, self.pairs);
        // SAFETY: the aligned mapping has COUNT * pairs whole blocks, remains
        // live for the borrow and the two processes access only atomic samples.
        unsafe {
            std::slice::from_raw_parts(
                self.mapping.view.Value.cast::<PairBlock>().add(start),
                self.pairs,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_carries_a_whole_part_to_the_other_process() {
        let id = format!("Taktloft-{}-page-test", std::process::id());
        let host = Mapping::open(&id, true).unwrap();
        let worker = Mapping::open(&id, false).unwrap();
        assert!(Mapping::open(&id, true).is_err(), "taken");
        for len in [PART, PART - 1, 5, 4, 1, 0] {
            let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            host.put(&data).unwrap();
            assert!(worker.get() == data, "{len}");
        }
        assert!(host.put(&vec![0; PART + 1]).is_err());
    }

    #[test]
    fn the_last_packet_of_every_output_lies_in_the_mapping() {
        let id = format!("Taktloft-{}-last-test", std::process::id());
        let page = Mapping::open(&id, true).unwrap();
        assert!(Returns::open(&page, 0, true).unwrap().is_none());
        assert!(Returns::open(&page, MAX_PAIRS + 1, true).is_err());
        let returns = Returns::open(&page, MAX_PAIRS, true).unwrap().unwrap();
        for seq in [0, COUNT as u32 - 1, u32::MAX] {
            let block = returns.block(seq);
            assert_eq!(block.len(), MAX_PAIRS);
            let sample = &block[MAX_PAIRS - 1][audio::MAX_BLOCK - 1][1];
            sample.store(seq, Relaxed);
            assert_eq!(sample.load(Relaxed), seq);
        }
    }
}
