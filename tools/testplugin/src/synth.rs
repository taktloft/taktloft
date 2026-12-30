// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! "Taktloft Test Scenes": an instrument with three stereo outputs that plays every part on
//! its main output *and* on "Scene A", as many synths do (Surge XT, #695). A host that sends
//! all of them to the mix plays them past the track's volume, mute and solo.

use clack_extensions::audio_ports::{
    AudioPortFlags, AudioPortInfo, AudioPortInfoWriter, AudioPortType, PluginAudioPorts,
    PluginAudioPortsImpl,
};
use clack_extensions::note_ports::{
    NoteDialect, NoteDialects, NotePortInfo, NotePortInfoWriter, PluginNotePorts,
    PluginNotePortsImpl,
};
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::prelude::*;

/// The outputs, the main one first.
const OUTPUTS: [&[u8]; 3] = [b"Main", b"Scene A", b"Scene B"];
/// Peak of the square wave a held note plays.
const LEVEL: f32 = 0.1;

pub struct TestScenes;

impl Plugin for TestScenes {
    type AudioProcessor<'a> = Voice;
    type Shared<'a> = ();
    type MainThread<'a> = Main;

    fn declare_extensions(builder: &mut PluginExtensions<Self>, _: Option<&()>) {
        builder
            .register::<PluginAudioPorts>()
            .register::<PluginNotePorts>();
    }
}

pub fn descriptor() -> PluginDescriptor {
    use clack_plugin::plugin::features::{INSTRUMENT, STEREO, SYNTHESIZER};
    PluginDescriptor::new("de.taktloft.test-scenes", "Taktloft Test Scenes")
        .with_vendor("Taktloft tests")
        .with_features([INSTRUMENT, SYNTHESIZER, STEREO])
}

pub struct Main;

impl PluginMainThread<'_, ()> for Main {}

impl PluginAudioPortsImpl for Main {
    fn count(&self, is_input: bool) -> u32 {
        if is_input { 0 } else { OUTPUTS.len() as u32 }
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut AudioPortInfoWriter) {
        let Some(name) = OUTPUTS.get(index as usize).filter(|_| !is_input) else {
            return;
        };
        writer.set(&AudioPortInfo {
            id: ClapId::new(index),
            name,
            channel_count: 2,
            flags: if index == 0 {
                AudioPortFlags::IS_MAIN
            } else {
                AudioPortFlags::empty()
            },
            port_type: Some(AudioPortType::STEREO),
            in_place_pair: None,
        });
    }
}

impl PluginNotePortsImpl for Main {
    fn count(&self, is_input: bool) -> u32 {
        u32::from(is_input)
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut NotePortInfoWriter) {
        if index == 0 && is_input {
            writer.set(&NotePortInfo {
                id: ClapId::new(0),
                name: b"Notes",
                preferred_dialect: Some(NoteDialect::Clap),
                supported_dialects: NoteDialects::CLAP,
            });
        }
    }
}

/// How many notes are held, and the square wave they play.
pub struct Voice {
    held: u32,
    phase: u32,
}

impl<'a> PluginAudioProcessor<'a, (), Main> for Voice {
    fn activate(
        _: HostAudioProcessorHandle<'a>,
        _: &Main,
        _: &'a (),
        _: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        Ok(Voice { held: 0, phase: 0 })
    }

    fn process(
        &mut self,
        _: Process,
        mut audio: Audio,
        events: Events,
    ) -> Result<ProcessStatus, PluginError> {
        for event in events.input {
            match event.as_core_event() {
                Some(CoreEventSpace::NoteOn(_)) => self.held += 1,
                Some(CoreEventSpace::NoteOff(_)) => self.held = self.held.saturating_sub(1),
                _ => {}
            }
        }
        let level = if self.held > 0 { LEVEL } else { 0.0 };
        let start = self.phase;
        for (index, mut port) in (&mut audio).into_iter().enumerate() {
            let Some(channels) = port.channels()?.into_f32() else {
                continue;
            };
            for pair in channels {
                let (ChannelPair::OutputOnly(out)
                | ChannelPair::InputOutput(_, out)
                | ChannelPair::InPlace(out)) = pair
                else {
                    continue;
                };
                self.phase = start;
                for sample in out {
                    let up = self.phase % 200 < 100;
                    // Scene B is there, but nothing is on it.
                    *sample = match index {
                        2 => 0.0,
                        _ if up => level,
                        _ => -level,
                    };
                    self.phase = self.phase.wrapping_add(1);
                }
            }
        }
        Ok(ProcessStatus::Continue)
    }
}
