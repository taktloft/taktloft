// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded SPSC exchange. A worker gets one MAX_BLOCK of lookahead, no waits
//! on a live callback. Packets keep their sample time across variable block sizes.
use super::mapping::{COUNT, Mapping};
use audio::{Event, EventKind as K, MAX_BLOCK, Processor};
use std::{
    any::Any,
    sync::{
        Arc,
        atomic::{
            AtomicBool, AtomicU32 as Word,
            Ordering::{Acquire, Relaxed, Release},
        },
    },
    time::{Duration, Instant},
};
const EVENTS: usize = 512;
pub const PIPE: u32 = MAX_BLOCK as u32;

#[repr(C)]
pub struct Packet {
    params: [[Word; 2]; 256],
    count: Word,
    clock: [std::sync::atomic::AtomicU64; 9],
    at: Word,
    n: Word,
    events: Word,
    restart: Word,
    midi: [[Word; 5]; EVENTS],
    audio: [[Word; 2]; MAX_BLOCK],
    keyed: Word,
    key: [[Word; 2]; MAX_BLOCK],
}
fn encode(e: &Event) -> [u32; 5] {
    let [kind, a, b, c] = match e.kind {
        K::NoteOn {
            channel,
            key,
            velocity,
        } => [1, channel.into(), key.into(), velocity.to_bits()],
        K::NoteOff { channel, key } => [2, channel.into(), key.into(), 0],
        K::PitchBend { channel, semitones } => [3, channel.into(), 0, semitones.to_bits()],
        K::Expression { channel, value } => [4, channel.into(), 0, value.to_bits()],
        K::Action { index } => [5, index, 0, 0],
        K::Preset { bank, program } => [6, bank.into(), program.into(), 0],
        K::Sustain { channel, on } => [7, channel.into(), 0, on.into()],
        K::AllNotesOff => [0; 4],
    };
    [e.frame, kind, a, b, c]
}
fn decode(row: &[Word; 5]) -> Event {
    let [frame, kind, a, b, c] = row.each_ref().map(|w| w.load(Relaxed));
    let channel = a as u8;
    let key = b as u8;
    Event {
        frame,
        kind: match kind {
            1 => K::NoteOn {
                channel,
                key,
                velocity: f32::from_bits(c),
            },
            2 => K::NoteOff { channel, key },
            3 => K::PitchBend {
                channel,
                semitones: f32::from_bits(c),
            },
            4 => K::Expression {
                channel,
                value: f32::from_bits(c),
            },
            5 => K::Action { index: a },
            6 => K::Preset {
                bank: a as u8,
                program: key,
            },
            7 => K::Sustain {
                channel,
                on: c != 0,
            },
            _ => K::AllNotesOff,
        },
    }
}
impl Packet {
    fn set_time(&self, t: audio::Transport) {
        let data = [
            t.bpm,
            t.seconds,
            t.beats,
            t.bar_start,
            t.loop_beats[0],
            t.loop_beats[1],
            t.loop_seconds[0],
            t.loop_seconds[1],
        ];
        for (word, value) in self.clock.iter().zip(data) {
            word.store(value.to_bits(), Relaxed);
        }
        self.clock[8].store(
            t.bar as u32 as u64
                | (t.numerator as u64) << 32
                | (t.denominator as u64) << 40
                | (t.playing as u64) << 48,
            Relaxed,
        );
    }
    fn time(&self) -> Option<audio::Transport> {
        let get = |i: usize| f64::from_bits(self.clock[i].load(Relaxed));
        let meta = self.clock[8].load(Relaxed);
        (get(0) > 0.).then(|| audio::Transport {
            bpm: get(0),
            seconds: get(1),
            beats: get(2),
            bar_start: get(3),
            loop_beats: [get(4), get(5)],
            loop_seconds: [get(6), get(7)],
            bar: meta as i32,
            numerator: (meta >> 32) as u8,
            denominator: (meta >> 40) as u8,
            playing: meta >> 48 != 0,
        })
    }
    fn write(&self, l: &[f32], r: &[f32]) {
        for ((a, b), out) in l.iter().zip(r).zip(&self.audio) {
            out[0].store(a.to_bits(), Relaxed);
            out[1].store(b.to_bits(), Relaxed);
        }
    }
    fn sample(&self, i: usize) -> [f32; 2] {
        self.audio[i]
            .each_ref()
            .map(|w| f32::from_bits(w.load(Relaxed)))
    }
}
pub struct Proxy {
    outputs: Vec<String>,
    mono_outputs: u64,
    returns: Option<super::mapping::Returns>,
    pairs: Vec<[Vec<f32>; 2]>,
    pub page: Arc<Mapping>,
    pub fault: Arc<AtomicBool>,
    pub name: String,
    automation: Vec<(u32, f32)>,
    transport: audio::Transport,
    has_key: bool,
    key: Option<usize>,
    read: u32,
    write: u32,
    time: u32,
    restart: bool,
    offline: bool,
    dry: [[f32; 2]; MAX_BLOCK],
    missed: usize,
}
impl Proxy {
    pub fn new(
        page: Arc<Mapping>,
        fault: Arc<AtomicBool>,
        name: String,
        has_key: bool,
        outputs: Vec<String>,
        mono_outputs: u64,
        returns: Option<super::mapping::Returns>,
    ) -> Self {
        Self {
            page,
            fault,
            name,
            pairs: (0..outputs.len())
                .map(|_| [vec![0.; MAX_BLOCK], vec![0.; MAX_BLOCK]])
                .collect(),
            outputs,
            mono_outputs,
            returns,
            automation: Vec::with_capacity(256),
            transport: Default::default(),
            has_key,
            key: None,
            read: 0,
            write: 0,
            time: 0,
            restart: true,
            offline: false,
            dry: [[0.; 2]; MAX_BLOCK],
            missed: 0,
        }
    }
}
impl Processor for Proxy {
    fn mono_outputs(&self) -> u64 {
        self.mono_outputs
    }
    fn output_names(&self) -> &[String] {
        &self.outputs
    }
    fn output(&self, i: usize) -> Option<(&[f32], &[f32])> {
        let pair = self.pairs.get(i)?;
        Some((&pair[0], &pair[1]))
    }
    fn has_sidechain(&self) -> bool {
        self.has_key
    }
    fn sidechain(&mut self, l: &[f32], r: &[f32]) {
        if !self.has_key
            || self.write.wrapping_sub(self.page.completed.load(Acquire)) >= COUNT as u32
            || self.write.wrapping_sub(self.read) >= COUNT as u32
        {
            return;
        }
        let packet = &self.page.packets[self.write as usize % COUNT];
        for ((a, b), out) in l.iter().zip(r).zip(&packet.key) {
            out[0].store(a.to_bits(), Relaxed);
            out[1].store(b.to_bits(), Relaxed);
        }
        self.key = Some(l.len());
    }
    fn automate(&mut self, id: u32, v: f64) {
        if self.automation.len() < 256 {
            self.automation.push((id, v as f32))
        }
    }
    fn set_transport(&mut self, time: audio::Transport) {
        self.transport = time;
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn latency_frames(&self) -> Option<u32> {
        Some(if self.fault.load(Acquire) {
            0
        } else {
            self.page
                .latency
                .load(Relaxed)
                .saturating_add(if self.offline { 0 } else { PIPE })
        })
    }
    fn start(&mut self) {
        self.read = self.write;
        self.time = 0;
        self.restart = true;
        self.missed = 0;
        self.dry.fill([0.; 2]);
    }
    fn set_offline(&mut self, v: bool) {
        self.offline = v;
    }
    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        for pair in &mut self.pairs {
            for c in pair {
                c[..left.len()].fill(0.);
            }
        }
        if self.fault.load(Acquire) || left.is_empty() {
            return;
        }
        let page = &self.page;
        let n = left.len();
        // Keep outstanding packets owned by the worker even across a graph restart.
        let completed = page.completed.load(Acquire);
        if self.write.wrapping_sub(self.read) >= COUNT as u32
            || self.write.wrapping_sub(completed) >= COUNT as u32
        {
            self.fault.store(true, Release);
            return;
        }
        let packet = &page.packets[self.write as usize % COUNT];
        packet
            .keyed
            .store((self.key.take() == Some(n)) as u32, Relaxed);
        packet.count.store(self.automation.len() as u32, Relaxed);
        for (entry, (id, v)) in packet.params.iter().zip(self.automation.drain(..)) {
            entry[0].store(id, Relaxed);
            entry[1].store(v.to_bits(), Relaxed);
        }
        packet.set_time(self.transport);
        packet.at.store(self.time, Relaxed);
        packet.n.store(n as u32, Relaxed);
        packet.restart.store(self.restart as u32, Relaxed);
        self.restart = false;
        packet
            .events
            .store(events.len().min(EVENTS) as u32, Relaxed);
        for (row, e) in packet.midi.iter().zip(events) {
            for (dst, word) in row.iter().zip(encode(e)) {
                dst.store(word, Relaxed);
            }
        }
        packet.write(left, right);
        self.write = self.write.wrapping_add(1);
        page.submitted.store(self.write, Release);
        page.wake();
        if self.offline {
            let deadline = Instant::now() + Duration::from_secs(3);
            while page.completed.load(Acquire) != self.write {
                if self.fault.load(Acquire) || Instant::now() >= deadline {
                    self.fault.store(true, Release);
                    return;
                }
                std::thread::yield_now();
            }
        }
        let done = page.completed.load(Acquire);
        let mut missed = 0;
        for (frame, (a, b)) in left.iter_mut().zip(right).enumerate() {
            let t = self.time.wrapping_sub(if self.offline { 0 } else { PIPE });
            let mut arrived = false;
            let mut out =
                std::mem::replace(&mut self.dry[self.time as usize % MAX_BLOCK], [*a, *b]);
            while self.write.wrapping_sub(self.read) > 0
                && done.wrapping_sub(self.read) as usize <= COUNT
                && self.read != done
            {
                let ready = &page.packets[self.read as usize % COUNT];
                let i = t.wrapping_sub(ready.at.load(Relaxed)) as i32;
                if i < 0 {
                    break;
                }
                let len = ready.n.load(Relaxed).min(PIPE) as i32;
                if i >= len {
                    self.read = self.read.wrapping_add(1);
                    continue;
                }
                arrived = true;
                out = ready.sample(i as usize);
                if let Some(extra) = &self.returns {
                    let block = extra.block(self.read);
                    for (dst, samples) in self.pairs.iter_mut().zip(block) {
                        let src = &samples[i as usize];
                        dst[0][frame] = f32::from_bits(src[0].load(Relaxed));
                        dst[1][frame] = f32::from_bits(src[1].load(Relaxed));
                    }
                }
                if i + 1 == len {
                    self.read = self.read.wrapping_add(1)
                }
                break;
            }
            if !arrived && self.time >= PIPE {
                missed += 1;
            }
            [*a, *b] = out;
            self.time = self.time.wrapping_add(1);
        }
        self.missed = if missed == n { self.missed + n } else { 0 };
        if self.missed >= 16384 {
            self.fault.store(true, Release);
        }
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

pub fn run(
    page: Arc<Mapping>,
    mut processor: Box<dyn Processor>,
    quit: Arc<AtomicBool>,
    returns: Option<super::mapping::Returns>,
) -> Box<dyn Processor> {
    let mut l = [0.; MAX_BLOCK];
    let mut r = l;
    let (mut kl, mut kr) = (l, l);
    let mut keyed = false;
    let mut events = Vec::with_capacity(EVENTS);
    let mut seq = 0u32;
    let mut started = false;
    audio::set_audio_thread(true);
    'worker: while !quit.load(Acquire) {
        if page.submitted.load(Acquire) == seq {
            page.wait();
            if page.submitted.load(Acquire) == seq {
                processor.idle();
            }
            continue;
        }
        let packet = &page.packets[seq as usize % COUNT];
        let n = packet.n.load(Relaxed).min(PIPE) as usize;
        let want = packet.keyed.load(Relaxed) != 0;
        if want != keyed {
            if started {
                processor.stop();
                started = false;
            }
            page.switch_key.store(if want { 2 } else { 1 }, Release);
            while page.switch_key.load(Acquire) != 0 && !quit.load(Acquire) {
                std::thread::sleep(Duration::from_micros(250));
            }
            if quit.load(Acquire) {
                break;
            }
            keyed = want;
        }
        if packet.restart.load(Relaxed) != 0 || !started {
            if started {
                processor.stop()
            }
            processor.start();
            started = true;
        }
        events.clear();
        for row in packet
            .midi
            .iter()
            .take(packet.events.load(Relaxed) as usize)
        {
            events.push(decode(row));
        }
        for i in 0..n {
            [l[i], r[i]] = packet.sample(i);
        }
        for entry in packet
            .params
            .iter()
            .take(packet.count.load(Relaxed) as usize)
        {
            processor.automate(
                entry[0].load(Relaxed),
                f32::from_bits(entry[1].load(Relaxed)) as f64,
            );
        }
        if let Some(time) = packet.time() {
            processor.set_transport(time);
        }
        if keyed {
            for i in 0..n {
                [kl[i], kr[i]] = packet.key[i]
                    .each_ref()
                    .map(|x| f32::from_bits(x.load(Relaxed)));
            }
            processor.sidechain(&kl[..n], &kr[..n]);
        }
        processor.process(&events, &mut l[..n], &mut r[..n]);
        // Never let one bad processor poison the shared mix or its delay lines.
        if l[..n].iter().chain(&r[..n]).any(|v| !v.is_finite()) {
            break;
        }
        packet.write(&l[..n], &r[..n]);
        if let Some(extra) = &returns {
            for (index, dst) in extra.block(seq).iter().enumerate() {
                let pair = processor.output(index);
                for (i, s) in dst[..n].iter().enumerate() {
                    let (a, b) = pair.map_or((0., 0.), |(a, b)| (a[i], b[i]));
                    if !a.is_finite() || !b.is_finite() {
                        break 'worker;
                    }
                    s[0].store(a.to_bits(), Relaxed);
                    s[1].store(b.to_bits(), Relaxed);
                }
            }
        }
        seq = seq.wrapping_add(1);
        page.completed.store(seq, Release);
    }
    if started {
        processor.stop()
    }
    audio::set_audio_thread(false);
    processor
}

#[cfg(test)]
mod tests {
    use super::super::mapping::Returns;
    use super::*;
    struct Split([Vec<f32>; 4]);
    impl Processor for Split {
        fn name(&self) -> &str {
            "Separate returns"
        }
        fn process(&mut self, _: &[Event], l: &mut [f32], r: &mut [f32]) {
            for (i, c) in self.0.iter_mut().enumerate() {
                for (out, x) in c.iter_mut().zip(l.iter()) {
                    *out = *x * (i + 2) as f32;
                }
            }
            r.copy_from_slice(l);
        }
        fn output(&self, i: usize) -> Option<(&[f32], &[f32])> {
            Some((&self.0[2 * i], &self.0[2 * i + 1]))
        }
        fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
            self
        }
    }
    #[test]
    fn every_event_reaches_the_other_process_as_it_was() {
        let channel = 9;
        for kind in [
            K::NoteOn {
                channel,
                key: 60,
                velocity: 0.7,
            },
            K::NoteOff { channel, key: 60 },
            K::PitchBend {
                channel,
                semitones: -1.5,
            },
            K::Expression {
                channel,
                value: 0.25,
            },
            K::Action { index: 300 },
            K::Preset {
                bank: 128,
                program: 7,
            },
            K::Sustain { channel, on: true },
            K::Sustain { channel, on: false },
            K::AllNotesOff,
        ] {
            let event = Event { frame: 77, kind };
            assert_eq!(decode(&encode(&event).map(Word::new)), event);
        }
    }

    #[test]
    fn separate_pairs_survive_packet_wrap_and_variable_blocks() {
        let id = format!("Taktloft-{}-pair-test", std::process::id());
        let host = Arc::new(Mapping::open(&id, true).unwrap());
        let child = Arc::new(Mapping::open(&id, false).unwrap());
        let out = Returns::open(&child, 2, true).unwrap();
        let input = Returns::open(&host, 2, false).unwrap();
        let end = Arc::new(AtomicBool::new(false));
        let flag = end.clone();
        let dsp = std::thread::spawn(move || {
            run(
                child,
                Box::new(Split(std::array::from_fn(|_| vec![0.; MAX_BLOCK]))),
                flag,
                out,
            )
        });
        let mut p = Proxy::new(
            host.clone(),
            Arc::new(AtomicBool::new(false)),
            String::new(),
            false,
            vec!["A".into(), "B".into()],
            4,
            input,
        );
        assert_eq!(p.mono_outputs(), 4);
        p.set_offline(true);
        p.start();
        for block in 0..COUNT * 2 + 3 {
            let n = [1, 37, 128, 1024, 503][block % 5];
            let mut l = vec![block as f32 + 1.; n];
            let mut r = vec![0.; n];
            p.process(&[], &mut l, &mut r);
            assert_eq!(r, l);
            for k in 0..2 {
                let (a, b) = p.output(k).unwrap();
                for i in 0..n {
                    assert_eq!(a[i], l[i] * (2 * k + 2) as f32);
                    assert_eq!(b[i], l[i] * (2 * k + 3) as f32);
                }
            }
        }
        end.store(true, Release);
        host.wake();
        drop(dsp.join().unwrap());
    }
}
