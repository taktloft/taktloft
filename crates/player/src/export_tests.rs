// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::sync::Arc;

use super::*;
use crate::{MixState, find_soundfont};

/// The SoundFont of a checkout that has fetched its sounds, if any.
fn font() -> Option<Arc<synth::SoundFont>> {
    let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop");
    let path = find_soundfont(None, Some(&apps))?;
    Some(synth::load_soundfont(&std::fs::read(path).ok()?).ok()?.font)
}

/// Keeps every block of every part.
#[derive(Default)]
struct Collect {
    parts: Vec<Part>,
    rate: u32,
    audio: Vec<(Vec<f32>, Vec<f32>)>,
    /// Stop with an error after this many blocks.
    fail_after: Option<usize>,
    blocks: usize,
}

impl Sink for Collect {
    fn start(&mut self, parts: &[Part], sample_rate: u32) -> Result<(), String> {
        self.parts = parts.to_vec();
        self.rate = sample_rate;
        self.audio = vec![(Vec::new(), Vec::new()); parts.len()];
        Ok(())
    }

    fn write(&mut self, parts: &[(Part, &[f32], &[f32])]) -> Result<(), String> {
        self.blocks += 1;
        if self.fail_after.is_some_and(|n| self.blocks > n) {
            return Err("disk full".into());
        }
        for ((part, l, r), (al, ar)) in parts.iter().zip(&mut self.audio) {
            assert!(self.parts.contains(part));
            al.extend_from_slice(l);
            ar.extend_from_slice(r);
        }
        Ok(())
    }
}

fn whole() -> Request {
    Request {
        from: 0,
        until: None,
        metronome: false,
        count_in: false,
        per_track: false,
    }
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

macro_rules! need_font {
    () => {
        match font() {
            Some(font) => font,
            None => {
                eprintln!("skipped: no SoundFont (run apps/desktop/scripts/fetch-sounds.sh)");
                return;
            }
        }
    };
}

#[test]
fn the_mix_and_the_tracks_of_the_demo_song_add_up() {
    let font = need_font!();
    let score = engine::demo::score();
    let mut player = Player::new(font, audio::OutputRequest::default());
    let settings = Settings::default();
    let progress = Progress::default();

    let mut mix = Collect::default();
    let exported = player
        .export(&score, &whole(), &settings, &progress, &mut mix)
        .unwrap();
    assert_eq!(mix.parts, vec![Part::Mix]);
    assert_eq!(exported.sample_rate, mix.rate);
    let (left, right) = &mix.audio[0];
    assert_eq!(left.len() as u64, exported.frames);
    assert!(peak(left) > 0.01 && peak(right) > 0.01);
    assert!(left.iter().chain(right).all(|x| x.is_finite()));
    // The song, its two seconds of tail, and nothing much after.
    let total = progress.total.load(Relaxed);
    assert!(exported.frames >= total);
    assert!(exported.frames <= total + (MAX_TAIL * f64::from(mix.rate)) as u64);
    assert_eq!(progress.fraction(), 1.0);

    let tracked = Request {
        per_track: true,
        ..whole()
    };
    let mut parts = Collect::default();
    player
        .export(&score, &tracked, &settings, &progress, &mut parts)
        .unwrap();
    let tracks: Vec<Part> = (0..score.tracks.len()).map(Part::Track).collect();
    assert_eq!(parts.parts, tracks, "every track, no metronome");
    // The parts add up to the mix (the demo song has no master inserts).
    for (i, (l, r)) in left.iter().zip(right).enumerate().step_by(97) {
        let sum_l: f32 = parts.audio.iter().map(|(pl, _)| pl[i]).sum();
        let sum_r: f32 = parts.audio.iter().map(|(_, pr)| pr[i]).sum();
        assert!(
            (sum_l - l).abs() < 1e-4 && (sum_r - r).abs() < 1e-4,
            "frame {i}"
        );
    }
}

#[test]
fn some_bars_once_with_the_metronome_and_count_in() {
    let font = need_font!();
    let score = engine::demo::score();
    let mut player = Player::new(font, audio::OutputRequest::default());
    let settings = Settings::default();
    let progress = Progress::default();
    let bars = Request {
        from: 1,
        until: Some(3),
        ..whole()
    };
    let mut two = Collect::default();
    player
        .export(&score, &bars, &settings, &progress, &mut two)
        .unwrap();
    let rate = f64::from(two.rate);
    // Two bars and the tail (the demo song has no tempo below 60).
    let seconds = two.audio[0].0.len() as f64 / rate;
    let performance = playback::Performance::compile(&score);
    let length = performance.bar_seconds[3] - performance.bar_seconds[1];
    assert!(
        seconds >= length + 2.0 && seconds <= length + 2.0 + MAX_TAIL,
        "{seconds} s for {length} s of music"
    );

    let clicks = Request {
        metronome: true,
        count_in: true,
        per_track: true,
        ..bars
    };
    let mut with = Collect::default();
    player
        .export(&score, &clicks, &settings, &progress, &mut with)
        .unwrap();
    assert_eq!(with.parts.last(), Some(&Part::Metronome));
    let (click_l, _) = &with.audio[with.parts.len() - 1];
    // The count-in sounds before the music does.
    assert!(peak(&click_l[..(0.2 * rate) as usize]) > 0.001);
    let count_in = performance
        .count_in(performance.first_occurrence(1).unwrap(), 1)
        .1;
    assert!(click_l.len() as f64 / rate >= seconds + count_in - 0.01);

    // A muted track has no file, and the metronome none when it is silenced.
    let mut mix = MixState {
        tracks: vec![crate::TrackMix::default(); score.tracks.len()],
        ..MixState::default()
    };
    mix.tracks[0].mute = true;
    let muted = Settings {
        mix: Some(mix),
        ..Settings::default()
    };
    let mut without = Collect::default();
    player
        .export(&score, &clicks, &muted, &progress, &mut without)
        .unwrap();
    assert!(!without.parts.contains(&Part::Track(0)));
    assert!(without.parts.contains(&Part::Track(1)));
}

#[test]
fn an_export_stops_when_cancelled_or_when_the_sink_fails() {
    let font = need_font!();
    let score = engine::demo::score();
    let mut player = Player::new(font, audio::OutputRequest::default());
    let progress = Progress::default();
    progress.cancel.store(true, Relaxed);
    let mut sink = Collect::default();
    let result = player.export(&score, &whole(), &Settings::default(), &progress, &mut sink);
    assert!(matches!(result, Err(Error::Cancelled)));
    let progress = Progress::default();
    let mut failing = Collect {
        fail_after: Some(3),
        ..Collect::default()
    };
    let result = player.export(
        &score,
        &whole(),
        &Settings::default(),
        &progress,
        &mut failing,
    );
    assert!(matches!(result, Err(Error::Export(_))));
    // The player plays on afterwards (the inserts are back).
    let mut again = Collect::default();
    player
        .export(
            &score,
            &whole(),
            &Settings::default(),
            &progress,
            &mut again,
        )
        .unwrap();
}

#[test]
fn files_are_named_after_the_mix_and_removed_when_cancelled() {
    let font = need_font!();
    let score = engine::demo::score();
    let dir = std::env::temp_dir().join(format!("taktloft-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let target = Target {
        path: dir.join("Demo.flac"),
        options: io_audio::Options::new(io_audio::Format::Flac, 48_000),
        metronome_name: "Metronome".into(),
        may_replace: Vec::new(),
    };
    let mut player = Player::new(font, audio::OutputRequest::default());
    let request = Request {
        until: Some(1),
        metronome: true,
        per_track: true,
        ..whole()
    };
    let progress = Progress::default();
    let files = export_files(
        &mut player,
        &score,
        &request,
        &Settings::default(),
        &target,
        &progress,
    )
    .unwrap();
    assert_eq!(files.len(), score.tracks.len() + 1);
    let width = 2;
    let first = dir.join(format!(
        "Demo - {:0width$} {}.flac",
        1,
        score.tracks[0].name.trim()
    ));
    assert_eq!(files[0], first);
    assert_eq!(files.last(), Some(&dir.join("Demo - Metronome.flac")));
    for file in &files {
        let reader = claxon::FlacReader::open(file).unwrap();
        assert!(reader.streaminfo().samples.unwrap() > 48_000);
    }

    let cancelled = Progress::default();
    cancelled.cancel.store(true, Relaxed);
    let mix = Target {
        path: dir.join("Gone.wav"),
        options: io_audio::Options::new(io_audio::Format::Wav, 48_000),
        ..target.clone()
    };
    let result = export_files(
        &mut player,
        &score,
        &whole(),
        &Settings::default(),
        &mix,
        &cancelled,
    );
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(!dir.join("Gone.wav").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// #874: whatever stops an export, the files it was to replace are as they were, and nothing of
/// its own is left; complete, it replaces them.
#[test]
fn an_export_replaces_files_only_when_it_is_complete() {
    let score = engine::demo::score();
    let dir = std::env::temp_dir().join(format!("taktloft-replaces-{}", std::process::id()));
    let mut player = Player::new(
        crate::tests::swells::sine_font(),
        audio::OutputRequest::default(),
    );
    for per_track in [false, true] {
        let request = Request {
            until: Some(1),
            per_track,
            ..whole()
        };
        let mut target = Target {
            path: dir.join("Song.wav"),
            options: io_audio::Options::new(io_audio::Format::Wav, 48_000),
            metronome_name: "Metronome".into(),
            may_replace: Vec::new(),
        };
        let names: Vec<_> = score.tracks.iter().map(|t| t.name.clone()).collect();
        let paths: Vec<_> = if per_track {
            let track = |t| part_path(&target, Part::Track(t), &names);
            (0..names.len()).map(track).collect()
        } else {
            vec![target.path.clone()]
        };
        let mut export_to = |target: &Target, progress: &Progress| {
            let settings = Settings::default();
            export_files(&mut player, &score, &request, &settings, target, progress)
        };
        let there = || std::fs::read_dir(&dir).unwrap().count();
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for path in &paths {
            std::fs::write(path, "old").unwrap();
        }
        let files = paths.len();
        let as_before = |paths: &[PathBuf]| {
            for path in paths {
                assert_eq!(std::fs::read(path).unwrap(), b"old", "{}", path.display());
            }
            assert_eq!(there(), files, "nothing else is left");
        };

        // #883: none is replaced unless the user has said so, for every one of them.
        for asked in [&paths[..0], &paths[1..]] {
            target.may_replace = asked.to_vec();
            let result = export_to(&target, &Progress::default());
            let Err(Error::Exist(exist)) = result else {
                panic!("{result:?}");
            };
            assert_eq!(exist, paths[..paths.len() - asked.len()]);
            as_before(&paths);
        }
        target.may_replace = paths.clone();
        let mut export = |progress: &Progress| export_to(&target, progress);

        let cancelled = Progress::default();
        cancelled.cancel.store(true, Relaxed);
        assert!(matches!(export(&cancelled), Err(Error::Cancelled)));
        as_before(&paths);

        // The last file can't be written: a folder has its name.
        let (last, others) = paths.split_last().unwrap();
        std::fs::remove_file(last).unwrap();
        std::fs::create_dir(last).unwrap();
        assert!(matches!(
            export(&Progress::default()),
            Err(Error::Export(_))
        ));
        as_before(others);
        std::fs::remove_dir(last).unwrap();

        assert_eq!(export(&Progress::default()).unwrap(), paths);
        for path in &paths {
            assert!(std::fs::read(path).unwrap().starts_with(b"RIFF"));
        }
        assert_eq!(there(), paths.len());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn part_names_are_safe_file_names() {
    let target = Target {
        path: Path::new("out").join("My Song.mp3"),
        options: io_audio::Options::new(io_audio::Format::Mp3, 48_000),
        metronome_name: "Click".into(),
        may_replace: Vec::new(),
    };
    let names: Vec<String> = ["Lead: Guitar?", " ", "B"].map(String::from).to_vec();
    assert_eq!(part_path(&target, Part::Mix, &names), target.path);
    assert_eq!(
        part_path(&target, Part::Track(0), &names),
        Path::new("out").join("My Song - 01 Lead_ Guitar_.mp3")
    );
    assert_eq!(
        part_path(&target, Part::Track(1), &names),
        Path::new("out").join("My Song - 02.mp3")
    );
    assert_eq!(
        part_path(&target, Part::Metronome, &names),
        Path::new("out").join("My Song - Click.mp3")
    );
    // The mix is written where the user said, to the letter.
    let typed = Target {
        path: Path::new("out").join("My Song v1.2.MP3"),
        ..target
    };
    assert_eq!(part_path(&typed, Part::Mix, &names), typed.path);
    assert_eq!(
        part_path(&typed, Part::Track(2), &names),
        Path::new("out").join("My Song v1.2 - 03 B.mp3")
    );
}

#[test]
fn requests_come_from_the_ui_parameters() {
    let params = |pairs: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.to_string())
        }
    };
    let (request, options, name) = request_from(params(&[
        ("format", "flac"),
        ("bits", "16"),
        ("from", "2"),
        ("until", "5"),
        ("metronome", "1"),
        ("perTrack", "1"),
        ("metronomeName", "Klick"),
    ]))
    .unwrap();
    assert_eq!(
        request,
        Request {
            from: 2,
            until: Some(5),
            metronome: true,
            count_in: false,
            per_track: true,
        }
    );
    assert_eq!((options.format, options.bits), (io_audio::Format::Flac, 16));
    assert_eq!(name, "Klick");
    let (_, options, name) = request_from(params(&[("format", "mp3"), ("kbps", "192")])).unwrap();
    assert_eq!((options.mp3_kbps, name.as_str()), (192, "Metronome"));
    assert!(request_from(params(&[("format", "aiff")])).is_err());
    assert!(request_from(params(&[("format", "wav"), ("bits", "lots")])).is_err());
}

#[test]
fn a_job_reports_how_it_goes() {
    let job = Job::new();
    assert!(job.is_running());
    job.progress.total.store(200, Relaxed);
    job.progress.done.store(50, Relaxed);
    assert_eq!(job.status_json(), r#"{"state":"running","progress":0.25}"#);
    job.finish(Ok(vec![PathBuf::from("a \"b\".wav")]));
    assert!(!job.is_running());
    assert_eq!(
        job.status_json(),
        r#"{"state":"done","files":["a \"b\".wav"]}"#
    );
    // The idle answer the hosts send without a job is the same type's.
    assert_eq!(
        IDLE_JSON,
        crate::api::to_json(&crate::api::AudioExportStatus::Idle)
    );
    let cancelled = Job::new();
    cancelled.finish(Err(Error::Cancelled));
    assert_eq!(cancelled.status_json(), r#"{"state":"cancelled"}"#);
    let changed = Job::new();
    changed.finish(Err(Error::SongChanged));
    assert_eq!(changed.status_json(), r#"{"state":"songChanged"}"#);
    let failed = Job::new();
    failed.finish(Err(Error::Export("disk full".into())));
    assert_eq!(
        failed.status_json(),
        r#"{"state":"failed","error":"disk full"}"#
    );
}

/// Counts up from 1 on every frame, or holds what goes through it back by some frames.
enum Signal {
    Ramp(u32),
    Late(std::collections::VecDeque<(f32, f32)>),
}

impl audio::Processor for Signal {
    fn name(&self) -> &str {
        "test signal"
    }
    fn latency_frames(&self) -> Option<u32> {
        match self {
            Signal::Ramp(_) => Some(0),
            Signal::Late(line) => Some(line.len() as u32),
        }
    }
    fn process(&mut self, _: &[audio::Event], left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            match self {
                Signal::Ramp(n) => {
                    *n += 1;
                    (*l, *r) = (*n as f32, -(*n as f32));
                }
                Signal::Late(line) => {
                    line.push_back((*l, *r));
                    (*l, *r) = line.pop_front().unwrap();
                }
            }
        }
    }
    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any + Send> {
        self
    }
}

/// Effects that take their time (a lookahead) don't move the music in the file: neither the
/// mix, which also waits for the master's, nor the tracks' own files, which don't.
#[test]
fn an_export_starts_where_the_song_does_whatever_the_effects_delay() {
    let late = |id, frames| {
        let line = std::iter::repeat_n((0.0, 0.0), frames).collect();
        audio::Insert::new(id, Box::new(Signal::Late(line)))
    };
    let track = |inserts| audio::Track {
        name: String::new(),
        instrument: Box::new(Signal::Ramp(0)),
        inserts,
        sequence: audio::Sequence::default(),
        gain: 1.0,
    };
    let bus = audio::BUS_BASE;
    let routes = audio::Routing {
        buses: vec![(bus, 1.0, 1.0)],
        ..Default::default()
    };
    // Shorter and longer than a block, and with the graph's other way of mixing.
    for (on_track, on_master, routed) in [
        (0, 0, false),
        (300, 700, false),
        (3 * BLOCK, 5, false),
        (300, 700, true),
    ] {
        for wanted in [vec![Part::Mix], vec![Part::Track(0), Part::Track(1)]] {
            let mut graph = Graph::with_workers(
                vec![track(vec![late(1, on_track)]), track(vec![])],
                vec![late(2, on_master)],
                0,
            );
            if routed {
                graph.set_routes(routes.compile(2).unwrap());
            }
            graph.keep_stems();
            graph.set_playing(true);
            let mut out = Collect::default();
            out.start(&wanted, 48_000).unwrap();
            let total = 2 * BLOCK as u64 + 11;
            let progress = Progress::default();
            let frames = render(&mut graph, &wanted, 2, total, total, &progress, &mut out);
            assert_eq!(frames.unwrap(), total);
            for (l, r) in &out.audio {
                assert_eq!((l.len(), r.len()), (total as usize, total as usize));
                // The mix is both tracks, a file one of them.
                let one = if wanted.len() == 1 { 2.0 } else { 1.0 };
                for (i, (l, r)) in l.iter().zip(r).enumerate() {
                    let at = one * (i + 1) as f32;
                    assert_eq!((*l, *r), (at, -at), "frame {i}, {on_track} + {on_master}");
                }
            }
            graph.stop();
        }
    }
}
