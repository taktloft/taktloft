// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! WASAPI's exclusive mode (Windows): the device plays for Taktloft alone, past Windows'
//! mixer, with a buffer as short as the driver takes. cpal only opens shared streams, so this
//! goes through the `wasapi` crate's safe wrappers.
//!
//! Every COM object lives on the thread that made it: opening asks the device for a format on
//! a thread of its own, and a stream's thread makes, runs and drops everything it uses.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::ErrorKind;
use wasapi::{
    AudioClient, AudioRenderClient, Device, DeviceEnumerator, Direction, Handle, SampleType,
    StreamMode, WasapiError, WaveFormat, calculate_period_100ns, initialize_mta,
};

use crate::Error;
use crate::output::Render;

pub(crate) const CHANNELS: u16 = 2;

/// The buffer when none is asked for, in 100 ns: 10 ms, what shared streams have.
const DEFAULT_PERIOD: i64 = 100_000;

/// Intel's High Definition Audio takes only buffers of a multiple of this many bytes.
const ALIGN_BYTES: u32 = 128;

/// How long the device may take to ask for its next buffer before it counts as gone.
const EVENT_TIMEOUT_MS: u32 = 2000;

/// `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED`: ask for the size the device gives instead.
const NOT_ALIGNED: i32 = 0x8889_0019_u32 as i32;

/// How samples go to the device, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Samples {
    Float32,
    /// 24 bits in the upper part of 32, and plain 32 bits: written the same way.
    Int24In32,
    Int32,
    Int24,
    Int16,
}

impl Samples {
    const ALL: [Samples; 5] = [
        Samples::Float32,
        Samples::Int32,
        Samples::Int24In32,
        Samples::Int24,
        Samples::Int16,
    ];

    fn format(self, sample_rate: u32) -> WaveFormat {
        let (store, valid, kind) = match self {
            Samples::Float32 => (32, 32, SampleType::Float),
            Samples::Int32 => (32, 32, SampleType::Int),
            Samples::Int24In32 => (32, 24, SampleType::Int),
            Samples::Int24 => (24, 24, SampleType::Int),
            Samples::Int16 => (16, 16, SampleType::Int),
        };
        WaveFormat::new(
            store,
            valid,
            kind,
            sample_rate as usize,
            usize::from(CHANNELS),
            None,
        )
    }

    fn bytes(self) -> usize {
        crate::pcm::bytes(self.encoding())
    }

    fn encoding(self) -> crate::pcm::Encoding {
        use crate::pcm::Encoding;
        match self {
            Samples::Float32 => Encoding::Float32,
            Samples::Int32 | Samples::Int24In32 => Encoding::Int32,
            Samples::Int24 => Encoding::Int24,
            Samples::Int16 => Encoding::Int16,
        }
    }
}

/// A device that takes a format exclusively.
pub(crate) struct ExclusiveOutput {
    id: String,
    sample_rate: u32,
    samples: Samples,
    frames: Option<u32>,
}

/// What `f` returns on a new thread with COM.
fn with_com<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    std::thread::spawn(move || {
        initialize_mta().ok().map_err(WasapiError::from)?;
        f()
    })
    .join()
    .unwrap_or_else(|_| Err(cpal::Error::new(ErrorKind::BackendError).into()))
}

fn device(id: &str) -> Result<Device, Error> {
    Ok(DeviceEnumerator::new()?.get_device(id)?)
}

impl ExclusiveOutput {
    /// Asks the device `id` for a format it takes exclusively: at `sample_rate`, else at the
    /// rate set in Windows, else 48 and 44.1 kHz.
    pub(crate) fn open(
        id: String,
        sample_rate: Option<u32>,
        frames: Option<u32>,
    ) -> Result<ExclusiveOutput, Error> {
        with_com(move || {
            let device = device(&id)?;
            let client = device.get_iaudioclient()?;
            let rates = match sample_rate {
                Some(rate) => vec![rate],
                None => {
                    let set = device.get_device_format().map(|f| f.get_samplespersec());
                    set.into_iter().chain([48_000, 44_100]).collect()
                }
            };
            for rate in rates {
                for samples in Samples::ALL {
                    let format = samples.format(rate);
                    if client.is_supported_exclusive_with_quirks(&format).is_ok() {
                        return Ok(ExclusiveOutput {
                            id,
                            sample_rate: rate,
                            samples,
                            frames,
                        });
                    }
                }
            }
            Err(Error::NoFormat("none exclusively".to_string()))
        })
    }

    pub(crate) fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub(crate) fn format_name(&self) -> String {
        format!("{:?}", self.samples)
    }

    /// Starts the stream's thread and waits until the device has taken it.
    pub(crate) fn start(
        &self,
        render: impl Render,
        on_error: impl FnMut(ErrorKind) + Send + 'static,
    ) -> Result<ExclusiveStream, Error> {
        let stop = Arc::new(AtomicBool::new(false));
        let (ready, started) = sync_channel(1);
        let (id, rate, samples, frames) =
            (self.id.clone(), self.sample_rate, self.samples, self.frames);
        let stopped = stop.clone();
        let thread = std::thread::Builder::new()
            .name("exclusive audio".to_string())
            .spawn(move || {
                run(
                    &id, rate, samples, frames, render, on_error, &stopped, &ready,
                );
            })
            .map_err(|e| cpal::Error::with_message(ErrorKind::ResourceExhausted, e.to_string()))?;
        let stream = ExclusiveStream {
            stop,
            thread: Some(thread),
        };
        match started.recv() {
            Ok(Ok(())) => Ok(stream),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(cpal::Error::new(ErrorKind::BackendError).into()),
        }
    }
}

/// A running exclusive stream; ends when dropped.
pub(crate) struct ExclusiveStream {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for ExclusiveStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// An initialised stream, ready for its first buffer.
struct Opened {
    client: AudioClient,
    render: AudioRenderClient,
    event: Handle,
    frames: usize,
}

fn open(id: &str, rate: u32, samples: Samples, frames: Option<u32>) -> Result<Opened, Error> {
    initialize_mta().ok().map_err(WasapiError::from)?;
    let device = device(id)?;
    let mut client = device.get_iaudioclient()?;
    let format = client.is_supported_exclusive_with_quirks(&samples.format(rate))?;
    let wanted = frames.map_or(DEFAULT_PERIOD, |f| {
        calculate_period_100ns(i64::from(f), i64::from(rate))
    });
    let period = client.calculate_aligned_period_near(wanted, Some(ALIGN_BYTES), &format)?;
    let mode = |period_hns| StreamMode::EventsExclusive { period_hns };
    match client.initialize_client(&format, Direction::Render, mode(period), None) {
        Err(WasapiError::Windows(e)) if e.code().0 == NOT_ALIGNED => {
            let aligned =
                calculate_period_100ns(i64::from(client.get_buffer_size()?), i64::from(rate));
            client = device.get_iaudioclient()?;
            client.initialize_client(&format, Direction::Render, mode(aligned), None)?;
        }
        other => other?,
    }
    let event = client.set_get_eventhandle()?;
    let render = client.get_audiorenderclient()?;
    let frames = client.get_buffer_size()? as usize;
    Ok(Opened {
        client,
        render,
        event,
        frames,
    })
}

/// The stream's thread: a buffer whenever the device asks for one, without allocating.
#[allow(clippy::too_many_arguments)]
fn run(
    id: &str,
    rate: u32,
    samples: Samples,
    frames: Option<u32>,
    mut render: impl Render,
    mut on_error: impl FnMut(ErrorKind),
    stop: &AtomicBool,
    ready: &SyncSender<Result<(), Error>>,
) {
    let stream = match open(id, rate, samples, frames) {
        Ok(stream) => stream,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    let mut mix = vec![0.0_f32; stream.frames * usize::from(CHANNELS)];
    let mut bytes = vec![0_u8; mix.len() * samples.bytes()];
    // Silence until the first event, as Microsoft's example does.
    let begun = stream
        .render
        .write_to_device(&bytes, None)
        .and_then(|()| stream.client.start_stream());
    if let Err(error) = begun {
        let _ = ready.send(Err(error.into()));
        return;
    }
    let _ = ready.send(Ok(()));
    let priority = crate::realtime::promote_current_thread();
    if priority.is_none() {
        on_error(ErrorKind::RealtimeDenied);
    }
    // A buffer is heard when the one before it has ended.
    let latency = Duration::from_secs_f64(stream.frames as f64 / f64::from(rate));
    while !stop.load(Ordering::Acquire) {
        let asked = stream.event.wait_for_event(EVENT_TIMEOUT_MS);
        if asked.is_err() {
            on_error(ErrorKind::DeviceNotAvailable);
            break;
        }
        render.render(&mut mix, latency);
        crate::pcm::encode(&mix, samples.encoding(), &mut bytes);
        if stream.render.write_to_device(&bytes, None).is_err() {
            on_error(ErrorKind::StreamInvalidated);
            break;
        }
    }
    let _ = stream.client.stop_stream();
}
