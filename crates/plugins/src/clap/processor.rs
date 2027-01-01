// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A CLAP plugin on the audio thread.

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use audio::{Event, EventKind, Processor};
use clack_extensions::params::PluginParams;
use clack_host::events::event_types::{
    MidiEvent, NoteOffEvent, NoteOnEvent, ParamValueEvent, TransportEvent, TransportFlags,
};
use clack_host::events::io::{OutputEventBuffer, TryPushError};
use clack_host::events::spaces::CoreEventSpace;
use clack_host::events::{Match, UnknownEvent};
use clack_host::prelude::*;

use super::Host;
use crate::midi;

/// As many values of parameters wait for the next block, which takes them all.
pub(super) const EDITS: usize = 256;

/// What a plugin says about a knob in its window, by the parameter's number.
pub(super) enum Move {
    Begin(u32),
    Value(u32, f64),
    End(u32),
}

/// The plugin's output events: what it says about its knobs goes to the main thread.
pub(super) struct Moves(pub(super) rtrb::Producer<Move>);

impl OutputEventBuffer for Moves {
    fn try_push(&mut self, event: &UnknownEvent) -> Result<(), TryPushError> {
        let knob = match event.as_core_event() {
            Some(CoreEventSpace::ParamGestureBegin(e)) => {
                e.param_id().map(|p| Move::Begin(p.get()))
            }
            Some(CoreEventSpace::ParamValue(e)) => {
                e.param_id().map(|p| Move::Value(p.get(), e.value()))
            }
            Some(CoreEventSpace::ParamGestureEnd(e)) => e.param_id().map(|p| Move::End(p.get())),
            _ => None,
        };
        knob.map_or(Ok(()), |knob| {
            self.0.push(knob).map_err(|_| TryPushError::new())
        })
    }
}

pub(super) struct ClapProcessor {
    pub(super) latency: Arc<AtomicU32>,
    pub(super) name: String,
    pub(super) processor: PluginAudioProcessor<Host>,
    pub(super) input_ports: AudioPorts,
    pub(super) output_ports: AudioPorts,
    /// Port → channel → samples, each `max_frames` long.
    pub(super) inputs: Vec<Vec<Vec<f32>>>,
    pub(super) pairs: crate::OutputPairs,
    pub(super) outputs: Vec<Vec<Vec<f32>>>,
    pub(super) main_in: Option<usize>,
    pub(super) aux: Option<usize>,
    pub(super) keyed: bool,
    pub(super) main_out: Option<usize>,
    pub(super) events: EventBuffer,
    pub(super) notes: Option<(u16, bool)>,
    /// The note port takes MIDI, which pitch bend, expression and the pedal are sent as.
    pub(super) midi: bool,
    /// Channels whose pitch-bend range was set (RPN 0) already.
    pub(super) ranged: u16,
    /// Channels with a bend or expression other than the rest value.
    pub(super) bent: u16,
    /// Channels whose sustain pedal is down.
    pub(super) pedal: u16,
    pub(super) rest: midi::Rest,
    /// Held keys per channel, for all-notes-off.
    pub(super) held: [u128; 16],
    pub(super) steady_time: u64,
    pub(super) transport: Option<TransportEvent>,
    pub(super) edits: rtrb::Consumer<(u32, f64)>,
    pub(super) moves: Moves,
    pub(super) params: Option<PluginParams>,
    /// [`super::Shared::flush`].
    pub(super) flush: Arc<AtomicBool>,
}

impl ClapProcessor {
    /// Puts the values that wait among the events, before all others.
    fn take_edits(&mut self) {
        self.events.clear();
        while let Ok((id, value)) = self.edits.pop() {
            if let Some(id) = ClapId::from_raw(id) {
                let all = Pckn::match_all();
                let event = ParamValueEvent::new(0, id, all, value);
                self.events.push(&event);
            }
        }
    }

    fn push_event(&mut self, event: &Event) {
        let Some((port, clap)) = self.notes else {
            return;
        };
        let time = event.frame;
        if self.midi {
            for channel in self.rest.before(&event.kind) {
                let m = midi::expression_message(channel, 1.0);
                self.events.push(&MidiEvent::new(time, port, m));
            }
        }
        match event.kind {
            EventKind::NoteOn {
                channel,
                key,
                velocity,
            } => {
                self.held[usize::from(channel & 15)] |= 1 << (key & 127);
                if clap {
                    let pckn = Pckn::new(port, u16::from(channel), u16::from(key), Match::All);
                    self.events
                        .push(&NoteOnEvent::new(time, pckn, f64::from(velocity)));
                } else {
                    let v = (velocity * 127.0).round().clamp(1.0, 127.0) as u8;
                    self.events
                        .push(&MidiEvent::new(time, port, [0x90 | (channel & 15), key, v]));
                }
            }
            EventKind::NoteOff { channel, key } => {
                self.held[usize::from(channel & 15)] &= !(1 << (key & 127));
                self.note_off(time, port, clap, channel, key);
            }
            EventKind::AllNotesOff => {
                for channel in 0..16u8 {
                    let mut keys = std::mem::take(&mut self.held[usize::from(channel)]);
                    while keys != 0 {
                        let key = keys.trailing_zeros() as u8;
                        keys &= keys - 1;
                        self.note_off(time, port, clap, channel, key);
                    }
                }
                // Notes stopped while bent or faded must not leave the channel that way.
                if self.midi {
                    let pedal = std::mem::take(&mut self.pedal);
                    for channel in (0..16u8).filter(|c| pedal & (1 << c) != 0) {
                        let m = midi::sustain_message(channel, false);
                        self.events.push(&MidiEvent::new(time, port, m));
                    }
                    let bent = std::mem::take(&mut self.bent);
                    for channel in (0..16u8).filter(|c| bent & (1 << c) != 0) {
                        for m in [
                            midi::bend_message(channel, 0.0),
                            midi::expression_message(channel, 1.0),
                        ] {
                            self.events.push(&MidiEvent::new(time, port, m));
                        }
                    }
                }
            }
            EventKind::PitchBend { channel, semitones } => {
                if !self.midi {
                    return;
                }
                let bit = 1 << (channel & 15);
                if self.ranged & bit == 0 {
                    // The plugin bends over its own default range until told ours.
                    self.ranged |= bit;
                    for m in midi::bend_range_messages(channel) {
                        self.events.push(&MidiEvent::new(time, port, m));
                    }
                }
                self.bent |= bit;
                self.events.push(&MidiEvent::new(
                    time,
                    port,
                    midi::bend_message(channel, semitones),
                ));
            }
            EventKind::Expression { channel, value } => {
                if self.midi {
                    self.bent |= 1 << (channel & 15);
                    self.events.push(&MidiEvent::new(
                        time,
                        port,
                        midi::expression_message(channel, value),
                    ));
                }
            }
            EventKind::Sustain { channel, on } => {
                if self.midi {
                    let bit = 1 << (channel & 15);
                    self.pedal = if on {
                        self.pedal | bit
                    } else {
                        self.pedal & !bit
                    };
                    let m = midi::sustain_message(channel, on);
                    self.events.push(&MidiEvent::new(time, port, m));
                }
            }
            // Built-in instruments' own events.
            EventKind::Action { .. } | EventKind::Preset { .. } => {}
        }
    }

    fn note_off(&mut self, time: u32, port: u16, clap: bool, channel: u8, key: u8) {
        if clap {
            let pckn = Pckn::new(port, u16::from(channel), u16::from(key), Match::All);
            self.events.push(&NoteOffEvent::new(time, pckn, 0.0));
        } else {
            self.events
                .push(&MidiEvent::new(time, port, [0x80 | (channel & 15), key, 0]));
        }
    }
}

impl Processor for ClapProcessor {
    fn mono_outputs(&self) -> u64 {
        self.pairs.mono_outputs(self.main_out, &self.outputs)
    }
    fn output_names(&self) -> &[String] {
        &self.pairs.names
    }
    fn output(&self, i: usize) -> Option<(&[f32], &[f32])> {
        self.pairs.read(i, &self.outputs)
    }
    fn has_sidechain(&self) -> bool {
        self.aux.is_some()
    }
    fn sidechain(&mut self, l: &[f32], r: &[f32]) {
        if let Some(port) = self.aux.and_then(|i| self.inputs.get_mut(i)) {
            if port.len() == 1 {
                for ((dst, a), b) in port[0].iter_mut().zip(l).zip(r) {
                    *dst = (*a + *b) * 0.5;
                }
            } else if port.len() == 2 {
                port[0][..l.len()].copy_from_slice(l);
                port[1][..r.len()].copy_from_slice(r);
            }
            self.keyed = true;
        }
    }
    fn set_transport(&mut self, t: audio::Transport) {
        use TransportFlags as F;
        let mut flags =
            F::HAS_TEMPO | F::HAS_BEATS_TIMELINE | F::HAS_SECONDS_TIMELINE | F::HAS_TIME_SIGNATURE;
        flags.set(F::IS_PLAYING, t.playing);
        flags.set(F::IS_LOOP_ACTIVE, t.loop_beats[1] > t.loop_beats[0]);
        self.transport = Some(TransportEvent {
            header: Default::default(),
            flags,
            tempo: t.bpm,
            tempo_inc: 0.,
            song_pos_beats: t.beats.into(),
            song_pos_seconds: t.seconds.into(),
            loop_start_beats: t.loop_beats[0].into(),
            loop_end_beats: t.loop_beats[1].into(),
            loop_start_seconds: t.loop_seconds[0].into(),
            loop_end_seconds: t.loop_seconds[1].into(),
            bar_start: t.bar_start.into(),
            bar_number: t.bar,
            time_signature_numerator: t.numerator.into(),
            time_signature_denominator: t.denominator.into(),
        });
    }
    fn latency_frames(&self) -> Option<u32> {
        Some(self.latency.load(Ordering::Relaxed))
    }
    fn name(&self) -> &str {
        &self.name
    }

    fn start(&mut self) {
        let _ = self.processor.ensure_processing_started();
    }

    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        self.pairs.clear(&mut self.outputs, n);
        let keyed = std::mem::take(&mut self.keyed);
        for (p, port) in self.inputs.iter_mut().enumerate() {
            if keyed && Some(p) == self.aux {
                continue;
            }
            for (c, channel) in port.iter_mut().enumerate() {
                let buf = &mut channel[..n];
                match (Some(p) == self.main_in, c) {
                    (true, 0) => buf.copy_from_slice(left),
                    (true, 1) => buf.copy_from_slice(right),
                    _ => buf.fill(0.0),
                }
            }
        }
        self.take_edits();
        for event in events {
            self.push_event(event);
        }
        let Ok(started) = self.processor.ensure_processing_started() else {
            return;
        };
        let ins = self
            .input_ports
            .with_input_buffers(self.inputs.iter_mut().map(|port| AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_input_only(port.iter_mut().map(|c| {
                    InputChannel {
                        buffer: &mut c[..n],
                        is_constant: false,
                    }
                })),
            }));
        let mut outs = self
            .output_ports
            .with_output_buffers(self.outputs.iter_mut().map(|port| AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_output_only(
                    port.iter_mut().map(|c| &mut c[..n]),
                ),
            }));
        let result = started.process(
            &ins,
            &mut outs,
            &InputEvents::from_buffer(&self.events),
            &mut OutputEvents::from_buffer(&mut self.moves),
            Some(self.steady_time),
            self.transport.as_ref(),
        );
        self.pairs.valid = result.is_ok();
        self.steady_time += n as u64;
        let Some(main) = self.main_out.and_then(|m| self.outputs.get(m)) else {
            left.fill(0.0);
            right.fill(0.0);
            return;
        };
        if result.is_err() || main.is_empty() {
            left.fill(0.0);
            right.fill(0.0);
            return;
        }
        left.copy_from_slice(&main[0][..n]);
        right.copy_from_slice(&main[main.len().min(2) - 1][..n]);
    }

    fn idle(&mut self) {
        let asked = self.flush.swap(false, Ordering::AcqRel);
        let Some(params) = self.params.filter(|_| asked || !self.edits.is_empty()) else {
            return;
        };
        self.take_edits();
        params.flush_active(
            &mut self.processor.plugin_handle(),
            &InputEvents::from_buffer(&self.events),
            &mut OutputEvents::from_buffer(&mut self.moves),
        );
    }

    fn stop(&mut self) {
        let _ = self.processor.stop_processing();
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}
