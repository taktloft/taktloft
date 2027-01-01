// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A CLAP effect for tests: "Taktloft Test Gain" halves the level (−6 dB). The browser tests
//! (`ui/scripts/inserts.mjs`, `mixer.mjs`) and the player's tests need a plugin to insert,
//! and no plugin may be assumed on a test machine. Build it with
//! `cargo build -p testplugin`, then copy `target/debug/libtestplugin.so` to a folder named
//! in `CLAP_PATH` as `Taktloft Test Gain.clap`. The same file has an instrument with separate
//! outputs, "Taktloft Test Scenes" (`synth.rs`), and an effect and an instrument whose window
//! turns their knobs by itself, "Taktloft Test Knobs" and "Taktloft Test Knob Synth" (`knobs.rs`).

use std::ffi::CStr;

use clack_plugin::entry::prelude::*;
use clack_plugin::prelude::*;

mod knobs;
mod synth;

pub struct TestGain;

/// The factor the plugin applies.
pub const GAIN: f32 = 0.5;

impl Plugin for TestGain {
    type AudioProcessor<'a> = Processor;
    type Shared<'a> = ();
    type MainThread<'a> = ();
}

fn gain_descriptor() -> PluginDescriptor {
    use clack_plugin::plugin::features::{AUDIO_EFFECT, STEREO, UTILITY};
    PluginDescriptor::new("de.strassan.taktloft.test-gain", "Taktloft Test Gain")
        .with_vendor("Taktloft tests")
        .with_features([AUDIO_EFFECT, UTILITY, STEREO])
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

/// The plugins of the file.
struct Factory([PluginDescriptor; 4]);

impl PluginFactoryImpl for Factory {
    fn plugin_count(&self) -> u32 {
        self.0.len() as u32
    }

    fn plugin_descriptor(&self, index: u32) -> Option<&PluginDescriptor> {
        self.0.get(index as usize)
    }

    fn create_plugin<'a>(&'a self, host: HostInfo<'a>, id: &CStr) -> Option<PluginInstance<'a>> {
        let [gain, scenes, effect, synth] = &self.0;
        if Some(id) == gain.id() {
            Some(PluginInstance::new::<TestGain>(
                host,
                gain,
                |_| Ok(()),
                |_, _| Ok(()),
            ))
        } else if Some(id) == scenes.id() {
            Some(PluginInstance::new::<synth::TestScenes>(
                host,
                scenes,
                |_| Ok(()),
                |_, _| Ok(synth::Main),
            ))
        } else {
            let knobs = [effect, synth].into_iter().find(|d| Some(id) == d.id())?;
            let is_synth = Some(id) == synth.id();
            Some(PluginInstance::new::<knobs::TestKnobs>(
                host,
                knobs,
                move |_| Ok(knobs::Knobs::new(is_synth)),
                |_, shared| Ok(knobs::Main { shared }),
            ))
        }
    }
}

struct TestEntry(PluginFactoryWrapper<Factory>);

impl Entry for TestEntry {
    fn new(_: Option<&CStr>) -> Result<Self, EntryLoadError> {
        let [effect, synth] = knobs::descriptors();
        let plugins = [gain_descriptor(), synth::descriptor(), effect, synth];
        Ok(TestEntry(PluginFactoryWrapper::new(Factory(plugins))))
    }

    fn declare_factories<'a>(&'a self, builder: &mut EntryFactories<'a>) {
        builder.register_factory(&self.0);
    }
}

clack_export_entry!(TestEntry);
