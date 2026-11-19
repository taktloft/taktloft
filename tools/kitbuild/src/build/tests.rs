// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;

use audio::{Event, EventKind, Processor};

use super::*;
use crate::recipe::{Choke, KeyInfo, Mapping, SourceSpec};

const RATE_F: f32 = 44100.0;

fn table(mix: &[MixChannel]) -> MixTable {
    let channels: HashMap<String, usize> = mix
        .iter()
        .enumerate()
        .map(|(i, m)| (m.name.to_string(), i))
        .collect();
    resolve_mix(mix, &channels).unwrap()
}

#[test]
fn mix_gain_pan_and_polarity() {
    let mix = [
        MixChannel {
            name: "L",
            gain_db: 0.0,
            pan: -1.0,
            invert: false,
        },
        MixChannel {
            name: "R",
            gain_db: -6.0,
            pan: 1.0,
            invert: false,
        },
        MixChannel {
            name: "C",
            gain_db: 0.0,
            pan: 0.0,
            invert: false,
        },
        MixChannel {
            name: "X",
            gain_db: 0.0,
            pan: -1.0,
            invert: true,
        },
    ];
    let t = table(&mix);
    assert!((t[0].1 - 1.0).abs() < 1e-6 && t[0].2.abs() < 1e-6);
    assert!(t[1].1.abs() < 1e-6 && (t[1].2 - 0.501).abs() < 1e-3);
    // Centre: constant power, -3 dB on both sides.
    assert!(
        (t[2].1 - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3
            && (t[2].2 - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3
    );
    assert!((t[3].1 + 1.0).abs() < 1e-6);

    let wav = Wav {
        channels: 4,
        rate: 44100,
        frames: 2,
        data: vec![1.0, 0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 0.5],
    };
    let out = mix_down(&wav, &t);
    assert!(
        (out[0] - (1.0 - 0.5)).abs() < 1e-6,
        "left of frame 0: {}",
        out[0]
    );
    assert!((out[3] - 0.501).abs() < 1e-3);
}

#[test]
fn trim_cuts_silence_and_fades_the_end() {
    let rate = 44100usize;
    let mut s = vec![0.0f32; rate * 4 * 2];
    for i in 0..rate * 3 {
        let t = i as f32 / RATE_F;
        let v = (-t * 3.0).exp() * (t * 800.0).sin();
        s[(rate / 10 + i) * 2] = v;
        s[(rate / 10 + i) * 2 + 1] = v;
    }
    let out = trim(&s, 44100, 1.0, 0.05);
    let frames = out.len() / 2;
    // Onset 0.1 s (the first sample above -40 dB comes a few frames later), minus 1 ms.
    assert!(frames <= rate + 60 && frames >= rate - 200, "{frames}");
    assert!(out[(frames - 1) * 2].abs() < 1e-3);
    // The tail would have ended where it falls to -60 dB (2.3 s) without the cap: with a longer
    // cap the cut is at about that point.
    let long = trim(&s, 44100, 10.0, 0.05);
    let seconds = long.len() as f32 / 2.0 / RATE_F;
    assert!((2.0..3.0).contains(&seconds), "{seconds}");
    // Silence gives nothing.
    assert!(trim(&vec![0.0; 100], 44100, 1.0, 0.1).is_empty());
}

#[test]
fn layers_split_by_velocity_and_cover_the_range() {
    // 12 hits spread evenly; 4 layers, 2 round robins.
    let vels: Vec<f32> = (0..12).map(|i| 5.0 + i as f32 * 10.5).collect();
    let layers = make_layers(&vels, 4, 2);
    assert_eq!(layers.len(), 4);
    assert_eq!(layers[0].lovel, 1);
    assert_eq!(layers[3].hivel, 127);
    for pair in layers.windows(2) {
        assert_eq!(pair[0].hivel + 1, pair[1].lovel);
    }
    assert!(layers.iter().all(|l| l.hits.len() == 2));
    // The hits of a layer lie in its bin.
    for (l, layer) in layers.iter().enumerate() {
        for &h in &layer.hits {
            assert_eq!((vels[h] / (127.0 / 4.0)) as usize, l);
        }
    }
    // An empty bin is absorbed: hits only at the extremes still cover 1..127.
    let sparse = make_layers(&[5.0, 6.0, 125.0], 4, 3);
    assert_eq!(sparse.len(), 2);
    assert_eq!((sparse[0].lovel, sparse[1].hivel), (1, 127));
    assert_eq!(sparse[0].hivel + 1, sparse[1].lovel);
    assert_eq!(sparse[0].hits, vec![0, 1]);
    // Velocity from power: relative to the loudest, with the exponent.
    let v = velocities(&[0.25, 1.0], 0.5);
    assert!((v[0] - 63.5).abs() < 1e-3 && (v[1] - 127.0).abs() < 1e-3);
}

// ---- A whole build on synthetic hits ----

struct Mem {
    files: HashMap<String, Vec<u8>>,
}

impl Source for Mem {
    fn text(&self, path: &str) -> Result<String> {
        Ok(String::from_utf8(
            self.files
                .get(path)
                .ok_or_else(|| anyhow!("{path}"))?
                .clone(),
        )?)
    }
    fn frames(&self, path: &str) -> Result<usize> {
        Ok(hound::WavReader::new(Cursor::new(
            self.files
                .get(path)
                .ok_or_else(|| anyhow!("{path}"))?
                .clone(),
        ))?
        .duration() as usize)
    }
    fn read(&self, path: &str, max_frames: usize) -> Result<Wav> {
        crate::source::read_wav(
            Cursor::new(
                self.files
                    .get(path)
                    .ok_or_else(|| anyhow!("{path}"))?
                    .clone(),
            ),
            max_frames,
        )
    }
}

fn hit_wav(freq: f32, amp: f32, seconds: f32) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels: 3,
        sample_rate: 44100,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut out = Cursor::new(Vec::new());
    let mut w = hound::WavWriter::new(&mut out, spec).unwrap();
    for i in 0..(seconds * RATE_F) as usize {
        let t = i as f32 / RATE_F;
        let v = amp * (-t * 6.0).exp() * (t * freq * std::f32::consts::TAU).sin();
        w.write_sample(v).unwrap();
        w.write_sample(v * 0.5).unwrap();
        w.write_sample(0.9).unwrap(); // a channel the recipe leaves out
    }
    w.finalize().unwrap();
    out.into_inner()
}

fn mem_kit() -> Mem {
    let mut files = HashMap::new();
    files.insert(
        "Test.xml".to_string(),
        br#"<drumkit><instruments>
            <instrument name="Snare" file="Snare/Snare.xml"/><instrument name="Hat" file="Hat/Hat.xml"/>
            </instruments></drumkit>"#
            .to_vec(),
    );
    for (name, count) in [("Snare", 8usize), ("Hat", 4)] {
        let mut xml = format!("<instrument name=\"{name}\"><samples>");
        for i in 0..count {
            let power = (i + 1) as f32 / count as f32;
            xml += &format!(
                "<sample name=\"{name}-{i}\" power=\"{power}\">\
                 <audiofile filechannel=\"1\" file=\"samples/{i}.wav\" channel=\"A\"/>\
                 <audiofile filechannel=\"2\" file=\"samples/{i}.wav\" channel=\"B\"/>\
                 <audiofile filechannel=\"3\" file=\"samples/{i}.wav\" channel=\"Trigger\"/></sample>"
            );
            files.insert(
                format!("{name}/samples/{i}.wav"),
                hit_wav(200.0 + 40.0 * i as f32, power, 0.6),
            );
        }
        xml += "</samples></instrument>";
        files.insert(format!("{name}/{name}.xml"), xml.into_bytes());
    }
    Mem { files }
}

const MIX_T: &[MixChannel] = &[
    MixChannel {
        name: "A",
        gain_db: 0.0,
        pan: -0.5,
        invert: false,
    },
    MixChannel {
        name: "B",
        gain_db: -3.0,
        pan: 0.5,
        invert: true,
    },
];
const SOURCES_T: &[SourceSpec] = &[
    SourceSpec {
        instrument: "Snare",
        layers: 2,
        round_robins: 2,
        max_len: 0.5,
        fade: 0.05,
    },
    SourceSpec {
        instrument: "Hat",
        layers: 1,
        round_robins: 2,
        max_len: 0.3,
        fade: 0.05,
    },
];
const SNARE_KEYS: &[KeyInfo] = &[(38, 38, "Snare")];
const RIM_KEYS: &[KeyInfo] = &[(91, 38, "Rim")];
const HAT_KEYS: &[KeyInfo] = &[(42, 42, "Hat")];
const MAPPINGS_T: &[Mapping] = &[
    Mapping {
        instrument: "Snare",
        keys: SNARE_KEYS,
        select: Select::All,
        extra: "",
    },
    Mapping {
        instrument: "Snare",
        keys: RIM_KEYS,
        select: Select::Top(1),
        extra: "volume=2",
    },
    Mapping {
        instrument: "Hat",
        keys: HAT_KEYS,
        select: Select::All,
        extra: "group=1",
    },
];
const CHOKES_T: &[Choke] = &[Choke {
    key: 94,
    gm: 51,
    group: 31,
    label: "Choke",
}];
const RECIPE_T: Recipe = Recipe {
    name: "Test Kit",
    kit_xml: "Test.xml",
    mix: MIX_T,
    exponent: 0.5,
    min_hit: 0.05,
    peak_db: -1.0,
    sources: SOURCES_T,
    mappings: MAPPINGS_T,
    chokes: CHOKES_T,
    global: "loop_mode=one_shot amp_veltrack=25",
};

fn options() -> Options {
    Options {
        threads: 3,
        wav_dir: None,
    }
}

#[test]
fn build_is_reproducible_and_loads() {
    let kit = mem_kit();
    let a = build(&kit, &RECIPE_T, &options()).unwrap();
    let b = build(
        &kit,
        &RECIPE_T,
        &Options {
            threads: 1,
            wav_dir: None,
        },
    )
    .unwrap();
    assert_eq!(a.zip, b.zip, "two builds differ");

    let dir = std::env::temp_dir().join(format!("kitbuild-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("kit.zip");
    std::fs::write(&path, &a.zip).unwrap();

    // The zip holds the SFZ, the texts and the samples, stored.
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
    let names: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .map(|n| n.into_owned())
        .collect();
    assert!(
        names.contains(&"Test_Kit.sfz".to_string()) && names.contains(&"CREDITS.md".to_string())
    );
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    let mut credits = String::new();
    archive
        .by_name("CREDITS.md")
        .unwrap()
        .read_to_string(&mut credits)
        .unwrap();
    assert!(
        credits.contains("DrumGizmo.org")
            && credits.contains("CC BY 4.0")
            && credits.contains("Lars Muldjord")
    );
    assert!(archive.by_index(0).unwrap().compression() == zip::CompressionMethod::Stored);

    // The sampler plays it: keys, layers, chokes, and the loudest hit is at the set peak.
    let kit = Arc::new(sampler::load(&path).unwrap());
    let keys = kit.keys();
    assert!(keys[38] && keys[91] && keys[42] && keys[94] && !keys[40]);
    assert!(kit.info().warnings.is_empty(), "{:?}", kit.info().warnings);
    assert_eq!(kit.info().samples, 5);
    let mut peak = 0.0f32;
    for key in [38u8, 91] {
        for vel in [0.1, 0.5, 1.0] {
            let mut inst = sampler::KitInstrument::new(&kit, 44100);
            let (mut l, mut r) = (vec![0.0; 4096], vec![0.0; 4096]);
            inst.process(
                &[Event {
                    frame: 0,
                    kind: EventKind::NoteOn {
                        channel: 9,
                        key,
                        velocity: vel,
                    },
                }],
                &mut l,
                &mut r,
            );
            assert!(
                l.iter().chain(&r).any(|v| v.abs() > 1e-4),
                "key {key} velocity {vel} is silent"
            );
            peak = l.iter().chain(&r).fold(peak, |m, v| m.max(v.abs()));
        }
    }
    // The loudest hit is at -1 dB (0.891); the rim shot's volume=2 adds 2 dB at most.
    assert!(peak > 0.8 && peak < 1.2, "{peak}");
    let _ = std::fs::remove_dir_all(&dir);

    // Statistics.
    assert_eq!(a.stats.iter().map(|s| s.hits).sum::<usize>(), 5);
}
