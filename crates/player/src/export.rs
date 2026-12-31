// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Audio export (issue #157): the song as it plays, rendered offline into audio files.
//!
//! ```text
//!  Player::export ── stops the device, takes the song's inserts and instrument plugins ──▶
//!     a graph like a play's (same plan, mixer, amps, plugins, automation), rendered as fast
//!     as it goes ──blocks──▶ the sink (io_audio writers) ──▶ inserts parked again
//! ```
//!
//! What is exported: the whole song, or some bars once (a selection or the loop's bars,
//! [`Request::until`]); with or without the metronome and the count-in; as one mix, or one
//! file per track that is heard in the mix (its part of it: instrument, inserts, volume, pan
//! and automation, and the master volume; the master's inserts only shape the mix; see
//! [`audio::Graph::keep_stems`]), the metronome as a file of its own when it plays. The
//! music is followed by its tail: the two seconds a play keeps going, and on while
//! something still sounds (a long reverb), up to [`MAX_TAIL`] seconds more.
//!
//! The rate is the one the song's plugins run at (the audio device's), so that they keep
//! their state; plugins can't be loaded at another rate without losing it yet.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use audio::{Cue, Graph, MASTER};
use model::Score;

use crate::api::{AudioExportStatus, rounded, to_json};
use crate::plan::{Origin, Plan, mixer_for, tracks};
use crate::replace::Replacing;
use crate::{Error, PlayFrom, Player, Settings, Sound};

/// Seconds an export goes on after the music's tail while something still sounds.
pub const MAX_TAIL: f64 = 10.0;
/// Below this level (about -100 dBFS) the tail counts as silence.
const SILENCE: f32 = 1e-5;
/// Frames rendered at a time.
const BLOCK: usize = 512;

/// What to export.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// The master bar it starts at (0-based).
    pub from: usize,
    /// The master bar it stops before (exclusive); `None`: the end of the song.
    pub until: Option<usize>,
    pub metronome: bool,
    pub count_in: bool,
    /// One file per track instead of the mix.
    pub per_track: bool,
}

/// How an export goes, shared with whoever shows its progress: frames done of the frames
/// expected (the tail can add a little), and a flag that cancels it.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

impl Progress {
    /// From 0 to 1.
    pub fn fraction(&self) -> f64 {
        let total = self.total.load(Relaxed);
        if total == 0 {
            return 0.0;
        }
        (self.done.load(Relaxed) as f64 / total as f64).min(1.0)
    }
}

/// One part of an export: the mix, a track, or the metronome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Mix,
    Track(usize),
    Metronome,
}

/// Where an export's audio goes.
pub trait Sink {
    /// Before the first block: the parts every block will have, in this order, and the
    /// sample rate.
    fn start(&mut self, parts: &[Part], sample_rate: u32) -> Result<(), String>;
    /// One block: each part's left and right channels, in the order [`Sink::start`] had.
    fn write(&mut self, parts: &[(Part, &[f32], &[f32])]) -> Result<(), String>;
}

/// What an export rendered.
#[derive(Clone, Debug, PartialEq)]
pub struct Exported {
    pub sample_rate: u32,
    /// Frames of each part.
    pub frames: u64,
    /// The parts, in the order the blocks have them.
    pub parts: Vec<Part>,
}

impl Player {
    /// Renders `request` of `score` with `settings` (the mixer and the tracks' sounds; speed,
    /// metronome, count-in and loop are taken from the request) into `sink`, which may stop
    /// the export by returning an error. Stops the music; the song's inserts and instrument
    /// plugins are used and parked again afterwards. Fails with [`Error::Cancelled`] once
    /// `progress.cancel` is set.
    pub fn export(
        &mut self,
        score: &Score,
        request: &Request,
        settings: &Settings,
        progress: &Progress,
        sink: &mut dyn Sink,
    ) -> Result<Exported, Error> {
        self.pause();
        self.release_engine();
        self.reclaim();
        let rate = match self.inserts.rate() {
            Some(rate) => rate,
            None => self.plugin_rate()?,
        };
        let settings = Settings {
            speed: 1.0,
            metronome: request.metronome,
            count_in: u32::from(request.count_in),
            looping: None,
            ..settings.clone()
        };
        let plan = Plan::build_until(
            score,
            Origin::Start(PlayFrom::bar(request.from)),
            &settings,
            &self.available(),
            request.until,
        )?;
        if let Some(mix) = &settings.mix {
            self.mix = mix.clone();
        } else if self.mix.tracks.len() != plan.instruments.len() {
            self.mix = crate::initial_mix(score);
        }
        self.inserts.drop_beyond(plan.instruments.len());
        let mixer = mixer_for(&self.mix, plan.instruments.len());
        crate::mix::apply_drums(&mixer, &self.drums);
        let inserts = &mut self.inserts;
        let (mut graph_tracks, latencies) = tracks(
            &self.font,
            self.kit.as_ref(),
            &plan.instruments,
            rate,
            |track| inserts.take_instrument(track),
        )?;
        for (i, track) in graph_tracks
            .iter_mut()
            .enumerate()
            .take(plan.instruments.len())
        {
            track.inserts = self.inserts.take_parked(i);
        }
        let master = self.inserts.take_parked(MASTER);
        let mut graph = Graph::new_mixed(graph_tracks, master, mixer.clone());
        self.wire_buses(&mut graph, plan.instruments.len() + 1);
        graph.set_offline(true);
        let leads: Vec<usize> = latencies
            .iter()
            .enumerate()
            .map(|(track, l)| l + self.inserts.latency(track))
            .collect();

        // The parts: the mix, or every track heard in it (and the clicks, if there are any).
        let metronome = plan.instruments.len();
        let wanted: Vec<Part> = if request.per_track {
            graph.keep_stems();
            let any_solo = mixer.any_solo();
            let mut wanted: Vec<Part> = (0..metronome)
                .filter(|&t| mixer.audible(t, any_solo))
                .map(Part::Track)
                .collect();
            if (request.metronome || request.count_in) && mixer.audible(metronome, any_solo) {
                wanted.push(Part::Metronome);
            }
            wanted
        } else {
            vec![Part::Mix]
        };

        let rate_f = f64::from(rate);
        let mut cue = Cue {
            sequences: plan.sequences(score, rate_f, &leads),
            automation: plan.automation(rate_f),
            position: 0,
            at: None,
            keep_notes: false,
            instruments: Vec::new(),
        };
        graph.cue(&mut cue);
        graph.set_playing(true);
        let total = (plan.timeline.end * rate_f).ceil() as u64;
        let limit = total + (MAX_TAIL * rate_f) as u64;
        progress.total.store(total, Relaxed);
        progress.done.store(0, Relaxed);

        let rendered = sink
            .start(&wanted, rate)
            .map_err(Error::Export)
            .and_then(|()| render(&mut graph, &wanted, metronome, total, limit, progress, sink));

        // Everything back where a play finds it, whatever happened.
        graph.stop();
        graph.set_offline(false);
        for (_, insert) in graph.take_inserts() {
            self.inserts.park(insert);
        }
        for (track, instrument) in graph.take_instruments() {
            if matches!(plan.instruments.get(track), Some(Sound::Plugin { .. })) {
                self.inserts.park_instrument(track, instrument);
            }
        }
        drop(graph.into_processors());
        let frames = rendered?;
        Ok(Exported {
            sample_rate: rate,
            frames,
            parts: wanted,
        })
    }
}

/// Renders `graph` block by block into `sink`: `total` frames, then on while the mix sounds,
/// up to `limit`. What the effects delay the music by is left out at the start, so the file
/// begins where the song does. Returns the frames written.
fn render(
    graph: &mut Graph,
    wanted: &[Part],
    metronome: usize,
    total: u64,
    limit: u64,
    progress: &Progress,
    sink: &mut dyn Sink,
) -> Result<u64, Error> {
    let (mut left, mut right) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    graph.start();
    let mut done = 0u64;
    // Frames still to leave out, known once the first block has run through the effects.
    let mut early: Option<usize> = None;
    while done < limit {
        if progress.cancel.load(Relaxed) {
            return Err(Error::Cancelled);
        }
        let n = if done < total {
            (total - done).min(BLOCK as u64) as usize
        } else {
            BLOCK
        };
        let (l, r) = (&mut left[..n], &mut right[..n]);
        graph.render(l, r);
        let early = early.get_or_insert_with(|| match wanted {
            [Part::Mix] => graph.delay() as usize,
            _ => graph.stem_delay() as usize,
        });
        let from = n.min(*early);
        *early -= from;
        if from == n {
            continue;
        }
        let blocks: Vec<(Part, &[f32], &[f32])> = wanted
            .iter()
            .map(|&part| {
                let stem = match part {
                    Part::Mix => None,
                    Part::Track(t) => graph.stem(t),
                    Part::Metronome => graph.stem(metronome),
                };
                let (a, b) = stem.unwrap_or((&l[..], &r[..]));
                (part, &a[from..n], &b[from..n])
            })
            .collect();
        sink.write(&blocks).map_err(Error::Export)?;
        done += (n - from) as u64;
        progress.done.store(done.min(total), Relaxed);
        // The tail: on while the mix still sounds.
        if done >= total {
            let peak = l.iter().chain(r.iter()).fold(0.0f32, |m, x| m.max(x.abs()));
            if peak < SILENCE {
                break;
            }
        }
    }
    Ok(done)
}

/// The files of an export: where they go and how they are written.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The mix's file, with its extension: it is written at exactly this path. The files of the
    /// parts are named after it (`Song - 01 Guitar.wav`).
    pub path: PathBuf,
    pub options: io_audio::Options,
    /// The name of the metronome's file part (from the UI's message catalog).
    pub metronome_name: String,
    /// The files the user has said may be replaced; any other that exists ends the export
    /// before it renders ([`Error::Exist`]).
    pub may_replace: Vec<PathBuf>,
}

/// The file of `part` for `target` in a score with these track names.
pub fn part_path(target: &Target, part: Part, names: &[String]) -> PathBuf {
    let extension = target.options.format.extension();
    let stem = target
        .path
        .file_stem()
        .map_or_else(|| "song".to_string(), |s| s.to_string_lossy().into_owned());
    let dir = target.path.parent().unwrap_or(Path::new(""));
    let name = match part {
        Part::Mix => return target.path.clone(),
        Part::Track(t) => {
            let width = names.len().to_string().len().max(2);
            let name = names.get(t).map(|n| n.trim()).unwrap_or_default();
            if name.is_empty() {
                format!("{stem} - {:0width$}", t + 1)
            } else {
                format!("{stem} - {:0width$} {name}", t + 1)
            }
        }
        Part::Metronome => format!("{stem} - {}", target.metronome_name),
    };
    dir.join(format!("{}.{extension}", file_safe(&name)))
}

/// `name` without the characters file names can't have on Windows, macOS or Linux.
pub fn file_safe(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    cleaned.trim_end_matches(['.', ' ']).to_string()
}

/// Writes each part into its file.
struct Files<'a> {
    target: &'a Target,
    names: Vec<String>,
    /// Files that are in the way.
    exist: Vec<PathBuf>,
    writers: Vec<io_audio::Writer<std::io::BufWriter<std::fs::File>>>,
    /// After the writers: they are closed before the files of a failed export are removed.
    replacing: Replacing,
}

impl Sink for Files<'_> {
    fn start(&mut self, parts: &[Part], sample_rate: u32) -> Result<(), String> {
        let options = io_audio::Options {
            sample_rate,
            ..self.target.options
        };
        let paths = parts
            .iter()
            .map(|&part| part_path(self.target, part, &self.names));
        let paths: Vec<PathBuf> = paths.collect();
        let asked = |path: &&PathBuf| self.target.may_replace.contains(path);
        self.exist = (paths.iter())
            .filter(|path| path.exists() && !asked(path))
            .cloned()
            .collect();
        if !self.exist.is_empty() {
            return Err("files exist".into());
        }
        for path in paths {
            let said = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
            let temporary = self.replacing.add(path.clone()).map_err(|e| said(&e))?;
            let writer = io_audio::create(&temporary, &options).map_err(|e| said(&e))?;
            self.writers.push(writer);
        }
        Ok(())
    }

    fn write(&mut self, parts: &[(Part, &[f32], &[f32])]) -> Result<(), String> {
        for ((_, left, right), writer) in parts.iter().zip(&mut self.writers) {
            writer.write(left, right).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// Exports `request` of `score` into files at `target` (see [`Player::export`]); returns the
/// files written. They replace files of their names only when all are complete: an export that
/// failed or was cancelled leaves everything as it was.
pub fn export_files(
    player: &mut Player,
    score: &Score,
    request: &Request,
    settings: &Settings,
    target: &Target,
    progress: &Progress,
) -> Result<Vec<PathBuf>, Error> {
    let mut files = Files {
        target,
        names: score.tracks.iter().map(|t| t.name.clone()).collect(),
        exist: Vec::new(),
        writers: Vec::new(),
        replacing: Replacing::default(),
    };
    let exported = player.export(score, request, settings, progress, &mut files);
    if !files.exist.is_empty() {
        return Err(Error::Exist(files.exist));
    }
    exported?;
    for writer in files.writers {
        writer.finish().map_err(|e| Error::Export(e.to_string()))?;
    }
    files.replacing.finish(&|| progress.cancel.load(Relaxed))
}

/// What the UI asks for, from its parameters (the desktop app's command and the devserver's
/// query take the same names; every value is text):
///
/// - `format`: `wav`, `flac`, `mp3` or `ogg`; `bits` (WAV 16, 24 or 32; FLAC 16 or 24),
///   `kbps` (MP3), `quality` (Ogg Vorbis, 0 to 10);
/// - `from` and `until`: the master bars (0-based; `until` exclusive, absent: to the end);
/// - `metronome`, `countIn`, `perTrack`: `1` or `0`;
/// - `metronomeName`: the name of the metronome's file part.
///
/// The sample rate is filled in when the export starts. The error names what is wrong.
pub fn request_from(
    param: impl Fn(&str) -> Option<String>,
) -> Result<(Request, io_audio::Options, String), String> {
    let format = param("format")
        .as_deref()
        .and_then(io_audio::Format::parse)
        .ok_or("no audio format given")?;
    let number = |name: &str| -> Result<Option<f64>, String> {
        param(name)
            .map(|v| v.trim().parse::<f64>().map_err(|_| format!("{name}: {v}")))
            .transpose()
    };
    let flag = |name: &str| param(name).is_some_and(|v| v == "1" || v == "true");
    let defaults = io_audio::Options::new(format, 0);
    let options = io_audio::Options {
        bits: number("bits")?.map_or(defaults.bits, |b| b as u16),
        mp3_kbps: number("kbps")?.map_or(defaults.mp3_kbps, |k| k as u32),
        ogg_quality: number("quality")?.map_or(defaults.ogg_quality, |q| q as f32),
        ..defaults
    };
    let from = number("from")?.map_or(0, |b| b.max(0.0) as usize);
    let until = number("until")?.map(|b| (b.max(0.0) as usize).max(from + 1));
    let request = Request {
        from,
        until,
        metronome: flag("metronome"),
        count_in: flag("countIn"),
        per_track: flag("perTrack"),
    };
    let name = param("metronomeName")
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "Metronome".into());
    Ok((request, options, name))
}

/// How a finished export ended: the files written, or how the UI is told why not.
type Outcome = Option<Result<Vec<PathBuf>, AudioExportStatus>>;

/// An export that runs on a thread of its own, for the host's status and cancel commands.
#[derive(Clone, Default)]
pub struct Job {
    pub progress: std::sync::Arc<Progress>,
    outcome: std::sync::Arc<std::sync::Mutex<Outcome>>,
}

fn shown(files: &[PathBuf]) -> Vec<String> {
    files.iter().map(|f| f.display().to_string()).collect()
}

impl Job {
    /// A job that has started.
    pub fn new() -> Job {
        Job::default()
    }

    /// The export is over: these files were written, or why not.
    pub fn finish(&self, outcome: Result<Vec<PathBuf>, Error>) {
        let outcome = outcome.map_err(|e| match e {
            Error::Cancelled => AudioExportStatus::Cancelled,
            Error::SongChanged => AudioExportStatus::SongChanged,
            Error::Exist(files) => AudioExportStatus::Exist {
                files: shown(&files),
            },
            other => AudioExportStatus::Failed {
                error: other.to_string(),
            },
        });
        if let Ok(mut slot) = self.outcome.lock() {
            *slot = Some(outcome);
        }
    }

    pub fn cancel(&self) {
        self.progress.cancel.store(true, Relaxed);
    }

    pub fn is_running(&self) -> bool {
        self.outcome.lock().is_ok_and(|o| o.is_none())
    }

    /// The files written, once it is done.
    pub fn files(&self) -> Option<Vec<PathBuf>> {
        self.outcome
            .lock()
            .ok()
            .and_then(|o| o.as_ref().and_then(|r| r.as_ref().ok().cloned()))
    }

    /// How it goes, as JSON for the UI (an [`AudioExportStatus`]): `{"state":"running","progress":0.42}`,
    /// `{"state":"done","files":["/music/Song.wav"]}`, `{"state":"failed","error":"…"}`,
    /// `{"state":"songChanged"}`, `{"state":"exist","files":["/music/Song.wav"]}` or `{"state":"cancelled"}`.
    pub fn status_json(&self) -> String {
        let outcome = self.outcome.lock().ok().and_then(|o| o.clone());
        to_json(&match outcome {
            None => AudioExportStatus::Running {
                progress: rounded(self.progress.fraction(), 4),
            },
            Some(Ok(files)) => AudioExportStatus::Done {
                files: shown(&files),
            },
            Some(Err(why)) => why,
        })
    }
}

/// No export has run: what the status command answers then.
pub const IDLE_JSON: &str = r#"{"state":"idle"}"#;

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
