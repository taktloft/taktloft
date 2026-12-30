// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The audio-thread side of a loaded VST3 plugin.

use std::any::Any;

use audio::{Event as AudioEvent, EventKind, Processor};
use vst3::Steinberg::Vst::Event_::EventTypes_::{kNoteOffEvent, kNoteOnEvent};
use vst3::Steinberg::Vst::ProcessContext_::StatesAndFlags_::{
    kContTimeValid, kPlaying, kProjectTimeMusicValid, kTempoValid, kTimeSigValid,
};
use vst3::Steinberg::Vst::ProcessModes_::kRealtime;
use vst3::Steinberg::Vst::SymbolicSampleSizes_::kSample32;
use vst3::Steinberg::Vst::{
    AudioBusBuffers, AudioBusBuffers__type0, Event as VstEvent, Event__type0, IAudioProcessor,
    IAudioProcessorTrait, IEventList, IParameterChanges, NoteOffEvent, NoteOnEvent, ParamID,
    ParamValue, ProcessContext, ProcessData,
};
use vst3::Steinberg::kResultOk;
use vst3::{ComPtr, ComWrapper};

use crate::AudioSetup;
use crate::midi::{MidiMap, Rest};

use super::com::{EventList, ParameterChanges};

// ---------------------------------------------------------------------------------------
// Audio-thread side

pub(super) struct Vst3Processor {
    name: String,
    pub(super) processor: ComPtr<IAudioProcessor>,
    /// Bus → channel → samples, each `max_frames` long.
    in_buffers: Vec<Vec<Vec<f32>>>,
    out_buffers: Vec<Vec<Vec<f32>>>,
    /// Bus → channel pointers into the buffers above (what AudioBusBuffers points to).
    _in_pointers: Vec<Vec<*mut f32>>,
    _out_pointers: Vec<Vec<*mut f32>>,
    in_buses: Vec<AudioBusBuffers>,
    out_buses: Vec<AudioBusBuffers>,
    main_in: Option<usize>,
    main_out: Option<usize>,
    events: Option<ComWrapper<EventList>>,
    param_in: ComWrapper<ParameterChanges>,
    param_out: ComWrapper<ParameterChanges>,
    edits: rtrb::Consumer<(ParamID, ParamValue)>,
    context: ProcessContext,
    held: [u128; 16],
    /// Where the plugin maps pitch bend and expression.
    midi_map: MidiMap,
    /// Channels with a bend or expression other than the rest value.
    bent: u16,
    /// Channels whose sustain pedal is down.
    pedal: u16,
    rest: Rest,
    processing: bool,
}

// SAFETY: the raw pointers point into the heap buffers this struct owns (they don't move when
// the struct moves), and the COM objects are only used by whichever single thread currently
// owns the processor.
unsafe impl Send for Vst3Processor {}

impl Vst3Processor {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        name: String,
        processor: ComPtr<IAudioProcessor>,
        in_channels: &[usize],
        out_channels: &[usize],
        main_in: Option<usize>,
        main_out: Option<usize>,
        has_event_input: bool,
        midi_map: MidiMap,
        edits: rtrb::Consumer<(ParamID, ParamValue)>,
        setup: AudioSetup,
    ) -> Vst3Processor {
        let max = setup.max_frames as usize;
        let alloc = |counts: &[usize]| -> Vec<Vec<Vec<f32>>> {
            counts.iter().map(|&n| vec![vec![0.0; max]; n]).collect()
        };
        let mut in_buffers = alloc(in_channels);
        let mut out_buffers = alloc(out_channels);
        let pointers = |buffers: &mut Vec<Vec<Vec<f32>>>| -> Vec<Vec<*mut f32>> {
            buffers
                .iter_mut()
                .map(|bus| bus.iter_mut().map(|c| c.as_mut_ptr()).collect())
                .collect()
        };
        let mut in_pointers = pointers(&mut in_buffers);
        let mut out_pointers = pointers(&mut out_buffers);
        let buses = |pointers: &mut Vec<Vec<*mut f32>>| -> Vec<AudioBusBuffers> {
            pointers
                .iter_mut()
                .map(|p| AudioBusBuffers {
                    numChannels: p.len() as i32,
                    silenceFlags: 0,
                    __field0: AudioBusBuffers__type0 {
                        channelBuffers32: p.as_mut_ptr(),
                    },
                })
                .collect()
        };
        let in_buses = buses(&mut in_pointers);
        let out_buses = buses(&mut out_pointers);
        // SAFETY: ProcessContext is plain data; all-zero is a valid (empty) value.
        let mut context: ProcessContext = unsafe { std::mem::zeroed() };
        context.sampleRate = setup.sample_rate;
        context.tempo = 120.0;
        context.timeSigNumerator = 4;
        context.timeSigDenominator = 4;
        context.state =
            (kPlaying | kTempoValid | kTimeSigValid | kProjectTimeMusicValid | kContTimeValid)
                as u32;
        Vst3Processor {
            name,
            processor,
            in_buffers,
            out_buffers,
            _in_pointers: in_pointers,
            _out_pointers: out_pointers,
            in_buses,
            out_buses,
            main_in,
            main_out,
            events: has_event_input.then(|| ComWrapper::new(EventList::with_capacity(1024))),
            param_in: ComWrapper::new(ParameterChanges::input(64)),
            param_out: ComWrapper::new(ParameterChanges::output()),
            edits,
            context,
            held: [0; 16],
            midi_map,
            bent: 0,
            pedal: 0,
            rest: Rest::default(),
            processing: false,
        }
    }

    fn note_event(frame: u32, kind: i32, channel: u8, key: u8, velocity: f32) -> VstEvent {
        let body = if kind == kNoteOnEvent as i32 {
            Event__type0 {
                noteOn: NoteOnEvent {
                    channel: i16::from(channel),
                    pitch: i16::from(key),
                    tuning: 0.0,
                    velocity,
                    length: 0,
                    noteId: -1,
                },
            }
        } else {
            Event__type0 {
                noteOff: NoteOffEvent {
                    channel: i16::from(channel),
                    pitch: i16::from(key),
                    velocity,
                    noteId: -1,
                    tuning: 0.0,
                },
            }
        };
        VstEvent {
            busIndex: 0,
            sampleOffset: frame as i32,
            ppqPosition: 0.0,
            flags: 0,
            r#type: kind as u16,
            __field0: body,
        }
    }

    fn push_events(&mut self, events: &[AudioEvent]) {
        if let Some(list) = &self.events {
            list.clear();
        }
        for e in events {
            if let Some(list) = &self.events {
                Self::push_note(list, &mut self.held, e);
            }
            self.push_controls(e);
        }
    }

    /// Pitch bend, expression and the pedal as parameter points, where the plugin maps them to a
    /// parameter (its `IMidiMapping`); otherwise they are dropped.
    fn push_controls(&mut self, e: &AudioEvent) {
        let frame = e.frame as i32;
        for channel in self.rest.before(&e.kind) {
            if let Some((id, v)) = self.midi_map.expression(channel, 1.0) {
                self.param_in.add_point(id, frame, v);
            }
        }
        match e.kind {
            EventKind::PitchBend { channel, semitones } => {
                if let Some((id, v)) = self.midi_map.bend(channel, semitones) {
                    self.bent |= 1 << (channel & 15);
                    self.param_in.add_point(id, frame, v);
                }
            }
            EventKind::Expression { channel, value } => {
                if let Some((id, v)) = self.midi_map.expression(channel, value) {
                    self.bent |= 1 << (channel & 15);
                    self.param_in.add_point(id, frame, v);
                }
            }
            EventKind::Sustain { channel, on } => {
                if let Some((id, v)) = self.midi_map.sustain(channel, on) {
                    let bit = 1 << (channel & 15);
                    self.pedal = if on {
                        self.pedal | bit
                    } else {
                        self.pedal & !bit
                    };
                    self.param_in.add_point(id, frame, v);
                }
            }
            EventKind::AllNotesOff => {
                let pedal = std::mem::take(&mut self.pedal);
                for channel in (0..16u8).filter(|c| pedal & (1 << c) != 0) {
                    if let Some((id, v)) = self.midi_map.sustain(channel, false) {
                        self.param_in.add_point(id, frame, v);
                    }
                }
                // Notes stopped while bent or faded must not leave the channel that way.
                let bent = std::mem::take(&mut self.bent);
                for channel in (0..16u8).filter(|c| bent & (1 << c) != 0) {
                    if let Some((id, v)) = self.midi_map.bend(channel, 0.0) {
                        self.param_in.add_point(id, frame, v);
                    }
                    if let Some((id, v)) = self.midi_map.expression(channel, 1.0) {
                        self.param_in.add_point(id, frame, v);
                    }
                }
            }
            _ => {}
        }
    }

    fn push_note(list: &ComWrapper<EventList>, held: &mut [u128; 16], e: &AudioEvent) {
        {
            match e.kind {
                EventKind::NoteOn {
                    channel,
                    key,
                    velocity,
                } => {
                    held[usize::from(channel & 15)] |= 1 << (key & 127);
                    list.push(Self::note_event(
                        e.frame,
                        kNoteOnEvent as i32,
                        channel,
                        key,
                        velocity,
                    ));
                }
                EventKind::NoteOff { channel, key } => {
                    held[usize::from(channel & 15)] &= !(1 << (key & 127));
                    list.push(Self::note_event(
                        e.frame,
                        kNoteOffEvent as i32,
                        channel,
                        key,
                        0.0,
                    ));
                }
                EventKind::AllNotesOff => {
                    for channel in 0..16u8 {
                        let mut keys = std::mem::take(&mut held[usize::from(channel)]);
                        while keys != 0 {
                            let key = keys.trailing_zeros() as u8;
                            keys &= keys - 1;
                            list.push(Self::note_event(
                                e.frame,
                                kNoteOffEvent as i32,
                                channel,
                                key,
                                0.0,
                            ));
                        }
                    }
                }
                // Built-in instruments' own events, and the controls (`push_controls`).
                EventKind::Action { .. }
                | EventKind::PitchBend { .. }
                | EventKind::Expression { .. }
                | EventKind::Sustain { .. }
                | EventKind::Preset { .. } => {}
            }
        }
    }
}

impl Processor for Vst3Processor {
    fn name(&self) -> &str {
        &self.name
    }

    fn start(&mut self) {
        if !self.processing {
            // SAFETY: the component is active; called on the audio thread as documented.
            unsafe { self.processor.setProcessing(1) };
            self.processing = true;
        }
    }

    fn process(&mut self, events: &[AudioEvent], left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        for (b, bus) in self.in_buffers.iter_mut().enumerate() {
            for (c, channel) in bus.iter_mut().enumerate() {
                let buf = &mut channel[..n];
                match (Some(b) == self.main_in, c) {
                    (true, 0) => buf.copy_from_slice(left),
                    (true, 1) => buf.copy_from_slice(right),
                    _ => buf.fill(0.0),
                }
            }
        }
        self.param_in.clear();
        while let Ok((id, value)) = self.edits.pop() {
            self.param_in.set(id, value);
        }
        self.push_events(events);
        let events_ptr: *mut IEventList = self
            .events
            .as_ref()
            .and_then(|e| e.as_com_ref::<IEventList>())
            .map_or(std::ptr::null_mut(), |r| r.as_ptr());
        let param_in = self
            .param_in
            .as_com_ref::<IParameterChanges>()
            .map_or(std::ptr::null_mut(), |r| r.as_ptr());
        let param_out = self
            .param_out
            .as_com_ref::<IParameterChanges>()
            .map_or(std::ptr::null_mut(), |r| r.as_ptr());
        self.context.projectTimeMusic =
            self.context.projectTimeSamples as f64 / self.context.sampleRate * self.context.tempo
                / 60.0;
        let mut data = ProcessData {
            processMode: kRealtime as i32,
            symbolicSampleSize: kSample32 as i32,
            numSamples: n as i32,
            numInputs: self.in_buses.len() as i32,
            numOutputs: self.out_buses.len() as i32,
            inputs: self.in_buses.as_mut_ptr(),
            outputs: self.out_buses.as_mut_ptr(),
            inputParameterChanges: param_in,
            outputParameterChanges: param_out,
            inputEvents: events_ptr,
            outputEvents: std::ptr::null_mut(),
            processContext: &mut self.context,
        };
        // SAFETY: every pointer in `data` points into buffers and objects this struct owns,
        // sized for `max_frames` ≥ n.
        let result = unsafe { self.processor.process(&mut data) };
        self.context.projectTimeSamples += n as i64;
        self.context.continousTimeSamples += n as i64;
        let main = self.main_out.and_then(|m| self.out_buffers.get(m));
        match main {
            Some(bus) if result == kResultOk && !bus.is_empty() => {
                left.copy_from_slice(&bus[0][..n]);
                right.copy_from_slice(&bus[bus.len().min(2) - 1][..n]);
            }
            _ => {
                left.fill(0.0);
                right.fill(0.0);
            }
        }
    }

    fn stop(&mut self) {
        if self.processing {
            // SAFETY: as in `start`.
            unsafe { self.processor.setProcessing(0) };
            self.processing = false;
        }
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}
