// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Output devices without a sound card, for tests (unit tests, and the browser tests through
//! the devserver's `--fake-audio`): they take the music at the speed a real one would and
//! throw it away, and can be plugged in, unplugged and made to refuse.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::Error;
use crate::output::{DeviceInfo, OutputRequest, Render, choose};

/// The devices of a computer that doesn't exist. Clones share them; the first one that is
/// plugged in is the system's default.
#[derive(Clone, Debug, Default)]
pub struct FakeOutputs(Arc<Mutex<Vec<FakeDevice>>>);

/// One of [`FakeOutputs`].
#[derive(Clone, Debug)]
pub struct FakeDevice {
    pub id: String,
    pub name: String,
    pub sample_rate: u32,
    /// Whether it can be had exclusively.
    pub exclusive: bool,
    /// The smallest buffer it takes; its stream doesn't start with a smaller one.
    pub smallest_buffer: u32,
    /// Set when it is unplugged; its streams end.
    gone: Arc<AtomicBool>,
}

impl FakeDevice {
    pub fn new(id: &str, name: &str, sample_rate: u32) -> FakeDevice {
        FakeDevice {
            id: id.to_string(),
            name: name.to_string(),
            sample_rate,
            exclusive: true,
            smallest_buffer: 1,
            gone: Arc::default(),
        }
    }
}

impl FakeOutputs {
    pub fn new(devices: Vec<FakeDevice>) -> FakeOutputs {
        FakeOutputs(Arc::new(Mutex::new(devices)))
    }

    fn devices(&self) -> MutexGuard<'_, Vec<FakeDevice>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn plug(&self, device: FakeDevice) {
        self.devices().push(device);
    }

    /// Takes the device away: what plays on it ends as with a real one.
    pub fn unplug(&self, id: &str) -> bool {
        let mut devices = self.devices();
        let before = devices.len();
        devices.retain(|d| {
            if d.id == id {
                d.gone.store(true, Ordering::Release);
            }
            d.id != id
        });
        devices.len() < before
    }

    pub(crate) fn list(&self) -> Vec<DeviceInfo> {
        let list = |(i, d): (usize, &FakeDevice)| DeviceInfo {
            host: "Test".to_string(),
            id: d.id.clone(),
            name: d.name.clone(),
            is_default: i == 0,
            default_format: String::new(),
        };
        self.devices().iter().enumerate().map(list).collect()
    }

    pub(crate) fn open(&self, request: &OutputRequest) -> Result<FakeOutput, Error> {
        let devices = self.devices();
        let device = if request.id.is_none() && request.device.is_none() {
            devices
                .first()
                .cloned()
                .ok_or_else(|| Error::NoDevice("(default)".to_string()))?
        } else {
            let all = devices
                .iter()
                .map(|d| (d.id.clone(), d.name.clone(), d.clone()));
            choose(request.id.as_deref(), request.device.as_deref(), all)?
        };
        if request.exclusive && !device.exclusive {
            return Err(Error::NoFormat("in use".to_string()));
        }
        Ok(FakeOutput {
            name: device.name,
            sample_rate: request.sample_rate.unwrap_or(device.sample_rate),
            frames: request.buffer_frames.unwrap_or(480),
            smallest_buffer: device.smallest_buffer,
            gone: device.gone,
        })
    }
}

pub(crate) struct FakeOutput {
    pub(crate) name: String,
    pub(crate) sample_rate: u32,
    frames: u32,
    smallest_buffer: u32,
    gone: Arc<AtomicBool>,
}

/// A running stream of a fake device.
pub(crate) struct FakeStream {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl FakeOutput {
    pub(crate) fn start(
        &self,
        mut render: impl Render,
        on_error: impl FnMut(cpal::ErrorKind) + Send + 'static,
    ) -> Result<FakeStream, Error> {
        if self.frames < self.smallest_buffer {
            return Err(cpal::Error::new(cpal::ErrorKind::UnsupportedConfig).into());
        }
        let mut data = vec![0.0_f32; self.frames as usize * 2];
        let period = Duration::from_secs_f64(f64::from(self.frames) / f64::from(self.sample_rate));
        FakeStream::run(
            period,
            self.gone.clone(),
            move |latency| render.render(&mut data, latency),
            on_error,
        )
    }
}

impl FakeStream {
    /// Calls `buffer` once per `period`, never sooner, until the stream is dropped or the device
    /// is `gone`.
    pub(crate) fn run(
        period: Duration,
        gone: Arc<AtomicBool>,
        mut buffer: impl FnMut(Duration) + Send + 'static,
        mut on_error: impl FnMut(cpal::ErrorKind) + Send + 'static,
    ) -> Result<FakeStream, Error> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::Builder::new()
            .name("fake audio device".to_string())
            .spawn(move || {
                let mut next = Instant::now();
                while !stopped.load(Ordering::Acquire) {
                    if gone.load(Ordering::Acquire) {
                        on_error(cpal::ErrorKind::DeviceNotAvailable);
                        return;
                    }
                    buffer(period);
                    // A buffer that came too late is lost, as with a real device: caught up on, the
                    // music would race on after every pause of a busy computer.
                    next = (next + period).max(Instant::now());
                    std::thread::sleep(next.saturating_duration_since(Instant::now()));
                }
            })
            .map_err(|e| {
                cpal::Error::with_message(cpal::ErrorKind::ResourceExhausted, e.to_string())
            })?;
        Ok(FakeStream {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for FakeStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn a_stream_that_was_held_up_does_not_catch_up() {
        const PERIOD: Duration = Duration::from_millis(5);
        let (sender, calls) = mpsc::channel();
        let mut held_up = false;
        let stream = FakeStream::run(
            PERIOD,
            Arc::default(),
            move |_| {
                if !held_up {
                    std::thread::sleep(PERIOD * 40);
                    held_up = true;
                }
                let _ = sender.send(Instant::now());
            },
            |_| {},
        )
        .unwrap();
        let times: Vec<Instant> = calls.iter().take(21).collect();
        drop(stream);
        // The first comes at once; from then on there are 19 whole periods.
        let taken = times[20].duration_since(times[0]);
        assert!(taken >= PERIOD * 18, "20 buffers in {taken:?}");
    }
}
