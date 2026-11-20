// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A CLAP effect for tests: "Taktloft Test Gain" halves the level (−6 dB). The browser tests
//! (`ui/scripts/inserts.mjs`, `mixer.mjs`) and the player's tests need a plugin to insert,
//! and no plugin may be assumed on a test machine. Build it with
//! `cargo build -p testplugin`, then copy `target/debug/libtestplugin.so` to a folder named
//! in `CLAP_PATH` as `Taktloft Test Gain.clap`.

use clack_plugin::prelude::*;

pub struct TestGain;

/// The factor the plugin applies.
pub const GAIN: f32 = 0.5;

impl Plugin for TestGain {
    type AudioProcessor<'a> = Processor;
    type Shared<'a> = ();
    type MainThread<'a> = ();
}

impl DefaultPluginFactory for TestGain {
    fn get_descriptor() -> PluginDescriptor {
        use clack_plugin::plugin::features::{AUDIO_EFFECT, STEREO, UTILITY};
        PluginDescriptor::new("de.strassan.taktloft.test-gain", "Taktloft Test Gain")
            .with_vendor("Taktloft tests")
            .with_features([AUDIO_EFFECT, UTILITY, STEREO])
    }

    fn new_shared(_host: HostSharedHandle<'_>) -> Result<Self::Shared<'_>, PluginError> {
        Ok(())
    }

    fn new_main_thread<'a>(
        _host: HostMainThreadHandle<'a>,
        _shared: &'a Self::Shared<'a>,
    ) -> Result<Self::MainThread<'a>, PluginError> {
        Ok(())
    }
}

pub struct Processor;

impl<'a> PluginAudioProcessor<'a, (), ()> for Processor {
    fn activate(
        _host: HostAudioProcessorHandle<'a>,
        _main_thread: &(),
        _shared: &'a (),
        _audio_config: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        Ok(Processor)
    }

    fn process(
        &mut self,
        _process: Process,
        mut audio: Audio,
        _events: Events,
    ) -> Result<ProcessStatus, PluginError> {
        for mut port in &mut audio {
            let Some(channels) = port.channels()?.into_f32() else {
                continue;
            };
            for pair in channels {
                match pair {
                    ChannelPair::InputOnly(_) => {}
                    ChannelPair::OutputOnly(out) => out.fill(0.0),
                    ChannelPair::InputOutput(input, output) => {
                        for (i, o) in input.iter().zip(output) {
                            *o = i * GAIN;
                        }
                    }
                    ChannelPair::InPlace(buffer) => {
                        for sample in buffer {
                            *sample *= GAIN;
                        }
                    }
                }
            }
        }
        Ok(ProcessStatus::Continue)
    }
}

clack_export_entry!(SinglePluginEntry<TestGain>);
