// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Counts heap allocations made on the audio thread, to check the "no allocation on the
//! audio thread" rule (plan §12.1) for our code and for the plugins we host.
//!
//! A binary opts in with
//! `#[global_allocator] static ALLOC: audio::CountingAllocator = audio::CountingAllocator;`.
//! Without that, [`audio_thread_allocations`] stays 0.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

thread_local! {
    // `const` and without a destructor: reading it never allocates, which matters because
    // it is read from inside the allocator.
    static IS_AUDIO_THREAD: Cell<bool> = const { Cell::new(false) };
}

static AUDIO_THREAD_ALLOCATIONS: AtomicU64 = AtomicU64::new(0);

/// Marks the current thread as the audio thread (or not) for the allocation counter. The
/// engine sets it for the duration of each callback.
pub fn set_audio_thread(on: bool) {
    let _ = IS_AUDIO_THREAD.try_with(|flag| flag.set(on));
}

/// Whether the current thread is inside an audio callback (see [`set_audio_thread`]).
pub fn is_audio_thread() -> bool {
    IS_AUDIO_THREAD.try_with(Cell::get).unwrap_or(false)
}

/// Allocations (including reallocations) made on the audio thread so far.
pub fn audio_thread_allocations() -> u64 {
    AUDIO_THREAD_ALLOCATIONS.load(Relaxed)
}

fn count() {
    if is_audio_thread() {
        AUDIO_THREAD_ALLOCATIONS.fetch_add(1, Relaxed);
    }
}

/// The system allocator plus a counter of allocations on the audio thread.
pub struct CountingAllocator;

// SAFETY: every method forwards to `System` with the caller's arguments unchanged, so this
// allocator upholds exactly the guarantees `System` does. `count` only touches a const
// thread-local `Cell<bool>` and an atomic, neither of which allocates or can recurse.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: forwarded unchanged; the caller guarantees a non-zero-size layout.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: as for `alloc`.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller guarantees `ptr` came from this allocator (i.e. from `System`)
        // with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        // SAFETY: as for `dealloc`, plus the caller's guarantees on `new_size`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}
