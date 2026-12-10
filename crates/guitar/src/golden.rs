// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Golden test for #465: the events `score::compile` makes must not change when the guitar
//! stops depending on the playback compiler. Each case is compiled with humanizing on and a
//! fixed seed; its events (frame, string, action), frames, bar times and note count are
//! reduced to a 64-bit FNV-1a hash of their `Debug` text (floats print exactly), next to the
//! event count. Temporary: removed once the new path is shown equal (the hashes stay in git
//! history), since later picking-hand features (#342, #227) change them on purpose.
//!
//! To read the current values after a change: `GOLDEN_PRINT=1 cargo test -p guitar golden --
//! --nocapture`.

use model::{BeatMarks, Bend, Groove, GrooveTemplate, Harmonic, NoteEffects, SwingGrid};
use model::{Score, TempoChange, TripletFeel};
use timing::Rational;

use crate::etude;
use crate::score::{Options, Performance};
use crate::testkit::compile;
use crate::tests::{fretted, quarter, section_score};

const FS: u32 = 48_000;

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn digest(perf: &Performance) -> (usize, u64) {
    let text = format!(
        "{:?} {} {:?} {}",
        perf.events, perf.frames, perf.bar_seconds, perf.notes
    );
    (perf.events.len(), fnv(&text))
}

fn tempo(
    ids: &mut model::IdGen,
    bar: usize,
    offset: Rational,
    qpm: f64,
    ramp: bool,
) -> TempoChange {
    TempoChange {
        id: ids.next_id(),
        bar,
        offset,
        quarters_per_minute: qpm,
        beats_per_minute: qpm,
        beat_unit: Rational::new(1, 4),
        ramp_to_next: ramp,
        text: String::new(),
    }
}

/// The étude with triplet feel, dotted feel and tempo changes (one a ramp) on top.
fn feel_and_tempo() -> Score {
    let mut score = etude::score();
    score.master_bars[1].triplet_feel = TripletFeel::Triplet8th;
    score.master_bars[2].triplet_feel = TripletFeel::Triplet8th;
    score.master_bars[5].triplet_feel = TripletFeel::Dotted16th;
    score.master_bars[8].triplet_feel = TripletFeel::Scottish8th;
    let mut ids = model::IdGen::default();
    ids.next_id();
    score.tempo_changes.extend([
        tempo(&mut ids, 3, Rational::new(1, 4), 140.0, false),
        tempo(&mut ids, 5, Rational::ZERO, 80.0, true),
        tempo(&mut ids, 7, Rational::new(1, 2), 120.0, false),
    ]);
    score
}

fn cases() -> Vec<(String, (usize, u64))> {
    let mut out = Vec::new();
    let mut add = |name: String, perf: Performance| out.push((name, digest(&perf)));
    let humanized = Options::default();

    let score = etude::score();
    for phrase in etude::phrases() {
        let perf = compile(&score, phrase.track, phrase.bars.clone(), FS, &humanized).unwrap();
        add(format!("etude {}", phrase.name), perf);
    }
    let seven = Options {
        seed: 7,
        tail: 0.5,
        ..Options::default()
    };
    for track in 0..score.tracks.len() {
        let perf = compile(&score, track, 0..12, FS, &seven).unwrap();
        add(format!("etude track {track}, bars 0..12, seed 7"), perf);
    }
    let perf = compile(&score, 0, 4..9, 44_100, &humanized).unwrap();
    add("etude track 0, bars 4..9, 44.1 kHz".into(), perf);

    let felt = feel_and_tempo();
    for track in 0..felt.tracks.len() {
        let perf = compile(&felt, track, 0..12, FS, &seven).unwrap();
        add(format!("feel and tempo, track {track}"), perf);
    }
    // Starting inside the ramp: the tempo in force there carries over.
    let perf = compile(&felt, 0, 6..12, FS, &humanized).unwrap();
    add("feel and tempo, track 0, bars 6..12".into(), perf);

    // The bars of tests.rs, humanized.
    let one = |beats, groove| {
        let score = section_score(beats, groove);
        compile(&score, 0, 0..1, FS, &humanized).unwrap()
    };
    let plain = || BeatMarks::default();
    let trill = NoteEffects {
        trill: Some(7),
        ..Default::default()
    };
    add(
        "trill".into(),
        one(vec![quarter(plain(), vec![fretted(0, 5, trill)])], None),
    );
    let tremolo = BeatMarks {
        tremolo_picking: 2,
        ..Default::default()
    };
    let none = NoteEffects::default();
    add(
        "tremolo".into(),
        one(
            vec![quarter(tremolo, vec![fretted(1, 3, none.clone())])],
            None,
        ),
    );
    let whammy = BeatMarks {
        whammy: Some(Bend {
            origin: (0.0, 0.0),
            middle1: (50.0, -100.0),
            middle2: (50.0, -100.0),
            destination: (100.0, -100.0),
        }),
        ..Default::default()
    };
    add(
        "whammy".into(),
        one(
            vec![quarter(
                whammy,
                vec![fretted(1, 5, none.clone()), fretted(2, 5, none.clone())],
            )],
            None,
        ),
    );
    let harmonic = |kind: &str| NoteEffects {
        harmonic: Some(Harmonic {
            kind: kind.into(),
            fret: 12.0,
        }),
        ..Default::default()
    };
    add(
        "harmonics".into(),
        one(
            vec![
                quarter(plain(), vec![fretted(0, 12, harmonic("Natural"))]),
                quarter(plain(), vec![fretted(0, 5, harmonic("Pinch"))]),
            ],
            None,
        ),
    );
    let eighths = || {
        (1..=4)
            .map(|counter| {
                let mut beat = quarter(plain(), vec![fretted(0, 3, none.clone())]);
                beat.id.counter = counter;
                beat.duration.value = model::NoteValue::Eighth;
                beat
            })
            .collect::<Vec<_>>()
    };
    let groove = Groove {
        grid: SwingGrid::Eighth,
        swing: Groove::triplet(),
        template: Some(GrooveTemplate::Shuffle),
        amount: 100,
    };
    add("groove".into(), one(eighths(), Some(groove)));
    out
}

/// (name, events, hash) of every case, as the code before #465 made them.
const GOLDEN: &[(&str, usize, u64)] = &[
    ("etude clean-arpeggio", 18, 0xf68fc095b78ad990),
    ("etude strumming", 124, 0xf976747c7c981cb4),
    ("etude palm-muted-riff", 52, 0x0a0783c90ea79ab7),
    ("etude lead", 25, 0x7c01f3606c6022e2),
    ("etude harmonics", 14, 0x75fda5dfb0d4a41a),
    ("etude fingerstyle", 40, 0x53787cf35fb2ba32),
    ("etude stroke-marks", 56, 0x881c8466e5b3e136),
    ("etude bass-line", 26, 0x998502d2edf3639a),
    ("etude seven-string-riff", 28, 0x3252126beb6d76c3),
    ("etude track 0, bars 0..12, seed 7", 329, 0x66e1b7792c7e5164),
    ("etude track 1, bars 0..12, seed 7", 26, 0x25c888c88942e3f7),
    ("etude track 2, bars 0..12, seed 7", 28, 0x3762059028a1019c),
    ("etude track 0, bars 4..9, 44.1 kHz", 91, 0x3de53ab384059f9a),
    ("feel and tempo, track 0", 329, 0x7611544d22c42f96),
    ("feel and tempo, track 1", 26, 0x4b77e1d6357cfa1d),
    ("feel and tempo, track 2", 28, 0x869862ab55b4d094),
    (
        "feel and tempo, track 0, bars 6..12",
        135,
        0x5e339bbd7333daaa,
    ),
    ("trill", 5, 0xaf020d30c6e2dfcb),
    ("tremolo", 8, 0x36f782ba7ada05a8),
    ("whammy", 6, 0x6d941a8ee969e3a2),
    ("harmonics", 4, 0x7c6519747f2fb586),
    ("groove", 8, 0x03bd04506d168d36),
];

#[test]
fn compile_makes_the_same_events_as_before_465() {
    let got = cases();
    if std::env::var_os("GOLDEN_PRINT").is_some() {
        for (name, (events, hash)) in &got {
            println!("    ({name:?}, {events}, {hash:#018x}),");
        }
    }
    let want: Vec<_> = GOLDEN
        .iter()
        .map(|&(n, e, h)| (n.to_string(), (e, h)))
        .collect();
    assert_eq!(got, want);
}
