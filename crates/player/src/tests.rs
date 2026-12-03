// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::time::{Duration, Instant};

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
    let first = score.tempo_changes[0].clone();
    score.tempo_changes[0].ramp_to_next = true;
    score.tempo_changes.push(model::TempoChange {
        bar: score.master_bars.len() - 1,
        quarters_per_minute: 2.0 * first.quarters_per_minute,
        ramp_to_next: false,
        text: String::new(),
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
    let Sound::Guitar(setup) = &plan.instruments[0] else {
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
        automation: Default::default(),
        position: 0,
        at: None,
        instruments: Vec::new(),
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

/// The amp preset every guitar and bass track of a fixture gets by default (as the amp
/// insert of an offline render, or of a song opened without chains).
fn presets(score: &Score, settings: &Settings) -> Vec<Option<amp::Preset>> {
    let plan = Plan::new(score, 0, settings).unwrap();
    plan.instruments
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match s {
            Sound::Guitar(_) => Some(if settings.no_amp_tracks.contains(&i) {
                None
            } else {
                crate::sounds::default_amp(&score.tracks[i])
            }),
            _ => None,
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
    let Sound::Guitar(setup) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
    let instrument = guitar::GuitarInstrument::new(setup, rate);
    // The amp is the track's insert (#382).
    let mut inserts = Vec::new();
    let mut latency = 0;
    if let Some(p) = preset {
        let (handle, processor) =
            crate::ampinsert::AmpHandle::new(crate::AmpSettings::preset(p), rate).unwrap();
        latency = handle.latency();
        inserts.push(audio::Insert::new(1, Box::new(processor)));
        // The handle can go: the processor keeps its amp.
        drop(handle);
    }
    let track = Track {
        name: "guitar".into(),
        instrument: Box::new(instrument),
        inserts,
        sequence: Sequence::default(),
        gain: guitar::GUITAR_GAIN,
    };
    let mut graph = audio::Graph::with_workers(vec![track], Vec::new(), 0);
    let lead = if compensate { latency } else { 0 };
    let mut sequences = plan.sequences(score, f64::from(rate), &[lead]);
    sequences.truncate(1);
    graph.cue(&mut audio::Cue {
        sequences,
        automation: Default::default(),
        position: 0,
        at: None,
        instruments: Vec::new(),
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
    let Sound::Guitar(setup) = &plan.instruments[0] else {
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
        automation: Default::default(),
        position: 0,
        at: None,
        instruments: Vec::new(),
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
        metronome_db: 0.0,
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
        metronome_db: 0.0,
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
    let Sound::Guitar(setup) = &plan.instruments[0] else {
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
        automation: Default::default(),
        position: 0,
        at: None,
        instruments: Vec::new(),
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

// ---------------------------------------------------------------------------------------
// Chasing notes and re-cueing after an edit

/// A fixture with a note that starts in one bar and still sounds when the next bar (the first
/// occurrence of the master bar `bar`) begins: (score, track, bar, key).
fn held_across_a_bar() -> (Score, usize, usize, u8) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io-gp/tests/alphatab");
    let mut files = Vec::new();
    for dir in ["gp5", "gp"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            files.push(format!(
                "{dir}/{}",
                entry.unwrap().file_name().into_string().unwrap()
            ));
        }
    }
    files.sort();
    for file in files {
        let Some(score) = std::fs::read(root.join(&file))
            .ok()
            .and_then(|bytes| io_gp::import(&bytes).ok())
            .map(|i| i.score)
        else {
            continue;
        };
        let performance = Performance::compile(&score);
        for (track, part) in performance.parts.iter().enumerate() {
            if part.drums {
                continue;
            }
            for (k, occurrence) in performance.bars.iter().enumerate().skip(1) {
                if performance.first_occurrence(occurrence.bar) != Some(k) {
                    continue;
                }
                let at = performance.bar_seconds[k];
                // One note held and none starting there, so counts are unambiguous.
                let held: Vec<_> = part.notes.iter().filter(|n| chased(n, at)).collect();
                let starting = part.notes.iter().filter(|n| (n.start - at).abs() < 1e-3);
                if held.len() == 1 && starting.count() == 0 {
                    return (score, track, occurrence.bar, held[0].key);
                }
            }
        }
    }
    panic!("no fixture has a note held across a bar line");
}

#[test]
fn a_note_held_into_the_play_position_sounds_from_it() {
    let (score, track, bar, key) = held_across_a_bar();
    let plan = Plan::new(&score, bar, &soundfont()).unwrap();
    let mut sequence = plan.sequences(&score, RATE, &[])[track].clone();
    let ons = note_ons(&mut sequence, 10_000_000);
    // Played from the bar, the held note starts right away, once.
    assert_eq!(ons.iter().filter(|o| o.1 == key && o.0 == 0).count(), 1);
    // It ends where it would have: its note-off is in the sequence.
    let mut out = Vec::with_capacity(4096);
    sequence.seek(0);
    sequence.collect(0, 10_000_000, &mut out);
    let offs = out
        .iter()
        .filter(|e| matches!(e.kind, EventKind::NoteOff { key: k, .. } if k == key))
        .count();
    assert!(offs >= 1);
}

#[test]
fn a_loop_picks_up_held_notes_once_per_pass() {
    let (score, track, bar, key) = held_across_a_bar();
    let settings = Settings {
        looping: Some(bar..bar + 1),
        ..soundfont()
    };
    let plan = Plan::new(&score, bar, &settings).unwrap();
    let t = &plan.timeline;
    let (start, end) = t.looping.unwrap();
    let span = ((end - start) / t.speed * RATE).round() as u32;
    let mut sequence = plan.sequences(&score, RATE, &[])[track].clone();
    let mut out = Vec::with_capacity(4096);
    sequence.seek(0);
    sequence.collect(0, span * 3, &mut out);
    let at_start: Vec<u32> = out
        .iter()
        .filter(|e| matches!(e.kind, EventKind::NoteOn { key: k, .. } if k == key))
        .map(|e| e.frame)
        .filter(|f| f % span == 0)
        .collect();
    // Frames 0, span and 2 * span: one note-on each, none doubled.
    assert_eq!(at_start, vec![0, span, 2 * span]);
}

#[test]
fn starting_inside_a_loop_plays_on_and_then_repeats_the_whole_section() {
    let score = score("gp5/repeat-close.gp5");
    let settings = Settings {
        looping: Some(0..2),
        ..soundfont()
    };
    let whole = Plan::new(&score, 0, &settings).unwrap();
    let (start, end) = whole.timeline.looping.unwrap();
    let section = ((end - start) * RATE).round() as u32;
    // Resume in the middle of the second bar, with the engine's clock at 10 s.
    let from = whole.timeline.performance.bar_seconds[1] + 0.2;
    let o = &whole.timeline.performance.bars[1];
    let offset = whole.timeline.performance.tempo.position(from) - o.start.to_f64();
    let plan = Plan::build(
        &score,
        Origin::Resume {
            occurrence: 1,
            bar: o.bar,
            offset,
            clock: 10.0,
        },
        &settings,
        &Available::default(),
    )
    .unwrap();
    let t = &plan.timeline;
    assert!(t.starts_inside_loop());
    let sequences = plan.sequences(&score, RATE, &[]);
    let rest = ((end - t.from) * RATE).round() as u32;
    let origin = (10.0 * RATE) as u64;
    let mut out = Vec::with_capacity(8192);
    let mut sequence = sequences[0].clone();
    sequence.seek(origin);
    sequence.collect(origin, rest + 3 * section, &mut out);
    // After the rest of the section, every pass is the whole section again.
    let ons = |from: u32, to: u32| -> Vec<(u32, u8)> {
        out.iter()
            .filter_map(|e| match e.kind {
                EventKind::NoteOn { key, .. } if e.frame >= from && e.frame < to => {
                    Some((e.frame - from, key))
                }
                _ => None,
            })
            .collect()
    };
    let first = ons(rest, rest + section);
    assert!(!first.is_empty());
    assert_eq!(ons(rest + section, rest + 2 * section), first);
    assert_eq!(ons(rest + 2 * section, rest + 3 * section), first);
    // The status follows: after `rest` frames the clock is at the section's start again.
    let seconds = t.performance_seconds(10.0 + f64::from(rest) / RATE + 0.001);
    assert!(
        (seconds - (start + 0.001)).abs() < 1e-6,
        "{seconds} {start}"
    );
}

#[test]
fn a_ringing_string_is_picked_up_again_quieter() {
    use ::guitar::{Action, Attack, Mute, Touch};
    let pluck = |pitch: f32, velocity: f32| Action::Pluck {
        pitch,
        velocity,
        attack: Attack::Pick,
        mute: Mute::Open,
        harmonic: 1,
        upstroke: false,
        touch: Touch::default(),
    };
    let events = vec![
        (100, 0, pluck(40.0, 0.8)),
        (150, 1, pluck(45.0, 0.8)),
        (400, 1, Action::Release),
        (
            500,
            0,
            Action::Legato {
                pitch: 42.0,
                velocity: 0.8,
                attack: Attack::Pick,
            },
        ),
        (900, 2, pluck(50.0, 0.8)),
    ];
    let resumed = guitar::resume(&events, 800, 1000);
    // String 0 rings (moved to 42 by the hammer-on), string 1 was damped: the note comes
    // back at frame 0, quieter; what follows is shifted.
    assert_eq!(resumed.len(), 2);
    match resumed[0] {
        (
            0,
            0,
            Action::Pluck {
                pitch, velocity, ..
            },
        ) => {
            assert_eq!(pitch, 42.0);
            assert!(velocity < 0.8 && velocity > 0.28, "{velocity}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(resumed[1].0, 100);
    // Starting after the damping picks up nothing on that string.
    assert!(guitar::resume(&events, 450, 1000).iter().all(|e| e.1 != 1));
}

/// A score with the notes of master bar `bar` removed from every track.
fn silenced(score: &Score, bar: usize) -> Score {
    let mut edited = score.clone();
    for track in &mut edited.tracks {
        for staff in &mut track.staves {
            if let Some(b) = staff.bars.get_mut(bar) {
                for voice in &mut b.voices {
                    for beat in &mut voice.beats {
                        beat.notes.clear();
                    }
                }
            }
        }
    }
    edited
}

#[test]
fn a_recue_hears_the_edit_from_the_play_position_on() {
    let score = score("gp5/repeat-close.gp5");
    let edited = silenced(&score, score.master_bars.len() - 1);
    let settings = soundfont();
    let plain = Plan::new(&score, 0, &settings).unwrap();
    let clock = plain.timeline.performance.bar_seconds[1] + 0.1;
    let seconds = plain.timeline.performance_seconds(clock);
    let cursor = plain.timeline.performance.locate(seconds).unwrap();
    let origin = Origin::Resume {
        occurrence: cursor.occurrence,
        bar: cursor.bar,
        offset: cursor.offset,
        clock,
    };
    let same = Plan::build(&score, origin, &settings, &Available::default()).unwrap();
    let after = Plan::build(&edited, origin, &settings, &Available::default()).unwrap();
    // The playhead didn't move.
    assert!((same.timeline.from - after.timeline.from).abs() < 1e-9);
    let count = |plan: &Plan, score: &Score| -> usize {
        plan.sequences(score, RATE, &[])[..score.tracks.len()]
            .iter()
            .cloned()
            .map(|mut s| {
                let mut out = Vec::with_capacity(4096);
                let position = (clock * RATE) as u64;
                s.seek(position);
                s.collect(position, 10_000_000, &mut out);
                out.iter()
                    .filter(|e| matches!(e.kind, EventKind::NoteOn { .. }))
                    .count()
            })
            .sum()
    };
    let (before, now) = (count(&same, &score), count(&after, &edited));
    assert!(now < before, "{now} notes after the edit, {before} before");
}

#[test]
fn a_scheduled_cue_swaps_at_its_frame_without_allocating() {
    use audio::{Cue, Graph};

    let score = score("gp5/repeat-close.gp5");
    let edited = silenced(&score, 0);
    let rate = 48_000u32;
    let settings = Settings::default();
    let plan = Plan::new(&score, 0, &settings).unwrap();
    let Sound::Guitar(setup) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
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
        automation: Default::default(),
        position: 0,
        at: None,
        instruments: Vec::new(),
    });
    graph.set_playing(true);

    // At 0.5 s the music is swapped for the edited one (bar 0 silenced); the clock goes on.
    let at = u64::from(rate) / 2;
    let swapped = Plan::build(
        &edited,
        Origin::Resume {
            occurrence: 0,
            bar: 0,
            offset: 0.0,
            clock: at as f64 / f64::from(rate),
        },
        &settings,
        &Available::default(),
    )
    .unwrap();
    let mut new_sequences = swapped.sequences(&edited, f64::from(rate), &[]);
    new_sequences.truncate(1);
    let mut cue = Some(Box::new(Cue {
        sequences: new_sequences,
        automation: Default::default(),
        position: 0,
        at: Some(at),
        instruments: Vec::new(),
    }));
    let total = 2 * rate as usize;
    let mut left = vec![0.0; total];
    let mut right = left.clone();
    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    let mut applied = None;
    for (i, (l, r)) in left.chunks_mut(100).zip(right.chunks_mut(100)).enumerate() {
        if i == 3 {
            // Commands arrive between blocks, before the frame is reached.
            assert!(graph.schedule(cue.take().unwrap()).is_none());
        }
        graph.render(l, r);
        applied = applied.or_else(|| graph.take_applied());
    }
    let allocations = audio::audio_thread_allocations() - before;
    audio::set_audio_thread(false);
    assert_eq!(allocations, 0);
    // It took effect once, the position just went on, and the old sequence came back.
    assert_eq!(graph.position(), total as u64);
    let applied = applied.expect("the cue took effect");
    assert!(applied.sequences[0].event_count() > 0);
}

/// A score with the settings a session reported, as the document holds them.
fn with_settings(score: &Score, song: &SavedSong) -> Score {
    let mut score = score.clone();
    score.mixer = saved::to_mixer(&score, song).0;
    score
}

#[test]
fn a_session_takes_the_mix_from_the_song() {
    let score = score("gp5/repeat-close.gp5");
    let mut first = Session::new(None, Default::default());
    first.open_song(&score, None);
    assert!(first.take_changed().is_none());
    first.set_mixer(
        &score,
        Some(0),
        &MixUpdate {
            volume_db: Some(-9.0),
            mute: Some(true),
            ..MixUpdate::default()
        },
    );
    first.set_mixer(
        &score,
        None,
        &MixUpdate {
            master_db: Some(-2.0),
            ..MixUpdate::default()
        },
    );
    let saved = first.mixer(&score).clone();
    let changed = first.take_changed().expect("the settings changed");
    assert!(first.take_changed().is_none());
    // The song holds them: the next session opens it with the same mix.
    let song = with_settings(&score, &changed);
    let mut second = Session::new(None, Default::default());
    second.open_song(&song, saved::from_mixer(&song, &|_| None));
    assert_eq!(second.mixer(&song), &saved);
    assert_eq!(saved.tracks[0].volume_db, -9.0);
    // A song without settings starts from what its file says.
    let mut plain = Session::new(None, Default::default());
    plain.open_song(&score, saved::from_mixer(&score, &|_| None));
    assert_eq!(plain.mixer(&score), &initial_mix(&score));
    // Channels of tracks that are gone are dropped, the others kept by ID.
    let mut fewer = song.clone();
    fewer.tracks.remove(0);
    let mut third = Session::new(None, Default::default());
    third.open_song(&fewer, saved::from_mixer(&fewer, &|_| None));
    assert_eq!(third.mixer(&fewer).tracks.len(), fewer.tracks.len());
    assert_eq!(third.mixer(&fewer).master_db, -2.0);
}

#[test]
fn the_old_settings_file_is_read_and_becomes_a_mixer() {
    let score = score("gp5/repeat-close.gp5");
    let dir = temp_dir("migrate");
    let key = SongKey {
        path: "song.gp5".into(),
        hash: 7,
    };
    let old = SavedSong {
        mix: Some(MixState {
            tracks: initial_mix(&score).tracks,
            master_db: -3.0,
            metronome_db: 0.0,
        }),
        inserts: vec![SavedInsert {
            track: audio::MASTER,
            name: "Limiter".into(),
            key: "vst3:AABB:00000001".into(),
            bypass: true,
            state: Some(vec![1, 2, 3]),
            amp: None,
        }],
        amp_chains: Vec::new(),
        sounds: vec![SavedSound {
            track: 0,
            choice: SoundChoice::SoundFont,
            name: String::new(),
            state: None,
        }],
    };
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(saved::file_for(&dir, &key.path), old.to_text(&key)).unwrap();
    // Found for the same file content only.
    assert!(
        saved::load(
            &dir,
            &SongKey {
                hash: 8,
                ..key.clone()
            }
        )
        .is_none()
    );
    let loaded = saved::load(&dir, &key).expect("the old file is read");
    let (mixer, blobs) = saved::to_mixer(&score, &loaded);
    assert_eq!(blobs.len(), 1);
    assert_eq!(
        mixer.chain(None)[0].state,
        Some(saved::hash_state(&[1, 2, 3]))
    );
    assert_eq!(mixer.sound(score.tracks[0].id).unwrap().kind, "soundfont");
    // And back: the song's settings equal the old file's.
    let mut song = score.clone();
    song.mixer = mixer;
    let state = blobs[0].clone();
    let back = saved::from_mixer(&song, &|h| (h == &state.0).then(|| state.1.clone())).unwrap();
    let mut expected = old.clone();
    expected.mix.as_mut().unwrap().metronome_db = 0.0;
    // The master's chain is written in the current version.
    expected.amp_chains = vec![audio::MASTER];
    assert_eq!(back, expected);
    let _ = std::fs::remove_dir_all(&dir);
}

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

#[test]
fn a_plugins_state_is_saved_and_restored_in_both_formats() {
    use plugins::{Format, Kind};
    // Uses the effects installed on this machine (none: nothing to check).
    let (found, _) = plugins::scan(&[]);
    for format in [Format::Clap, Format::Vst3] {
        let Some(info) = found
            .iter()
            .find(|p| p.format == format && p.kind == Kind::Effect)
        else {
            continue;
        };
        let mut inserts = Inserts::new();
        let insert = inserts.load(0, 0, info, 48_000).unwrap();
        let id = insert.id;
        inserts.park(insert);
        let saved = inserts.export();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].key, plugin_key(info));
        let state = saved[0].state.clone().expect("the plugin has a state");
        assert!(!state.is_empty());
        assert!(
            inserts.load_state(id, &state),
            "{format:?} takes its own state"
        );
        // Garbage is refused rather than crashing the plugin host.
        let _ = inserts.load_state(id, &[1, 2, 3]);
        inserts.clear();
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
            std::hint::black_box(crate::ampinsert::AmpHandle::new(amp, rate).unwrap());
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

// ---- The drum kit file (ADR 0006) ----

/// A kit zip with one sine sample on key 36, for the tests of the kit's loading.
fn kit_zip(dir: &Path) -> std::path::PathBuf {
    use std::io::{Cursor, Write};
    let mut wav = Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::new(&mut wav, spec).unwrap();
    for i in 0..4410 {
        w.write_sample((8000.0 * (i as f32 * 0.05).sin()) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
    let path = dir.join(KIT_FILE);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("kit.sfz", stored).unwrap();
    zip.write_all(b"<region> key=36 sample=a.wav").unwrap();
    zip.start_file("a.wav", stored).unwrap();
    zip.write_all(&wav.into_inner()).unwrap();
    zip.finish().unwrap();
    path
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("taktloft-player-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sounds")).unwrap();
    dir
}

#[test]
fn find_kit_prefers_the_explicit_path_then_the_resources() {
    let dir = temp_dir("find-kit");
    let explicit = dir.join("mine.zip");
    assert_eq!(find_kit(Some(&explicit), Some(&dir)), Some(explicit));
    // Without an explicit path: the environment variable wins if it is set, else the
    // resources folder.
    if std::env::var_os(KIT_VARIABLE).is_none() {
        let kit = kit_zip(&dir.join("sounds"));
        assert_eq!(find_kit(None, Some(&dir)), Some(kit));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn session_loads_a_kit_in_the_background() {
    let dir = temp_dir("load-kit");
    let path = kit_zip(&dir.join("sounds"));
    let mut session = Session::new(None, Default::default());
    assert!(session.wait_for_kit().is_err(), "no kit was asked for");
    session.load_kit(Some(path));
    let kit = session.wait_for_kit().unwrap();
    assert!(kit.keys()[36] && !kit.keys()[38]);
    assert!(!session.kit_loading());
    let info = session.kit_info().unwrap();
    assert_eq!((info.regions, info.samples), (1, 1));

    // A missing or broken kit is an error, not a hang.
    session.load_kit(Some(dir.join("missing.zip")));
    assert!(session.wait_for_kit().is_err());
    assert!(session.kit_info().is_none());
    session.load_kit(None);
    assert!(
        session
            .wait_for_kit()
            .unwrap_err()
            .contains("no drum kit found")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- What plays a track (ADR 0006, steps 3 and 4) ----

/// What a loaded kit with every key of the Taktloft Rock Kit offers.
fn rock_kit_keys() -> [bool; 128] {
    let mut keys = [false; 128];
    for key in [
        29, 31, 35, 36, 37, 38, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 55, 57, 59,
        91, 92, 93, 94, 95, 96, 97, 98, 126, 127,
    ] {
        keys[key] = true;
    }
    keys
}

fn with_kit() -> Available {
    Available {
        kit_keys: Some(rock_kit_keys()),
        plugin_tracks: Vec::new(),
    }
}

fn plugin_on(tracks: &[usize]) -> Available {
    Available {
        kit_keys: Some(rock_kit_keys()),
        plugin_tracks: tracks.to_vec(),
    }
}

fn choosing(choices: &[SoundChoice]) -> Settings {
    Settings {
        sounds: choices.to_vec(),
        ..Settings::default()
    }
}

fn drum_track(score: &Score) -> usize {
    score
        .tracks
        .iter()
        .position(|t| t.instrument.kind == model::InstrumentKind::Drums)
        .expect("a drum track")
}

#[test]
fn drum_tracks_play_the_kit_when_it_has_their_sounds() {
    // The demo song's drums use kick, snare, hi-hat and crash: the kit has them all.
    let demo = engine::demo::score();
    let drums = drum_track(&demo);
    let plan = Plan::with(&demo, 0, &Settings::default(), &with_kit()).unwrap();
    assert_eq!(plan.instruments[drums], Sound::Kit);
    // No kit: the SoundFont.
    let plan = Plan::new(&demo, 0, &Settings::default()).unwrap();
    assert!(matches!(
        plan.instruments[drums],
        Sound::SoundFont { drums: true, .. }
    ));
    // The fixture with every percussion piece of Guitar Pro is only half covered.
    let tabs = score("gp/drum-tabs.gp");
    let plan = Plan::with(&tabs, 0, &Settings::default(), &with_kit()).unwrap();
    assert!(matches!(
        plan.instruments[drum_track(&tabs)],
        Sound::SoundFont { .. }
    ));
    // A kit with one key covers too little of the track.
    let tabs = demo;
    let mut keys = [false; 128];
    keys[36] = true;
    let poor = Available {
        kit_keys: Some(keys),
        plugin_tracks: Vec::new(),
    };
    let plan = Plan::with(&tabs, 0, &Settings::default(), &poor).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));
    // ... but a kit chosen by hand plays whatever it has.
    let by_hand = choosing(&vec![SoundChoice::Kit; tabs.tracks.len()]);
    let plan = Plan::with(&tabs, 0, &by_hand, &poor).unwrap();
    assert_eq!(plan.instruments[drums], Sound::Kit);
}

#[test]
fn percussion_the_kit_lacks_stays_on_the_soundfont() {
    let percussion = score_with_drums();
    let drums = drum_track(&percussion);
    let covered = sounds::drum_coverage(&percussion.tracks[drums], &rock_kit_keys()).unwrap();
    assert!(covered < KIT_COVERAGE, "coverage {covered}");
    let plan = Plan::with(&percussion, 0, &Settings::default(), &with_kit()).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));
}

#[test]
fn explicit_choices_override_and_impossible_ones_are_ignored() {
    let tabs = score("gp/drum-tabs.gp");
    let drums = drum_track(&tabs);
    let mut choices = vec![SoundChoice::Auto; tabs.tracks.len()];
    choices[drums] = SoundChoice::SoundFont;
    let plan = Plan::with(&tabs, 0, &choosing(&choices), &with_kit()).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));
    // `--soundfont-track` applies to drums too.
    let settings = Settings {
        soundfont_tracks: vec![drums],
        ..Settings::default()
    };
    let plan = Plan::with(&tabs, 0, &settings, &with_kit()).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));

    // A kit on a guitar is ignored: the guitar engine plays it.
    let riff = score("gp5/repeat-close.gp5");
    let plan = Plan::with(&riff, 0, &choosing(&[SoundChoice::Kit]), &with_kit()).unwrap();
    assert!(matches!(plan.instruments[0], Sound::Guitar(..)));
    // The old word for the clean guitar plays the guitar (its amp is an insert); a guitar
    // can be sent to the SoundFont.
    let plan = Plan::with(
        &riff,
        0,
        &choosing(&[SoundChoice::GuitarClean]),
        &with_kit(),
    )
    .unwrap();
    assert!(matches!(plan.instruments[0], Sound::Guitar(_)));
    let plan = Plan::with(&riff, 0, &choosing(&[SoundChoice::SoundFont]), &with_kit()).unwrap();
    assert!(matches!(plan.instruments[0], Sound::SoundFont { .. }));
    // A guitar sound on drums is ignored too.
    let mut choices = vec![SoundChoice::Kit; tabs.tracks.len()];
    choices[drums] = SoundChoice::Guitar;
    let plan = Plan::with(&tabs, 0, &choosing(&choices), &with_kit()).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));
    choices[drums] = SoundChoice::Kit;
    let plan = Plan::with(&tabs, 0, &choosing(&choices), &with_kit()).unwrap();
    assert_eq!(plan.instruments[drums], Sound::Kit);
}

/// The note-ons (key, channel) of a sequence.
fn keys_and_channels(sequence: &mut Sequence) -> Vec<(u8, u8)> {
    let mut out = Vec::with_capacity(8192);
    sequence.seek(0);
    sequence.collect(0, 10_000_000, &mut out);
    out.iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, channel, .. } => Some((key, channel)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_kit_gets_articulations_the_soundfont_gets_general_midi_without_chokes() {
    let tabs = score("gp/drum-tabs.gp");
    let drums = drum_track(&tabs);
    let by_hand = choosing(&vec![SoundChoice::Kit; tabs.tracks.len()]);
    let kit_plan = Plan::with(&tabs, 0, &by_hand, &with_kit()).unwrap();
    let font_plan = Plan::new(&tabs, 0, &Settings::default()).unwrap();
    let kit = keys_and_channels(&mut kit_plan.sequences(&tabs, RATE, &[])[drums]);
    let font = keys_and_channels(&mut font_plan.sequences(&tabs, RATE, &[])[drums]);
    assert!(kit.iter().all(|&(_, channel)| channel == 9));
    assert!(font.iter().all(|&(_, channel)| channel == 9));
    let keys: Vec<u8> = kit.iter().map(|&(k, _)| k).collect();
    for key in [29, 31, 91, 92, 93, 94, 95] {
        assert!(keys.contains(&key), "the fixture plays articulation {key}");
    }
    let chokes = keys
        .iter()
        .filter(|&&k| playback::drums::is_choke(k))
        .count();
    assert!(chokes > 0);
    // The SoundFont plays everything else, on the plain notes.
    assert_eq!(font.len() + chokes, kit.len());
    assert!(font.iter().all(|&(k, _)| k < 91));
    assert!(font.iter().any(|&(k, _)| k == 46) && font.iter().any(|&(k, _)| k == 38));
}

#[test]
fn a_plugin_is_the_sound_only_while_the_track_has_one() {
    let tabs = score("gp/drum-tabs.gp");
    let drums = drum_track(&tabs);
    let mut choices = vec![SoundChoice::Auto; tabs.tracks.len()];
    choices[drums] = SoundChoice::Plugin("clap:x:1".into());
    let settings = choosing(&choices);
    // Chosen but not loaded: automatic.
    let plan = Plan::with(&tabs, 0, &settings, &with_kit()).unwrap();
    assert!(matches!(plan.instruments[drums], Sound::SoundFont { .. }));
    // Loaded: it plays, drums on channel 10 with General MIDI keys and no chokes.
    let plan = Plan::with(&tabs, 0, &settings, &plugin_on(&[drums])).unwrap();
    assert_eq!(plan.instruments[drums], Sound::Plugin { track: drums });
    let font = Plan::new(&tabs, 0, &Settings::default()).unwrap();
    let theirs = keys_and_channels(&mut plan.sequences(&tabs, RATE, &[])[drums]);
    let general = keys_and_channels(&mut font.sequences(&tabs, RATE, &[])[drums]);
    assert_eq!(theirs, general);
    assert!(theirs.iter().all(|&(_, channel)| channel == 9));
    // A pitched track on a plugin plays on channel 1 (0).
    let riff = score("gp5/repeat-close.gp5");
    let settings = choosing(&[SoundChoice::Plugin("clap:x:1".into())]);
    let plan = Plan::with(&riff, 0, &settings, &plugin_on(&[0])).unwrap();
    assert_eq!(plan.instruments[0], Sound::Plugin { track: 0 });
    let played = keys_and_channels(&mut plan.sequences(&riff, RATE, &[])[0]);
    assert!(!played.is_empty() && played.iter().all(|&(_, channel)| channel == 0));
}

#[test]
fn instrument_plugins_are_parked_between_graphs() {
    let mut inserts = Inserts::new();
    assert!(inserts.instrument_tracks().is_empty());
    inserts.park_test_instrument(2, "Synth");
    assert_eq!(inserts.instrument_tracks(), [2]);
    let view = inserts.instrument(2, &[]).unwrap();
    assert_eq!(view.name, "Synth");
    // A graph takes it; while it is away nothing is parked, and it comes back.
    let processor = inserts.take_instrument(2).expect("parked");
    assert_eq!(processor.name(), "silence");
    assert!(inserts.take_instrument(2).is_none());
    inserts.park_instrument(2, processor);
    assert!(inserts.take_instrument(2).is_some());
    // Instruments of tracks beyond the song are dropped with the song's other plugins.
    inserts.park_instrument(2, Box::new(audio::Silence));
    inserts.drop_beyond(2);
    assert!(inserts.instrument_tracks().is_empty());
}

/// A session with the drum fixture opened as a song.
fn session_in(_dir: &Path) -> (Session, Score, ()) {
    let mut session = Session::new(None, Default::default());
    let score = score("gp/drum-tabs.gp");
    session.open_song(&score, None);
    (session, score, ())
}

#[test]
fn the_sound_of_a_track_is_saved_with_the_song() {
    let dir = temp_dir("sounds-saved");
    let (mut session, score, ()) = session_in(&dir);
    let drums = drum_track(&score);
    assert!(session.sound_choices().is_empty());
    // Nothing to play on: the choice is still taken, and the next play uses it.
    session
        .set_track_sound(&score, drums, SoundChoice::SoundFont)
        .unwrap();
    assert_eq!(session.sound_choices()[drums], SoundChoice::SoundFont);
    // Impossible choices are refused and change nothing.
    assert!(
        session
            .set_track_sound(&score, drums, SoundChoice::Guitar)
            .is_err()
    );
    assert!(
        session
            .set_track_sound(&score, 99, SoundChoice::SoundFont)
            .is_err()
    );
    assert!(
        session
            .set_track_sound(&score, drums, SoundChoice::Plugin("clap:nothing:0".into()))
            .is_err()
    );
    assert_eq!(session.sound_choices()[drums], SoundChoice::SoundFont);
    // The song holds it: another session finds it again when the song opens.
    let song = with_settings(&score, &session.take_changed().expect("changed"));
    let mut again = Session::new(None, Default::default());
    again.open_song(&song, saved::from_mixer(&song, &|_| None));
    assert_eq!(again.sound_choices()[drums], SoundChoice::SoundFont);
    // Back to automatic: nothing is saved for it.
    session
        .set_track_sound(&score, drums, SoundChoice::Auto)
        .unwrap();
    let song = with_settings(&score, &session.take_changed().expect("changed"));
    let mut third = Session::new(None, Default::default());
    third.open_song(&song, saved::from_mixer(&song, &|_| None));
    assert!(
        third
            .sound_choices()
            .iter()
            .all(|c| *c == SoundChoice::Auto)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sounds_json_lists_what_each_track_can_play() {
    let dir = temp_dir("sounds-json");
    let (mut session, tabs, _) = session_in(&dir);
    let json = session.sounds_json(&tabs);
    assert!(json.contains(r#""kit":{"state":"missing"}"#), "{json}");
    assert!(json.contains(r#""scanning":"#));
    // Without a kit a drum track plays the SoundFont and offers no kit.
    let drums = drum_track(&tabs);
    let tracks: Vec<&str> = json.split(r#"{"choice":"#).skip(1).collect();
    assert_eq!(tracks.len(), tabs.tracks.len());
    let own = tracks[drums];
    assert!(
        own.starts_with(r#""auto","plays":"soundfont","options":["auto","soundfont","plugin"]"#),
        "{own}"
    );
    assert!(own.contains(r#""coverage":null"#) && own.contains(r#""plugin":null"#));
    // A guitar offers the guitar (its amp is an insert, #382).
    let riff = score("gp/pick-slide.gp");
    let json = session.sounds_json(&riff);
    assert!(
        json.contains(
            r#""plays":"guitar","options":["auto","guitar","soundfont","plugin"],"coverage""#
        ),
        "{json}"
    );
    // With a kit loaded, drums offer it, play it and report the coverage.
    let path = kit_zip_with_keys(&dir.join("sounds"), &[35, 36, 38, 42, 46, 49, 51]);
    session.load_kit(Some(path));
    session.wait_for_kit().unwrap();
    let json = session.sounds_json(&tabs);
    assert!(json.contains(r#""kit":{"state":"ready"}"#));
    let own = json.split(r#"{"choice":"#).nth(drums + 1).unwrap();
    assert!(
        own.contains(r#""options":["auto","kit","soundfont","plugin"]"#),
        "{own}"
    );
    assert!(own.contains(r#""coverage":0."#), "{own}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A kit zip with a sine sample on each of `keys`.
fn kit_zip_with_keys(dir: &Path, keys: &[u8]) -> std::path::PathBuf {
    use std::io::{Cursor, Write};
    let mut wav = Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::new(&mut wav, spec).unwrap();
    for i in 0..22050 {
        let fade = 1.0 - i as f32 / 22050.0;
        w.write_sample((12000.0 * fade * (i as f32 * 0.07).sin()) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
    let path = dir.join(KIT_FILE);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("kit.sfz", stored).unwrap();
    for key in keys {
        zip.write_all(format!("<region> key={key} sample=a.wav\n").as_bytes())
            .unwrap();
    }
    zip.start_file("a.wav", stored).unwrap();
    zip.write_all(&wav.into_inner()).unwrap();
    zip.finish().unwrap();
    path
}

/// The SoundFont of a checkout that has fetched its sounds, if any (the metronome needs one).
fn test_font() -> Option<Arc<synth::SoundFont>> {
    let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop");
    let path = find_soundfont(None, Some(&apps))?;
    Some(synth::load_soundfont(&std::fs::read(path).ok()?).ok()?.font)
}

/// Renders the drums of the demo song (the only track kept) on `sounds`.
fn render_demo_drums(sounds: &Sounds, settings: &Settings, seconds: f64) -> Rendered {
    let mut demo = engine::demo::score();
    let drums = drum_track(&demo);
    demo.tracks = vec![demo.tracks.swap_remove(drums)];
    render(sounds, &demo, 0, settings, 48_000, seconds, 128, Some(0)).unwrap()
}

fn peak(rendered: &Rendered) -> f32 {
    rendered
        .left
        .iter()
        .chain(&rendered.right)
        .fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn a_synthetic_kit_plays_the_demo_drums_without_allocating() {
    let Some(font) = test_font() else {
        eprintln!("skipped: no SoundFont (run apps/desktop/scripts/fetch-sounds.sh)");
        return;
    };
    let dir = temp_dir("render-kit");
    let path = kit_zip_with_keys(&dir.join("sounds"), &[35, 36, 38, 42, 46, 49]);
    let mut sounds = Sounds::new(&font);
    sounds.kit = Some(Arc::new(sampler::load(&path).unwrap()));
    let rendered = render_demo_drums(&sounds, &Settings::default(), 6.0);
    assert_eq!(rendered.kit_tracks, 1);
    assert_eq!(rendered.allocations, 0);
    assert!(
        rendered
            .left
            .iter()
            .chain(&rendered.right)
            .all(|x| x.is_finite())
    );
    let peak = peak(&rendered);
    assert!(peak > 0.01 && peak < 1.0, "peak {peak}");
    // The same drums without the kit are the SoundFont's.
    let without = render_demo_drums(&Sounds::new(&font), &Settings::default(), 6.0);
    assert_eq!(without.kit_tracks, 0);
    assert_ne!(without.left, rendered.left);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_real_kit_plays_the_demo_drums() {
    let Some(font) = test_font() else {
        eprintln!("skipped: no SoundFont (run apps/desktop/scripts/fetch-sounds.sh)");
        return;
    };
    let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop");
    let Some(path) = find_kit(None, Some(&apps)) else {
        eprintln!("skipped: no drum kit (build it with tools/kitbuild, or set TAKTLOFT_KIT)");
        return;
    };
    let mut sounds = Sounds::new(&font);
    sounds.kit = Some(Arc::new(sampler::load(&path).unwrap()));
    let rendered = render_demo_drums(&sounds, &Settings::default(), 12.0);
    assert_eq!(rendered.kit_tracks, 1);
    assert_eq!(rendered.allocations, 0);
    let peak = peak(&rendered);
    assert!(peak > 0.05 && peak < 1.0, "peak {peak}");
}

/// A bass left on Automatic plays Taktloft's own simulated bass, with the bass amp as its
/// default insert (owner, 2026-11-20; #382); a bass the user puts on an instrument plugin
/// plays the plugin, and the old word for DI plays the simulated bass.
#[test]
fn a_bass_plays_the_simulated_bass_unless_the_user_chooses_another_sound() {
    let score = engine::demo::score();
    let bass = score.tracks.iter().position(|t| t.name == "Bass").unwrap();
    let choose = |choice: SoundChoice| Settings {
        sounds: (0..score.tracks.len())
            .map(|t| {
                if t == bass {
                    choice.clone()
                } else {
                    SoundChoice::Auto
                }
            })
            .collect(),
        ..Settings::default()
    };
    let nothing_loaded = crate::sounds::Available::default();
    match crate::sounds::resolve(&score, bass, &Settings::default(), &nothing_loaded) {
        Sound::Guitar(setup) => {
            assert_eq!(setup.strings().len(), 4, "a four-string bass");
            assert_eq!(
                crate::sounds::default_amp(&score.tracks[bass]),
                Some(amp::Preset::Bass)
            );
        }
        other => panic!("Automatic plays {other:?}"),
    }
    // The user's plugin, once it is loaded on the track, is what plays.
    let plugin_loaded = crate::sounds::Available {
        kit_keys: None,
        plugin_tracks: vec![bass],
    };
    let plugin = choose(SoundChoice::Plugin("clap:some.synth:1".into()));
    assert!(matches!(
        crate::sounds::resolve(&score, bass, &plugin, &plugin_loaded),
        Sound::Plugin { track } if track == bass
    ));
    // DI: the same simulated bass without the amp.
    assert!(matches!(
        crate::sounds::resolve(
            &score,
            bass,
            &choose(SoundChoice::GuitarClean),
            &nothing_loaded
        ),
        Sound::Guitar(_)
    ));
}

/// The demo's Guitar 2 plays bars 17–23 in 7/8 (a meter region): eight local bars of seven
/// eighths. Both the SoundFont compiler and the guitar engine play them, in time.
#[test]
fn a_meter_region_plays_its_local_bars() {
    let score = engine::demo::score();
    let guitar2 = score
        .tracks
        .iter()
        .position(|t| t.name == "Guitar 2")
        .unwrap();
    let performance = playback::Performance::compile(&score);
    let (from, to) = (performance.bar_seconds[16], performance.bar_seconds[23]);
    let notes: Vec<_> = performance.parts[guitar2]
        .notes
        .iter()
        .filter(|n| n.start >= from - 1e-9 && n.start < to - 1e-9)
        .collect();
    // 8 bars × 7 eighths, one note each.
    assert_eq!(notes.len(), 56);
    // Evenly spaced eighths across the bar lines of the master bars.
    let eighth = (to - from) / 56.0;
    for (k, note) in notes.iter().enumerate() {
        let expected = from + eighth * k as f64;
        assert!(
            (note.start - expected).abs() < 1e-6,
            "note {k} at {}",
            note.start
        );
    }

    // The guitar engine: the region alone, and the song played through it.
    let options = ::guitar::score::Options::default();
    let region = ::guitar::score::compile(&score, guitar2, 16..23, 48_000, &options).unwrap();
    assert_eq!(region.notes, 56);
    let whole = ::guitar::score::compile(&score, guitar2, 0..32, 48_000, &options).unwrap();
    let before = ::guitar::score::compile(&score, guitar2, 0..16, 48_000, &options).unwrap();
    let after = ::guitar::score::compile(&score, guitar2, 23..32, 48_000, &options).unwrap();
    assert_eq!(whole.notes, before.notes + 56 + after.notes);
}

/// The pitch-bend events of a sequence, with the channels of the note-ons.
fn bend_events(sequence: &mut Sequence) -> (Vec<(u8, f32)>, Vec<u8>) {
    let mut out = Vec::with_capacity(1 << 20);
    sequence.seek(0);
    sequence.collect(0, 100_000_000, &mut out);
    let mut bends = Vec::new();
    let mut channels = Vec::new();
    for e in &out {
        match e.kind {
            EventKind::PitchBend { channel, semitones } => bends.push((channel, semitones)),
            EventKind::NoteOn { channel, .. } => channels.push(channel),
            _ => {}
        }
    }
    (bends, channels)
}

#[test]
fn bends_become_pitch_bend_events_on_effect_channels() {
    let score = score("gp5/bends.gp5");
    let plan = Plan::new(&score, 0, &soundfont()).unwrap();
    let part = &plan.timeline.performance.parts[0];
    let curved = part.notes.iter().filter(|n| n.curve.is_some()).count();
    assert!(curved > 0, "the file has bends");
    let mut sequence = plan.sequences(&score, 2000.0, &[])[0].clone();
    let (bends, channels) = bend_events(&mut sequence);
    assert!(
        bends.iter().any(|&(_, s)| s.abs() > 0.5),
        "bends reach the sequence"
    );
    assert!(bends.iter().all(|&(_, s)| s.abs() <= audio::BEND_RANGE));
    // Bent notes are on their own channels, the plain ones on the track's.
    assert!(channels.iter().any(|&c| c != 0));
    assert!(channels.iter().all(|&c| c != DRUM_CHANNEL));
    assert!(bends.iter().all(|&(c, _)| c != DRUM_CHANNEL));
}

// ---- Automation lanes (ADR 0008) --------------------------------------------------------------

/// Outputs a constant 1.0 whatever it is told, so what comes out of the graph is the gain.
struct Dc;

impl audio::Processor for Dc {
    fn name(&self) -> &str {
        "dc"
    }
    fn process(&mut self, _: &[audio::Event], left: &mut [f32], right: &mut [f32]) {
        left.fill(1.0);
        right.fill(1.0);
    }
    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any + Send> {
        self
    }
}

const AUTO_RATE: u32 = 48_000;

fn point(
    n: u32,
    bar: usize,
    offset: Rational,
    value: f32,
    shape: model::CurveShape,
) -> model::AutomationPoint {
    model::AutomationPoint {
        id: model::Id {
            origin: 5,
            counter: n,
        },
        bar,
        offset,
        value,
        shape,
    }
}

/// `repeat-close.gp5` with a volume lane on its first track: 0 dB at the start of bar 0, falling
/// in a straight line to -20 dB at the start of bar 1, and a pan lane on it: hard left from
/// bar 0, centre at bar 1. A master lane takes -6 dB from bar 1.
fn automated() -> Score {
    use model::{AutomationLane, AutomationTarget, CurveShape::*, Id};
    let mut score = score("gp5/repeat-close.gp5");
    let track = score.tracks[0].id;
    let z = Rational::ZERO;
    let lane = |n: u32, target, points| AutomationLane {
        id: Id {
            origin: 5,
            counter: n,
        },
        target,
        points,
    };
    score.automation = vec![
        lane(
            100,
            AutomationTarget::TrackVolume(track),
            vec![point(1, 0, z, 0.0, Linear), point(2, 1, z, -20.0, Step)],
        ),
        lane(
            101,
            AutomationTarget::TrackPan(track),
            vec![point(3, 0, z, -1.0, Step), point(4, 1, z, 0.0, Step)],
        ),
        lane(
            102,
            AutomationTarget::MasterVolume,
            vec![point(5, 0, z, 0.0, Step), point(6, 1, z, -6.0, Step)],
        ),
    ];
    score
}

/// Renders the first track of `plan` as a constant signal through the graph for `seconds`.
fn render_dc(plan: &Plan, score: &Score, seconds: f64) -> (Vec<f32>, Vec<f32>) {
    use audio::{Cue, Graph};
    let rate = f64::from(AUTO_RATE);
    let track = Track {
        name: "dc".into(),
        instrument: Box::new(Dc),
        inserts: Vec::new(),
        sequence: Sequence::default(),
        gain: 1.0,
    };
    let mut graph = Graph::with_workers(vec![track], Vec::new(), 0);
    let mut sequences = plan.sequences(score, rate, &[0]);
    sequences.truncate(1);
    graph.cue(&mut Cue {
        sequences,
        automation: plan.automation(rate),
        position: 0,
        at: None,
        instruments: Vec::new(),
    });
    graph.set_playing(true);
    let total = (seconds * rate) as usize;
    let (mut l, mut r) = (vec![0.0; total], vec![0.0; total]);
    audio::set_audio_thread(true);
    let before = audio::audio_thread_allocations();
    for (l, r) in l.chunks_mut(128).zip(r.chunks_mut(128)) {
        graph.render(l, r);
    }
    let allocations = audio::audio_thread_allocations() - before;
    audio::set_audio_thread(false);
    assert_eq!(allocations, 0, "evaluating automation must not allocate");
    (l, r)
}

fn db(gain: f32) -> f32 {
    20.0 * gain.log10()
}

#[test]
fn an_automation_lane_changes_a_tracks_level_over_time() {
    let score = automated();
    // The volume lane only: it adds to the fader, which is at unity.
    let mut volume_only = score.clone();
    volume_only.automation.truncate(1);
    let plan = Plan::new(&volume_only, 0, &soundfont()).unwrap();
    let performance = &plan.timeline.performance;
    let bar = (performance.bar_seconds[1] - performance.bar_seconds[0]) * f64::from(AUTO_RATE);
    let (left, _) = render_dc(&plan, &volume_only, performance.bar_seconds[1] + 0.5);
    // Centre pan has unity gain on both sides, so the output is the gain itself.
    assert!((db(left[0]) - 0.0).abs() < 0.2, "start {}", db(left[0]));
    // Half way down the first bar's ramp: -10 dB (a few ms ahead for the block).
    let mid = (bar / 2.0) as usize;
    assert!(
        (db(left[mid]) + 10.0).abs() < 0.5,
        "middle {}",
        db(left[mid])
    );
    // The ramp goes on to -20 dB, which then holds.
    let held = (bar + 4800.0) as usize;
    assert!(
        (db(left[held]) + 20.0).abs() < 0.2,
        "held {}",
        db(left[held])
    );
    // Monotonic fall across the first bar.
    assert!(left[..bar as usize].windows(2).all(|w| w[1] <= w[0] + 1e-6));
}

#[test]
fn pan_replaces_the_faders_and_the_master_lane_scales_everything() {
    let score = automated();
    let plan = Plan::new(&score, 0, &soundfont()).unwrap();
    let performance = &plan.timeline.performance;
    let bar = (performance.bar_seconds[1] - performance.bar_seconds[0]) * f64::from(AUTO_RATE);
    let (left, right) = render_dc(&plan, &score, performance.bar_seconds[1] + 0.5);
    // Bar 0: hard left, the master at 0 dB: only the left channel, +3 dB (constant power).
    let early = (bar / 4.0) as usize;
    assert!(right[early].abs() < 1e-4);
    // Hard left is +3 dB; a quarter into the volume ramp it is at -5 dB.
    assert!(
        (db(left[early]) - (3.01 - 5.0)).abs() < 0.3,
        "{}",
        db(left[early])
    );
    // Bar 1: centred, the volume at -20 dB and the master at -6 dB.
    let held = (bar + 4800.0) as usize;
    assert!((db(left[held]) + 26.0).abs() < 0.3, "{}", db(left[held]));
    assert!((db(right[held]) + 26.0).abs() < 0.3);
}

#[test]
fn playing_from_a_later_bar_starts_at_its_value_without_a_ramp() {
    let score = automated();
    // Starting at bar 1 (first occurrence) with a count-in: the curves hold the value there
    // during the count-in, and the very first frames are already at it.
    let settings = Settings {
        count_in: true,
        ..soundfont()
    };
    let plan = Plan::new(&score, 1, &settings).unwrap();
    assert!(plan.timeline.count_in > 0.0);
    let (left, right) = render_dc(&plan, &score, 0.2);
    // -20 dB volume, centre pan, -6 dB master.
    for frame in [0, 1, 50, 5000] {
        assert!(
            (db(left[frame]) + 26.0).abs() < 0.1,
            "{frame}: {}",
            db(left[frame])
        );
        assert!((db(right[frame]) + 26.0).abs() < 0.1);
    }
}

#[test]
fn the_curve_repeats_with_the_bars_and_a_loop_keeps_its_value() {
    let score = automated();
    let mut volume_only = score.clone();
    volume_only.automation.truncate(1);
    // The repeat: bar 0 plays again after bar 1 or later; the volume starts from 0 dB again.
    let plan = Plan::new(&volume_only, 0, &soundfont()).unwrap();
    let performance = &plan.timeline.performance;
    let again = performance.bars.iter().skip(1).position(|o| o.bar == 0);
    if let Some(index) = again {
        let start = performance.bar_seconds[index + 1];
        let (left, _) = render_dc(&plan, &volume_only, start + 0.2);
        let frame = (start * f64::from(AUTO_RATE)) as usize + 2400;
        assert!(db(left[frame]) > -3.0, "{}", db(left[frame]));
    }
    // A loop over bars 0 and 1, started in bar 1 (inside it): bar 1 plays once at its value
    // (-20 dB), then the section begins with bar 0's ramp from 0 dB, and again after each pass.
    let settings = Settings {
        looping: Some(0..2),
        ..soundfont()
    };
    let plan = Plan::new(&volume_only, 1, &settings).unwrap();
    let performance = &plan.timeline.performance;
    let rate = f64::from(AUTO_RATE);
    let bar_one = performance.bar_seconds[2] - performance.bar_seconds[1];
    let section = performance.bar_seconds[2] - performance.bar_seconds[0];
    let (left, _) = render_dc(&plan, &volume_only, bar_one + 2.0 * section);
    let at = |seconds: f64| db(left[(seconds * rate) as usize]);
    assert!((at(0.0) + 20.0).abs() < 0.1, "{}", at(0.0));
    assert!((at(bar_one - 0.01) + 20.0).abs() < 0.1);
    assert!(at(bar_one + 0.05) > -3.0, "{}", at(bar_one + 0.05));
    assert!(at(bar_one + section + 0.05) > -3.0);
    assert!(at(bar_one + 2.0 * section - 0.01) < -15.0);
}

#[test]
fn audio_and_playback_agree_about_straight_lines() {
    // The audio crate evaluates knots on its own; it must give what the playback crate does.
    let knots = [(0.0, 0.0f32), (1.0, -12.0), (1.0, -3.0), (2.5, 4.0)];
    let play: Vec<playback::automation::Knot> = knots
        .iter()
        .map(|&(seconds, value)| playback::automation::Knot { seconds, value })
        .collect();
    let lane = audio::Lane {
        track: 0,
        param: audio::Param::Pan,
        knots: knots
            .iter()
            .map(|&(seconds, value)| audio::Knot { seconds, value })
            .collect(),
    };
    let automation = audio::Automation::once(vec![lane], 1000.0);
    for frame in (0..3000u64).step_by(37) {
        let mut out = audio::Levels::new(1);
        automation.evaluate(frame, &mut out);
        let want = playback::automation::value_at(&play, frame as f64 / 1000.0).clamp(-1.0, 1.0);
        assert!((out.pan[0] - want).abs() < 1e-6, "frame {frame}");
    }
}

/// Renders the first guitar track of `plan` from the start for `seconds`, through the graph.
fn render_guitar(score: &Score, plan: &Plan, seconds: f64) -> Vec<f32> {
    use audio::{Cue, Graph};

    let Sound::Guitar(setup) = &plan.instruments[0] else {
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
    let mut sequences = plan.sequences(score, f64::from(rate), &[]);
    sequences.truncate(1);
    graph.cue(&mut Cue {
        sequences,
        automation: Default::default(),
        position: 0,
        at: None,
        instruments: Vec::new(),
    });
    graph.set_playing(true);
    let mut left = vec![0.0; (seconds * f64::from(rate)) as usize];
    let mut right = left.clone();
    for (l, r) in left.chunks_mut(128).zip(right.chunks_mut(128)) {
        graph.render(l, r);
    }
    left
}

#[test]
fn a_fade_in_on_a_guitar_track_ramps_the_level_up() {
    let score = score("gp/effects.gp");
    let plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    let part = &plan.timeline.performance.parts[0];
    // The first note of a beat with a fade-in.
    let note = part
        .notes
        .iter()
        .find(|n| {
            n.curve
                .and_then(|c| part.curves.get(c as usize))
                .is_some_and(|c| c.fades() && c.volume_at(0.0) < 0.01 && c.volume_at(1e3) > 0.99)
        })
        .expect("a fade-in in the file");
    let rate = 48_000.0;
    let seconds = note.start + note.length + 0.2;
    let faded = render_guitar(&score, &plan, seconds);
    // The same track without the fades.
    let mut plain_plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    plain_plan.timeline.performance.parts[0].curves.clear();
    let plain = render_guitar(&score, &plain_plan, seconds);
    let rms = |x: &[f32], from: f64, to: f64| {
        let x = &x[(from * rate) as usize..(to * rate) as usize];
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    };
    let (a, b) = (note.start, note.start + note.length);
    let quarter = note.length / 4.0;
    let early = rms(&faded, a, a + quarter) / rms(&plain, a, a + quarter);
    let late = rms(&faded, b - quarter, b) / rms(&plain, b - quarter, b);
    assert!(early < 0.4, "start of the fade {early}");
    assert!(
        late > 0.6 && late > 1.8 * early,
        "end of the fade {late} vs {early}"
    );
    // Before the fade nothing changes.
    let before = rms(&faded, 0.0, a) / rms(&plain, 0.0, a).max(1e-9);
    assert!(
        (before - 1.0).abs() < 0.01 || rms(&plain, 0.0, a) < 1e-6,
        "{before}"
    );
}

#[test]
fn a_play_starts_at_a_beat_inside_a_bar_in_its_first_pass() {
    let score = score("gp5/repeat-close.gp5");
    let settings = soundfont();
    let performance = Performance::compile(&score);
    // A bar that is played more than once (a repeat).
    let bar = (0..score.master_bars.len())
        .find(|&b| performance.bars.iter().filter(|o| o.bar == b).count() > 1)
        .expect("a repeated bar");
    let first = performance.first_occurrence(bar).unwrap();
    let length = performance.bars[first].length.to_f64();
    let start = |from: PlayFrom| {
        Plan::build(
            &score,
            Origin::Start(from),
            &settings,
            &Available::default(),
        )
        .unwrap()
        .timeline
    };
    let seconds = |occurrence: usize, offset: f64| {
        let o = &performance.bars[occurrence];
        performance
            .tempo
            .seconds(o.start + Rational::new((offset * 7680.0).round() as i64, 7680))
    };
    // At the bar's start, as a play from the bar always did.
    let t = start(PlayFrom::bar(bar));
    assert!((t.from - performance.bar_seconds[first]).abs() < 1e-9);
    assert_eq!(t.occurrences.start, first);
    // Half a bar in: the first pass of the bar, half-way through.
    let half = start(PlayFrom {
        bar,
        offset: length / 2.0,
        occurrence: None,
    });
    assert_eq!(half.occurrences.start, first);
    assert!((half.from - seconds(first, length / 2.0)).abs() < 1e-9);
    assert!(half.from > t.from);
    // A later pass when asked for; a pass of another bar is not taken.
    let later = performance.bars.iter().rposition(|o| o.bar == bar).unwrap();
    let again = start(PlayFrom {
        bar,
        offset: 0.0,
        occurrence: Some(later),
    });
    assert_eq!(again.occurrences.start, later);
    let wrong = (0..performance.bars.len())
        .find(|&o| performance.bars[o].bar != bar)
        .unwrap();
    let fallback = start(PlayFrom {
        bar,
        offset: 0.0,
        occurrence: Some(wrong),
    });
    assert_eq!(fallback.occurrences.start, first);
    // Looping elsewhere: a start outside the loop goes to the loop's start.
    let elsewhere = if bar == 0 { 1 } else { 0 };
    let looping = Settings {
        looping: Some(elsewhere..elsewhere + 1),
        ..soundfont()
    };
    let t = Plan::build(
        &score,
        Origin::Start(PlayFrom {
            bar,
            offset: length / 2.0,
            occurrence: None,
        }),
        &looping,
        &Available::default(),
    )
    .unwrap()
    .timeline;
    let loop_start = performance.first_occurrence(elsewhere).unwrap();
    assert!((t.from - performance.bar_seconds[loop_start]).abs() < 1e-9);
}

#[test]
fn the_guitar_swaps_instruments_but_a_plugin_rebuilds_the_graph() {
    let setup = ::guitar::Setup::new(::guitar::Kind::Guitar, vec![64, 59, 55, 50, 45, 40]);
    let amp = Sound::Guitar(setup.clone());
    let di = Sound::Guitar(::guitar::Setup::new(
        ::guitar::Kind::Bass,
        vec![43, 38, 33, 28],
    ));
    let font = Sound::SoundFont {
        program: 0,
        drums: false,
    };
    let plugin = Sound::Plugin { track: 0 };
    let can = |old: &[&Sound], new: &[&Sound]| {
        let own = |list: &[&Sound]| list.iter().map(|&s| s.clone()).collect::<Vec<_>>();
        swappable(&own(old), &own(new))
    };
    assert!(can(&[&amp, &font], &[&di, &font]));
    assert!(can(&[&di], &[&font]));
    assert!(!can(&[&amp], &[&plugin]));
    assert!(!can(&[&plugin], &[&di]));
    assert!(can(&[&plugin, &amp], &[&plugin, &di]));
    assert!(!can(&[&amp], &[&di, &font]));
}

/// The amp insert (#382) plays the demo's guitar exactly as loud as the amp did when it was
/// part of the guitar instrument: the old way was the DI through the amp, at the track gain
/// `amp_gain`; the new way is the DI at `GUITAR_GAIN` through the amp insert and its trim.
#[test]
fn the_amp_insert_plays_the_guitar_as_loud_as_before() {
    let score = engine::demo::score();
    let rate = 48_000;
    let preset = crate::sounds::default_amp(&score.tracks[0]).expect("the demo guitar has an amp");
    assert_eq!(preset, amp::Preset::Crunch);
    let (mut di, _) = amped_graph(&score, None, rate, false);
    let (mut amped, _) = amped_graph(&score, Some(preset), rate, false);
    let di = render_mono(&mut di, 6, rate, 128);
    let new = render_mono(&mut amped, 6, rate, 128);
    // The old way, from the same DI.
    let mut old: Vec<f32> = di.iter().map(|x| x / guitar::GUITAR_GAIN).collect();
    let mut amp = amp::BuiltinAmp::new(preset, rate).unwrap();
    for block in old.chunks_mut(128) {
        amp.process(block);
    }
    for x in &mut old {
        *x *= guitar::amp_gain(preset);
    }
    let db = |x: &[f32]| {
        10.0 * (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).log10()
    };
    let (old_db, new_db) = (db(&old), db(&new));
    eprintln!("LEVEL old {old_db:.3} dB, new {new_db:.3} dB");
    assert!(old_db > -60.0, "the guitar plays");
    assert!((old_db - new_db).abs() < 0.01, "{old_db} vs {new_db}");
    let worst = old
        .iter()
        .zip(&new)
        .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    let peak = old.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    eprintln!("LEVEL largest difference {worst} at a peak of {peak}");
    assert!(worst < peak * 1e-3, "{worst} of {peak}");
}

/// Songs from before the amp was an insert keep their sound (#382): `guitar` and automatic
/// become the guitar with the amp as the first insert, `guitar-clean` the guitar without it;
/// a chain the song holds in the current version is left as it is.
#[test]
fn old_sound_choices_become_the_amp_insert() {
    let score = engine::demo::score();
    let (guitar, bass) = (
        0,
        score.tracks.iter().position(|t| t.name == "Bass").unwrap(),
    );
    let reverb = |track| SavedInsert {
        track,
        name: "Reverb".into(),
        key: "clap:reverb:1".into(),
        bypass: false,
        state: None,
        amp: None,
    };
    let sound = |track, choice| SavedSound {
        track,
        choice,
        name: String::new(),
        state: None,
    };
    let amps = |song: &SavedSong, track| -> Vec<Option<amp::Preset>> {
        song.inserts
            .iter()
            .filter(|i| i.track == track)
            .map(|i| i.amp.map(|a| a.preset))
            .collect()
    };
    // `guitar` (with a plugin after it) and automatic.
    let mut song = SavedSong {
        inserts: vec![reverb(guitar)],
        sounds: vec![sound(guitar, SoundChoice::Guitar)],
        ..SavedSong::default()
    };
    saved::migrate_amps(&score, &mut song);
    assert_eq!(amps(&song, guitar), [Some(amp::Preset::Crunch), None]);
    assert_eq!(amps(&song, bass), [Some(amp::Preset::Bass)]);
    assert_eq!(song.sounds[0].choice, SoundChoice::Guitar);
    assert!(song.amp_chains.contains(&guitar) && song.amp_chains.contains(&audio::MASTER));
    // Once is enough.
    let again = song.clone();
    saved::migrate_amps(&score, &mut song);
    assert_eq!(song, again);
    // `guitar-clean`: the guitar, without the amp. The SoundFont: no amp either.
    let mut song = SavedSong {
        sounds: vec![
            sound(guitar, SoundChoice::GuitarClean),
            sound(bass, SoundChoice::SoundFont),
        ],
        ..SavedSong::default()
    };
    saved::migrate_amps(&score, &mut song);
    assert!(amps(&song, guitar).is_empty() && amps(&song, bass).is_empty());
    assert_eq!(song.sounds[0].choice, SoundChoice::Guitar);
    // Through the document: a version 1 chain is migrated, the current one (here: empty,
    // the amp removed) stays.
    let id = |t: usize| score.tracks[t].id;
    let mut old = score.clone();
    old.mixer = model::Mixer {
        chains: vec![(
            Some(id(guitar)),
            vec![model::InsertSpec {
                plugin_key: "clap:reverb:1".into(),
                name: "Reverb".into(),
                bypass: false,
                state: None,
                amp: None,
            }],
        )],
        legacy_chains: vec![Some(id(guitar))],
        ..model::Mixer::default()
    };
    old.mixer.chains.push((Some(id(bass)), Vec::new()));
    let mut song = saved::from_mixer(&old, &|_| None).unwrap();
    assert_eq!(song.amp_chains, [bass]);
    saved::migrate_amps(&old, &mut song);
    assert_eq!(amps(&song, guitar), [Some(amp::Preset::Crunch), None]);
    assert!(
        amps(&song, bass).is_empty(),
        "the bass's amp was removed: it stays so"
    );
}

/// The amp's settings go into the song as structured values and come back the same.
#[test]
fn amp_settings_round_trip_through_the_song() {
    let score = engine::demo::score();
    let settings = crate::AmpSettings {
        preset: amp::Preset::HighGain,
        controls: amp::Controls {
            gain: 9.0,
            volume_db: -6.5,
            bass: 3.0,
            middle: 8.0,
            treble: 4.5,
        },
    };
    let song = SavedSong {
        inserts: vec![SavedInsert {
            track: 1,
            name: crate::AMP_NAME.into(),
            key: crate::AMP_KEY.into(),
            bypass: true,
            state: None,
            amp: Some(settings),
        }],
        amp_chains: (0..score.tracks.len()).chain([audio::MASTER]).collect(),
        ..SavedSong::default()
    };
    let (mixer, blobs) = saved::to_mixer(&score, &song);
    assert!(blobs.is_empty(), "no blob: the settings are values");
    let spec = mixer.chain(Some(score.tracks[1].id))[0]
        .amp
        .clone()
        .unwrap();
    assert_eq!(spec.gain, 9.0);
    assert_eq!(spec.preset, "high-gain");
    // Every channel has its chain, the empty ones too.
    assert_eq!(mixer.chains.len(), score.tracks.len() + 1);
    let mut with = score.clone();
    with.mixer = mixer;
    assert_eq!(
        saved::from_mixer(&with, &|_| None).unwrap().inserts,
        song.inserts
    );
}
