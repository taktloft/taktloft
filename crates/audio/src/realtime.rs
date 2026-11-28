// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Real-time priority for the audio threads (ADR 0002, #321).
//!
//! Windows and macOS: `audio_thread_priority` (MMCSS "Audio" task, Mach time constraints).
//!
//! Linux: first `SCHED_FIFO` directly, which works where the user has an RLIMIT_RTPRIO
//! limit (an `audio` or `pipewire` group with limits, or `CAP_SYS_NICE`). A stock desktop
//! gives a normal user none, so then we ask rtkit over the system bus, as PipeWire and
//! PulseAudio do: `MakeThreadRealtime` gives the thread `SCHED_RR`. rtkit only does that for
//! a process whose `RLIMIT_RTTIME` is at most its `RTTimeUSecMax` (200 ms by default), so we
//! lower the limit to that first; it is the same limit PipeWire's client library sets.
//!
//! On Linux a thread is promoted from another thread by its id ([`promote_thread`]), and only
//! once a graph plays on a device (`Engine::start`): cpal's callback thread never waits on
//! D-Bus itself, and tests and offline renders don't get real-time threads. (A dozen busy
//! real-time test threads starved rtkit's watchdog, which then demoted every real-time
//! thread on the machine, PipeWire's too.)

/// The priority we ask for: in the middle of rtkit's default range (1–20), below PipeWire's
/// own data threads, which feed the sound card.
#[cfg(target_os = "linux")]
const PRIORITY: i32 = 10;

/// Keeps the thread's priority (on Windows, the MMCSS registration) while it lives.
#[cfg(not(target_os = "linux"))]
pub(crate) struct Priority {
    _handle: audio_thread_priority::RtPriorityHandle,
}

/// Windows, macOS: gives the calling thread real-time priority. `None` where the system
/// refuses it; the thread then runs at normal priority.
#[cfg(not(target_os = "linux"))]
pub(crate) fn promote_current_thread() -> Option<Priority> {
    // The sample rate only matters to rtkit, which this path doesn't use.
    audio_thread_priority::promote_current_thread_to_real_time(0, 48_000)
        .ok()
        .map(|handle| Priority { _handle: handle })
}

/// The calling thread's kernel id, for [`promote_thread`]. A system call, no allocation: safe
/// on the audio thread.
#[cfg(target_os = "linux")]
pub(crate) fn current_thread_id() -> i32 {
    // SAFETY: gettid has no preconditions.
    #[allow(unsafe_code)]
    unsafe {
        libc::gettid()
    }
}

/// Gives thread `tid` of this process real-time priority: `SCHED_FIFO` if we may, else
/// through rtkit. Blocks on D-Bus, so not for the audio thread itself. False if both refuse.
#[cfg(target_os = "linux")]
pub(crate) fn promote_thread(tid: i32) -> bool {
    fifo(tid) || rtkit::make_realtime(tid, PRIORITY).is_ok()
}

#[cfg(target_os = "linux")]
fn fifo(tid: i32) -> bool {
    let param = libc::sched_param {
        sched_priority: PRIORITY,
    };
    // SAFETY: `param` is a valid sched_param; an unknown tid only makes the call fail.
    #[allow(unsafe_code)]
    let result = unsafe {
        libc::sched_setscheduler(tid, libc::SCHED_FIFO | libc::SCHED_RESET_ON_FORK, &param)
    };
    result == 0
}

#[cfg(target_os = "linux")]
mod rtkit {
    use std::sync::Mutex;
    use std::time::Duration;

    use dbus::blocking::Connection;
    use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;

    const NAME: &str = "org.freedesktop.RealtimeKit1";
    const PATH: &str = "/org/freedesktop/RealtimeKit1";
    const TIMEOUT: Duration = Duration::from_secs(2);

    /// One system-bus connection for every request (a graph promotes up to eight threads at
    /// once); dropped after an error, so the next request connects again.
    static BUS: Mutex<Option<Connection>> = Mutex::new(None);

    pub(super) fn make_realtime(tid: i32, priority: i32) -> Result<(), dbus::Error> {
        let mut bus = BUS.lock().unwrap_or_else(|e| e.into_inner());
        if bus.is_none() {
            *bus = Some(Connection::new_system()?);
        }
        let result = request(bus.as_ref().expect("connected above"), tid, priority);
        if result.is_err() {
            *bus = None;
        }
        result
    }

    fn request(bus: &Connection, tid: i32, priority: i32) -> Result<(), dbus::Error> {
        let proxy = bus.with_proxy(NAME, PATH, TIMEOUT);
        let max_priority: i32 = proxy.get(NAME, "MaxRealtimePriority")?;
        let max_rttime: i64 = proxy.get(NAME, "RTTimeUSecMax")?;
        limit_rttime(u64::try_from(max_rttime).unwrap_or(0))?;
        let priority = priority.clamp(1, max_priority.max(1));
        proxy.method_call(
            NAME,
            "MakeThreadRealtime",
            (u64::try_from(tid).unwrap_or(0), priority as u32),
        )
    }

    /// Lowers RLIMIT_RTTIME (CPU time a real-time thread may use without blocking) to at most
    /// `max_us`, which rtkit insists on. A thread that goes past the soft limit gets SIGXCPU.
    fn limit_rttime(max_us: u64) -> Result<(), dbus::Error> {
        let failed = |what: &str| {
            dbus::Error::new_failed(&format!("{what}: {}", std::io::Error::last_os_error()))
        };
        let mut limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: `limit` is a valid rlimit to write into.
        #[allow(unsafe_code)]
        if unsafe { libc::getrlimit(libc::RLIMIT_RTTIME, &mut limit) } != 0 {
            return Err(failed("getrlimit"));
        }
        if limit.rlim_max <= max_us && limit.rlim_cur <= max_us {
            return Ok(());
        }
        let lowered = libc::rlimit {
            rlim_cur: limit.rlim_cur.min(max_us),
            rlim_max: limit.rlim_max.min(max_us),
        };
        // SAFETY: `lowered` is a valid rlimit; lowering a limit needs no privilege.
        #[allow(unsafe_code)]
        if unsafe { libc::setrlimit(libc::RLIMIT_RTTIME, &lowered) } != 0 {
            return Err(failed("setrlimit"));
        }
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn thread_ids_are_never_zero_and_differ_between_threads() {
        // The engine uses 0 for "the callback hasn't published its id yet".
        let here = current_thread_id();
        let there = std::thread::spawn(current_thread_id).join().unwrap();
        assert!(here > 0 && there > 0);
        assert_ne!(here, there);
    }
}
