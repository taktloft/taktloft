// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Callback statistics, written by the audio thread with atomics and read by anyone.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Upper bounds (in per mille of the buffer duration) of the load histogram buckets. A
/// callback whose processing took longer than its buffer lasts (≥ 1000 ‰) is an overrun: the
/// device would have run dry if it had no extra buffering.
pub const LOAD_BUCKETS: [u64; 6] = [100, 250, 500, 750, 1000, u64::MAX];

/// Live counters of the audio callback.
#[derive(Debug, Default)]
pub struct Stats {
    callbacks: AtomicU64,
    frames: AtomicU64,
    min_frames: AtomicU64,
    max_frames: AtomicU64,
    busy_ns: AtomicU64,
    max_load_permille: AtomicU64,
    load_histogram: [AtomicU64; 6],
    late_callbacks: AtomicU64,
    xruns: AtomicU64,
    errors: AtomicU64,
    dropped_events: AtomicU64,
}

/// A copy of [`Stats`] at one moment; subtract two to get the numbers for an interval.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StatsSnapshot {
    pub callbacks: u64,
    pub frames: u64,
    /// Smallest and largest device buffer seen, in frames (0 if no callback yet). Not
    /// interval values: always since the start.
    pub min_frames: u64,
    pub max_frames: u64,
    /// Time spent inside the callback.
    pub busy_ns: u64,
    /// Highest callback duration ÷ buffer duration since the start, in per mille.
    pub max_load_permille: u64,
    /// Callbacks per load bucket ([`LOAD_BUCKETS`]).
    pub load_histogram: [u64; 6],
    /// Callbacks that came more than 1.5 buffer durations (+ 1 ms) after the previous one.
    pub late_callbacks: u64,
    /// Under- or overruns reported by the driver.
    pub xruns: u64,
    /// Other errors reported by the driver.
    pub errors: u64,
    /// Events dropped because a block had more than the event buffer holds.
    pub dropped_events: u64,
}

impl Stats {
    pub fn new() -> Stats {
        Stats {
            min_frames: AtomicU64::new(u64::MAX),
            ..Stats::default()
        }
    }

    /// Records one callback: `frames` frames, `busy_ns` spent processing them, at
    /// `sample_rate`. `late` says whether it came late (see [`StatsSnapshot::late_callbacks`]).
    pub fn record_callback(&self, frames: u64, busy_ns: u64, sample_rate: f64, late: bool) {
        self.callbacks.fetch_add(1, Relaxed);
        self.frames.fetch_add(frames, Relaxed);
        self.min_frames.fetch_min(frames, Relaxed);
        self.max_frames.fetch_max(frames, Relaxed);
        self.busy_ns.fetch_add(busy_ns, Relaxed);
        let budget_ns = (frames as f64 / sample_rate * 1e9).max(1.0);
        let load = (busy_ns as f64 / budget_ns * 1000.0) as u64;
        self.max_load_permille.fetch_max(load, Relaxed);
        let bucket = LOAD_BUCKETS.iter().position(|&max| load < max).unwrap_or(5);
        self.load_histogram[bucket].fetch_add(1, Relaxed);
        if late {
            self.late_callbacks.fetch_add(1, Relaxed);
        }
    }

    pub fn record_xrun(&self) {
        self.xruns.fetch_add(1, Relaxed);
    }

    pub fn record_error(&self) {
        self.errors.fetch_add(1, Relaxed);
    }

    pub fn record_dropped_events(&self, count: u64) {
        if count > 0 {
            self.dropped_events.fetch_add(count, Relaxed);
        }
    }

    pub fn snapshot(&self) -> StatsSnapshot {
        let min_frames = self.min_frames.load(Relaxed);
        StatsSnapshot {
            callbacks: self.callbacks.load(Relaxed),
            frames: self.frames.load(Relaxed),
            min_frames: if min_frames == u64::MAX {
                0
            } else {
                min_frames
            },
            max_frames: self.max_frames.load(Relaxed),
            busy_ns: self.busy_ns.load(Relaxed),
            max_load_permille: self.max_load_permille.load(Relaxed),
            load_histogram: std::array::from_fn(|i| self.load_histogram[i].load(Relaxed)),
            late_callbacks: self.late_callbacks.load(Relaxed),
            xruns: self.xruns.load(Relaxed),
            errors: self.errors.load(Relaxed),
            dropped_events: self.dropped_events.load(Relaxed),
        }
    }
}

impl StatsSnapshot {
    /// The counters accumulated since `earlier`. Extremes (min/max frames, max load) are kept
    /// from `self`.
    pub fn since(&self, earlier: &StatsSnapshot) -> StatsSnapshot {
        StatsSnapshot {
            callbacks: self.callbacks - earlier.callbacks,
            frames: self.frames - earlier.frames,
            busy_ns: self.busy_ns - earlier.busy_ns,
            load_histogram: std::array::from_fn(|i| {
                self.load_histogram[i] - earlier.load_histogram[i]
            }),
            late_callbacks: self.late_callbacks - earlier.late_callbacks,
            xruns: self.xruns - earlier.xruns,
            errors: self.errors - earlier.errors,
            dropped_events: self.dropped_events - earlier.dropped_events,
            ..*self
        }
    }

    /// Average time in the callback ÷ audio time, in per cent ("DSP load").
    pub fn average_load_percent(&self, sample_rate: f64) -> f64 {
        if self.frames == 0 {
            return 0.0;
        }
        let audio_ns = self.frames as f64 / sample_rate * 1e9;
        self.busy_ns as f64 / audio_ns * 100.0
    }

    /// Callbacks that took longer than their buffer lasts.
    pub fn overruns(&self) -> u64 {
        self.load_histogram[5]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_lands_in_the_right_bucket() {
        let stats = Stats::new();
        // 480 frames at 48 kHz = 10 ms. 1 ms busy = 10 %, 12 ms busy = 120 %.
        stats.record_callback(480, 1_000_000, 48_000.0, false);
        stats.record_callback(480, 12_000_000, 48_000.0, true);
        let s = stats.snapshot();
        assert_eq!(s.load_histogram, [0, 1, 0, 0, 0, 1]);
        assert_eq!(s.overruns(), 1);
        assert_eq!(s.late_callbacks, 1);
        assert_eq!(s.max_load_permille, 1200);
        assert_eq!((s.min_frames, s.max_frames), (480, 480));
        assert!((s.average_load_percent(48_000.0) - 65.0).abs() < 1e-9);
    }

    #[test]
    fn interval_subtracts_counters() {
        let stats = Stats::new();
        stats.record_callback(128, 100, 48_000.0, false);
        let first = stats.snapshot();
        stats.record_callback(256, 100, 48_000.0, false);
        stats.record_xrun();
        let delta = stats.snapshot().since(&first);
        assert_eq!(delta.callbacks, 1);
        assert_eq!(delta.frames, 256);
        assert_eq!(delta.xruns, 1);
        assert_eq!(delta.min_frames, 128);
    }
}
