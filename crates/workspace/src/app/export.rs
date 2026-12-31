// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What leaves Taktloft (the window "Print and export", #152): the pages for print and their
//! preview, the notes as files (PDF, …), and the audio export.
//!
//! Print and preview ask for the pages of a choice of tracks ([`print_layout`]) and then for
//! one page after the other as an SVG drawing ([`print_page`]). Files are written by a job on
//! a thread of its own, the audio export's or [`export_score`]'s: [`export_status`] says how
//! it goes, [`export_cancel`] stops it.
//!
//! A new file format for the notes is one entry of [`FORMATS`].

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use engine::io_musicxml::Staves;
use engine::printout::Printout;
use engine::{io_gp, io_midi, io_musicxml};
use model::{ExportIssue, Score};
use player::export::{Job, Progress, file_safe};
use serde_json::Value;

use super::{App, Asked, Failure, OpenExport, Reply, Request, SaveAsk, SaveKind, lock};
use crate::Workspace;
use crate::answers::{ExportReport, ExportStart, PrintLayout};

type Answer = Result<Reply, Failure>;

/// Another export is running: one at a time.
fn free(app: &App) -> Result<(), Failure> {
    if lock(&app.export).as_ref().is_some_and(Job::is_running) {
        return Err(Failure::Busy("an export is running".into()));
    }
    Ok(())
}

fn value(answer: impl serde::Serialize) -> Answer {
    serde_json::to_value(answer)
        .map(Reply::Value)
        .map_err(|e| Failure::Internal(e.to_string()))
}

// ---- Pages (#151) ---------------------------------------------------------------------------

/// The pages laid out last, so that turning them doesn't lay out the song again.
#[derive(Default)]
pub struct Printouts(Vec<(PagesKey, Arc<Mutex<Printout>>)>);

/// Which pages: the song, its state, and the tracks (none: all).
type PagesKey = (String, u64, Option<Vec<usize>>);

/// How many choices of tracks are kept: the score and the parts next to the one shown.
const KEPT: usize = 4;

fn printout(app: &App, request: &Request) -> Result<Arc<Mutex<Printout>>, Failure> {
    let tracks = request.numbers("tracks");
    let key = app.with_song(|song| (song.id().to_string(), song.engine.revision(), tracks))?;
    if let Some((_, found)) = lock(&app.printouts).0.iter().find(|(k, _)| *k == key) {
        return Ok(Arc::clone(found));
    }
    let made = Arc::new(Mutex::new(Printout::new(app.score()?, key.2.clone())));
    let kept = &mut lock(&app.printouts).0;
    kept.retain(|(k, _)| (&k.0, k.1) == (&key.0, key.1) && *k != key);
    kept.truncate(KEPT - 1);
    kept.insert(0, (key, Arc::clone(&made)));
    Ok(made)
}

/// How many pages the tracks `tracks` (all without it) have, and how large they are.
pub fn print_layout(app: &Arc<App>, request: &Request) -> Answer {
    let printout = printout(app, request)?;
    let printout = lock(&printout);
    let [width, height] = printout.page_mm();
    value(PrintLayout {
        pages: printout.page_count(),
        width,
        height,
        missing: printout.missing_characters(),
    })
}

/// Page `page` (0-based) of the tracks `tracks` as an SVG drawing.
pub fn print_page(app: &Arc<App>, request: &Request) -> Answer {
    let page = request.number("page").unwrap_or(0.0) as usize;
    let printout = printout(app, request)?;
    let svg = lock(&printout).svg(page);
    svg.map(|svg| Reply::Bytes(svg.into_bytes()))
        .ok_or_else(|| Failure::NotFound(format!("there is no page {page}")))
}

/// Forgets the pages: nobody looks at them any more.
pub fn print_done(app: &Arc<App>, _: &Request) -> Answer {
    lock(&app.printouts).0.clear();
    Ok(Reply::Empty)
}

// ---- The notes as files (#152) --------------------------------------------------------------

/// A file format for the notes.
struct Format {
    /// What the UI calls it.
    name: &'static str,
    /// The files' extension, with the options the UI sent.
    extension: fn(options: &Value) -> &'static str,
    /// Its name in the save dialog.
    label: &'static str,
    /// What of these tracks (`None`: all) a file of it can't hold as it is ([`export_issues`]);
    /// in MusicXML that depends on the staves it gets.
    issues: fn(&Score, Option<&[usize]>, Staves) -> BTreeSet<ExportIssue>,
    write: Write,
}

/// Makes a file with the tracks at these indices (`None`: all) and the options the UI sent.
/// It says how far it is (0 to 1); when that answers `false`, it stops and returns `None`.
type Write = fn(
    score: Score,
    tracks: Option<Vec<usize>>,
    options: &Value,
    progress: &mut dyn FnMut(f64) -> bool,
) -> Result<Option<Vec<u8>>, String>;

const FORMATS: &[Format] = &[
    Format {
        name: "pdf",
        extension: |_| "pdf",
        label: "PDF",
        issues: |_, _, _| BTreeSet::new(),
        write: |score, tracks, _, progress| {
            let mut printout = Printout::new(score, tracks);
            let count = printout.page_count().max(1) as f64;
            printout
                .pdf(|done| progress(done as f64 / count))
                .map_err(|e| e.to_string())
        },
    },
    Format {
        name: "musicxml",
        extension: |options| {
            if compressed(options) {
                "mxl"
            } else {
                "musicxml"
            }
        },
        label: "MusicXML",
        issues: io_musicxml::issues,
        write: |score, tracks, options, progress| {
            let staves = staves_of(options["staves"].as_str());
            let xml = io_musicxml::export(score, tracks.as_deref(), staves, progress);
            let file = xml.map(|xml| match compressed(options) {
                true => io_musicxml::compress(&xml).map_err(|e| e.to_string()),
                false => Ok(xml.into_bytes()),
            });
            file.transpose()
        },
    },
    Format {
        name: "gp",
        extension: |_| "gp",
        label: "Guitar Pro",
        issues: |score, tracks, _| io_gp::issues(score, tracks),
        write: |score, tracks, _, progress| {
            io_gp::export(score, tracks.as_deref(), progress).map_err(|e| e.to_string())
        },
    },
    Format {
        name: "midi",
        extension: |_| "mid",
        label: "MIDI",
        // What it can't hold is the same for every song: the window says it (formats.tsx).
        issues: |_, _, _| BTreeSet::new(),
        write: |score, tracks, _, progress| Ok(io_midi::export(score, tracks.as_deref(), progress)),
    },
];

/// The staves of a MusicXML file by what the UI calls them.
fn staves_of(name: Option<&str>) -> Staves {
    match name {
        Some("standard") => Staves::Standard,
        Some("tab") => Staves::Tab,
        _ => Staves::Shown,
    }
}

/// Whether a MusicXML file is to be packed (`.mxl`).
fn compressed(options: &Value) -> bool {
    options["compressed"].as_bool() == Some(true)
}

fn format_of(request: &Request) -> Result<&'static Format, Failure> {
    let name = request.text("format").unwrap_or_default();
    FORMATS
        .iter()
        .find(|f| f.name == name)
        .ok_or_else(|| Failure::Invalid(format!("unknown format {name:?}")))
}

/// What of the tracks `tracks` (all without it) a file of the format `format` can't hold as it
/// is, for the user to know before saving: an [`ExportReport`]. `staves` is that option of a
/// MusicXML file.
pub fn export_issues(app: &Arc<App>, request: &Request) -> Answer {
    let format = format_of(request)?;
    let tracks = request.numbers("tracks");
    let staves = staves_of(request.text("staves").as_deref());
    let found = (format.issues)(&app.score()?, tracks.as_deref(), staves);
    value(ExportReport::from(&found))
}

/// A file to write: its name without extension, and its tracks.
#[derive(Debug, PartialEq)]
struct Part {
    name: String,
    tracks: Option<Vec<usize>>,
}

/// The files for the chosen tracks of a song: one with all of them (`files` is `one`), one per
/// track (`parts`), or `both`. `song` is the first part of their names.
fn parts(song: &str, names: &[String], chosen: Option<Vec<usize>>, files: &str) -> Vec<Part> {
    let mut chosen = chosen.unwrap_or_else(|| (0..names.len()).collect());
    chosen.retain(|&track| track < names.len());
    let mut found: Vec<Part> = Vec::new();
    let mut add = |name: String, tracks: Vec<usize>| {
        let name = file_safe(&name);
        // Two tracks can have the same name; files that differ only in case are one file on
        // Windows.
        let taken = |n: &str| {
            found
                .iter()
                .any(|part| part.name.to_lowercase() == n.to_lowercase())
        };
        let name = (2..)
            .map(|k| format!("{name} ({k})"))
            .find(|n| !taken(n))
            .filter(|_| taken(&name))
            .unwrap_or(name);
        let tracks = (tracks.len() < names.len()).then_some(tracks);
        found.push(Part { name, tracks });
    };
    if files != "parts" && chosen.len() > 1 {
        add(song.to_string(), chosen.clone());
    }
    if files != "one" || chosen.len() == 1 {
        for &track in &chosen {
            let name = names[track].trim();
            let name = match name {
                _ if names.len() == 1 => song.to_string(),
                "" => format!("{song} - {}", track + 1),
                name => format!("{song} - {name}"),
            };
            add(name, vec![track]);
        }
    }
    found
}

/// Starts writing the song as `format`: the tracks `tracks` (all without it), as `files` says
/// ([`parts`]), named after `name`; `options` are the format's own. Asks the host for the file
/// first, or for a folder if there are several; answers an [`ExportStart`]. If files exist that
/// the save dialog hasn't asked about, it names them and writes nothing: the same request with
/// `replace` then goes on with that file or folder.
pub fn export_score(app: &Arc<App>, request: &Request) -> Answer {
    free(app)?;
    let format = format_of(request)?;
    let options: Value = serde_json::from_str(&request.json_text("options")).unwrap_or_default();
    let extension = (format.extension)(&options);
    let (score, home, id) = app.with_song(|song| {
        let home = song.file().and_then(Path::parent).map(Path::to_path_buf);
        let score = song.engine.document().score().clone();
        (score, home, song.id().to_string())
    })?;
    let answered = Asked::answered(&app.export_asked, request, &id).map(|asked| asked.path);
    let exist = |path: PathBuf, files: Vec<String>| {
        *lock(&app.export_asked) = Some(Asked {
            song: id.clone(),
            path,
            files: Vec::new(),
        });
        value(ExportStart::Exist { files })
    };
    let names: Vec<String> = score.tracks.iter().map(|t| t.name.clone()).collect();
    let song = request.text("name").unwrap_or_default();
    let song = Some(song.trim())
        .filter(|n| !n.is_empty())
        .unwrap_or("song");
    let files = request.text("files").unwrap_or_default();
    let parts = parts(song, &names, request.numbers("tracks"), &files);
    let paths: Vec<PathBuf> = match &parts[..] {
        [] => return Err(Failure::Invalid("no tracks".into())),
        [part] => {
            let ask = SaveAsk {
                kind: SaveKind::Export,
                suggested: &part.name,
                chosen: Some(&part.name),
                extension,
                label: format.label,
                folder: home.as_deref(),
            };
            let path = match answered {
                Some(path) => path,
                None => {
                    let Some(chosen) = app.host.save_path(&ask)? else {
                        return value(ExportStart::Cancelled);
                    };
                    let path = with_extension(chosen.clone(), extension);
                    if path.exists() && !app.has_asked(SaveKind::Export, &chosen, &path) {
                        let name = super::file_name(&path);
                        return exist(path, vec![name]);
                    }
                    path
                }
            };
            vec![path]
        }
        parts => {
            let known = answered.is_some();
            let Some(folder) = (match answered {
                Some(folder) => Some(folder),
                None => app.host.export_folder(home.as_deref())?,
            }) else {
                return value(ExportStart::Cancelled);
            };
            let file = |part: &Part| format!("{}.{}", part.name, extension);
            let there: Vec<String> = parts
                .iter()
                .map(file)
                .filter(|name| folder.join(name).exists())
                .collect();
            if !known && !there.is_empty() {
                return exist(folder, there);
            }
            parts.iter().map(|part| folder.join(file(part))).collect()
        }
    };
    let job = Job::new();
    *lock(&app.export) = Some(job.clone());
    let app = Arc::clone(app);
    std::thread::spawn(move || {
        let started = Instant::now();
        let outcome = write_files(&score, format, &parts, &options, &job.progress)
            .and_then(|files| save_files(paths, &files));
        match &outcome {
            Ok(files) => app.print(&format!(
                "export: {} {} file(s) in {:.2} s",
                files.len(),
                format.label,
                started.elapsed().as_secs_f64()
            )),
            Err(e) => app.print(&format!("export: {e}")),
        }
        job.finish(outcome);
    });
    value(ExportStart::Started)
}

/// `path` with the extension, unless it has it. (`Path::with_extension` would take ".2" from
/// "Song v1.2".)
fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
    {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(extension);
    name.into()
}

/// How finely the progress of a file is counted.
const STEPS: f64 = 1000.0;

/// Makes all files before any is saved, so that a cancelled export changes nothing.
fn write_files(
    score: &Score,
    format: &Format,
    parts: &[Part],
    options: &Value,
    progress: &Progress,
) -> Result<Vec<Vec<u8>>, player::Error> {
    let total = parts.len() as f64 * STEPS;
    progress.total.store(total as u64, Ordering::Relaxed);
    let mut files = Vec::with_capacity(parts.len());
    for (index, part) in parts.iter().enumerate() {
        let mut goes_on = |fraction: f64| {
            let done = (index as f64 + fraction) * STEPS;
            progress.done.store(done as u64, Ordering::Relaxed);
            !progress.cancel.load(Ordering::Relaxed)
        };
        let file = (format.write)(score.clone(), part.tracks.clone(), options, &mut goes_on)
            .map_err(player::Error::Export)?;
        files.push(file.ok_or(player::Error::Cancelled)?);
    }
    Ok(files)
}

fn save_files(paths: Vec<PathBuf>, files: &[Vec<u8>]) -> Result<Vec<PathBuf>, player::Error> {
    for (path, bytes) in paths.iter().zip(files) {
        engine::native::write_atomic(path, bytes)
            .map_err(|e| player::Error::Export(format!("{}: {e}", path.display())))?;
    }
    Ok(paths)
}

// ---- Audio (#157) ---------------------------------------------------------------------------

/// Starts an audio export of the open song (the parameters of `player::export::request_from`,
/// in `options` or at the top, and `name`, the file name to suggest). Asks the host where to
/// save it first; answers `"cancelled"` if the user didn't say, else `"started"`. The export
/// renders on a thread of its own, with the player: `export_status` says how it goes,
/// `export_cancel` stops it. The music stops.
///
/// What is rendered is the song as it is when that begins, with the sounds and the mixer it has
/// then: an edit can come while the save dialog is open or the player is busy, and the player's
/// settings are by the tracks' positions (#858). If another song is in front by then, or a bar
/// that `from` or `until` meant is gone, nothing is exported.
///
/// Files that exist are replaced only if the save dialog has asked about them. Else the export
/// ends with the status `exist` before it renders, and the same request with `replace` goes on
/// with the file chosen (#881, #883).
pub fn export_audio(app: &Arc<App>, request: &Request) -> Answer {
    free(app)?;
    let option = |name: &str| match request.grouped("options", name)? {
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    };
    let (export, file_options, metronome_name) = player::export::request_from(option)?;
    let (wanted, file) = app.with_song(|song| {
        (
            Wanted::new(song, export),
            song.file().map(Path::to_path_buf),
        )
    })?;
    let extension = file_options.format.extension();
    let name = option("name");
    let suggested = name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or("song");
    let label = file_options.format.label();
    let ask = SaveAsk {
        kind: SaveKind::Export,
        suggested,
        chosen: name.as_deref(),
        extension,
        label,
        folder: file.as_deref().and_then(Path::parent),
    };
    let (path, may_replace) = match Asked::answered(&app.export_asked, request, &wanted.song) {
        Some(asked) => (asked.path, asked.files),
        None => {
            let Some(chosen) = app.host.save_path(&ask)? else {
                return Ok(Reply::Value(Value::String("cancelled".into())));
            };
            let path = with_extension(chosen.clone(), extension);
            let asked = app.has_asked(SaveKind::Export, &chosen, &path);
            let may_replace = Vec::from_iter(asked.then(|| path.clone()));
            (path, may_replace)
        }
    };
    let target = player::export::Target {
        path,
        may_replace,
        options: file_options,
        metronome_name,
    };
    let job = Job::new();
    *lock(&app.export) = Some(job.clone());
    app.playing.store(false, Ordering::Relaxed);
    let app = Arc::clone(app);
    std::thread::spawn(move || {
        let started = Instant::now();
        let outcome = app.render_export(&wanted, &target, &job.progress);
        match &outcome {
            Ok(files) => app.print(&format!(
                "export: {} file(s) in {:.2} s",
                files.len(),
                started.elapsed().as_secs_f64()
            )),
            Err(e) => app.print(&format!("export: {e}")),
        }
        if let Err(player::Error::Exist(exist)) = &outcome {
            *lock(&app.export_asked) = Some(Asked {
                song: wanted.song,
                path: target.path,
                files: [&target.may_replace[..], exist].concat(),
            });
        }
        job.finish(outcome);
    });
    Ok(Reply::Value(Value::String("started".into())))
}

/// What an audio export was asked for, however the song changes before it is rendered.
struct Wanted {
    song: String,
    request: player::export::Request,
    /// The first and the last bar, unless it is the whole song.
    first: Option<model::Id>,
    last: Option<model::Id>,
}

impl Wanted {
    fn new(song: &Workspace, request: player::export::Request) -> Wanted {
        let bars = &song.engine.document().score().master_bars;
        let id = |bar: usize| bars.get(bar).map(|b| b.id);
        Wanted {
            song: song.id().to_string(),
            first: (request.from > 0 || request.until.is_some())
                .then(|| id(request.from))
                .flatten(),
            last: (request.until).and_then(|until| id(until.min(bars.len()).checked_sub(1)?)),
            request,
        }
    }

    /// The request for `song` as it is now; `None` if it is another one or a bar is gone.
    fn now(&self, song: &Workspace) -> Option<player::export::Request> {
        if song.id() != self.song {
            return None;
        }
        let bars = &song.engine.document().score().master_bars;
        let at = |id: model::Id| bars.iter().position(|b| b.id == id);
        let mut request = self.request.clone();
        if let Some(first) = self.first {
            request.from = at(first)?;
        }
        if let Some(last) = self.last {
            request.until = Some(at(last)? + 1);
        }
        // The two can have changed places.
        let ordered = request.until.is_none_or(|until| until > request.from);
        ordered.then_some(request)
    }
}

impl App {
    /// Whether the save dialog, which answered `chosen`, has asked about `path`, the name the
    /// file really gets.
    pub(super) fn has_asked(&self, kind: SaveKind, chosen: &Path, path: &Path) -> bool {
        chosen == path && self.host.asks_to_replace(kind)
    }

    /// Renders an audio export, with the song and the player at the same tracks.
    fn render_export(
        &self,
        wanted: &Wanted,
        target: &player::export::Target,
        progress: &Progress,
    ) -> Result<Vec<PathBuf>, player::Error> {
        let (song, mut player) = self
            .in_step(|song| {
                let request = wanted.now(song)?;
                Some((request, song.engine.document().score().clone()))
            })
            .map_err(|_| player::Error::SongChanged)?;
        let files = match song {
            Some((request, score)) => player.export_audio(&score, &request, target, progress),
            None if progress.cancel.load(Ordering::Relaxed) => Err(player::Error::Cancelled),
            None => Err(player::Error::SongChanged),
        };
        self.tell_song(&mut player);
        files
    }
}

/// How the export goes, as JSON (`Job::status_json`; `{"state":"idle"}`
/// when none has run).
pub fn export_status(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(lock(&app.export).as_ref().map_or_else(
        || player::export::IDLE_JSON.to_string(),
        Job::status_json,
    )))
}

/// Cancels the export; nothing of it stays.
pub fn export_cancel(app: &Arc<App>, _: &Request) -> Answer {
    if let Some(job) = lock(&app.export).as_ref() {
        job.cancel();
    }
    Ok(Reply::Empty)
}

/// Opens what the finished export has written (#812): its file (`what` = `file`), or its folder
/// (`folder`). The request names no path: only files the app has just written can be opened.
pub fn export_open(app: &Arc<App>, request: &Request) -> Answer {
    let how = match request.text("what").as_deref() {
        Some("file") => OpenExport::File,
        Some("folder") => OpenExport::Folder,
        _ => return Err(Failure::Invalid("what: file or folder".into())),
    };
    let files = app.export_files();
    let Some(file) = files.first() else {
        return Err(Failure::Invalid("no export has finished".into()));
    };
    app.host.open_export(file, how)?;
    Ok(Reply::Empty)
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
