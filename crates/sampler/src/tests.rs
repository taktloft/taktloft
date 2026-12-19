// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::sync::Arc;

use audio::{Event, EventKind, Processor};

use crate::sfz;
use crate::*;

const BLOCK: usize = 128;

/// Sample files held in memory.
struct Mem(HashMap<String, Vec<u8>>);

impl SampleSource for Mem {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        self.0
            .get(path)
            .cloned()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "not found"))
    }
}

fn wav16(samples: &[i16], channels: u16, rate: u32) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut out = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(&mut out, spec).unwrap();
    for &s in samples {
        w.write_sample(s).unwrap();
    }
    w.finalize().unwrap();
    out.into_inner()
}

/// `frames` frames of the constant `value` (full scale = 32768), mono, 44.1 kHz.
fn constant(value: i16, frames: usize) -> Vec<u8> {
    wav16(&vec![value; frames], 1, 44100)
}

fn sine(freq: f64, rate: u32, seconds: f64, amp: f64) -> Vec<i16> {
    (0..(rate as f64 * seconds) as usize)
        .map(|i| {
            (amp * 32767.0 * (2.0 * std::f64::consts::PI * freq * i as f64 / rate as f64).sin())
                .round() as i16
        })
        .collect()
}

fn flac(samples: &[i16], channels: usize, rate: u32) -> Vec<u8> {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    let pcm: Vec<i32> = samples.iter().map(|&s| i32::from(s)).collect();
    let config = flacenc::config::Encoder::default().into_verified().unwrap();
    let source = flacenc::source::MemSource::from_samples(&pcm, channels, 16, rate as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size).unwrap();
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream.write(&mut sink).unwrap();
    sink.as_slice().to_vec()
}

fn kit(sfz_text: &str, files: &[(&str, Vec<u8>)]) -> Arc<Kit> {
    let mem = Mem(files
        .iter()
        .map(|(n, b)| (n.to_string(), b.clone()))
        .collect());
    Arc::new(load_sfz_text(sfz_text, &mem).unwrap())
}

fn note_on(key: u8, velocity: f32) -> EventKind {
    EventKind::NoteOn {
        channel: 9,
        key,
        velocity,
    }
}

fn note_off(key: u8) -> EventKind {
    EventKind::NoteOff { channel: 9, key }
}

/// Renders `frames` frames in blocks of 128; events are (absolute frame, kind), sorted.
fn render(
    inst: &mut KitInstrument,
    events: &[(usize, EventKind)],
    frames: usize,
) -> (Vec<f32>, Vec<f32>) {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let mut start = 0;
    while start < frames {
        let len = BLOCK.min(frames - start);
        let block: Vec<Event> = events
            .iter()
            .filter(|(f, _)| (start..start + len).contains(f))
            .map(|&(f, kind)| Event {
                frame: (f - start) as u32,
                kind,
            })
            .collect();
        let (mut l, mut r) = (vec![0.0; len], vec![0.0; len]);
        inst.process(&block, &mut l, &mut r);
        left.extend(l);
        right.extend(r);
        start += len;
    }
    (left, right)
}

/// The first output value of each of `count` hits of `key`, 256 frames apart.
fn hit_values(inst: &mut KitInstrument, key: u8, velocity: f32, count: usize) -> Vec<f32> {
    (0..count)
        .map(|_| {
            let (l, _) = render(inst, &[(0, note_on(key, velocity))], 256);
            l[10]
        })
        .collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// Frequency of a sine in `signal` from its positive-going zero crossings.
fn frequency(signal: &[f32], rate: f64) -> f64 {
    let mut crossings = Vec::new();
    for i in 1..signal.len() {
        if signal[i - 1] < 0.0 && signal[i] >= 0.0 {
            crossings
                .push(i as f64 - 1.0 + f64::from(-signal[i - 1] / (signal[i] - signal[i - 1])));
        }
    }
    let periods = (crossings.len() - 1) as f64;
    rate * periods / (crossings[crossings.len() - 1] - crossings[0])
}

fn db(x: f32) -> f32 {
    20.0 * x.abs().max(1e-12).log10()
}

// ---- Parser ----

#[test]
fn parser_inherits_headers_in_order() {
    let p = sfz::parse(
        "<control> default_path=samples\\\n\
         <global> volume=-3 pan=10\n\
         <master> volume=-6\n\
         <group> lovel=1 hivel=64 volume=-9\n\
         <region> sample=a.wav key=36\n\
         <region> sample=b.wav key=37 volume=-1\n\
         <group> lovel=65\n\
         <region> sample=c.wav key=36",
    );
    assert_eq!(p.regions.len(), 3);
    assert_eq!(p.default_path, "samples/");
    assert_eq!(p.regions[0].sample, "samples/a.wav");
    assert_eq!((p.regions[0].volume, p.regions[0].pan), (-9.0, 10.0));
    assert_eq!(p.regions[1].volume, -1.0);
    // A new group starts from the master again.
    assert_eq!(
        (p.regions[2].volume, p.regions[2].lovel, p.regions[2].hivel),
        (-6.0, 65, 127)
    );
    assert_eq!(
        (
            p.regions[0].lokey,
            p.regions[0].hikey,
            p.regions[0].keycenter
        ),
        (36, 36, 36)
    );
}

#[test]
fn parser_comments_note_names_and_spaces() {
    let p = sfz::parse(
        "// a comment\n<region> /* block\ncomment */ sample=My Drums/snare hit 1.wav lokey=c4 hikey=d#4 // end\n\
         <region> sample=x.wav key=db3 pitch_keycenter=a-1",
    );
    assert_eq!(p.regions[0].sample, "My Drums/snare hit 1.wav");
    assert_eq!((p.regions[0].lokey, p.regions[0].hikey), (60, 63));
    assert_eq!(p.regions[1].lokey, 49);
    assert_eq!(p.regions[1].keycenter, 9);
    assert_eq!(sfz::parse_key("c-1"), Some(0));
    assert_eq!(sfz::parse_key("g9"), Some(127));
    assert_eq!(sfz::parse_key("h4"), None);
}

#[test]
fn parser_silence_warnings_and_dropped_regions() {
    let p = sfz::parse(
        "#define $KEY 36\n<curve> curve_index=1 v000=0\n<effect> type=reverb\n\
         <region> sample=*silence key=97 group=12\n\
         <region> sample=a.wav key=36 bogus_opcode=1 bogus_opcode=2\n\
         <region> sample=r.wav key=36 trigger=release\n\
         <region> sample=l.wav key=36 loop_mode=loop_continuous\n\
         <region> key=40",
    );
    assert_eq!(p.regions.len(), 3);
    assert!(p.regions[0].silence);
    assert_eq!(p.regions[1].sample, "a.wav");
    let all = p.warnings.join("\n");
    assert!(all.contains("#define"));
    assert!(all.contains("<curve>") && all.contains("<effect>"));
    assert_eq!(all.matches("bogus_opcode").count(), 1);
    assert!(all.contains("trigger=release"));
    assert!(all.contains("loop_continuous"));
    assert!(all.contains("without a sample"));
    // Opcodes of a skipped header don't leak into the next region.
    assert!(!all.contains("curve_index"));
}

// ---- Selecting regions ----

#[test]
fn velocity_layers_pick_the_right_region() {
    let k = kit(
        "<group> amp_veltrack=0 key=36\n\
         <region> sample=a.wav lovel=1 hivel=40\n\
         <region> sample=b.wav lovel=41 hivel=90\n\
         <region> sample=c.wav lovel=91 hivel=127",
        &[
            ("a.wav", constant(8192, 200)),
            ("b.wav", constant(16384, 200)),
            ("c.wav", constant(24576, 200)),
        ],
    );
    let mut inst = KitInstrument::new(&k, 44100);
    assert!(near(hit_values(&mut inst, 36, 0.2, 1)[0], 0.25));
    assert!(near(hit_values(&mut inst, 36, 0.5, 1)[0], 0.5));
    assert!(near(hit_values(&mut inst, 36, 0.9, 1)[0], 0.75));
    // Other keys play nothing.
    assert_eq!(hit_values(&mut inst, 37, 0.9, 1)[0], 0.0);
}

fn round_robin_kit() -> Arc<Kit> {
    kit(
        "<group> amp_veltrack=0 key=38 seq_length=3\n\
         <region> sample=a.wav seq_position=1\n\
         <region> sample=b.wav seq_position=2\n\
         <region> sample=c.wav seq_position=3",
        &[
            ("a.wav", constant(8192, 100)),
            ("b.wav", constant(16384, 100)),
            ("c.wav", constant(24576, 100)),
        ],
    )
}

#[test]
fn round_robin_cycles() {
    let mut inst = KitInstrument::new(&round_robin_kit(), 44100);
    let v = hit_values(&mut inst, 38, 0.7, 6);
    for (got, want) in v.iter().zip([0.25, 0.5, 0.75, 0.25, 0.5, 0.75]) {
        assert!(near(*got, want), "{v:?}");
    }
}

#[test]
fn round_robin_counts_per_velocity_layer() {
    // Two layers with two round robins each: hits alternating between the layers still walk
    // through both positions of each layer.
    let k = kit(
        "<global> amp_veltrack=0 key=38 seq_length=2\n\
         <group> lovel=1 hivel=64\n<region> sample=a.wav seq_position=1\n<region> sample=b.wav seq_position=2\n\
         <group> lovel=65 hivel=127\n<region> sample=c.wav seq_position=1\n<region> sample=d.wav seq_position=2",
        &[
            ("a.wav", constant(4096, 100)),
            ("b.wav", constant(8192, 100)),
            ("c.wav", constant(16384, 100)),
            ("d.wav", constant(24576, 100)),
        ],
    );
    let mut inst = KitInstrument::new(&k, 44100);
    let mut got = Vec::new();
    for _ in 0..2 {
        got.push(hit_values(&mut inst, 38, 0.2, 1)[0]);
        got.push(hit_values(&mut inst, 38, 0.9, 1)[0]);
    }
    for (g, w) in got.iter().zip([0.125, 0.5, 0.25, 0.75]) {
        assert!(near(*g, w), "{got:?}");
    }
}

#[test]
fn random_ranges_are_even_and_reproducible() {
    let sfz = "<group> amp_veltrack=0 key=40\n\
         <region> sample=a.wav lorand=0 hirand=0.3333\n\
         <region> sample=b.wav lorand=0.3333 hirand=0.6666\n\
         <region> sample=c.wav lorand=0.6666 hirand=1.0001";
    let files = [
        ("a.wav", constant(8192, 100)),
        ("b.wav", constant(16384, 100)),
        ("c.wav", constant(24576, 100)),
    ];
    let k = kit(sfz, &files);
    let run = || hit_values(&mut KitInstrument::new(&k, 44100), 40, 0.7, 3000);
    let first = run();
    for want in [0.25, 0.5, 0.75] {
        let n = first.iter().filter(|v| near(**v, want)).count();
        assert!(n >= 750, "{want}: {n} of 3000");
    }
    assert_eq!(first, run());
}

// ---- Chokes and polyphony ----

#[test]
fn closed_hat_chokes_the_open_hat() {
    let k = kit(
        "<group> amp_veltrack=0 loop_mode=one_shot\n\
         <region> key=42 group=1 sample=closed.wav\n\
         <region> key=46 group=2 off_by=1 sample=open.wav",
        &[
            ("closed.wav", constant(8192, 20000)),
            ("open.wav", constant(16384, 40000)),
        ],
    );
    let mut inst = KitInstrument::new(&k, 48000);
    let events = [(0, note_on(46, 0.8)), (1000, note_on(42, 0.8))];
    let (l, _) = render(&mut inst, &events, 6000);
    // Before the closed hit only the open hat sounds (0.5, resampled constant).
    assert!(near(l[900], 0.5));
    assert!(near(l[1000 + 1], 0.25 + 0.5 * (1.0 - 1.0 / 288.0)));
    // 6 ms later (288 frames at 48 kHz) the open hat is silent: only the closed hat is left.
    for (i, &v) in l.iter().enumerate().take(5000).skip(1000 + 290) {
        assert!(near(v, 0.25), "frame {i}: {v}");
    }
    let tail = (0.5f32 - 0.25).abs();
    assert!(db(l[1300] - 0.25) < db(tail) - 60.0);
}

#[test]
fn silence_region_chokes_crashes() {
    let k = kit(
        "<group> amp_veltrack=0 loop_mode=one_shot\n\
         <region> key=49 group=11 off_by=12 sample=crash.wav\n\
         <region> key=97 group=12 sample=*silence",
        &[("crash.wav", constant(16384, 60000))],
    );
    assert!(k.keys()[97]);
    let mut inst = KitInstrument::new(&k, 48000);
    let (l, _) = render(
        &mut inst,
        &[(0, note_on(49, 0.8)), (2000, note_on(97, 0.8))],
        4000,
    );
    assert!(near(l[1999], 0.5));
    assert!(l[2000 + 290..].iter().all(|v| db(*v) < -60.0));
    assert_eq!(inst.active_voices(), 0);
}

#[test]
fn note_polyphony_releases_the_oldest() {
    let k = kit(
        "<group> amp_veltrack=0 loop_mode=one_shot key=60 note_polyphony=2\n<region> sample=a.wav",
        &[("a.wav", constant(6554, 40000))],
    );
    let mut inst = KitInstrument::new(&k, 44100);
    let events = [
        (0, note_on(60, 0.8)),
        (300, note_on(60, 0.8)),
        (600, note_on(60, 0.8)),
    ];
    let (l, _) = render(&mut inst, &events, 2000);
    let one = 6554.0 / 32768.0;
    assert!(near(l[500], 2.0 * one));
    // The third hit takes the first one's place: still two voices after the fade.
    assert!(near(l[1500], 2.0 * one), "{}", l[1500]);
}

#[test]
fn group_polyphony_limits_across_keys() {
    let k = kit(
        "<group> amp_veltrack=0 loop_mode=one_shot group=7 polyphony=2\n\
         <region> key=60 sample=a.wav\n<region> key=61 sample=a.wav\n<region> key=62 sample=a.wav",
        &[("a.wav", constant(6554, 40000))],
    );
    let mut inst = KitInstrument::new(&k, 44100);
    let events = [
        (0, note_on(60, 0.8)),
        (300, note_on(61, 0.8)),
        (600, note_on(62, 0.8)),
    ];
    let (l, _) = render(&mut inst, &events, 2000);
    let one = 6554.0 / 32768.0;
    assert!(near(l[500], 2.0 * one));
    assert!(near(l[1500], 2.0 * one));
}

#[test]
fn one_shot_ignores_note_off_and_no_loop_releases() {
    let k = kit(
        "<group> amp_veltrack=0\n\
         <region> key=60 loop_mode=one_shot sample=a.wav\n\
         <region> key=61 loop_mode=no_loop ampeg_release=0.1 sample=a.wav\n\
         <region> key=62 sample=a.wav",
        &[("a.wav", constant(16384, 44100))],
    );
    let run = |key: u8| {
        let mut inst = KitInstrument::new(&k, 44100);
        render(
            &mut inst,
            &[(0, note_on(key, 0.8)), (1000, note_off(key))],
            8000,
        )
        .0
    };
    let one_shot = run(60);
    assert!(near(one_shot[7000], 0.5));
    // 0.1 s release is -90 dB over 4410 frames: -45 dB after half of it.
    let released = run(61);
    let expect = 0.5 * 10f32.powf(-45.0 / 20.0);
    assert!(
        (released[1000 + 2205] / expect - 1.0).abs() < 0.1,
        "{}",
        released[1000 + 2205]
    );
    assert!(db(released[7000]) < -85.0);
    // No release time: a 6 ms fade, not a click.
    let cut = run(62);
    assert!(cut[1000 + 300].abs() < 1e-3);
    assert!(cut[1000 + 100] > 0.0 && cut[1000 + 100] < 0.5);
}

// ---- Pitch, gain, envelope ----

fn sine_kit(extra: &str) -> Arc<Kit> {
    let sine = wav16(&sine(441.0, 44100, 1.0, 0.5), 1, 44100);
    kit(
        &format!("<region> key=60 loop_mode=one_shot amp_veltrack=0 sample=s.wav {extra}"),
        &[("s.wav", sine)],
    )
}

fn measured(k: &Arc<Kit>, rate: u32) -> f64 {
    let mut inst = KitInstrument::new(k, rate);
    let (l, _) = render(&mut inst, &[(0, note_on(60, 0.8))], rate as usize * 6 / 10);
    frequency(&l[100..], f64::from(rate))
}

#[test]
fn pitch_follows_rate_tune_and_keytrack() {
    let plain = sine_kit("");
    for rate in [44100, 48000, 96000] {
        let f = measured(&plain, rate);
        assert!((f / 441.0 - 1.0).abs() < 0.001, "{rate}: {f}");
    }
    let octave = measured(&sine_kit("tune=1200"), 48000);
    assert!((octave / 882.0 - 1.0).abs() < 0.001, "{octave}");
    // Key 72 is an octave above the key center; keytrack 0 switches that off.
    let sine = wav16(&sine(441.0, 44100, 1.0, 0.5), 1, 44100);
    let k = kit(
        "<region> key=72 pitch_keycenter=60 pitch_keytrack=0 sample=s.wav",
        &[("s.wav", sine.clone())],
    );
    let mut inst = KitInstrument::new(&k, 44100);
    let (l, _) = render(&mut inst, &[(0, note_on(72, 0.8))], 20000);
    assert!((frequency(&l[100..], 44100.0) / 441.0 - 1.0).abs() < 0.001);
    let k = kit(
        "<region> key=72 pitch_keycenter=60 sample=s.wav",
        &[("s.wav", sine)],
    );
    let mut inst = KitInstrument::new(&k, 44100);
    let (l, _) = render(&mut inst, &[(0, note_on(72, 0.8))], 20000);
    assert!((frequency(&l[100..], 44100.0) / 882.0 - 1.0).abs() < 0.001);
}

#[test]
fn gain_velocity_volume_and_pan() {
    let files = [("a.wav", constant(16384, 2000))];
    let value = |opcodes: &str, velocity: f32| {
        let k = kit(
            &format!("<region> key=60 loop_mode=one_shot sample=a.wav {opcodes}"),
            &files,
        );
        let mut inst = KitInstrument::new(&k, 44100);
        render(&mut inst, &[(0, note_on(60, velocity))], 300)
    };
    // 0.5 times (64/127)^2 with the default velocity curve.
    let (l, r) = value("amp_veltrack=100", 64.0 / 127.0);
    let want = 0.5 * (64.0f32 / 127.0).powi(2);
    assert!(near(l[100], want) && near(r[100], want), "{}", l[100]);
    let (l, _) = value("amp_veltrack=0", 64.0 / 127.0);
    assert!(near(l[100], 0.5));
    let (l, _) = value("amp_veltrack=0 volume=-6", 1.0);
    assert!((l[100] / 0.5 - 0.501).abs() < 0.002);
    let (l, r) = value("amp_veltrack=0 pan=100", 1.0);
    assert!(l[100].abs() < 1e-6);
    assert!(r[100] > 0.5);
    let (l, r) = value("amp_veltrack=0 pan=-100", 1.0);
    assert!(l[100] > 0.5 && r[100].abs() < 1e-6);
}

#[test]
fn attack_ramp_and_offset() {
    let k = kit(
        "<group> amp_veltrack=0 loop_mode=one_shot\n\
         <region> key=60 ampeg_attack=0.01 sample=a.wav\n\
         <region> key=61 offset=100 sample=r.wav\n\
         <region> key=62 end=49 sample=a.wav",
        &[
            ("a.wav", constant(16384, 30000)),
            (
                "r.wav",
                wav16(
                    &(0..1000).map(|i| (i * 10) as i16).collect::<Vec<_>>(),
                    1,
                    44100,
                ),
            ),
        ],
    );
    let mut inst = KitInstrument::new(&k, 44100);
    let (l, _) = render(&mut inst, &[(0, note_on(60, 0.8))], 1000);
    // 441 frames of linear ramp to 0.5.
    assert!(near(l[220], 0.5 * 220.0 / 441.0));
    assert!(near(l[500], 0.5));
    let mut inst = KitInstrument::new(&k, 44100);
    let (l, _) = render(&mut inst, &[(0, note_on(61, 0.8))], 300);
    assert!((l[0] - 1000.0 / 32768.0).abs() < 1e-6 && (l[5] - 1050.0 / 32768.0).abs() < 1e-6);
    let mut inst = KitInstrument::new(&k, 44100);
    let (l, _) = render(&mut inst, &[(0, note_on(62, 0.8))], 300);
    assert!(near(l[49], 0.5) && l[50] == 0.0);
    assert_eq!(inst.active_voices(), 0);
}

#[test]
fn decay_to_sustain_and_all_notes_off() {
    let k = kit(
        "<region> key=60 amp_veltrack=0 ampeg_decay=0.05 ampeg_sustain=50 sample=a.wav",
        &[("a.wav", constant(16384, 44100))],
    );
    let mut inst = KitInstrument::new(&k, 44100);
    let (l, _) = render(
        &mut inst,
        &[(0, note_on(60, 0.8)), (10000, EventKind::AllNotesOff)],
        12000,
    );
    assert!(near(l[5000], 0.25));
    // 30 ms linear fade: gone after 1323 frames, not cut at once.
    assert!(l[10000 + 600] > 0.01 && l[10000 + 1400] == 0.0);
    assert_eq!(inst.active_voices(), 0);
}

// ---- Loading ----

#[test]
fn formats_decode_to_the_same_i16_data() {
    let sine = sine(330.0, 44100, 0.05, 0.7);
    let spec = |bits, format| hound::WavSpec {
        channels: 1,
        sample_rate: 44100,
        bits_per_sample: bits,
        sample_format: format,
    };
    let mut files: Vec<Vec<u8>> = vec![wav16(&sine, 1, 44100), flac(&sine, 1, 44100)];
    let mut out = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(&mut out, spec(24, hound::SampleFormat::Int)).unwrap();
    sine.iter()
        .for_each(|&s| w.write_sample(i32::from(s) << 8).unwrap());
    w.finalize().unwrap();
    files.push(out.into_inner());
    let mut out = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(&mut out, spec(32, hound::SampleFormat::Float)).unwrap();
    sine.iter()
        .for_each(|&s| w.write_sample(f32::from(s) / 32768.0).unwrap());
    w.finalize().unwrap();
    files.push(out.into_inner());
    for (i, bytes) in files.iter().enumerate() {
        let s = decode::decode(bytes).unwrap();
        assert_eq!(
            (s.channels, s.rate, s.frames),
            (1, 44100, sine.len()),
            "format {i}"
        );
        assert_eq!(s.audio(), &sine[..], "format {i}");
    }
}

#[test]
fn flac_stereo_keeps_the_channel_order() {
    let pairs: Vec<i16> = (0..2000).flat_map(|i| [i as i16, -(i as i16)]).collect();
    let s = decode::decode(&flac(&pairs, 2, 48000)).unwrap();
    assert_eq!((s.channels, s.rate, s.frames), (2, 48000, 2000));
    assert_eq!(s.audio(), &pairs[..]);
}

#[test]
fn missing_and_broken_samples_are_dropped_with_a_warning() {
    let mem = Mem([
        ("ok.wav".to_string(), constant(16384, 100)),
        ("bad.wav".to_string(), vec![1, 2, 3]),
    ]
    .into());
    let k = load_sfz_text(
        "<region> key=60 sample=ok.wav\n<region> key=61 sample=bad.wav\n<region> key=62 sample=gone.wav",
        &mem,
    )
    .unwrap();
    assert_eq!(k.info().regions, 1);
    assert_eq!(k.info().warnings.len(), 2);
    assert!(k.keys()[60] && !k.keys()[61]);
    assert!(matches!(
        load_sfz_text("<region> sample=gone.wav", &mem),
        Err(Error::Empty)
    ));
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("taktloft-sampler-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn load_reads_a_folder_an_sfz_and_a_zip() {
    let sfz_text = "<control> default_path=samples/\n<region> key=36 sample=kick.flac\n<region> key=38 sample=snare.wav";
    let kick = flac(&sine(60.0, 44100, 0.1, 0.5), 1, 44100);
    let snare = constant(16384, 500);

    let dir = temp_dir("kit");
    std::fs::create_dir_all(dir.join("samples")).unwrap();
    std::fs::write(dir.join("kit.sfz"), sfz_text).unwrap();
    std::fs::write(dir.join("samples/kick.flac"), &kick).unwrap();
    std::fs::write(dir.join("samples/snare.wav"), &snare).unwrap();

    let by_folder = load(&dir).unwrap();
    let by_sfz = load(&dir.join("kit.sfz")).unwrap();

    let zip_path = dir.join("kit.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("kit.sfz", options).unwrap();
    zip.write_all(sfz_text.as_bytes()).unwrap();
    zip.start_file("samples/kick.flac", options).unwrap();
    zip.write_all(&kick).unwrap();
    zip.start_file("samples/snare.wav", options).unwrap();
    zip.write_all(&snare).unwrap();
    zip.finish().unwrap();
    let by_zip = load(&zip_path).unwrap();

    for k in [&by_folder, &by_sfz, &by_zip] {
        let info = k.info();
        assert_eq!((info.regions, info.samples), (2, 2));
        assert_eq!(info.frames, 4410 + 500);
        assert!(k.keys()[36] && k.keys()[38] && !k.keys()[37]);
    }
    assert_eq!(by_zip.info().name, "kit");
    // Two .sfz files in one folder are ambiguous.
    std::fs::write(dir.join("other.sfz"), sfz_text).unwrap();
    assert!(matches!(load(&dir), Err(Error::NoSfz(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- Limits ----

#[test]
fn many_overlapping_notes_stay_within_the_voice_limit() {
    let k = kit(
        "<region> key=36 lokey=0 hikey=127 loop_mode=one_shot sample=a.wav",
        &[("a.wav", constant(1000, 44100))],
    );
    let mut inst = KitInstrument::new(&k, 44100);
    let events: Vec<_> = (0..200)
        .map(|i| (i * 5, note_on((i % 100) as u8, 0.7)))
        .collect();
    let mut peak = 0;
    for chunk in (0..1000).step_by(BLOCK) {
        let evs: Vec<_> = events
            .iter()
            .filter(|(f, _)| (chunk..chunk + BLOCK).contains(f))
            .copied()
            .collect();
        let mut part = events_to_block(&evs, chunk);
        let (mut l, mut r) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
        inst.process(&part, &mut l, &mut r);
        part.clear();
        peak = peak.max(inst.active_voices());
        assert!(inst.active_voices() <= MAX_VOICES);
    }
    assert_eq!(peak, MAX_VOICES);
}

fn events_to_block(events: &[(usize, EventKind)], start: usize) -> Vec<Event> {
    events
        .iter()
        .map(|&(f, kind)| Event {
            frame: (f - start) as u32,
            kind,
        })
        .collect()
}

#[test]
fn render_cost_stays_small() {
    // A coarse guard against an accidental slowdown (like `play_work_stays_fast`): 64 voices
    // for 1,000 blocks of 128 frames (0.23 s in a debug build, limit about 8x that). The audiocheck report has the real figure.
    let sine = wav16(&sine(200.0, 44100, 8.0, 0.2), 1, 44100);
    let k = kit(
        "<region> lokey=0 hikey=127 loop_mode=one_shot sample=s.wav",
        &[("s.wav", sine)],
    );
    let mut inst = KitInstrument::new(&k, 48000);
    let (mut l, mut r) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
    let events: Vec<Event> = (0..64)
        .map(|i| Event {
            frame: i,
            kind: note_on(i as u8, 0.7),
        })
        .collect();
    let start = std::time::Instant::now();
    inst.process(&events, &mut l, &mut r);
    for _ in 1..1000 {
        inst.process(&[], &mut l, &mut r);
    }
    let elapsed = start.elapsed();
    assert_eq!(inst.active_voices(), 64);
    assert!(elapsed < std::time::Duration::from_secs(2), "{elapsed:?}");
}

#[test]
fn drum_fader_changes_audio_without_changing_velocity_layer() {
    let k = round_robin_kit();
    let mut inst = KitInstrument::new(&k, 44100);
    let mut gains = [1.; 128];
    gains[38] = 0.5;
    inst.drum_gains(Some(&gains));
    let (l, _) = render(&mut inst, &[(0, note_on(38, 0.7))], 128);
    assert!(near(l[10], 0.125));
    let levels = inst.drum_levels().unwrap();
    assert!(near(levels[38][0][0], 0.125));
    assert_eq!(levels[36][0], [0.; 2]);
}

#[test]
fn two_rows_playing_the_same_key_keep_their_own_meter_and_gain() {
    let mut inst = KitInstrument::new(&round_robin_kit(), 44100);
    let mut keys = std::array::from_fn(|i| i as u8);
    keys[7] = 38;
    inst.drum_keys(Some(&keys));
    let mut gains = [1.; 128];
    gains[38] = 0.;
    inst.drum_gains(Some(&gains));
    let (l, _) = render(
        &mut inst,
        &[(0, note_on(38, 0.7)), (0, note_on(7, 0.7))],
        128,
    );
    assert!(near(l[10], 0.5));
    let levels = inst.drum_levels().unwrap();
    assert!(near(levels[7][0][0], 0.5));
    assert_eq!(levels[38][0], [0.; 2]);
}

#[test]
fn kick_centres_before_its_strip_and_is_not_also_in_the_sum() {
    let k = kit(
        "<region> key=36 pan=70 loop_mode=one_shot sample=a.wav",
        &[("a.wav", constant(16384, 2000))],
    );
    let mut inst = KitInstrument::new(&k, 44100);
    inst.split_drums(1 << 36);
    let (l, r) = render(
        &mut inst,
        &[(12, note_on(36, 1.)), (61, note_on(36, 0.5))],
        128,
    );
    assert!(l.iter().chain(&r).all(|s| *s == 0.));
    let (l, r) = inst.output(164).unwrap();
    assert!(l[..12].iter().all(|s| *s == 0.));
    assert!(l[30] > 0. && l[100] > 0.);
    assert_eq!(&l[..128], &r[..128]);
    let mut image = [None; 128];
    image[36] = Some(false);
    inst.drum_image(&image);
    render(&mut inst, &[], 128);
    let (l, r) = inst.output(164).unwrap();
    assert!(r[64] > l[64]);
}
