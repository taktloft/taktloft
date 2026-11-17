// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use super::*;
use audio::EventKind;

// Counts allocations on threads marked as the audio thread.
#[global_allocator]
static ALLOC: audio::CountingAllocator = audio::CountingAllocator;

const RATE: f64 = 1000.0;

fn score(file: &str) -> Score {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../io-gp/tests/alphatab")
        .join(file);
    io_gp::import(&std::fs::read(path).unwrap()).unwrap().score
}

/// Every track on the SoundFont, as before the guitar engine: for the tests of the timeline
/// that count note-ons.
fn soundfont() -> Settings {
    Settings {
        soundfont_tracks: (0..64).collect(),
        ..Settings::default()
    }
}

/// Note-on frames of a sequence over its first `frames` frames.
fn note_ons(sequence: &mut Sequence, frames: u32) -> Vec<(u32, u8)> {
    let mut out = Vec::with_capacity(4096);
    sequence.seek(0);
    sequence.collect(0, frames, &mut out);
    out.iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some((e.frame, key)),
            _ => None,
        })
        .collect()
}

#[test]
fn plain_play_follows_the_performance() {
    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &soundfont()).unwrap();
    let t = &plan.timeline;
    let sequences = plan.sequences(&score, RATE, &[]);
    assert_eq!(sequences.len(), score.tracks.len() + 1);
    // Every note of track 0 is cued at its performance time.
    let mut first = sequences[0].clone();
    let ons = note_ons(&mut first, 1_000_000);
    let notes = &t.performance.parts[0].notes;
    assert_eq!(ons.len(), notes.len());
    for (on, note) in ons.iter().zip(notes) {
        assert_eq!(u64::from(on.0), (note.start * RATE).round() as u64);
    }
    // The cursor at the start of the second occurrence is in its bar.
    let second = t.performance.bar_seconds[1];
    assert_eq!(
        t.status(second + 0.001),
        Status::Playing(t.performance.locate(second + 0.001).unwrap())
    );
    // No metronome, no count-in: the click track is empty.
    assert_eq!(sequences.last().unwrap().event_count(), 0);
}

#[test]
fn starting_later_skips_earlier_notes_and_shifts_time() {
    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 2, &Settings::default()).unwrap();
    let t = &plan.timeline;
    // Bar 2 comes after the repeat: its first occurrence is the fifth.
    assert_eq!(t.from, t.performance.bar_seconds[4]);
    match t.status(0.0) {
        Status::Playing(cursor) => assert_eq!(cursor.bar, 2),
        other => panic!("{other:?}"),
    }
}

#[test]
fn count_in_and_metronome_click() {
    let score = score("gp/time-signatures.gp");
    let settings = Settings {
        count_in: true,
        metronome: true,
        ..Settings::default()
    };
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let t = &plan.timeline;
    assert!(t.count_in > 0.0);
    assert_eq!(
        t.status(0.0),
        Status::CountIn {
            beat: 1,
            beats: t.count_in_beats
        }
    );
    let mut clicks = plan.sequences(&score, RATE, &[]).pop().unwrap();
    let ons = note_ons(&mut clicks, (t.count_in * RATE) as u32 + 10);
    // The count-in's beats, the first accented, then the first bar's accent at its end.
    assert_eq!(ons.len() as u32, t.count_in_beats + 1);
    assert_eq!(ons[0], (0, CLICK_ACCENT));
    assert_eq!(ons.last().unwrap().1, CLICK_ACCENT);
    // The music starts after the count-in.
    match t.status(t.count_in + 0.001) {
        Status::Playing(cursor) => assert_eq!(cursor.occurrence, 0),
        other => panic!("{other:?}"),
    }
}

#[test]
fn half_speed_doubles_the_times() {
    let score = score("gp5/repeat-close.gp5");
    let normal = Plan::new(&score, 0, &soundfont()).unwrap();
    let half = Plan::new(
        &score,
        0,
        &Settings {
            speed: 0.5,
            ..soundfont()
        },
    )
    .unwrap();
    let a = note_ons(
        &mut normal.sequences(&score, RATE, &[])[0].clone(),
        1_000_000,
    );
    let b = note_ons(&mut half.sequences(&score, RATE, &[])[0].clone(), 1_000_000);
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert!((i64::from(y.0) - 2 * i64::from(x.0)).abs() <= 1);
    }
    // The cursor maps back: 2 s at half speed is 1 s of music.
    assert_eq!(
        half.timeline.performance_seconds(2.0),
        normal.timeline.performance_seconds(1.0)
    );
}

#[test]
fn loop_repeats_its_bars() {
    let score = score("gp5/repeat-close.gp5");
    let settings = Settings {
        looping: Some(2..3),
        ..soundfont()
    };
    // Starting before the loop starts at the loop.
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let t = &plan.timeline;
    let (start, end) = t.looping.unwrap();
    assert_eq!(t.from, start);
    let length = end - start;
    for k in 0..3 {
        let at = f64::from(k) * length + 0.25 * length;
        match t.status(at) {
            Status::Playing(cursor) => assert_eq!(cursor.bar, 2),
            other => panic!("{other:?}"),
        }
    }
    // The sequence wraps: the bar's notes come again one loop later.
    let mut seq = plan.sequences(&score, RATE, &[])[0].clone();
    let span = (length * RATE).round() as u32;
    let ons = note_ons(&mut seq, 3 * span);
    let per_pass = ons.iter().filter(|o| o.0 < span).count();
    assert!(per_pass > 0);
    assert_eq!(ons.len(), 3 * per_pass);
}

#[test]
fn the_end_stops() {
    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    let t = &plan.timeline;
    assert!(matches!(t.status(t.end - 0.1), Status::Playing(_)));
    assert_eq!(t.status(t.end + 0.1), Status::Stopped);
    assert!(Plan::new(&score, 99, &Settings::default()).is_err());
}

// ---- The guitar engine ---------------------------------------------------------------------

/// A rate at which a frame is short against the guitar's timing (strums, humanizing).
const GUITAR_RATE: f64 = 48_000.0;

/// Frames at which the guitar's strings start a note (pluck or legato), by string, over the
/// first `frames` frames of its sequence.
fn guitar_onsets(sequence: &Sequence, frames: u64) -> Vec<(u64, u8)> {
    let mut sequence = sequence.clone();
    let table = sequence
        .actions()
        .and_then(|a| a.downcast_ref::<guitar::GuitarActions>())
        .expect("a guitar sequence")
        .0
        .clone();
    let mut out = Vec::with_capacity(512);
    let mut onsets = Vec::new();
    sequence.seek(0);
    let mut position = 0;
    while position < frames {
        out.clear();
        sequence.collect(position, 1024, &mut out);
        for event in &out {
            if let EventKind::Action { index } = event.kind {
                let (string, action) = table[index as usize];
                if matches!(
                    action,
                    ::guitar::Action::Pluck { .. } | ::guitar::Action::Legato { .. }
                ) {
                    onsets.push((position + u64::from(event.frame), string));
                }
            }
        }
        position += 1024;
    }
    onsets
}

/// Compares the guitar's onsets of track 0 with the SoundFont's note-ons of the same track
/// under the same settings: every SoundFont note has a guitar note on its string within
/// `tolerance` seconds (strums and humanizing move them a little), and most are much closer.
fn assert_guitar_follows_soundfont(score: &Score, from: usize, settings: &Settings) {
    let guitar_plan = Plan::new(score, from, settings).unwrap();
    assert!(matches!(guitar_plan.instruments[0], Sound::Guitar(..)));
    let font_plan = Plan::new(
        score,
        from,
        &Settings {
            soundfont_tracks: vec![0],
            ..settings.clone()
        },
    )
    .unwrap();
    let span = (guitar_plan.timeline.end * GUITAR_RATE) as u64;
    let guitar = guitar_onsets(&guitar_plan.sequences(score, GUITAR_RATE, &[])[0], span);
    let font = note_ons(
        &mut font_plan.sequences(score, GUITAR_RATE, &[])[0].clone(),
        span as u32,
    );
    assert!(!font.is_empty());
    // The SoundFont's note-ons carry keys, the guitar's strings: match by time and string.
    let strings: Vec<u8> = font_plan.timeline.performance.parts[0]
        .notes
        .iter()
        .map(|n| n.string.unwrap())
        .collect();
    let notes = &font_plan.timeline.performance.parts[0].notes;
    let mut errors = Vec::new();
    for (on, _) in &font {
        // The played note this note-on came from (they are in the same order).
        let note = notes
            .iter()
            .zip(&strings)
            .find(|(n, _)| (font_plan.timeline.at(n.start) * GUITAR_RATE).round() as u32 == *on);
        let Some((_, &string)) = note else { continue };
        let nearest = guitar
            .iter()
            .filter(|g| g.1 == string)
            .map(|g| (g.0 as f64 - f64::from(*on)).abs() / GUITAR_RATE)
            .fold(f64::INFINITY, f64::min);
        errors.push(nearest);
    }
    assert!(
        errors.len() * 10 >= font.len() * 9,
        "{} of {}",
        errors.len(),
        font.len()
    );
    errors.sort_by(f64::total_cmp);
    let median = errors[errors.len() / 2];
    let worst = *errors.last().unwrap();
    assert!(median < 0.006, "median {median} s");
    assert!(worst < 0.03, "worst {worst} s");
}

#[test]
fn guitar_tracks_play_on_the_guitar_engine() {
    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    assert!(matches!(plan.instruments[0], Sound::Guitar(..)));
    // The fallback puts it back on the SoundFont.
    let plan = Plan::new(&score, 0, &soundfont()).unwrap();
    assert!(matches!(plan.instruments[0], Sound::SoundFont { .. }));
    // Drums stay on the SoundFont.
    let drums = score_with_drums();
    let plan = Plan::new(&drums, 0, &Settings::default()).unwrap();
    let kinds: Vec<bool> = plan
        .instruments
        .iter()
        .map(|s| matches!(s, Sound::Guitar(..)))
        .collect();
    for (track, guitar) in drums.tracks.iter().zip(kinds) {
        assert_eq!(
            guitar,
            track.instrument.kind == model::InstrumentKind::Fretted,
            "{}",
            track.name
        );
    }
}

fn score_with_drums() -> Score {
    score("gp5/percussion-all.gp5")
}

#[test]
fn guitar_follows_repeats_speed_and_count_in() {
    let score = score("gp5/repeat-close.gp5");
    assert_guitar_follows_soundfont(&score, 0, &Settings::default());
    assert_guitar_follows_soundfont(
        &score,
        2,
        &Settings {
            speed: 0.7,
            count_in: true,
            metronome: true,
            ..Settings::default()
        },
    );
}

#[test]
fn guitar_follows_tempo_ramps_and_grace_notes() {
    let mut score = score("gp/grace.gp");
    // A ramp from the first tempo to twice as fast over the song.
    let first = score.tempo_changes[0];
    score.tempo_changes[0].ramp_to_next = true;
    score.tempo_changes.push(model::TempoChange {
        bar: score.master_bars.len() - 1,
        quarters_per_minute: 2.0 * first.quarters_per_minute,
        ramp_to_next: false,
        ..first
    });
    assert_guitar_follows_soundfont(&score, 0, &Settings::default());
}

#[test]
fn guitar_loops_with_the_other_tracks() {
    let score = score("gp5/repeat-close.gp5");
    let settings = Settings {
        looping: Some(2..3),
        count_in: true,
        ..Settings::default()
    };
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let t = &plan.timeline;
    let (start, end) = t.looping.unwrap();
    let sequences = plan.sequences(&score, GUITAR_RATE, &[]);
    // The guitar's loop is as long as the SoundFont's (the click track's).
    assert_eq!(sequences[0].length(), sequences.last().unwrap().length());
    let intro = (t.at(start) * GUITAR_RATE).round() as u64;
    let span = ((end - start) / t.speed * GUITAR_RATE).round() as u64;
    let onsets = guitar_onsets(&sequences[0], intro + 3 * span);
    let pass = |k: u64| -> Vec<(u64, u8)> {
        onsets
            .iter()
            .filter(|o| o.0 >= intro + k * span && o.0 < intro + (k + 1) * span)
            .map(|o| (o.0 - k * span, o.1))
            .collect()
    };
    assert!(!pass(0).is_empty());
    assert_eq!(pass(1), pass(0));
    assert_eq!(pass(2), pass(0));
    // Nothing plays during the count-in.
    assert!(
        onsets
            .iter()
            .all(|o| o.0 >= intro.saturating_sub(GUITAR_RATE as u64 / 20))
    );
}

#[test]
fn the_guitar_instrument_sounds_without_allocating() {
    use audio::{Cue, Graph};

    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    let Sound::Guitar(setup, _) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
    let rate = 48_000;
    let track = Track {
        name: "guitar".into(),
        instrument: Box::new(guitar::GuitarInstrument::new(setup, rate)),
        inserts: Vec::new(),
        sequence: Sequence::default(),
        gain: guitar::GUITAR_GAIN,
    };
    let mut graph = Graph::with_workers(vec![track], Vec::new(), 0);
    let mut sequences = plan.sequences(&score, f64::from(rate), &[]);
    sequences.truncate(1);
    graph.cue(&mut Cue {
        sequences,
        position: 0,
    });
    graph.set_playing(true);
    let seconds = 3;
    let mut left = vec![0.0; seconds * rate as usize];
    let mut right = left.clone();
    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    for (l, r) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
        graph.render(l, r);
    }
    let allocations = audio::audio_thread_allocations() - before;
    audio::set_audio_thread(false);
    assert_eq!(allocations, 0);
    assert_eq!(left, right);
    let peak = left.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(peak > 0.01 && peak < 1.0, "peak {peak}");
    // Silence before the first note, sound right after it.
    let first = plan.timeline.performance.parts[0].notes[0].start;
    let at = (first * f64::from(rate)) as usize;
    let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    if at > 2400 {
        assert!(rms(&left[..at - 1200]) < 1e-4);
    }
    assert!(rms(&left[at..at + 4800]) > 0.005);
}

/// The amp preset of every guitar and bass track of a fixture.
fn presets(score: &Score, settings: &Settings) -> Vec<Option<amp::Preset>> {
    let plan = Plan::new(score, 0, settings).unwrap();
    plan.instruments
        .iter()
        .filter_map(|s| match s {
            Sound::Guitar(_, preset) => Some(*preset),
            Sound::SoundFont { .. } => None,
        })
        .collect()
}

#[test]
fn the_amp_follows_the_sound_the_file_names() {
    use amp::Preset;
    let none = Settings::default();
    // Overdrive pedal and British stack, program "overdriven guitar".
    assert_eq!(
        presets(&score("gp/pick-slide.gp"), &none),
        [Some(Preset::Crunch)]
    );
    // A clean combo, a bass stack.
    assert_eq!(
        presets(&score("gp/anacrusis.gp"), &none),
        [Some(Preset::Clean)]
    );
    assert_eq!(
        presets(&score("gp/lyrics-null.gp"), &none),
        [Some(Preset::Bass)]
    );
    // A steel-string guitar with only an equalizer stays unamped.
    assert_eq!(presets(&score("gp/notes.gp"), &none), [None]);
    // The distortion program without effects in the file: high gain.
    let mut distorted = score("gp/notes.gp");
    distorted.tracks[0].instrument.midi_program = 30;
    distorted.tracks[0].instrument.gp_sound.effects.clear();
    assert_eq!(presets(&distorted, &none), [Some(Preset::HighGain)]);
    // The override turns the amp off for one track.
    let off = Settings {
        no_amp_tracks: vec![0],
        ..Settings::default()
    };
    assert_eq!(presets(&distorted, &off), [None]);
    assert_eq!(presets(&score("gp/pick-slide.gp"), &off), [None]);
    // Tracks on the SoundFont have no amp to report.
    assert!(presets(&score("gp/pick-slide.gp"), &soundfont()).is_empty());
}

/// The graph of the fixture's first track: the guitar engine with `preset`'s amp, its
/// sequence compensated for the amp's latency (unless `compensate` is off).
fn amped_graph(
    score: &Score,
    preset: Option<amp::Preset>,
    rate: u32,
    compensate: bool,
) -> (audio::Graph, usize) {
    let plan = Plan::new(score, 0, &Settings::default()).unwrap();
    let Sound::Guitar(setup, _) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
    let amp = preset.map(|p| amp::BuiltinAmp::new(p, rate).unwrap());
    let instrument = guitar::GuitarInstrument::with_amp(setup, rate, amp);
    let latency = instrument.latency();
    let track = Track {
        name: "guitar".into(),
        instrument: Box::new(instrument),
        inserts: Vec::new(),
        sequence: Sequence::default(),
        gain: preset.map_or(guitar::GUITAR_GAIN, guitar::amp_gain),
    };
    let mut graph = audio::Graph::with_workers(vec![track], Vec::new(), 0);
    let lead = if compensate { latency } else { 0 };
    let mut sequences = plan.sequences(score, f64::from(rate), &[lead]);
    sequences.truncate(1);
    graph.cue(&mut audio::Cue {
        sequences,
        position: 0,
    });
    graph.set_playing(true);
    (graph, latency)
}

fn render_mono(graph: &mut audio::Graph, seconds: usize, rate: u32, block: usize) -> Vec<f32> {
    let mut left = vec![0.0; seconds * rate as usize];
    let mut right = left.clone();
    for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        graph.render(l, r);
    }
    left
}

#[test]
fn amped_guitar_sounds_without_allocating_and_without_clipping() {
    let score = score("gp/pick-slide.gp");
    let rate = 48_000;
    let (mut graph, latency) = amped_graph(&score, Some(amp::Preset::HighGain), rate, true);
    assert!(latency >= 128, "{latency}");
    let mut out = vec![0.0; 4 * rate as usize];
    let mut right = out.clone();
    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    for (l, r) in out.chunks_mut(128).zip(right.chunks_mut(128)) {
        graph.render(l, r);
    }
    let allocations = audio::audio_thread_allocations() - before;
    audio::set_audio_thread(false);
    assert_eq!(allocations, 0);
    let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(peak > 0.02 && peak < 1.0, "peak {peak}");
}

/// Lag (frames) at which the envelope of `b` best matches that of `a`: positive when `b` is
/// later.
fn envelope_lag(a: &[f32], b: &[f32], max: i64) -> i64 {
    let envelope = |x: &[f32]| -> Vec<f32> {
        let mut y = 0.0f32;
        x.iter()
            .map(|v| {
                y += (v.abs() - y) * 0.05;
                y
            })
            .collect()
    };
    let (a, b) = (envelope(a), envelope(b));
    let score = |lag: i64| -> f64 {
        (0..a.len() as i64)
            .filter(|&i| i + lag >= 0 && ((i + lag) as usize) < b.len())
            .map(|i| f64::from(a[i as usize]) * f64::from(b[(i + lag) as usize]))
            .sum()
    };
    (-max..=max)
        .max_by(|&x, &y| score(x).total_cmp(&score(y)))
        .unwrap()
}

#[test]
fn amped_and_clean_guitar_are_aligned_after_compensation() {
    let score = score("gp/pick-slide.gp");
    let rate = 48_000;
    let (mut clean, _) = amped_graph(&score, None, rate, true);
    let (mut amped, latency) = amped_graph(&score, Some(amp::Preset::Crunch), rate, true);
    let (mut late, _) = amped_graph(&score, Some(amp::Preset::Crunch), rate, false);
    let clean = render_mono(&mut clean, 3, rate, 256);
    let compensated = render_mono(&mut amped, 3, rate, 256);
    let uncompensated = render_mono(&mut late, 3, rate, 256);
    let lag = envelope_lag(&clean, &compensated, 400);
    eprintln!("LAG compensated {lag}, latency {latency}");
    // What remains is the filters' group delay (the amp is not a pure delay): about a
    // millisecond, below what a player notices between instruments.
    assert!(lag.abs() <= 64, "lag {lag} frames");
    // Without the compensation the amp would be late by its latency.
    let lag = envelope_lag(&clean, &uncompensated, 400);
    eprintln!("LAG uncompensated {lag}");
    assert!(
        (lag - latency as i64).abs() <= 64 && lag > 64,
        "lag {lag}, latency {latency}"
    );
}

#[test]
fn compensated_guitar_loops_keep_the_first_events_of_every_pass() {
    let score = score("gp5/repeat-close.gp5");
    let settings = Settings {
        looping: Some(2..3),
        ..Settings::default()
    };
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let t = &plan.timeline;
    let (start, end) = t.looping.unwrap();
    let lead = 128u64;
    let plain = plan.sequences(&score, GUITAR_RATE, &[0]);
    let early = plan.sequences(&score, GUITAR_RATE, &[lead as usize]);
    assert_eq!(plain[0].length(), early[0].length());
    let intro = (t.at(start) * GUITAR_RATE).round() as u64;
    let span = ((end - start) / t.speed * GUITAR_RATE).round() as u64;
    let plain_onsets = guitar_onsets(&plain[0], intro + 3 * span);
    let early_onsets = guitar_onsets(&early[0], intro + 3 * span);
    // In each pass the compensated onsets are the plain ones, `lead` earlier (the loop's first
    // events of the next pass arrive at the end of the previous one).
    for pass in 0..3u64 {
        let from = intro + pass * span;
        let a: Vec<_> = plain_onsets
            .iter()
            .filter(|o| o.0 >= from && o.0 < from + span)
            .map(|o| (o.0.saturating_sub(lead), o.1))
            .collect();
        let b: Vec<_> = early_onsets
            .iter()
            .filter(|o| o.0 + lead >= from && o.0 + lead < from + span)
            .copied()
            .collect();
        assert!(!a.is_empty());
        // Events within `lead` of the loop's start play at its start instead (late by less
        // than `lead`); the others exactly `lead` early.
        assert_eq!(b.len(), a.len(), "pass {pass}: {b:?} {a:?}");
        for (b, a) in b.iter().zip(&a) {
            assert_eq!(b.1, a.1);
            assert!(b.0.abs_diff(a.0) <= lead, "pass {pass}: {b:?} {a:?}");
        }
    }
}

#[test]
fn the_mixer_starts_from_the_file() {
    // Guitar Pro 7: the bar 0 automation of the channel strip is 0.72, i.e. about -1.8 dB.
    let mix = initial_mix(&score("gp/chords.gp"));
    assert!(!mix.tracks.is_empty());
    for track in &mix.tracks {
        assert!((track.volume_db + 1.83).abs() < 0.02, "{}", track.volume_db);
        assert_eq!((track.pan, track.mute, track.solo), (0.0, false, false));
    }
    // Guitar Pro 5: 13 of 16 is just above unity.
    let mix = initial_mix(&score("gp5/notes.gp5"));
    assert!(
        (mix.tracks[0].volume_db - 0.27).abs() < 0.01,
        "{}",
        mix.tracks[0].volume_db
    );
}

#[test]
fn mixer_changes_are_heard_without_allocating() {
    use audio::{Cue, Graph};
    use std::sync::Arc;

    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    let Sound::Guitar(setup, _) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
    let rate = 48_000;
    let track = Track {
        name: "guitar".into(),
        instrument: Box::new(guitar::GuitarInstrument::new(setup, rate)),
        inserts: Vec::new(),
        sequence: Sequence::default(),
        gain: guitar::GUITAR_GAIN,
    };
    let mixer = mixer_for(&MixState::default(), 1);
    let mut graph = Graph::with_mixer(vec![track], Vec::new(), 0, Arc::clone(&mixer));
    let mut sequences = plan.sequences(&score, f64::from(rate), &[0]);
    sequences.truncate(1);
    graph.cue(&mut Cue {
        sequences,
        position: 0,
    });
    graph.set_playing(true);
    let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    let render = |graph: &mut Graph, frames: usize| {
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        audio::set_audio_thread(true);
        let before = audio::audio_thread_allocations();
        for (l, r) in l.chunks_mut(128).zip(r.chunks_mut(128)) {
            graph.render(l, r);
        }
        let allocations = audio::audio_thread_allocations() - before;
        audio::set_audio_thread(false);
        assert_eq!(allocations, 0);
        (l, r)
    };
    let (open, _) = render(&mut graph, 48_000);
    assert!(rms(&open) > 0.005);
    // Change every control while the graph keeps rendering.
    let mix = MixState {
        tracks: vec![TrackMix {
            volume_db: -6.0,
            pan: 1.0,
            mute: false,
            solo: false,
        }],
        master_db: 0.0,
    };
    mix.apply_to(&mixer);
    let _ = render(&mut graph, 4_800);
    let (l, r) = render(&mut graph, 48_000);
    assert!(rms(&l) < 1e-6, "the left channel is panned away");
    assert!(rms(&r) > 0.0);
    mixer.set_mute(0, true);
    let _ = render(&mut graph, 2_400);
    let (l, r) = render(&mut graph, 9_600);
    assert!(rms(&l) == 0.0 && rms(&r) == 0.0, "muted");
    mixer.set_solo(0, true);
    let _ = render(&mut graph, 2_400);
    let (_, r) = render(&mut graph, 9_600);
    assert!(rms(&r) > 0.0, "solo wins over mute");
}

#[test]
fn a_rebuilt_graph_gets_the_players_mixer() {
    // The player keeps its MixState and builds each graph's mixer from it.
    let mix = MixState {
        tracks: vec![
            TrackMix {
                volume_db: -12.0,
                pan: -0.5,
                mute: true,
                solo: false,
            },
            TrackMix {
                solo: true,
                ..TrackMix::default()
            },
        ],
        master_db: -3.0,
    };
    let mixer = mixer_for(&mix, 2);
    assert_eq!(mixer.len(), 3);
    assert!((mixer.volume(0) - audio::db_to_gain(-12.0)).abs() < 1e-6);
    assert_eq!(mixer.pan(0), -0.5);
    assert!(mixer.mute(0) && mixer.solo(1));
    assert!((mixer.master() - audio::db_to_gain(-3.0)).abs() < 1e-6);
    // The metronome (the last channel) ignores solo: it is heard although track 1 is soloed.
    assert!(mixer.audible(2, mixer.any_solo()));
    assert!(!mixer.audible(0, mixer.any_solo()));
}

/// Halves the signal, like a plugin that does something.
struct Half;

impl Processor for Half {
    fn name(&self) -> &str {
        "half"
    }
    fn process(&mut self, _: &[audio::Event], left: &mut [f32], right: &mut [f32]) {
        left.iter_mut()
            .chain(right.iter_mut())
            .for_each(|x| *x *= 0.5);
    }
    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any + Send> {
        self
    }
}

#[test]
fn inserts_change_while_playing_without_allocating() {
    use audio::{Cue, Graph, Insert, InsertChange};

    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    let Sound::Guitar(setup, _) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
    let rate = 48_000;
    let track = Track {
        name: "guitar".into(),
        instrument: Box::new(guitar::GuitarInstrument::new(setup, rate)),
        inserts: Vec::new(),
        sequence: Sequence::default(),
        gain: guitar::GUITAR_GAIN,
    };
    let mut graph = Graph::with_workers(vec![track], Vec::new(), 0);
    let mut sequences = plan.sequences(&score, f64::from(rate), &[0]);
    sequences.truncate(1);
    graph.cue(&mut Cue {
        sequences,
        position: 0,
    });
    graph.set_playing(true);
    graph.start();
    let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    // Renders `frames` and applies `changes` first, counting what the audio thread allocates
    // (the boxes of the changes are made on the main thread, before).
    let render = |graph: &mut Graph, frames: usize, mut changes: Vec<InsertChange>| {
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        audio::set_audio_thread(true);
        let before = audio::audio_thread_allocations();
        for change in &mut changes {
            graph.change_inserts(change);
        }
        for (l, r) in l.chunks_mut(128).zip(r.chunks_mut(128)) {
            graph.render(l, r);
        }
        let allocations = audio::audio_thread_allocations() - before;
        audio::set_audio_thread(false);
        assert_eq!(allocations, 0);
        // The changes leave here, to be freed on this thread.
        drop(changes);
        rms(&l)
    };
    let add = |id| InsertChange::Add {
        track: 0,
        index: usize::MAX,
        insert: Some(Insert::new(id, Box::new(Half))),
    };
    let plain = render(&mut graph, 24_000, Vec::new());
    assert!(plain > 0.005);
    let halved = render(&mut graph, 24_000, vec![add(1)]);
    assert!(halved < plain * 0.9, "{halved} vs {plain}");
    let count = |graph: &Graph| graph.tracks().next().unwrap().inserts.len();
    render(&mut graph, 4_800, vec![add(2), add(3)]);
    assert_eq!(count(&graph), 3);
    let to_front = InsertChange::Move {
        track: 0,
        id: 3,
        to: 0,
    };
    render(&mut graph, 4_800, vec![to_front]);
    let remove = |id| InsertChange::Remove {
        track: 0,
        id,
        removed: None,
    };
    render(&mut graph, 4_800, vec![remove(1), remove(2)]);
    assert_eq!(count(&graph), 1);
}
