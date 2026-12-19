// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stereo pure delay for the host null test. The original gain fixture is unchanged.
use clack_extensions::latency::{PluginLatency, PluginLatencyImpl};
use clack_plugin::prelude::*;

struct Delay;
struct Main;
const FRAMES: usize = 137;
impl PluginMainThread<'_, ()> for Main {}
impl PluginLatencyImpl for Main {
    fn get(&self) -> u32 {
        FRAMES as u32
    }
}
impl Plugin for Delay {
    type AudioProcessor<'a> = Line;
    type Shared<'a> = ();
    type MainThread<'a> = Main;
    fn declare_extensions(builder: &mut PluginExtensions<Self>, _: Option<&()>) {
        builder.register::<PluginLatency>();
    }
}
impl DefaultPluginFactory for Delay {
    fn get_descriptor() -> PluginDescriptor {
        if std::env::var("TAKTLOFT_FIXTURE").as_deref() == Ok("scan") {
            std::process::exit(42);
        }
        PluginDescriptor::new("de.taktloft.test-delay", "Taktloft Test Delay").with_features([
            clack_plugin::plugin::features::AUDIO_EFFECT,
            clack_plugin::plugin::features::STEREO,
        ])
    }
    fn new_shared(_: HostSharedHandle<'_>) -> Result<(), PluginError> {
        Ok(())
    }
    fn new_main_thread<'a>(_: HostMainThreadHandle<'a>, _: &'a ()) -> Result<Main, PluginError> {
        Ok(Main)
    }
}
struct Line {
    history: [[f32; FRAMES]; 2],
    pos: usize,
    failure: String,
}
impl<'a> PluginAudioProcessor<'a, (), Main> for Line {
    fn activate(
        _: HostAudioProcessorHandle<'a>,
        _: &Main,
        _: &'a (),
        _: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        let failure = std::env::var("TAKTLOFT_FIXTURE").unwrap_or_default();
        if failure == "load" {
            std::process::exit(42);
        }
        if failure == "hang" {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
        Ok(Self {
            failure,
            history: [[0.; FRAMES]; 2],
            pos: 0,
        })
    }
    fn process(
        &mut self,
        process: Process,
        mut audio: Audio,
        _: Events,
    ) -> Result<ProcessStatus, PluginError> {
        if self.failure == "clock" {
            let valid = process.transport.is_some_and(|t| {
                t.tempo == 93.
                    && t.time_signature_numerator == 6
                    && t.time_signature_denominator == 8
                    && t.bar_number == 1
                    && t.song_pos_beats == 3.5.into()
                    && t.loop_end_beats == 6.0.into()
                    && t.bar_start == 3.0.into()
                    && t.flags
                        .contains(clack_plugin::events::event_types::TransportFlags::IS_PLAYING)
            });
            if !valid {
                std::process::exit(43);
            }
        }
        if self.failure == "process" {
            std::process::exit(42);
        }
        let mut next = self.pos;
        for mut port in &mut audio {
            let Some(channels) = port.channels()?.into_f32() else {
                continue;
            };
            for (pair, h) in channels.into_iter().zip(&mut self.history) {
                let mut pos = self.pos;
                let mut delay = |v: f32| {
                    let y = std::mem::replace(&mut h[pos], v);
                    pos = (pos + 1) % FRAMES;
                    y
                };
                match pair {
                    ChannelPair::InputOutput(src, dst) => {
                        for (a, b) in src.iter().zip(dst) {
                            *b = delay(*a);
                        }
                    }
                    ChannelPair::InPlace(buf) => {
                        for v in buf {
                            *v = delay(*v);
                        }
                    }
                    ChannelPair::OutputOnly(buf) => buf.fill(0.),
                    ChannelPair::InputOnly(_) => {}
                }
                next = pos;
            }
        }
        self.pos = next;
        Ok(ProcessStatus::Continue)
    }
}
clack_export_entry!(SinglePluginEntry<Delay>);
