// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The output device: choosing one ([`OutputRequest`]), opening it ([`Output`]) and what to
//! try when it isn't there or refuses ([`OutputRequest::attempts`]).
//!
//! Three backends sit behind the same interface: cpal (every system), WASAPI's exclusive mode
//! (`exclusive.rs`, Windows; cpal only opens shared streams) and devices without a sound card
//! for tests ([`FakeOutputs`]). Each runs the same callback ([`Render`]) on its own thread.

use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

use crate::Error;
use crate::fake::{FakeOutput, FakeOutputs, FakeStream};

/// What the caller wants; everything left `None` uses the system default.
#[derive(Clone, Debug, Default)]
pub struct OutputRequest {
    /// cpal host name, case-insensitive: "ALSA", "JACK", "WASAPI", "ASIO", …
    pub host: Option<String>,
    /// The device by its lasting ID ([`DeviceInfo::id`]). One with exactly the name in
    /// `device` will do too: a device in another socket has another ID.
    pub id: Option<String>,
    /// Without `id`: part of the device name, case-insensitive.
    pub device: Option<String>,
    pub sample_rate: Option<u32>,
    /// Requested buffer size in frames. Drivers may ignore it (WASAPI shared mode does).
    pub buffer_frames: Option<u32>,
    /// The device for this program alone (WASAPI exclusive mode); only Windows has it.
    pub exclusive: bool,
    /// Devices without a sound card instead of the system's.
    pub fake: Option<FakeOutputs>,
}

/// Why the output isn't the one that was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    /// The device doesn't take the buffer size: its own is used.
    Buffer,
    /// The device can't be had exclusively: it is shared.
    Exclusive,
    /// The device isn't there or can't be opened: the system's default plays.
    Device,
}

impl OutputRequest {
    /// The request itself, then what comes closest when it can't be had, down to the
    /// system's default output.
    pub fn attempts(&self) -> Vec<(OutputRequest, Option<Fallback>)> {
        let mut attempts = vec![(self.clone(), None)];
        let mut last = self.clone();
        if self.exclusive {
            last.exclusive = false;
            attempts.push((last.clone(), Some(Fallback::Exclusive)));
        }
        if self.buffer_frames.is_some() {
            last.buffer_frames = None;
            let why = if self.exclusive {
                Fallback::Exclusive
            } else {
                Fallback::Buffer
            };
            attempts.push((last.clone(), Some(why)));
        }
        if self.id.is_some() {
            last.id = None;
            last.device = None;
            if self.buffer_frames.is_some() {
                let buffer_frames = self.buffer_frames;
                attempts.push((
                    OutputRequest {
                        buffer_frames,
                        ..last.clone()
                    },
                    Some(Fallback::Device),
                ));
            }
            attempts.push((last, Some(Fallback::Device)));
        }
        attempts
    }
}

/// An opened (not yet running) output device and the format we will use.
pub struct Output {
    backend: Backend,
    host_name: String,
    device_name: String,
    channels: u16,
    sample_rate: u32,
    buffer_frames: Option<u32>,
    format: String,
    buffer_range: String,
}

enum Backend {
    Cpal {
        device: Box<cpal::Device>,
        config: StreamConfig,
        format: SampleFormat,
    },
    #[cfg(windows)]
    Exclusive(crate::exclusive::ExclusiveOutput),
    Fake(FakeOutput),
}

/// A running stream; it stops when this is dropped, and its callback is dropped with it.
pub(crate) enum Stream {
    Cpal {
        _stream: cpal::Stream,
    },
    #[cfg(windows)]
    Exclusive {
        _stream: crate::exclusive::ExclusiveStream,
    },
    Fake {
        _stream: FakeStream,
    },
}

/// What fills the device's buffers, on the device's thread.
pub(crate) trait Render: Send + 'static {
    /// Fills `data` (interleaved); its first frame is heard `latency` from now.
    fn render<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T], latency: Duration);
}

/// A device as listed by [`list_devices`].
#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub host: String,
    /// What names the device lastingly, for [`OutputRequest::id`]; empty if it has none.
    pub id: String,
    pub name: String,
    pub is_default: bool,
    /// The default output format, e.g. "2 ch, 48000 Hz, F32, buffer 16–262144".
    pub default_format: String,
}

fn find_host(name: Option<&str>) -> Result<cpal::Host, Error> {
    let Some(name) = name else {
        return Ok(cpal::default_host());
    };
    let available = cpal::available_hosts();
    let id = available
        .iter()
        .find(|id| id.name().eq_ignore_ascii_case(name))
        .ok_or_else(|| {
            let names: Vec<&str> = available.iter().map(|id| id.name()).collect();
            Error::UnknownHost(name.to_string(), names.join(", "))
        })?;
    Ok(cpal::host_from_id(*id)?)
}

pub(crate) fn device_name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "(unnamed)".to_string())
}

pub(crate) fn device_id(device: &cpal::Device) -> String {
    device
        .id()
        .map(|id| id.id().to_string())
        .unwrap_or_default()
}

fn describe(config: &cpal::SupportedStreamConfig) -> String {
    let buffer = match config.buffer_size() {
        cpal::SupportedBufferSize::Range { min, max } => format!("buffer {min}–{max}"),
        cpal::SupportedBufferSize::Unknown => "buffer size unknown".to_string(),
    };
    format!(
        "{} ch, {} Hz, {:?}, {buffer}",
        config.channels(),
        config.sample_rate(),
        config.sample_format()
    )
}

/// Lists the output devices of every available host.
pub fn list_devices() -> Vec<DeviceInfo> {
    let mut list = Vec::new();
    for id in cpal::available_hosts() {
        let Ok(host) = cpal::host_from_id(id) else {
            continue;
        };
        let default_name = host.default_output_device().map(|d| device_name(&d));
        let Ok(devices) = host.output_devices() else {
            continue;
        };
        for device in devices {
            let name = device_name(&device);
            let default_format = device
                .default_output_config()
                .map(|c| describe(&c))
                .unwrap_or_else(|e| format!("({e})"));
            list.push(DeviceInfo {
                host: id.name().to_string(),
                id: device_id(&device),
                is_default: default_name.as_deref() == Some(name.as_str()),
                name,
                default_format,
            });
        }
    }
    list
}

/// The output devices of the default host for the user to choose from, without opening any
/// (`default_format` stays empty): opening takes time and can disturb what plays on them.
pub fn device_choices(fake: Option<&FakeOutputs>) -> Vec<DeviceInfo> {
    if let Some(fake) = fake {
        return fake.list();
    }
    let host = cpal::default_host();
    let default = host.default_output_device().map(|d| device_id(&d));
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };
    devices
        .map(|device| {
            let id = device_id(&device);
            DeviceInfo {
                host: host.id().name().to_string(),
                is_default: default.as_deref() == Some(id.as_str()),
                name: device_name(&device),
                id,
                default_format: String::new(),
            }
        })
        .filter(|d| !d.id.is_empty() && (d.host != "ALSA" || alsa_choice(&d.id)))
        .collect()
}

/// Whether an ALSA device is one to choose. ALSA lists every plugin as a device too: rate
/// converters, single speaker pairs of a surround card, and `default`, which is the system's
/// default anyway.
pub(crate) fn alsa_choice(id: &str) -> bool {
    let plugin = id.split(':').next().unwrap_or(id);
    ![
        "default",
        "null",
        "dmix",
        "dsnoop",
        "front",
        "iec958",
        "jack",
        "lavrate",
        "oss",
        "samplerate",
        "speex",
        "speexrate",
        "upmix",
        "usbstream",
        "vdownmix",
    ]
    .contains(&plugin)
        && !plugin.starts_with("surround")
}

/// ALSA's buffer when none is requested: PipeWire's default quantum. Behind PipeWire's ALSA
/// bridge, cpal's default gave a 512-frame stream under a 1024-frame quantum, which xruns
/// constantly (#321); 1024 frames is 21 ms at 48 kHz.
const ALSA_DEFAULT_BUFFER: u32 = 1024;

/// The buffer size to ask for when the caller doesn't say: ALSA's default, within what the
/// device allows; elsewhere the driver's own.
fn default_buffer(host: &cpal::Host, config: &cpal::SupportedStreamConfig) -> Option<u32> {
    if !host.id().name().eq_ignore_ascii_case("ALSA") {
        return None;
    }
    Some(match config.buffer_size() {
        cpal::SupportedBufferSize::Range { min, max } => ALSA_DEFAULT_BUFFER.clamp(*min, *max),
        cpal::SupportedBufferSize::Unknown => ALSA_DEFAULT_BUFFER,
    })
}

/// The device asked for by `id` and `name` among `devices` (each with its ID and name): the one
/// with the ID, else one with exactly the name; without an ID, one whose name contains it.
pub(crate) fn choose<D>(
    id: Option<&str>,
    name: Option<&str>,
    devices: impl IntoIterator<Item = (String, String, D)>,
) -> Result<D, Error> {
    let name = name.unwrap_or_default();
    let Some(id) = id else {
        let wanted = name.to_lowercase();
        return devices
            .into_iter()
            .find(|(_, n, _)| n.to_lowercase().contains(&wanted))
            .map(|(_, _, device)| device)
            .ok_or_else(|| Error::NoDevice(name.to_string()));
    };
    let mut same_name = None;
    for (device_id, device_name, device) in devices {
        if device_id == id {
            return Ok(device);
        }
        if device_name == name && same_name.is_none() {
            same_name = Some(device);
        }
    }
    same_name.ok_or_else(|| Error::NoDevice(if name.is_empty() { id } else { name }.to_string()))
}

impl Output {
    pub fn open(request: &OutputRequest) -> Result<Output, Error> {
        if let Some(fake) = &request.fake {
            let output = fake.open(request)?;
            return Ok(Output {
                host_name: "Test".to_string(),
                device_name: output.name.clone(),
                channels: 2,
                sample_rate: output.sample_rate,
                buffer_frames: request.buffer_frames,
                format: "F32".to_string(),
                buffer_range: "any".to_string(),
                backend: Backend::Fake(output),
            });
        }
        let host = find_host(request.host.as_deref())?;
        let device = if request.id.is_none() && request.device.is_none() {
            host.default_output_device()
                .ok_or_else(|| Error::NoDevice("(default)".to_string()))?
        } else {
            let devices = host.output_devices()?;
            choose(
                request.id.as_deref(),
                request.device.as_deref(),
                devices.map(|d| (device_id(&d), device_name(&d), d)),
            )?
        };
        if request.exclusive {
            return Output::exclusive(&device, request);
        }
        let default = device.default_output_config()?;
        let format = default.sample_format();
        if !matches!(
            format,
            SampleFormat::F32 | SampleFormat::I16 | SampleFormat::I32
        ) {
            return Err(Error::NoFormat(format!("{format:?}")));
        }
        let buffer_range = match default.buffer_size() {
            cpal::SupportedBufferSize::Range { min, max } => format!("{min}–{max}"),
            cpal::SupportedBufferSize::Unknown => "unknown".to_string(),
        };
        let mut config = default.config();
        if let Some(rate) = request.sample_rate {
            config.sample_rate = rate;
        }
        let buffer_frames = request.buffer_frames.or(default_buffer(&host, &default));
        if let Some(frames) = buffer_frames {
            config.buffer_size = cpal::BufferSize::Fixed(frames);
        }
        Ok(Output {
            host_name: host.id().name().to_string(),
            device_name: device_name(&device),
            channels: config.channels,
            sample_rate: config.sample_rate,
            buffer_frames,
            format: format!("{format:?}"),
            buffer_range,
            backend: Backend::Cpal {
                device: Box::new(device),
                config,
                format,
            },
        })
    }

    #[cfg(windows)]
    fn exclusive(device: &cpal::Device, request: &OutputRequest) -> Result<Output, Error> {
        let output = crate::exclusive::ExclusiveOutput::open(
            device_id(device),
            request.sample_rate,
            request.buffer_frames,
        )?;
        Ok(Output {
            host_name: "WASAPI exclusive".to_string(),
            device_name: device_name(device),
            channels: crate::exclusive::CHANNELS,
            sample_rate: output.sample_rate(),
            buffer_frames: request.buffer_frames,
            format: output.format_name(),
            buffer_range: "unknown".to_string(),
            backend: Backend::Exclusive(output),
        })
    }

    #[cfg(not(windows))]
    fn exclusive(_: &cpal::Device, _: &OutputRequest) -> Result<Output, Error> {
        Err(Error::NoFormat(
            "only Windows has an exclusive mode".to_string(),
        ))
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    /// One line for logs, e.g. "ALSA: default, 2 ch, 48000 Hz, F32, buffer 128 (16–262144)".
    pub fn description(&self) -> String {
        let buffer = match self.buffer_frames {
            Some(n) => format!("{n} requested"),
            None => "default".to_string(),
        };
        format!(
            "{}: {}, {} ch, {} Hz, {}, buffer {buffer} (device allows {})",
            self.host_name,
            self.device_name,
            self.channels,
            self.sample_rate,
            self.format,
            self.buffer_range
        )
    }

    /// Runs `render` on the device; `on_error` is told what the driver reports.
    pub(crate) fn start(
        &self,
        render: impl Render,
        mut on_error: impl FnMut(cpal::ErrorKind) + Send + 'static,
    ) -> Result<Stream, Error> {
        match &self.backend {
            Backend::Cpal {
                device,
                config,
                format,
            } => {
                let on_error = move |e: cpal::Error| on_error(e.kind());
                let stream = match format {
                    SampleFormat::F32 => device.build_output_stream(
                        *config,
                        filler::<f32>(render),
                        on_error,
                        None,
                    )?,
                    SampleFormat::I16 => device.build_output_stream(
                        *config,
                        filler::<i16>(render),
                        on_error,
                        None,
                    )?,
                    SampleFormat::I32 => device.build_output_stream(
                        *config,
                        filler::<i32>(render),
                        on_error,
                        None,
                    )?,
                    other => return Err(Error::NoFormat(format!("{other:?}"))),
                };
                stream.play()?;
                Ok(Stream::Cpal { _stream: stream })
            }
            #[cfg(windows)]
            Backend::Exclusive(output) => Ok(Stream::Exclusive {
                _stream: output.start(render, on_error)?,
            }),
            Backend::Fake(output) => Ok(Stream::Fake {
                _stream: output.start(render, on_error)?,
            }),
        }
    }
}

/// cpal's callback around `render`.
fn filler<T: SizedSample + FromSample<f32>>(
    mut render: impl Render,
) -> impl FnMut(&mut [T], &cpal::OutputCallbackInfo) + Send + 'static {
    move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
        let stamp = info.timestamp();
        // Zero when the driver gives no playback time.
        render.render(data, stamp.playback.duration_since(stamp.callback));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(id: &str, device: &str) -> OutputRequest {
        OutputRequest {
            id: (!id.is_empty()).then(|| id.to_string()),
            device: (!device.is_empty()).then(|| device.to_string()),
            ..OutputRequest::default()
        }
    }

    #[test]
    fn a_device_is_found_by_its_id_then_by_its_name() {
        let devices = || {
            [("a", "Speakers"), ("b", "Headphones"), ("c", "Speakers")]
                .map(|(id, name)| (id.to_string(), name.to_string(), id))
        };
        let some = |text: &'static str| (!text.is_empty()).then_some(text);
        let found = |id, name| choose(some(id), some(name), devices()).ok();
        assert_eq!(found("c", "Speakers"), Some("c"));
        assert_eq!(found("c", "Renamed"), Some("c"));
        assert_eq!(found("gone", "Speakers"), Some("a"));
        assert_eq!(found("gone", "Speaker"), None);
        assert_eq!(found("gone", ""), None);
        assert_eq!(found("", "phone"), Some("b"));
        assert_eq!(found("", "piano"), None);
        let error = choose(Some("gone"), Some("Piano"), devices()).unwrap_err();
        assert!(matches!(error, Error::NoDevice(name) if name == "Piano"));
    }

    #[test]
    fn the_attempts_give_up_one_wish_at_a_time() {
        let summary = |r: OutputRequest| -> Vec<_> {
            r.attempts()
                .into_iter()
                .map(|(r, why)| (r.id.is_some(), r.exclusive, r.buffer_frames, why))
                .collect()
        };
        assert_eq!(
            summary(OutputRequest::default()),
            [(false, false, None, None)]
        );
        let buffer = OutputRequest {
            buffer_frames: Some(64),
            ..OutputRequest::default()
        };
        assert_eq!(
            summary(buffer),
            [
                (false, false, Some(64), None),
                (false, false, None, Some(Fallback::Buffer))
            ]
        );
        let all = OutputRequest {
            buffer_frames: Some(64),
            exclusive: true,
            ..request("a", "A")
        };
        assert_eq!(
            summary(all),
            [
                (true, true, Some(64), None),
                (true, false, Some(64), Some(Fallback::Exclusive)),
                (true, false, None, Some(Fallback::Exclusive)),
                (false, false, Some(64), Some(Fallback::Device)),
                (false, false, None, Some(Fallback::Device)),
            ]
        );
    }

    #[test]
    fn alsas_plugins_are_no_devices_to_choose() {
        for id in [
            "default",
            "null",
            "surround51:CARD=PCH,DEV=0",
            "front:CARD=PCH,DEV=0",
        ] {
            assert!(!alsa_choice(id), "{id}");
        }
        for id in [
            "pipewire",
            "hw:CARD=PCH,DEV=0",
            "sysdefault:CARD=USB",
            "hdmi:CARD=HDMI,DEV=0",
        ] {
            assert!(alsa_choice(id), "{id}");
        }
    }
}
