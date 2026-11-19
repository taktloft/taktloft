// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player makes no allocation on the audio thread (plan §12.1).

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use audio::{Event, EventKind, Processor};
use sampler::{KitInstrument, MAX_VOICES, SampleSource, load_sfz_text};

#[global_allocator]
static ALLOC: audio::CountingAllocator = audio::CountingAllocator;

struct Mem(HashMap<String, Vec<u8>>);

impl SampleSource for Mem {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        self.0
            .get(path)
            .cloned()
            .ok_or_else(|| std::io::Error::other("not found"))
    }
}

fn wav(frames: usize, channels: u16, rate: u32) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut out = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(&mut out, spec).unwrap();
    for i in 0..frames * usize::from(channels) {
        w.write_sample(((i * 37) % 20000) as i16 - 10000).unwrap();
    }
    w.finalize().unwrap();
    out.into_inner()
}

#[test]
fn processing_does_not_allocate() {
    let mem = Mem(HashMap::from([
        ("long.wav".to_string(), wav(60_000, 2, 44100)),
        ("short.wav".to_string(), wav(3_000, 1, 44100)),
    ]));
    // Layers, round robins, a random pair, chokes, a voice limit and an envelope.
    let sfz = "<group> lokey=0 hikey=127 loop_mode=one_shot\n\
        <region> lovel=1 hivel=64 seq_length=2 seq_position=1 sample=long.wav group=1 off_by=2\n\
        <region> lovel=1 hivel=64 seq_length=2 seq_position=2 sample=short.wav group=1 off_by=2\n\
        <region> lovel=65 hivel=127 lorand=0 hirand=0.5 sample=short.wav group=2 off_by=1 note_polyphony=3\n\
        <region> lovel=65 hivel=127 lorand=0.5 hirand=1.01 sample=long.wav ampeg_attack=0.005 ampeg_decay=0.1 ampeg_sustain=40 tune=200\n\
        <region> key=97 sample=*silence group=2";
    let kit = Arc::new(load_sfz_text(sfz, &mem).unwrap());
    let mut inst = KitInstrument::new(&kit, 48000);
    let (mut l, mut r) = (vec![0.0f32; 128], vec![0.0f32; 128]);

    let mut state = 12345u32;
    let mut rand = move |n: u32| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 8) % n
    };
    let mut events: Vec<Event> = Vec::with_capacity(32);
    let mut peak = 0;

    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    for block in 0..2000 {
        events.clear();
        let mut frame = 0;
        for _ in 0..rand(6) {
            frame += rand(20);
            let key = rand(100) as u8;
            let kind = match rand(8) {
                0 => EventKind::NoteOff { channel: 9, key },
                1 => EventKind::NoteOn {
                    channel: 9,
                    key: 97,
                    velocity: 0.8,
                },
                _ => EventKind::NoteOn {
                    channel: 9,
                    key,
                    velocity: rand(100) as f32 / 100.0,
                },
            };
            events.push(Event { frame, kind });
        }
        if block % 100 == 99 {
            events.push(Event {
                frame: 100,
                kind: EventKind::AllNotesOff,
            });
        }
        inst.process(&events, &mut l, &mut r);
        peak = peak.max(inst.active_voices());
    }
    let allocations = audio::audio_thread_allocations() - before;
    audio::set_audio_thread(false);
    assert_eq!(allocations, 0);
    assert!(peak > 20 && peak <= MAX_VOICES, "peak voices {peak}");
    assert!(l.iter().all(|v| v.is_finite()));
}
