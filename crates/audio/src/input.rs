// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sound input (#202): the devices there are ([`input_choices`]), opening one ([`Input`]) and
//! what it records ([`InputStream`]).
//!
//! The device's callback only copies its samples into a wait-free queue: no allocation, no
//! lock, no log. Whoever holds the [`InputStream`] reads them on a thread of their own (the
//! tuner's analysis; later recording and line-in, M13), and the device stops recording when
//! it is dropped.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

use crate::Error;
use crate::fake::FakeStream;
use crate::fake_input::{FakeInput, FakeInputs};
use crate::output::{alsa_choice, choose, device_id, device_name};

/// How much sound waits for its reader before more is lost, in seconds.
const QUEUE: f64 = 2.0;

/// Which input to open; without `id` and `name` the system's default.
#[derive(Clone, Debug, Default)]
pub struct InputRequest {
    /// The device by its lasting ID ([`InputInfo::id`]).
    pub id: Option<String>,
    /// Its name: a device in another socket has another ID.
    pub name: Option<String>,
    /// Inputs without a sound card instead of the system's.
    pub fake: Option<FakeInputs>,
}

/// An input to choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputInfo {
    /// What names the device lastingly, for [`InputRequest::id`].
    pub id: String,
    pub name: String,
    pub is_default: bool,
    /// How many channels it records: the sockets of an interface.
    pub channels: u16,
}

/// Why an input gives no sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputProblem {
    /// It isn't there (any more), or there is none at all.
    Missing,
    /// The system doesn't let the app record.
    Denied,
    /// Another program has it.
    Busy,
    Other,
}

impl From<cpal::ErrorKind> for InputProblem {
    fn from(kind: cpal::ErrorKind) -> InputProblem {
        use cpal::ErrorKind as Kind;
        match kind {
            Kind::DeviceNotAvailable | Kind::HostUnavailable | Kind::StreamInvalidated => {
                InputProblem::Missing
            }
            Kind::PermissionDenied => InputProblem::Denied,
            // cpal has no word for WASAPI's "access denied", which is what Windows' privacy
            // settings answer.
            Kind::BackendError if cfg!(windows) => InputProblem::Denied,
            Kind::DeviceBusy => InputProblem::Busy,
            _ => InputProblem::Other,
        }
    }
}

impl From<&Error> for InputProblem {
    fn from(error: &Error) -> InputProblem {
        match error {
            Error::Device(e) => e.kind().into(),
            Error::NoDevice(_) | Error::UnknownHost(..) => InputProblem::Missing,
            _ => InputProblem::Other,
        }
    }
}

/// The input devices of the default host for the user to choose from.
pub fn input_choices(fake: Option<&FakeInputs>) -> Vec<InputInfo> {
    if let Some(fake) = fake {
        return fake.list();
    }
    let host = cpal::default_host();
    let alsa = host.id().name() == "ALSA";
    let default = host.default_input_device().map(|d| device_id(&d));
    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };
    devices
        .map(|device| (device_id(&device), device))
        .filter(|(id, _)| !id.is_empty() && (!alsa || alsa_choice(id)))
        .map(|(id, device)| InputInfo {
            is_default: default.as_deref() == Some(id.as_str()),
            name: device_name(&device),
            // One that can't say (another program has it) can still be chosen as a whole.
            channels: device.default_input_config().map_or(1, |c| c.channels()),
            id,
        })
        .collect()
}

/// An opened input device, not yet recording.
pub struct Input {
    backend: Backend,
    device_name: String,
    channels: u16,
    sample_rate: u32,
}

enum Backend {
    Cpal {
        device: Box<cpal::Device>,
        config: StreamConfig,
        format: SampleFormat,
    },
    Fake(FakeInput),
}

enum Running {
    Cpal { _stream: cpal::Stream },
    Fake { _stream: FakeStream },
}

/// What the device's thread and the reader share.
#[derive(Default)]
struct Shared {
    /// Frames that were lost because nobody read them in time.
    lost: AtomicU64,
    /// The device stopped by itself.
    ended: AtomicBool,
}

/// A recording input. It stops when this is dropped.
pub struct InputStream {
    /// Before the queue: the device's thread ends first.
    _running: Running,
    samples: rtrb::Consumer<f32>,
    shared: Arc<Shared>,
    channels: u16,
    sample_rate: u32,
}

impl Input {
    pub fn open(request: &InputRequest) -> Result<Input, Error> {
        if let Some(fake) = &request.fake {
            let device = fake.open(request)?;
            return Ok(Input {
                device_name: device.name.clone(),
                channels: device.channels(),
                sample_rate: device.sample_rate,
                backend: Backend::Fake(device),
            });
        }
        let host = cpal::default_host();
        let device = if request.id.is_none() && request.name.is_none() {
            host.default_input_device()
                .ok_or_else(|| Error::NoDevice("(default)".to_string()))?
        } else {
            let devices = host.input_devices()?;
            choose(
                request.id.as_deref(),
                request.name.as_deref(),
                devices.map(|d| (device_id(&d), device_name(&d), d)),
            )?
        };
        let default = device.default_input_config()?;
        Ok(Input {
            device_name: device_name(&device),
            channels: default.channels(),
            sample_rate: default.sample_rate(),
            backend: Backend::Cpal {
                format: default.sample_format(),
                config: default.config(),
                device: Box::new(device),
            },
        })
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Starts recording.
    pub fn start(self) -> Result<InputStream, Error> {
        let frames = (f64::from(self.sample_rate) * QUEUE) as usize;
        let (queue, samples) = rtrb::RingBuffer::new(frames * usize::from(self.channels));
        let shared = Arc::new(Shared::default());
        let recorder = Recorder {
            queue,
            channels: usize::from(self.channels),
            shared: shared.clone(),
        };
        let ended = shared.clone();
        let on_error = move |kind: cpal::ErrorKind| {
            use cpal::ErrorKind as Kind;
            if !matches!(
                kind,
                Kind::Xrun | Kind::RealtimeDenied | Kind::DeviceChanged
            ) {
                ended.ended.store(true, Ordering::Release);
            }
        };
        let running = match &self.backend {
            Backend::Cpal {
                device,
                config,
                format,
            } => Running::Cpal {
                _stream: record(device, *config, *format, recorder, on_error)?,
            },
            Backend::Fake(device) => Running::Fake {
                _stream: device.start(recorder, on_error)?,
            },
        };
        Ok(InputStream {
            _running: running,
            samples,
            shared,
            channels: self.channels,
            sample_rate: self.sample_rate,
        })
    }
}

/// Starts a cpal stream that gives its samples to `recorder`, whatever format they have.
fn record(
    device: &cpal::Device,
    config: StreamConfig,
    format: SampleFormat,
    recorder: Recorder,
    mut on_error: impl FnMut(cpal::ErrorKind) + Send + 'static,
) -> Result<cpal::Stream, Error> {
    fn taker<T: SizedSample>(
        mut recorder: Recorder,
    ) -> impl FnMut(&[T], &cpal::InputCallbackInfo) + Send + 'static
    where
        f32: FromSample<T>,
    {
        move |data, _| {
            // Counted in tests (alloc.rs).
            crate::set_audio_thread(true);
            recorder.take(data);
            crate::set_audio_thread(false);
        }
    }
    let on_error = move |e: cpal::Error| on_error(e.kind());
    macro_rules! stream {
        ($sample:ty) => {
            device.build_input_stream(config, taker::<$sample>(recorder), on_error, None)?
        };
    }
    let stream = match format {
        SampleFormat::F32 => stream!(f32),
        SampleFormat::I16 => stream!(i16),
        SampleFormat::I24 => stream!(cpal::I24),
        SampleFormat::I32 => stream!(i32),
        SampleFormat::U8 => stream!(u8),
        other => return Err(Error::NoFormat(format!("{other:?}"))),
    };
    stream.play()?;
    Ok(stream)
}

/// The device's side of the queue, on its thread.
pub(crate) struct Recorder {
    queue: rtrb::Producer<f32>,
    channels: usize,
    shared: Arc<Shared>,
}

impl Recorder {
    /// Takes `data` (interleaved), whole frames only: what finds no room is lost. Doesn't
    /// allocate or wait.
    pub(crate) fn take<T: SizedSample>(&mut self, data: &[T])
    where
        f32: FromSample<T>,
    {
        let frames = data.len() / self.channels;
        let room = self.queue.slots() / self.channels;
        let taken = frames.min(room);
        for &sample in &data[..taken * self.channels] {
            // There is room: only this side fills the queue.
            let _ = self.queue.push(f32::from_sample_(sample));
        }
        if taken < frames {
            let lost = (frames - taken) as u64;
            self.shared.lost.fetch_add(lost, Ordering::Relaxed);
        }
    }
}

impl InputStream {
    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Appends what was recorded since the last call to `out`: interleaved, whole frames.
    /// Doesn't wait. Returns the number of frames.
    pub fn read(&mut self, out: &mut Vec<f32>) -> usize {
        let channels = usize::from(self.channels);
        let frames = self.samples.slots() / channels;
        for _ in 0..frames * channels {
            out.extend(self.samples.pop());
        }
        frames
    }

    /// Frames lost so far because they weren't read in time.
    pub fn lost(&self) -> u64 {
        self.shared.lost.load(Ordering::Relaxed)
    }

    /// Whether the device stopped by itself: it was unplugged.
    pub fn ended(&self) -> bool {
        self.shared.ended.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorder(frames: usize, channels: usize) -> (Recorder, rtrb::Consumer<f32>) {
        let (queue, samples) = rtrb::RingBuffer::new(frames * channels);
        let shared = Arc::default();
        (
            Recorder {
                queue,
                channels,
                shared,
            },
            samples,
        )
    }

    #[test]
    fn the_callback_takes_whole_frames_and_counts_what_is_lost() {
        let (mut recorder, mut samples) = recorder(3, 2);
        recorder.take(&[0.1_f32, 0.2, 0.3, 0.4]);
        recorder.take(&[i16::MIN, 0, 16_384, 0, 0, 0]);
        assert_eq!(recorder.shared.lost.load(Ordering::Relaxed), 2);
        let taken: Vec<f32> = std::iter::from_fn(|| samples.pop().ok()).collect();
        assert_eq!(taken, [0.1, 0.2, 0.3, 0.4, -1.0, 0.0]);
    }

    #[test]
    fn why_an_input_gives_no_sound() {
        let device = |kind| InputProblem::from(&Error::Device(cpal::Error::new(kind)));
        assert_eq!(
            device(cpal::ErrorKind::PermissionDenied),
            InputProblem::Denied
        );
        assert_eq!(device(cpal::ErrorKind::DeviceBusy), InputProblem::Busy);
        assert_eq!(
            device(cpal::ErrorKind::DeviceNotAvailable),
            InputProblem::Missing
        );
        assert_eq!(
            device(cpal::ErrorKind::UnsupportedConfig),
            InputProblem::Other
        );
        assert_eq!(
            InputProblem::from(&Error::NoDevice(String::new())),
            InputProblem::Missing
        );
    }
}
