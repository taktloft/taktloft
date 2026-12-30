// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! How long a play and a re-cue take.

use super::*;

/// What a re-cue costs on a big song: `TAKTLOFT_BENCH_FILE=<song> cargo test -p player --release
/// -- --ignored --nocapture recue_cost`. Prints the time to compile the plan and its sequences
/// for the middle of the song (the work `Player::recue` does off the audio thread).
#[test]
#[ignore = "needs a song in TAKTLOFT_BENCH_FILE"]
fn recue_cost_of_a_song() {
    let path = std::env::var("TAKTLOFT_BENCH_FILE").expect("TAKTLOFT_BENCH_FILE");
    let score = io_gp::import(&std::fs::read(path).unwrap()).unwrap().score;
    let settings = Settings::default();
    let rate = 48_000.0;
    let started = std::time::Instant::now();
    let probe = Plan::new(&score, 0, &settings).unwrap();
    let total = started.elapsed();
    let middle = probe.timeline.performance.seconds() / 2.0;
    let cursor = probe.timeline.performance.locate(middle).unwrap();
    for round in 0..3 {
        let started = std::time::Instant::now();
        let plan = Plan::build(
            &score,
            Origin::Resume {
                occurrence: cursor.occurrence,
                bar: cursor.bar,
                offset: cursor.offset,
                clock: 10.0,
            },
            &settings,
            &Available::default(),
        )
        .unwrap();
        let built = started.elapsed();
        let sequences = plan.sequences(&score, rate, &vec![0; score.tracks.len()]);
        let all = started.elapsed();
        let events: usize = sequences.iter().map(Sequence::event_count).sum();
        println!(
            "round {round}: {} tracks, {} bars; plan (performance) {:.0} ms, sequences {:.0} ms, total {:.0} ms ({events} events); first plan {:.0} ms",
            score.tracks.len(),
            plan.timeline.performance.bars.len(),
            built.as_secs_f64() * 1000.0,
            (all - built).as_secs_f64() * 1000.0,
            all.as_secs_f64() * 1000.0,
            total.as_secs_f64() * 1000.0,
        );
    }
}

/// How long the work of a play takes on the demo song with its tracks copied four times
/// (16 tracks): compiling the score, turning it into sequences, and building the guitar
/// engine's instruments, half of them with the high-gain amp. Without a device, so it runs
/// everywhere.
fn play_work() -> (Duration, Duration, Duration) {
    let mut score = engine::demo::score();
    let original = score.tracks.clone();
    for _ in 1..4 {
        score.tracks.extend(original.iter().cloned());
    }
    let rate = 48_000;
    let started = Instant::now();
    let plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    let compile = started.elapsed();
    let started = Instant::now();
    let sequences = plan.sequences(&score, f64::from(rate), &vec![0; score.tracks.len()]);
    let sequenced = started.elapsed();
    assert_eq!(sequences.len(), score.tracks.len() + 1);
    let guitars: Vec<_> = plan
        .instruments
        .iter()
        .filter_map(|sound| match sound {
            Sound::Guitar(setup) => Some(setup),
            _ => None,
        })
        .collect();
    assert!(guitars.len() >= 8, "the demo song has guitars");
    let started = Instant::now();
    for (i, setup) in guitars.iter().enumerate() {
        std::hint::black_box(guitar::GuitarInstrument::new(setup, rate));
        if i % 2 == 0 {
            let amp = crate::AmpSettings::preset(amp::Preset::HighGain);
            std::hint::black_box(crate::ampinsert::AmpHandle::new(amp, rate, false).unwrap());
        }
    }
    let instruments = started.elapsed();
    (compile, sequenced, instruments)
}

/// Guards "play Ã¢â€ â€™ first sound" (plan Ã‚Â§16: < 75 ms, of which the driver takes ~32 ms on
/// Windows) against getting much slower: the work of a play on a 16-track song, with limits
/// about eight times what it takes on the test machine (Ryzen 7 3800X, debug build) so that
/// slow or busy CI machines pass and only a real regression (something gone quadratic, a
/// rebuild where none was needed) fails. The best of three runs counts. Release numbers:
/// `cargo test -p player --release -- --nocapture play_work`.
#[test]
fn play_work_stays_fast() {
    let (mut compile, mut sequences, mut instruments) =
        (Duration::MAX, Duration::MAX, Duration::MAX);
    for _ in 0..3 {
        let (c, s, i) = play_work();
        compile = compile.min(c);
        sequences = sequences.min(s);
        instruments = instruments.min(i);
    }
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    println!(
        "play work: compile {:.1} ms, sequences {:.1} ms, instruments {:.1} ms",
        ms(compile),
        ms(sequences),
        ms(instruments)
    );
    let (compile_limit, sequences_limit, instruments_limit) = PLAY_WORK_LIMITS_MS;
    assert!(
        ms(compile) < compile_limit,
        "compile took {:.1} ms",
        ms(compile)
    );
    assert!(
        ms(sequences) < sequences_limit,
        "sequences took {:.1} ms",
        ms(sequences)
    );
    assert!(
        ms(instruments) < instruments_limit,
        "building the instruments took {:.1} ms",
        ms(instruments)
    );
}

/// Limits for [`play_work_stays_fast`] in milliseconds: compile, sequences, instruments.
const PLAY_WORK_LIMITS_MS: (f64, f64, f64) = (50.0, 100.0, 200.0);
