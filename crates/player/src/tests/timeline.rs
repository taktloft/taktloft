// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The timeline: what a play sounds like (the start, the count-in and metronome, speed, loops, meter regions, bends) compiled for the SoundFont.

use super::*;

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
        count_in: 1,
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
            beats: t.count_in_beats,
            bar: 1,
            bars: 1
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
    // Starting at the loop's first bar.
    let plan = Plan::new(&score, 2, &settings).unwrap();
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
fn loop_can_start_and_end_inside_bars() {
    let score = score("gp5/repeat-close.gp5");
    let whole = Plan::new(
        &score,
        0,
        &Settings {
            looping: Some(1..3),
            ..soundfont()
        },
    )
    .unwrap();
    let (bar_start, bar_end) = whole.timeline.looping.unwrap();
    // From a quarter into bar 1 to a quarter into bar 2.
    let inside = Settings {
        looping: Some(1..3),
        loop_start: 0.25,
        loop_end: Some(0.25),
        ..soundfont()
    };
    let plan = Plan::new(&score, 0, &inside).unwrap();
    let t = &plan.timeline;
    let (start, end) = t.looping.unwrap();
    assert!(start > bar_start && end < bar_end && end > start);
    // Playing from before the loop plays on to the loop's first place (not its bar), and the
    // loop starts there.
    assert!(t.from < start);
    // The playhead wraps from the end back to the start.
    let length = end - start;
    let intro = (start - t.from) / t.speed;
    for k in 0..3 {
        let at = intro + f64::from(k) * length;
        match t.status(at + 0.01) {
            Status::Playing(cursor) => assert_eq!(cursor.bar, 1),
            other => panic!("{other:?}"),
        }
    }
    // Playing from the start of the loop's first bar, before the loop's start, plays on to it.
    let again = Plan::new(&score, 1, &inside).unwrap();
    assert!(again.timeline.from < start);
    // Playing from after the loop's end is no loop: the music goes to the end of the song.
    let early = Settings {
        looping: Some(0..1),
        loop_end: Some(0.25),
        ..soundfont()
    };
    let after = Plan::new(&score, 1, &early).unwrap();
    assert!(after.timeline.looping.is_none() && after.timeline.loop_occurrences.is_none());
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

/// The demo's Guitar 2 plays bars 17Ã¢â‚¬â€œ23 in 7/8 (a meter region): eight local bars of seven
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
    // 8 bars Ãƒâ€” 7 eighths, one note each.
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
    let region =
        crate::guitar_score::compile_once(&score, guitar2, 16..23, 48_000, &options).unwrap();
    assert_eq!(region.notes, 56);
    let whole =
        crate::guitar_score::compile_once(&score, guitar2, 0..32, 48_000, &options).unwrap();
    let before =
        crate::guitar_score::compile_once(&score, guitar2, 0..16, 48_000, &options).unwrap();
    let after =
        crate::guitar_score::compile_once(&score, guitar2, 23..32, 48_000, &options).unwrap();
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
    // Looping elsewhere: a start before the loop plays from there, on to the loop; after it,
    // there is no loop.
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
    assert!((t.from - seconds(first, length / 2.0)).abs() < 1e-9);
    assert_eq!(t.looping.is_some(), elsewhere > bar);
}

/// A strum that begins before its beat (#367) belongs to the bar of the beat: a loop that ends
/// there doesn't play its first strings, and one that begins there plays all of them.
#[test]
fn an_early_strum_belongs_to_its_beat() {
    let mut score = score("gp5/repeat-close.gp5");
    let mut ids = model::IdGen::new(4242);
    score.tracks.truncate(1);
    score.tracks[0].instrument.midi_program = 0;
    let voices = &mut score.tracks[0].staves[0].bars[2].voices;
    voices.truncate(1);
    let voice = &mut voices[0];
    voice.beats.truncate(1);
    let beat = &mut voice.beats[0];
    beat.duration.value = model::NoteValue::Quarter;
    beat.stroke = Some(model::Stroke {
        direction: model::StrokeDirection::Down,
        kind: model::StrokeKind::Brush {
            length: timing::Rational::new(1, 8),
            early: 1000,
        },
    });
    let note = |string| model::Note {
        id: ids.next_id(),
        pitch: model::NotePitch::Fretted { string, fret: 12 },
        tied: false,
        effects: model::NoteEffects::default(),
    };
    beat.notes = (0..3).map(note).collect();
    let keys = |looping: std::ops::Range<usize>| {
        let first = looping.start;
        let settings = Settings {
            looping: Some(looping),
            ..soundfont()
        };
        let plan = Plan::new(&score, first, &settings).unwrap();
        let (start, end) = plan.timeline.looping.unwrap();
        let span = ((end - start) * RATE).round() as u32;
        note_ons(&mut plan.sequences(&score, RATE, &[])[0].clone(), 2 * span)
    };
    let without = {
        let mut plain = score.clone();
        plain.tracks[0].staves[0].bars[2].voices[0].beats.clear();
        let settings = Settings {
            looping: Some(1..2),
            ..soundfont()
        };
        let plan = Plan::new(&plain, 1, &settings).unwrap();
        let (start, end) = plan.timeline.looping.unwrap();
        let span = ((end - start) * RATE).round() as u32;
        note_ons(&mut plan.sequences(&plain, RATE, &[])[0].clone(), 2 * span)
    };
    assert_eq!(keys(1..2), without);
    // All three strings, in both passes.
    assert_eq!(keys(2..3).len(), 6);
}

/// A golpe (#185) is a sound of the SoundFont's drum kit at its beat; a plugin has none.
#[test]
fn golpes_are_knocks_on_the_drum_channel() {
    let score = score("gp/golpe.gp");
    let knocks = |settings: &Settings| -> Vec<(u32, u8)> {
        let plan = Plan::new(&score, 0, settings).unwrap();
        let mut sequence = plan.sequences(&score, RATE, &[])[0].clone();
        let mut out = Vec::with_capacity(4096);
        sequence.seek(0);
        sequence.collect(0, 1_000_000, &mut out);
        let on = out.iter().filter_map(|e| match e.kind {
            EventKind::NoteOn { channel, key, .. } if channel == DRUM_CHANNEL => {
                Some((e.frame, key))
            }
            _ => None,
        });
        on.collect()
    };
    let performance = Performance::compile(&score);
    let expected = performance.parts[0].knocks.iter();
    let expected: Vec<(u32, u8)> = expected
        .map(|k| ((k.start * RATE).round() as u32, k.key))
        .collect();
    let heard = knocks(&soundfont());
    assert!(!expected.is_empty());
    assert_eq!(heard.len(), expected.len());
    for (heard, expected) in heard.iter().zip(&expected) {
        assert_eq!(heard.1, expected.1);
        assert!(heard.0.abs_diff(expected.0) <= 1, "{heard:?} {expected:?}");
    }
    let plugin = Settings {
        sounds: vec![SoundChoice::Plugin("clap:x:1".into()); 64],
        ..Settings::default()
    };
    assert_eq!(knocks(&plugin), []);
}

#[test]
fn plugin_clock_tracks_speed_ramps_count_in_pause_and_partial_loops() {
    use playback::{TempoMap, TempoPoint};
    use timing::Rational;
    let rate = 48_000.0;
    let score = score("gp5/repeat-close.gp5");
    let mut t = Plan::new(&score, 0, &soundfont()).unwrap().timeline;
    t.performance.tempo = TempoMap::new(&[
        TempoPoint {
            position: Rational::new(0, 1),
            qpm: 90.,
            ramp: true,
        },
        TempoPoint {
            position: Rational::new(1, 1),
            qpm: 150.,
            ramp: false,
        },
    ]);
    t.speed = 0.5;
    t.signatures[0] = timing::TimeSignature {
        numerator: 6,
        denominator: 8,
    };
    t.count_in = 1.;
    let automation = t.automation(rate);
    let at = |s: f64| {
        automation
            .transport((s * rate).round() as u64, true)
            .unwrap()
    };
    let pre = at(0.);
    assert_eq!((pre.bpm, pre.beats, pre.bar), (45., -0.75, -1));
    let first = at(1.);
    assert_eq!(
        (first.numerator, first.denominator, first.beats),
        (6, 8, 0.)
    );
    let mid = at(1. + t.performance.tempo.seconds(Rational::new(1, 2)) / t.speed);
    assert!((mid.bpm - 60.).abs() < 0.001 && (mid.beats - 2.).abs() < 0.001);
    assert!(!automation.transport(0, false).unwrap().playing);
    t.from = 0.5;
    t.looping = Some((0.25, 1.25));
    t.count_in = 0.;
    let automation = t.automation(rate);
    let start = automation.transport(0, true).unwrap();
    let wrap = automation.transport((1.5 * rate) as u64, true).unwrap();
    let next = automation.transport((3.5 * rate) as u64, true).unwrap();
    assert_eq!(start.seconds, 1.);
    assert_eq!(wrap.seconds, 0.5);
    assert_eq!(wrap, next);
    assert_eq!(wrap.loop_beats[0], wrap.beats);
}

#[test]
fn nudge_moves_only_the_selected_drum_performance() {
    let score = engine::demo::score();
    let mut plan = Plan::new(&score, 0, &soundfont()).unwrap();
    let parts = &plan.timeline.performance.parts;
    let i = parts
        .iter()
        .position(|p| p.drums && !p.notes.is_empty())
        .unwrap();
    let first = parts[i].notes[0].start;
    let other = parts
        .iter()
        .position(|p| !p.drums && !p.notes.is_empty())
        .unwrap();
    let same = parts[other].notes[0].start;
    plan.groove(&[crate::groove::Groove {
        track: parts[i].track,
        grid: 16,
        quantize: 0.,
        swing: 0.,
        unit: 8,
        random: 0.,
        nudge: 12.,
        human: 0.,
    }]);
    let parts = &plan.timeline.performance.parts;
    assert!((parts[i].notes[0].start - first - 0.012).abs() < 1e-8);
    assert_eq!(parts[other].notes[0].start, same);
}
