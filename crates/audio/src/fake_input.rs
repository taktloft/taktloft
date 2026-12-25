// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Input devices without a sound card, for tests, like the outputs in `fake.rs`: each plays a
//! sound to the app over and over at the speed of a real one, and can be unplugged or refuse.
//! [`strum`] makes such a sound: strings with everything that makes them hard to tell apart.

use std::f64::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::Error;
use crate::fake::FakeStream;
use crate::input::{InputInfo, InputRequest, Recorder};
use crate::output::choose;

/// The inputs of a computer that doesn't exist. Clones share them; the first one that is
/// plugged in is the system's default.
#[derive(Clone, Debug, Default)]
pub struct FakeInputs(Arc<Mutex<Vec<FakeInput>>>);

/// One of [`FakeInputs`].
#[derive(Clone, Debug)]
pub struct FakeInput {
    pub id: String,
    pub name: String,
    pub sample_rate: u32,
    /// The system doesn't let the app use it.
    pub denied: bool,
    /// Per channel what it records, over and over; empty is silence.
    sound: Vec<Arc<Mutex<Vec<f32>>>>,
    /// How many streams record from it.
    open: Arc<AtomicUsize>,
    gone: Arc<AtomicBool>,
}

impl FakeInput {
    pub fn new(id: &str, name: &str, sample_rate: u32, channels: u16) -> FakeInput {
        FakeInput {
            id: id.to_string(),
            name: name.to_string(),
            sample_rate,
            denied: false,
            sound: (0..channels).map(|_| Arc::default()).collect(),
            open: Arc::default(),
            gone: Arc::default(),
        }
    }

    /// What channel `channel` records from now on, from its start, over and over.
    pub fn play(&self, channel: usize, sound: Vec<f32>) {
        *lock(&self.sound[channel]) = sound;
    }

    /// Whether something records from it.
    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Acquire) > 0
    }

    pub(crate) fn channels(&self) -> u16 {
        self.sound.len() as u16
    }

    pub(crate) fn start(
        &self,
        mut recorder: Recorder,
        on_error: impl FnMut(cpal::ErrorKind) + Send + 'static,
    ) -> Result<FakeStream, Error> {
        let channels = self.sound.len();
        let mut data = vec![0.0_f32; self.sample_rate as usize / 100 * channels];
        let mut at = vec![0; channels];
        let sound = self.sound.clone();
        let open = Open::new(&self.open);
        FakeStream::run(
            Duration::from_millis(10),
            self.gone.clone(),
            move |_| {
                // Held until the stream is gone.
                let _ = &open;
                for (channel, (sound, at)) in sound.iter().zip(&mut at).enumerate() {
                    let sound = lock(sound);
                    for sample in data.iter_mut().skip(channel).step_by(channels) {
                        *at = if *at < sound.len() { *at } else { 0 };
                        *sample = sound.get(*at).copied().unwrap_or(0.0);
                        *at += 1;
                    }
                }
                recorder.take(&data);
            },
            on_error,
        )
    }
}

/// Counts a stream while it is there.
struct Open(Arc<AtomicUsize>);

impl Open {
    fn new(count: &Arc<AtomicUsize>) -> Open {
        count.fetch_add(1, Ordering::AcqRel);
        Open(count.clone())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FakeInputs {
    pub fn new(devices: Vec<FakeInput>) -> FakeInputs {
        FakeInputs(Arc::new(Mutex::new(devices)))
    }

    pub fn plug(&self, mut device: FakeInput) {
        device.gone = Arc::default();
        lock(&self.0).push(device);
    }

    /// Takes the device away (and gives it back to plug in again): what records from it ends.
    pub fn unplug(&self, id: &str) -> Option<FakeInput> {
        let mut devices = lock(&self.0);
        let index = devices.iter().position(|d| d.id == id)?;
        let device = devices.remove(index);
        device.gone.store(true, Ordering::Release);
        Some(device)
    }

    pub fn device(&self, id: &str) -> Option<FakeInput> {
        lock(&self.0).iter().find(|d| d.id == id).cloned()
    }

    pub(crate) fn list(&self) -> Vec<InputInfo> {
        let list = |(i, d): (usize, &FakeInput)| InputInfo {
            id: d.id.clone(),
            name: d.name.clone(),
            is_default: i == 0,
            channels: d.channels(),
        };
        lock(&self.0).iter().enumerate().map(list).collect()
    }

    pub(crate) fn open(&self, request: &InputRequest) -> Result<FakeInput, Error> {
        let devices = lock(&self.0);
        let device = if request.id.is_none() && request.name.is_none() {
            devices
                .first()
                .cloned()
                .ok_or_else(|| Error::NoDevice("(default)".to_string()))?
        } else {
            let all = devices
                .iter()
                .map(|d| (d.id.clone(), d.name.clone(), d.clone()));
            choose(request.id.as_deref(), request.name.as_deref(), all)?
        };
        if device.denied {
            return Err(cpal::Error::new(cpal::ErrorKind::PermissionDenied).into());
        }
        Ok(device)
    }
}

/// A string for [`strum`].
#[derive(Clone, Copy, Debug)]
pub struct FakeString {
    /// Its first partial.
    pub hz: f64,
    /// Its peak, about (1.0 is full scale).
    pub level: f64,
    /// B in `f(n) = n·f·√(1+B·n²)`: how much its stiffness pulls the higher partials up.
    pub stiffness: f64,
    /// How fast its first partial fades, per second; higher ones fade faster.
    pub decay: f64,
    /// Where it is picked, as a part of its length.
    pub pick: f64,
    /// Seconds after the start.
    pub at: f64,
}

impl FakeString {
    /// An ordinary string at `hz`.
    pub fn new(hz: f64) -> FakeString {
        FakeString {
            hz,
            level: 0.1,
            stiffness: 6e-5,
            decay: 0.8,
            pick: 0.17,
            at: 0.0,
        }
    }
}

/// `seconds` of `strings` with white noise of `noise` (its peak) and hum at 50 Hz and its
/// multiples of `hum`. `seed` places the noise and the partials' phases.
pub fn strum(
    rate: u32,
    seconds: f64,
    strings: &[FakeString],
    noise: f64,
    hum: f64,
    seed: u64,
) -> Vec<f32> {
    let rate = f64::from(rate);
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut random = move || {
        // xorshift64: the same sound for the same seed.
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1_u64 << 53) as f64
    };
    let mut sound = vec![0.0; (seconds * rate) as usize];
    // Turns a pointer instead of taking a sine per sample.
    let mut add = |hz: f64, level: f64, decay: f64, from: usize, phase: f64| {
        let turn = 2.0 * PI * hz / rate;
        let shrink = (-decay / rate).exp();
        let (sin, cos) = (turn.sin() * shrink, turn.cos() * shrink);
        let (mut x, mut y) = (level * phase.cos(), level * phase.sin());
        for (n, sample) in sound.iter_mut().skip(from).enumerate() {
            // Two milliseconds to start, without a click.
            *sample += y * (n as f64 / rate / 0.002).min(1.0);
            (x, y) = (x * cos - y * sin, x * sin + y * cos);
        }
    };
    for string in strings {
        let from = (string.at * rate) as usize;
        for n in 1..=40 {
            let n = f64::from(n);
            let stretch = (1.0 + string.stiffness * n * n) / (1.0 + string.stiffness);
            let hz = string.hz * n * stretch.sqrt();
            if hz > 0.45 * rate || hz > 8000.0 {
                break;
            }
            // A plucked string's partials, heard by a pickup.
            let level = string.level * (PI * n * string.pick).sin() / n;
            let decay = string.decay * (1.0 + 0.15 * n);
            add(hz, level, decay, from, 2.0 * PI * random());
        }
    }
    for (n, part) in [
        (1.0, 1.0),
        (2.0, 0.4),
        (3.0, 0.6),
        (4.0, 0.2),
        (5.0, 0.4),
        (7.0, 0.2),
    ] {
        add(50.0 * n, hum * part, 0.0, 0, 2.0 * PI * random());
    }
    sound
        .iter()
        .map(|x| (x + noise * (2.0 * random() - 1.0)) as f32)
        .collect()
}
