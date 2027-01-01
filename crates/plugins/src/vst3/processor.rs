// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The audio-thread side of a loaded VST3 plugin.

use std::any::Any;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use audio::{Event as AudioEvent, EventKind, Processor};
use vst3::Steinberg::Vst::Event_::EventTypes_::{kNoteOffEvent, kNoteOnEvent};
use vst3::Steinberg::Vst::ProcessContext_::StatesAndFlags_::{
    kBarPositionValid, kContTimeValid, kCycleActive, kCycleValid, kPlaying, kProjectTimeMusicValid,
    kTempoValid, kTimeSigValid,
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
    pub(super) pairs: crate::OutputPairs,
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
    aux: Option<usize>,
    keyed: bool,
    main_out: Option<usize>,
    events: Option<ComWrapper<EventList>>,
    automation: Vec<(u32, f64)>,
    param_in: ComWrapper<ParameterChanges>,
    param_out: ComWrapper<ParameterChanges>,
    edits: rtrb::Consumer<(ParamID, ParamValue)>,
    context: ProcessContext,
    latency: Arc<AtomicU32>,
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
        aux: Option<usize>,
        main_out: Option<usize>,
        has_event_input: bool,
        midi_map: MidiMap,
        edits: rtrb::Consumer<(ParamID, ParamValue)>,
        latency: Arc<AtomicU32>,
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
        context.state = kContTimeValid as u32;
        Vst3Processor {
            pairs: Default::default(),
            name,
            processor,
            in_buffers,
            out_buffers,
            _in_pointers: in_pointers,
            _out_pointers: out_pointers,
            in_buses,
            out_buses,
            main_in,
            aux,
            keyed: false,
            main_out,
            events: has_event_input.then(|| ComWrapper::new(EventList::with_capacity(1024))),
            automation: Vec::with_capacity(256),
            param_in: ComWrapper::new(ParameterChanges::input(320)),
            param_out: ComWrapper::new(ParameterChanges::output()),
            edits,
            context,
            latency,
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

fn apply_transport(c: &mut ProcessContext, t: audio::Transport) {
    let mut flags =
        kContTimeValid | kProjectTimeMusicValid | kTempoValid | kTimeSigValid | kBarPositionValid;
    if t.playing {
        flags |= kPlaying;
    }
    if t.loop_beats[1] > t.loop_beats[0] {
        flags |= kCycleActive | kCycleValid;
    }
    c.state = flags as u32;
    c.projectTimeSamples = (t.seconds * c.sampleRate).round() as i64;
    c.projectTimeMusic = t.beats;
    c.tempo = t.bpm;
    c.timeSigNumerator = t.numerator.into();
    c.timeSigDenominator = t.denominator.into();
    c.barPositionMusic = t.bar_start;
    [c.cycleStartMusic, c.cycleEndMusic] = t.loop_beats;
}

impl Vst3Processor {
    /// Runs `n` frames from the buffers, with the parameters that were set. None: only those, for
    /// which VST3 has a call without buses.
    fn run(&mut self, n: usize, events: *mut IEventList) -> i32 {
        let param_in = self
            .param_in
            .as_com_ref::<IParameterChanges>()
            .map_or(std::ptr::null_mut(), |r| r.as_ptr());
        let param_out = self
            .param_out
            .as_com_ref::<IParameterChanges>()
            .map_or(std::ptr::null_mut(), |r| r.as_ptr());
        let (ins, outs) = if n == 0 {
            (0, 0)
        } else {
            (self.in_buses.len(), self.out_buses.len())
        };
        let mut data = ProcessData {
            processMode: kRealtime as i32,
            symbolicSampleSize: kSample32 as i32,
            numSamples: n as i32,
            numInputs: ins as i32,
            numOutputs: outs as i32,
            inputs: self.in_buses.as_mut_ptr(),
            outputs: self.out_buses.as_mut_ptr(),
            inputParameterChanges: param_in,
            outputParameterChanges: param_out,
            inputEvents: events,
            outputEvents: std::ptr::null_mut(),
            processContext: &mut self.context,
        };
        // SAFETY: every pointer in `data` points into buffers and objects this struct owns (the
        // events too), sized for `max_frames` ≥ n.
        unsafe { self.processor.process(&mut data) }
    }
}

impl Processor for Vst3Processor {
    fn mono_outputs(&self) -> u64 {
        self.pairs.mono_outputs(self.main_out, &self.out_buffers)
    }
    fn output_names(&self) -> &[String] {
        &self.pairs.names
    }
    fn output(&self, i: usize) -> Option<(&[f32], &[f32])> {
        self.pairs.read(i, &self.out_buffers)
    }
    fn has_sidechain(&self) -> bool {
        self.aux.is_some()
    }
    fn sidechain(&mut self, l: &[f32], r: &[f32]) {
        if let Some(port) = self.aux.and_then(|i| self.in_buffers.get_mut(i)) {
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
    fn automate(&mut self, id: u32, v: f64) {
        if self.automation.len() < 256 {
            self.automation.push((id, v));
        }
    }
    fn set_transport(&mut self, time: audio::Transport) {
        apply_transport(&mut self.context, time);
    }
    fn latency_frames(&self) -> Option<u32> {
        Some(self.latency.load(Ordering::Relaxed))
    }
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
        self.pairs.clear(&mut self.out_buffers, n);
        for bus in &mut self.out_buses {
            bus.silenceFlags = 0;
        }
        let keyed = std::mem::take(&mut self.keyed);
        for (b, bus) in self.in_buffers.iter_mut().enumerate() {
            if keyed && Some(b) == self.aux {
                continue;
            }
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
        for (id, v) in self.automation.drain(..) {
            self.param_in.set(id, v);
        }
        self.push_events(events);
        let events_ptr: *mut IEventList = self
            .events
            .as_ref()
            .and_then(|e| e.as_com_ref::<IEventList>())
            .map_or(std::ptr::null_mut(), |r| r.as_ptr());
        let result = self.run(n, events_ptr);
        self.context.projectTimeSamples += n as i64;
        self.context.continousTimeSamples += n as i64;
        self.pairs.valid = result == kResultOk;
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

    fn idle(&mut self) {
        if self.edits.is_empty() {
            return;
        }
        self.param_in.clear();
        while let Ok((id, value)) = self.edits.pop() {
            self.param_in.set(id, value);
        }
        let processing = self.processing;
        self.start();
        self.run(0, std::ptr::null_mut());
        if !processing {
            self.stop();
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

#[test]
fn transport_preserves_ppq_through_rate_changes_and_clears_play_and_loop_flags() {
    // SAFETY: ProcessContext is plain data with an all-zero initial state.
    let mut c: ProcessContext = unsafe { std::mem::zeroed() };
    c.sampleRate = 48000.;
    c.continousTimeSamples = 12345;
    let mut t = audio::Transport {
        bpm: 93.,
        seconds: 2.,
        beats: 3.5,
        bar: 1,
        bar_start: 3.,
        numerator: 6,
        denominator: 8,
        playing: true,
        loop_beats: [3., 6.],
        loop_seconds: [1., 3.],
    };
    apply_transport(&mut c, t);
    assert_eq!(
        (c.tempo, c.timeSigNumerator, c.timeSigDenominator),
        (93., 6, 8)
    );
    assert_eq!(
        (
            c.projectTimeMusic,
            c.barPositionMusic,
            c.cycleStartMusic,
            c.cycleEndMusic
        ),
        (3.5, 3., 3., 6.)
    );
    assert_eq!(
        (c.projectTimeSamples, c.continousTimeSamples),
        (96000, 12345)
    );
    for f in [
        kPlaying,
        kTempoValid,
        kCycleActive,
        kCycleValid,
        kTimeSigValid,
        kBarPositionValid,
        kProjectTimeMusicValid,
    ] {
        assert_ne!(c.state & f as u32, 0);
    }
    t.playing = false;
    t.loop_beats = [0.; 2];
    t.bpm = 80.;
    apply_transport(&mut c, t);
    assert_eq!(c.state & (kPlaying | kCycleActive | kCycleValid) as u32, 0);
    assert_eq!(c.projectTimeMusic, 3.5);
}
