// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! "Taktloft Test Knobs" and "Taktloft Test Knob Synth" (#923): plugins with a window that shows
//! nothing and turns the knobs itself, as a hand would, each time it is opened. The first time
//! "Gain" goes to 0.25, the second time "Tone" to 5, and the third time a preset sets both (0.75
//! and 10). The effect's gain is heard. With a folder in `TAKTLOFT_TEST_KNOBS` each plugin writes
//! there where its knobs are, for the browser test (`ui/scripts/pluginknobs.mjs`).

use std::ffi::CStr;
use std::fmt::Write as _;
use std::io::{Read, Write as _};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};

use clack_extensions::gui::{
    GuiConfiguration, GuiSize, PluginGui, PluginGuiImpl, Window as ClapWindow,
};
use clack_extensions::params::{
    ParamDisplayWriter, ParamInfo, ParamInfoFlags, ParamInfoWriter, PluginAudioProcessorParams,
    PluginMainThreadParams, PluginParams,
};
use clack_extensions::state::{PluginState, PluginStateImpl};
use clack_plugin::events::event_types::{
    ParamGestureBeginEvent, ParamGestureEndEvent, ParamValueEvent,
};
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::prelude::*;
use clack_plugin::stream::{InputStream, OutputStream};
use clack_plugin::utils::Cookie;

/// The knobs by parameter: name, largest value and default.
const KNOBS: [(&[u8], f64, f64); 2] = [(b"Gain", 1.0, 0.5), (b"Tone", 10.0, 0.0)];

/// Where the knobs are, and how often the window was opened and a hand was in it.
pub struct Knobs {
    values: [AtomicU64; 2],
    opened: AtomicU32,
    turned: AtomicU32,
    is_synth: bool,
}

impl Knobs {
    pub fn new(is_synth: bool) -> Knobs {
        Knobs {
            is_synth,
            values: KNOBS.map(|(_, _, value)| AtomicU64::new(value.to_bits())),
            opened: AtomicU32::new(0),
            turned: AtomicU32::new(0),
        }
    }
}

impl Knobs {
    fn get(&self, index: usize) -> f64 {
        f64::from_bits(self.values[index].load(SeqCst))
    }

    fn set(&self, index: usize, value: f64) {
        self.values[index].store(value.to_bits(), SeqCst);
    }

    fn take(&self, input: &InputEvents) {
        for event in input {
            if let Some(CoreEventSpace::ParamValue(e)) = event.as_core_event()
                && let Some(id) = e.param_id().filter(|id| id.get() < 2)
            {
                self.set(id.get() as usize, e.value());
            }
        }
    }

    /// The window was opened: turns what is turned this time.
    fn turn(&self, output: &mut OutputEvents) {
        let times = self.turned.load(SeqCst);
        if times == self.opened.load(SeqCst) {
            return;
        }
        self.turned.store(times + 1, SeqCst);
        let all = Pckn::match_all();
        let mut value = |index: usize, value: f64| {
            self.set(index, value);
            let id = ClapId::new(index as u32);
            let _ = output.try_push(ParamValueEvent::new(0, id, all, value));
        };
        let (index, to) = match times {
            0 => (0, 0.25),
            1 => (1, 5.0),
            _ => {
                value(0, 0.75);
                value(1, 10.0);
                return;
            }
        };
        let id = ClapId::new(index as u32);
        let middle = (self.get(index) + to) / 2.0;
        let _ = output.try_push(ParamGestureBeginEvent::new(0, id));
        for at in [middle, to] {
            self.set(index, at);
            let _ = output.try_push(ParamValueEvent::new(0, id, all, at));
        }
        let _ = output.try_push(ParamGestureEndEvent::new(0, id));
    }
}

impl PluginShared<'_> for Knobs {}

pub struct TestKnobs;

impl Plugin for TestKnobs {
    type AudioProcessor<'a> = Sound<'a>;
    type Shared<'a> = Knobs;
    type MainThread<'a> = Main<'a>;

    fn declare_extensions(builder: &mut PluginExtensions<Self>, _: Option<&Knobs>) {
        builder
            .register::<PluginParams>()
            .register::<PluginState>()
            .register::<PluginGui>();
    }
}

pub fn descriptors() -> [PluginDescriptor; 2] {
    use clack_plugin::plugin::features::{AUDIO_EFFECT, INSTRUMENT, STEREO};
    [
        (
            "de.taktloft.test-knobs",
            "Taktloft Test Knobs",
            AUDIO_EFFECT,
        ),
        (
            "de.taktloft.test-knob-synth",
            "Taktloft Test Knob Synth",
            INSTRUMENT,
        ),
    ]
    .map(|(id, name, kind)| {
        PluginDescriptor::new(id, name)
            .with_vendor("Taktloft tests")
            .with_features([kind, STEREO])
    })
}

pub struct Main<'a> {
    pub shared: &'a Knobs,
}

impl<'a> PluginMainThread<'a, Knobs> for Main<'a> {}

impl PluginMainThreadParams for Main<'_> {
    fn count(&self) -> u32 {
        KNOBS.len() as u32
    }

    fn get_info(&self, index: u32, info: &mut ParamInfoWriter) {
        let Some(&(name, max_value, default_value)) = KNOBS.get(index as usize) else {
            return;
        };
        info.set(&ParamInfo {
            id: ClapId::new(index),
            flags: ParamInfoFlags::IS_AUTOMATABLE,
            cookie: Cookie::empty(),
            name,
            module: b"",
            min_value: 0.0,
            max_value,
            default_value,
        });
    }

    fn get_value(&self, id: ClapId) -> Option<f64> {
        (id.get() < 2).then(|| self.shared.get(id.get() as usize))
    }

    fn value_to_text(
        &self,
        _: ClapId,
        value: f64,
        writer: &mut ParamDisplayWriter,
    ) -> std::fmt::Result {
        write!(writer, "{value}")
    }

    fn text_to_value(&self, _: ClapId, text: &CStr) -> Option<f64> {
        text.to_str().ok()?.parse().ok()
    }

    fn flush(&self, input: &InputEvents, output: &mut OutputEvents) {
        self.shared.take(input);
        self.shared.turn(output);
    }
}

impl PluginStateImpl for Main<'_> {
    fn save(&self, output: &mut OutputStream) -> Result<(), PluginError> {
        for index in 0..KNOBS.len() {
            output.write_all(&self.shared.get(index).to_le_bytes())?;
        }
        Ok(())
    }

    fn load(&self, input: &mut InputStream) -> Result<(), PluginError> {
        for index in 0..KNOBS.len() {
            let mut value = [0; 8];
            input.read_exact(&mut value)?;
            self.shared.set(index, f64::from_le_bytes(value));
        }
        Ok(())
    }
}

/// A window of its own, as far as the host can tell.
impl PluginGuiImpl for Main<'_> {
    fn is_api_supported(&self, configuration: GuiConfiguration) -> bool {
        configuration.is_floating
    }

    fn get_preferred_api(&self) -> Option<GuiConfiguration<'_>> {
        None
    }

    fn create(&self, _: GuiConfiguration) -> Result<(), PluginError> {
        Ok(())
    }

    fn destroy(&self) {}

    fn set_scale(&self, _: f64) -> Result<(), PluginError> {
        Ok(())
    }

    fn get_size(&self) -> Option<GuiSize> {
        None
    }

    fn set_size(&self, _: GuiSize) -> Result<(), PluginError> {
        Ok(())
    }

    fn set_parent(&self, _: ClapWindow) -> Result<(), PluginError> {
        Err(PluginError::Message("only a window of its own"))
    }

    fn set_transient(&self, _: ClapWindow) -> Result<(), PluginError> {
        Ok(())
    }

    fn show(&self) -> Result<(), PluginError> {
        self.shared.opened.fetch_add(1, SeqCst);
        Ok(())
    }

    fn hide(&self) -> Result<(), PluginError> {
        Ok(())
    }
}

pub struct Sound<'a> {
    knobs: &'a Knobs,
    folder: Option<std::path::PathBuf>,
    told: [f64; 2],
}

impl Sound<'_> {
    /// No plugin for music would write a file here.
    fn tell(&mut self) {
        let now = [self.knobs.get(0), self.knobs.get(1)];
        if let Some(folder) = &self.folder
            && self.told != now
        {
            let name = if self.knobs.is_synth {
                "synth"
            } else {
                "effect"
            };
            let _ = std::fs::write(folder.join(name), format!("{} {}", now[0], now[1]));
            self.told = now;
        }
    }
}

impl<'a> PluginAudioProcessor<'a, Knobs, Main<'a>> for Sound<'a> {
    fn activate(
        _: HostAudioProcessorHandle<'a>,
        _: &Main<'a>,
        knobs: &'a Knobs,
        _: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        Ok(Sound {
            knobs,
            folder: std::env::var_os("TAKTLOFT_TEST_KNOBS").map(Into::into),
            told: [-1.0; 2],
        })
    }

    fn process(
        &mut self,
        _: Process,
        mut audio: Audio,
        events: Events,
    ) -> Result<ProcessStatus, PluginError> {
        self.knobs.take(events.input);
        self.knobs.turn(events.output);
        self.tell();
        let gain = self.knobs.get(0) as f32;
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
                            *o = i * gain;
                        }
                    }
                    ChannelPair::InPlace(buffer) => buffer.iter_mut().for_each(|s| *s *= gain),
                }
            }
        }
        Ok(ProcessStatus::Continue)
    }
}

impl PluginAudioProcessorParams for Sound<'_> {
    fn flush(&mut self, input: &InputEvents, output: &mut OutputEvents) {
        self.knobs.take(input);
        self.knobs.turn(output);
        self.tell();
    }
}
