// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pretend sound devices of `--fake-audio`, for the browser tests (#203, #202): outputs
//! "Speakers" (the default) and "Headphones", inputs "Microphone" (the default, silent) and
//! "USB interface" with two sockets, whose first has a guitar that is strummed again and
//! again.

use serde_json::{Map, Value};
use workspace::{FakeDevice, FakeInput, FakeInputs, FakeOutputs, FakeString, pitch, strum};

const RATE: u32 = 48_000;
/// Seconds from strum to strum.
const STRUM: f64 = 4.0;

pub struct FakeAudio {
    pub outputs: FakeOutputs,
    pub inputs: FakeInputs,
    interface: FakeInput,
}

fn headphones() -> FakeDevice {
    FakeDevice::new("headphones", "Headphones", 44_100)
}

/// A strum of `strings`: MIDI notes, and how many cents each is off.
fn guitar(strings: &[(u8, f64)]) -> Vec<f32> {
    let strings: Vec<FakeString> = strings
        .iter()
        .map(|&(midi, off)| FakeString::new(pitch(midi, 440.0) * (off / 1200.0).exp2()))
        .collect();
    strum(RATE, STRUM, &strings, 0.0003, 0.0, 7)
}

impl FakeAudio {
    pub fn new() -> FakeAudio {
        let interface = FakeInput::new("usb", "USB interface", RATE, 2);
        let tuning = [40, 45, 50, 55, 59, 64];
        let off = [-14.0, 1.0, -2.0, 21.0, 3.0, -1.0];
        interface.play(0, guitar(&tuning.into_iter().zip(off).collect::<Vec<_>>()));
        FakeAudio {
            outputs: FakeOutputs::new(vec![
                FakeDevice::new("speakers", "Speakers", RATE),
                headphones(),
            ]),
            inputs: FakeInputs::new(vec![
                FakeInput::new("mic", "Microphone", RATE, 1),
                interface.clone(),
            ]),
            interface,
        }
    }

    /// Changes the devices: `unplug=1|0` the headphones; `input=unplugged|denied|back` the USB
    /// interface; `strings=40:21,45:-3` what is strummed on it (MIDI note and cents off; empty
    /// is silence). Answers whether a program records from it.
    pub fn change(&self, args: &Map<String, Value>) -> bool {
        let text = |name| args.get(name).and_then(Value::as_str);
        if let Some(unplug) = text("unplug") {
            self.outputs.unplug("headphones");
            if unplug == "0" {
                self.outputs.plug(headphones());
            }
        }
        if let Some(input) = text("input") {
            self.inputs.unplug("usb");
            if input != "unplugged" {
                let mut interface = self.interface.clone();
                interface.denied = input == "denied";
                self.inputs.plug(interface);
            }
        }
        if let Some(strings) = text("strings") {
            let strings: Vec<(u8, f64)> = strings
                .split(',')
                .filter_map(|s| s.split_once(':'))
                .filter_map(|(midi, off)| Some((midi.parse().ok()?, off.parse().ok()?)))
                .collect();
            self.interface.play(0, guitar(&strings));
        }
        self.interface.is_open()
    }
}
