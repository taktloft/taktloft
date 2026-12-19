// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parallel track processing (plan §12.1, ADR 0002): worker threads that help the audio
//! thread render the tracks of a block.
//!
//! Each block, the audio thread publishes the block's parameters and a fresh *claim word*
//! (the block number in the high 32 bits, the next unclaimed track in the low 32 bits), wakes
//! the workers and then claims tracks itself. Whoever claims a track renders it into that
//! track's own buffers. The audio thread waits until every track is done, then sums them in
//! track order, so the result doesn't depend on which thread rendered what.
//!
//! Nothing here allocates, locks or blocks the audio thread: claiming is a compare-and-swap,
//! waking a worker is `Thread::unpark` (a futex wake on Linux), and waiting for the last
//! track is a short spin. A worker that wakes late finds every track claimed and goes back to
//! sleep.
//!
//! **Why the claim word carries the block number:** a worker reads the claim word, then the
//! block parameters, then claims with a compare-and-swap against the word it read. Before
//! writing a block's parameters the audio thread replaces the word with a *closed* one (this
//! block's number, an index no job reaches), and opens it only once they are complete. So a
//! claim either fails (the word changed) or was made under an open word whose parameters were
//! complete before the worker read them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::thread::{JoinHandle, Thread};

/// Renders one track for one block. Implemented by the graph's track slots.
pub(crate) trait Job: Send {
    fn run(&mut self, block: &Block);
}

/// What every track needs to know about the current block.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Block {
    pub frames: usize,
    pub position: u64,
    pub playing: bool,
    pub release_notes: bool,
}

/// The low half of a closed claim word: no job index reaches it.
const CLOSED: u64 = 0xFFFF_FFFF;

/// The job a claim under claim word `word` takes when the block has `count` jobs, and the
/// claim word after it; `None` when no job is left (or the word is closed). The pure
/// arithmetic behind the `unsafe` job access in [`Shared::help`]: the index is below `count`,
/// and the next word keeps the block number (`kani_claim_stays_in_block`, #631).
fn next_claim(word: u64, count: u32) -> Option<(usize, u64)> {
    let index = (word & 0xFFFF_FFFF) as u32;
    (index < count).then(|| (index as usize, word + 1))
}

struct Shared<J> {
    /// Block number (high 32 bits) and next unclaimed job (low 32 bits).
    claim: AtomicU64,
    /// Jobs of the current block, and how many.
    jobs: AtomicPtr<J>,
    count: AtomicU32,
    /// Jobs claimed but not finished, plus jobs not claimed yet.
    remaining: AtomicUsize,
    frames: AtomicUsize,
    position: AtomicU64,
    /// Bit 0: playing, bit 1: release notes.
    flags: AtomicU32,
    quit: AtomicBool,
    /// Workers that got real-time priority.
    realtime: AtomicUsize,
}

impl<J: Job> Shared<J> {
    fn block(&self) -> Block {
        let flags = self.flags.load(Ordering::Acquire);
        Block {
            frames: self.frames.load(Ordering::Acquire),
            position: self.position.load(Ordering::Acquire),
            playing: flags & 1 != 0,
            release_notes: flags & 2 != 0,
        }
    }

    /// Claims and runs jobs of the current block until none are left. Returns how many it
    /// ran.
    fn help(&self) -> usize {
        let mut ran = 0;
        loop {
            let word = self.claim.load(Ordering::Acquire);
            let block = self.block();
            let jobs = self.jobs.load(Ordering::Acquire);
            let count = self.count.load(Ordering::Acquire);
            let Some((index, next)) = next_claim(word, count) else {
                return ran;
            };
            if self
                .claim
                .compare_exchange_weak(word, next, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
            {
                continue;
            }
            // SAFETY: the claim made index `index` of this block ours alone; `jobs` points to
            // `count` jobs that stay alive and unmoved until `remaining` reaches zero, which
            // happens only after we decrement it below.
            #[allow(unsafe_code)]
            unsafe {
                (*jobs.add(index)).run(&block)
            };
            self.remaining.fetch_sub(1, Ordering::AcqRel);
            ran += 1;
        }
    }
}

// SAFETY: the raw job pointer is only dereferenced under a successful claim (see `help`), and
// jobs are `Send`.
#[allow(unsafe_code)]
unsafe impl<J: Job> Send for Shared<J> {}
#[allow(unsafe_code)]
unsafe impl<J: Job> Sync for Shared<J> {}

/// The worker threads of one graph.
pub(crate) struct Pool<J: Job + 'static> {
    shared: Arc<Shared<J>>,
    threads: Vec<Thread>,
    /// Linux: the workers' kernel thread ids, for [`Pool::promote`].
    #[cfg(target_os = "linux")]
    thread_ids: Vec<i32>,
    #[cfg(target_os = "linux")]
    promoted: bool,
    handles: Vec<JoinHandle<()>>,
    block_number: u32,
}

impl<J: Job + 'static> Pool<J> {
    /// Starts `workers` threads (0: everything runs on the audio thread).
    pub fn new(workers: usize) -> Pool<J> {
        let shared = Arc::new(Shared {
            claim: AtomicU64::new(0),
            jobs: AtomicPtr::new(std::ptr::null_mut()),
            count: AtomicU32::new(0),
            remaining: AtomicUsize::new(0),
            frames: AtomicUsize::new(0),
            position: AtomicU64::new(0),
            flags: AtomicU32::new(0),
            quit: AtomicBool::new(false),
            realtime: AtomicUsize::new(0),
        });
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let mut handles = Vec::with_capacity(workers);
        for k in 0..workers {
            let shared = Arc::clone(&shared);
            let ready = ready_tx.clone();
            let handle = std::thread::Builder::new()
                .name(format!("audio worker {k}"))
                .spawn(move || {
                    // Real-time priority, as the device's own audio thread has: otherwise the
                    // system may pause a worker in the middle of a block. Where it is refused,
                    // the worker still helps at normal priority. Linux: given from outside
                    // once the graph plays on a device (`Pool::promote`).
                    #[cfg(not(target_os = "linux"))]
                    let _priority = crate::realtime::promote_current_thread().inspect(|_| {
                        shared.realtime.fetch_add(1, Ordering::AcqRel);
                    });
                    #[cfg(target_os = "linux")]
                    let _ = ready.send(crate::realtime::current_thread_id());
                    #[cfg(not(target_os = "linux"))]
                    let _ = ready.send(0);
                    // Plugins may ask whether they are called on an audio thread.
                    crate::set_audio_thread(true);
                    while !shared.quit.load(Ordering::Acquire) {
                        shared.help();
                        std::thread::park();
                    }
                })
                .expect("can't start an audio worker thread");
            handles.push(handle);
        }
        // Wait until every worker has started (and, except on Linux, tried to get its
        // priority, so `realtime_workers()` is final).
        drop(ready_tx);
        let mut thread_ids = Vec::with_capacity(workers);
        for _ in 0..workers {
            if let Ok(id) = ready_rx.recv() {
                thread_ids.push(id);
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = thread_ids;
        Pool {
            #[cfg(target_os = "linux")]
            thread_ids,
            #[cfg(target_os = "linux")]
            promoted: false,
            threads: handles.iter().map(|h| h.thread().clone()).collect(),
            shared,
            handles,
            block_number: 0,
        }
    }

    pub fn workers(&self) -> usize {
        self.threads.len()
    }

    /// How many workers run at real-time priority.
    pub fn realtime_workers(&self) -> usize {
        self.shared.realtime.load(Ordering::Acquire)
    }

    /// Linux: gives the workers real-time priority (once; blocks on D-Bus if rtkit is asked).
    /// Elsewhere the workers asked for it themselves when they started.
    pub fn promote(&mut self) {
        #[cfg(target_os = "linux")]
        if !std::mem::replace(&mut self.promoted, true) {
            for &id in &self.thread_ids {
                if crate::realtime::promote_thread(id) {
                    self.shared.realtime.fetch_add(1, Ordering::AcqRel);
                }
            }
        }
    }

    /// Audio thread: runs every job of `jobs` for `block`, with the workers' help, and
    /// returns when all are done.
    pub fn run(&mut self, jobs: &mut [J], block: Block) {
        if jobs.is_empty() {
            return;
        }
        if self.threads.is_empty() || jobs.len() == 1 {
            for job in jobs {
                job.run(&block);
            }
            return;
        }
        let s = &self.shared;
        self.block_number = self.block_number.wrapping_add(1);
        let block_word = u64::from(self.block_number) << 32;
        // Close the claim word first: from now on a claim made under an older word fails,
        // and this block's word shows no job until its parameters are complete.
        s.claim.store(block_word | CLOSED, Ordering::Release);
        s.frames.store(block.frames, Ordering::Release);
        s.position.store(block.position, Ordering::Release);
        let flags = u32::from(block.playing) | (u32::from(block.release_notes) << 1);
        s.flags.store(flags, Ordering::Release);
        s.jobs.store(jobs.as_mut_ptr(), Ordering::Release);
        s.count.store(jobs.len() as u32, Ordering::Release);
        s.remaining.store(jobs.len(), Ordering::Release);
        s.claim.store(block_word, Ordering::Release);
        // Wake only as many workers as there are jobs beyond our own first one.
        for thread in self.threads.iter().take(jobs.len() - 1) {
            thread.unpark();
        }
        s.help();
        // The last jobs may still be running on workers: they are short, so spin.
        let mut spins = 0u32;
        while s.remaining.load(Ordering::Acquire) != 0 {
            spins += 1;
            if spins < 1 << 14 {
                std::hint::spin_loop();
            } else {
                std::thread::yield_now();
            }
        }
    }
}

impl<J: Job + 'static> Drop for Pool<J> {
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::Release);
        for thread in &self.threads {
            thread.unpark();
        }
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}

/// How many workers to start for `tracks` tracks: one fewer than the cores (the audio thread
/// is one), at most 7, and no more than there are tracks to share.
pub(crate) fn default_workers(tracks: usize) -> usize {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    cores.saturating_sub(1).min(7).min(tracks.saturating_sub(1))
}

/// Kani proof harnesses (#631): `cargo kani -p audio`.
#[cfg(kani)]
mod proofs {
    use super::*;

    /// Every claim takes a job that exists, never one of a closed word, and leaves the block
    /// number alone (the low half can't carry into it).
    #[kani::proof]
    fn kani_claim_stays_in_block() {
        let word: u64 = kani::any();
        let count: u32 = kani::any();
        if let Some((index, next)) = next_claim(word, count) {
            assert!(index < count as usize);
            assert_eq!(next >> 32, word >> 32);
            assert_eq!(next & 0xFFFF_FFFF, index as u64 + 1);
        }
        let block: u32 = kani::any();
        assert!(next_claim(u64::from(block) << 32 | CLOSED, count).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct Count {
        runs: usize,
        last_frames: usize,
        thread: Option<std::thread::ThreadId>,
        busy: u32,
    }

    impl Job for Count {
        fn run(&mut self, block: &Block) {
            self.runs += 1;
            self.last_frames = block.frames;
            self.thread = Some(std::thread::current().id());
            // A little work, so several threads get a share.
            let mut x = 0u64;
            for i in 0..self.busy {
                x = x.wrapping_mul(31).wrapping_add(u64::from(i));
            }
            std::hint::black_box(x);
        }
    }

    #[test]
    fn every_job_runs_exactly_once_per_block() {
        let mut pool = Pool::new(3);
        let mut jobs: Vec<Count> = (0..16)
            .map(|_| Count {
                runs: 0,
                last_frames: 0,
                thread: None,
                busy: if cfg!(miri) { 20 } else { 200_000 },
            })
            .collect();
        let threads = AtomicUsize::new(0);
        // Miri (#631) interprets every step: a few blocks are enough to find a data race.
        for block in 0..if cfg!(miri) { 3 } else { 200 } {
            pool.run(
                &mut jobs,
                Block {
                    frames: block,
                    ..Block::default()
                },
            );
            assert!(
                jobs.iter()
                    .all(|j| j.runs == block + 1 && j.last_frames == block)
            );
            let mut ids: Vec<_> = jobs.iter().filter_map(|j| j.thread).collect();
            ids.sort_by_key(|id| format!("{id:?}"));
            ids.dedup();
            threads.fetch_max(ids.len(), Ordering::Relaxed);
        }
        // With 16 busy jobs per block, the workers must have helped at some point (Miri's
        // few short blocks may finish before a worker wakes).
        assert!(cfg!(miri) || threads.load(Ordering::Relaxed) > 1);
    }

    #[test]
    fn no_workers_runs_everything_inline() {
        let mut pool = Pool::new(0);
        let mut jobs = vec![Count {
            runs: 0,
            last_frames: 0,
            thread: None,
            busy: 1,
        }];
        pool.run(&mut jobs, Block::default());
        assert_eq!(jobs[0].runs, 1);
        assert_eq!(jobs[0].thread, Some(std::thread::current().id()));
    }
}
