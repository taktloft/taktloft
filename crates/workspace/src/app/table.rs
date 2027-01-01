// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table: every command by name, and the engine's commands (the view, edits, the editor
//! panels' API).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::knobs::Before;
use super::{App, Failure, Reply, Request, export, songs, sound};

type Answer = Result<Reply, Failure>;

/// A command of the UI.
pub struct Command {
    /// Its name: the desktop app's IPC command; the devserver maps its routes onto it.
    pub name: &'static str,
    /// Short and waits neither for the player nor for the tabs (`App`'s fields say why): a host
    /// may run it on the thread the request arrived on (the desktop app's main thread), saving
    /// a hop and keeping edits in their order. Every other command runs on a worker thread
    /// (#336, #859).
    pub quick: bool,
    run: fn(&Arc<App>, &Request) -> Answer,
}

const fn quick(name: &'static str, run: fn(&Arc<App>, &Request) -> Answer) -> Command {
    Command {
        name,
        quick: true,
        run,
    }
}

const fn worker(name: &'static str, run: fn(&Arc<App>, &Request) -> Answer) -> Command {
    Command {
        name,
        quick: false,
        run,
    }
}

/// Every command of the UI that isn't the host's own (dialogs, windows, the clipboard).
pub const COMMANDS: &[Command] = &[
    // The view
    worker("atlas", atlas),
    worker("view", view),
    worker("columns", columns),
    worker("tracks", tracks),
    worker("set_checks", set_checks),
    quick("set_audition", set_audition),
    // Songs and tabs
    worker("start_file", songs::start_file),
    worker("songs", songs::songs),
    worker("new_song", songs::new_song),
    worker("demo_song", songs::demo_song),
    quick("last_session", songs::last_session),
    worker("restore_session", songs::restore_session),
    worker("switch_song", songs::switch_song),
    worker("close_song", songs::close_song),
    worker("move_song", songs::move_song),
    worker("open_path", songs::open_path_command),
    worker("open_bytes", songs::open_bytes),
    worker("save", songs::save),
    quick("song_info", songs::song_info),
    quick("set_view_state", songs::set_view_state),
    quick("view_state", songs::view_state),
    quick("session_state", songs::session_state),
    quick("song_data", songs::song_data),
    quick("set_song_data", songs::set_song_data),
    worker("recent_files", songs::recent_files),
    worker("forget_recent", songs::forget_recent),
    // Editing
    quick("edit", edit),
    quick("copy", copy),
    quick("editor_info", editor_info),
    quick("instruments", instruments),
    quick("lyrics_text", lyrics_text),
    quick("beat_texts", beat_texts),
    quick("inspect", inspect),
    quick("inspect_set", inspect_set),
    quick("status_bar", status_bar),
    quick("drum_grid", drum_grid),
    quick("drum_grid_set", drum_grid_set),
    quick("drum_grid_write", drum_grid_write),
    quick("instrument_notes", instrument_notes),
    quick("automation", automation),
    quick("automation_set", automation_set),
    quick("overview", overview),
    quick("history", history),
    quick("sections", sections),
    // Playback and the mixer
    worker("play", sound::play),
    worker("pause", sound::pause),
    quick("beat_at", sound::beat_at),
    worker("playback", sound::playback),
    worker("audio_output", sound::audio_output),
    worker("set_audio_output", sound::set_audio_output),
    worker("test_sound", sound::test_sound),
    worker("audio_inputs", sound::audio_inputs),
    worker("tuner", sound::tuner),
    worker("tuner_stop", sound::tuner_stop),
    worker("mixer", sound::mixer),
    worker("set_mixer", sound::set_mixer),
    worker("mixer_step", sound::mixer_step),
    worker("plugins", sound::plugins),
    worker("rescan_plugins", sound::rescan_plugins),
    worker("inserts", sound::inserts),
    worker("insert_add", sound::insert_add),
    worker("insert_change", sound::insert_change),
    worker("sounds", sound::sounds),
    worker("set_sound", sound::set_sound),
    worker("soundfont_presets", sound::soundfont_presets),
    worker("sound_editor", sound::sound_editor),
    worker("restore_sounds", sound::restore_sounds),
    worker("join_mixer", sound::join_mixer),
    // Free instruments
    worker("downloads_state", sound::downloads_state),
    worker("download_start", sound::download_start),
    worker("download_cancel", sound::download_cancel),
    worker("download_remove", sound::download_remove),
    worker("download_answer", sound::download_answer),
    // Print and export
    worker("print_layout", export::print_layout),
    worker("print_page", export::print_page),
    quick("print_done", export::print_done),
    worker("export_issues", export::export_issues),
    worker("export_score", export::export_score),
    worker("export_audio", export::export_audio),
    quick("export_status", export::export_status),
    quick("export_cancel", export::export_cancel),
    worker("export_open", export::export_open),
];

/// The command named `name`.
pub fn command(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name == name)
}

/// Runs the command `name`.
pub fn call(app: &Arc<App>, name: &str, request: &Request) -> Answer {
    match command(name) {
        Some(command) => (command.run)(app, request),
        None => Err(Failure::NotFound(format!("unknown command {name:?}"))),
    }
}

// ---- The view -------------------------------------------------------------------------------

/// The glyph atlas (`layout::glyphs`), made once.
fn atlas(_: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::Bytes(engine::protocol::atlas()))
}

/// What the score marks as probably wrong (#203) from the next view on, in every song.
fn set_checks(app: &Arc<App>, request: &Request) -> Answer {
    let on = |name| request.flag(name).unwrap_or(true);
    *super::lock(&app.checks) = engine::Checks {
        bars: on("bars"),
        notes: on("notes"),
    };
    Ok(Reply::Empty)
}

/// Whether edits are heard from now on (#768).
fn set_audition(app: &Arc<App>, request: &Request) -> Answer {
    let on = request.flag("on").unwrap_or(true);
    app.hear_edits.store(on, Ordering::Relaxed);
    Ok(Reply::Empty)
}

/// The room each track needs beside its name (`room`, staff spaces; #571) and what the score
/// marks (#203): the layout starts again if one changed.
fn prepare_view(app: &App, engine: &mut engine::Engine, request: &Request) {
    engine.set_checks(*super::lock(&app.checks));
    let room = request.number("room").unwrap_or(0.0).clamp(0.0, 200.0);
    engine.set_track_room(room.ceil() as u16);
}

/// The view on paper with `paper`, the page view with `page`, else the horizontal one.
fn view_mode(request: &Request) -> engine::ViewMode {
    if request.flag("paper") == Some(true) {
        engine::ViewMode::Paper
    } else if request.flag("page") == Some(true) {
        engine::ViewMode::Page
    } else {
        engine::ViewMode::Horizontal
    }
}

/// The first page of a view `width` staff spaces wide, each track at least `room` staff
/// spaces tall: the system, offsets and the columns to fill it. With `keep`, the UI still holds view `keep` of this song (it was in the back):
/// no reset if it is current (`Engine::resume`).
fn view(app: &Arc<App>, request: &Request) -> Answer {
    let width = request.number("width").unwrap_or(200.0) as f32;
    let mode = view_mode(request);
    let keep = request.number("keep").map(|g| g as u32);
    Ok(Reply::Bytes(app.with_engine(|engine| {
        prepare_view(app, engine, request);
        match keep {
            Some(generation) => engine.resume(generation, width, mode),
            None => engine.view(width, mode),
        }
    })?))
}

/// Columns `from..to`.
fn columns(app: &Arc<App>, request: &Request) -> Answer {
    let from = request.number("from").unwrap_or(0.0) as usize;
    let to = request.number("to").unwrap_or(0.0) as usize;
    Ok(Reply::Bytes(
        app.with_engine(|engine| engine.columns(from..to))?,
    ))
}

/// Shows only `tracks` (all without it) and starts a new view as `view` does.
fn tracks(app: &Arc<App>, request: &Request) -> Answer {
    let width = request.number("width").unwrap_or(200.0) as f32;
    let mode = view_mode(request);
    let tracks = request.numbers("tracks");
    Ok(Reply::Bytes(app.with_engine(|engine| {
        engine.show_tracks(tracks);
        prepare_view(app, engine, request);
        engine.view(width, mode)
    })?))
}

// ---- Editing ----------------------------------------------------------------------------------

/// An edit command (the body: 52 bytes, `engine::edit`) → the update. After an undo or redo
/// the amps take the song's settings; while music plays, the edit is heard from the play
/// position on.
fn edit(app: &Arc<App>, request: &Request) -> Answer {
    app.take_knobs_now(Before::command(request.body()));
    let (update, heard) =
        app.with_engine(|engine| (engine.edit(request.body()), engine.take_audition()))?;
    let update = update.map_err(|e| Failure::Invalid(e.to_string()))?;
    app.follow_soon();
    app.audition_soon(heard);
    Ok(Reply::Bytes(update))
}

/// Copies a selection (the body, `engine::edit`) into the engine's clipboard. Answers
/// `{"text": ASCII tab, "musicxml": the same as MusicXML, "bars": n, "staves": n, "kinds": [..], "pieces": [..]}`.
fn copy(app: &Arc<App>, request: &Request) -> Answer {
    let json = app
        .with_engine(|engine| engine.copy(request.body()))?
        .map_err(|e| Failure::Invalid(e.to_string()))?;
    Ok(Reply::JsonText(json))
}

/// What the editor needs to know about the engine. A value, not JSON text: the UI takes the
/// answer as it comes (#431).
fn editor_info(_: &Arc<App>, _: &Request) -> Answer {
    serde_json::from_str(&engine::editor_info())
        .map(Reply::Value)
        .map_err(|e| Failure::Invalid(e.to_string()))
}

/// The General MIDI instrument catalogue for the Add Track dialog (`player::instruments`,
/// #483): id, family, program, and whether the DI plays it and with which amp preset. The
/// same for every song; no player session is needed.
fn instruments(_: &Arc<App>, _: &Request) -> Answer {
    serde_json::to_value(player::instruments::catalogue())
        .map(Reply::Value)
        .map_err(|e| Failure::Invalid(e.to_string()))
}

/// The song's lyrics per track, bar and line, for the search (`Engine::lyrics_text`).
fn lyrics_text(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(app.with_engine(|e| e.lyrics_text())?))
}

/// The texts above the song's beats, for the suggestions while typing one
/// (`Engine::beat_texts`).
fn beat_texts(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(app.with_engine(|e| e.beat_texts())?))
}

/// A read of the editor panels' API (`engine::api`): `request` (or the body) is its JSON.
fn api_read(
    app: &Arc<App>,
    request: &Request,
    read: fn(&mut engine::Engine, &str) -> Result<String, engine::Error>,
) -> Answer {
    let json = request.json_text("request");
    Ok(Reply::JsonText(app.with_engine(|e| read(e, &json))??))
}

/// A write of the editor panels' API: the answer is the update, like an edit's; while music
/// plays, the change is heard from the play position on, and otherwise once, by itself. A
/// refusal keeps its problem code.
fn api_write(
    app: &Arc<App>,
    request: &Request,
    write: fn(&mut engine::Engine, &str) -> Result<Vec<u8>, engine::Error>,
) -> Answer {
    let json = request.json_text("request");
    let (update, heard) = app.with_engine(|e| (write(e, &json), e.take_audition()))?;
    let update = update?;
    app.follow_soon();
    app.audition_soon(heard);
    Ok(Reply::Bytes(update))
}

/// What the inspector shows for the cursor or the selection.
fn inspect(app: &Arc<App>, request: &Request) -> Answer {
    api_read(app, request, |e, json| e.inspect(json))
}

/// What the status bar shows for the cursor or the selection.
fn status_bar(app: &Arc<App>, request: &Request) -> Answer {
    api_read(app, request, |e, json| e.status(json))
}

/// Applies the inspector's changes (one undo step).
fn inspect_set(app: &Arc<App>, request: &Request) -> Answer {
    api_write(app, request, |e, json| e.inspect_set(json))
}

/// The hits of a drum track on a grid.
fn drum_grid(app: &Arc<App>, request: &Request) -> Answer {
    api_read(app, request, |e, json| e.drum_grid(json))
}

/// Sets or clears one hit of the drum grid.
fn drum_grid_set(app: &Arc<App>, request: &Request) -> Answer {
    api_write(app, request, |e, json| e.drum_grid_set(json))
}

/// Sets or clears several hits of the drum grid as one undo step.
fn drum_grid_write(app: &Arc<App>, request: &Request) -> Answer {
    api_write(app, request, |e, json| e.drum_grid_write(json))
}

/// The instrument of a staff and the notes of some of its bars.
fn instrument_notes(app: &Arc<App>, request: &Request) -> Answer {
    api_read(app, request, |e, json| e.instrument_notes(json))
}

/// The volume and pan lanes (`Engine::automation`).
fn automation(app: &Arc<App>, request: &Request) -> Answer {
    if let (Some(a), Some(b)) = (request.number("from"), request.number("to")) {
        return Ok(Reply::JsonText(
            app.with_engine(|e| e.automation_grid(a as usize, b as usize))?,
        ));
    }
    Ok(Reply::JsonText(app.with_engine(|e| e.automation())?))
}

/// Adds, changes or removes an automation lane (`{"op": "add"|"set"|"put"|"remove", …}`).
fn automation_set(app: &Arc<App>, request: &Request) -> Answer {
    api_write(app, request, |e, json| e.automation_set(json))
}

/// The latest changes that can be undone and redone.
fn history(app: &Arc<App>, _: &Request) -> Answer {
    app.take_knobs_now(Before::Other);
    Ok(Reply::JsonText(app.with_engine(|e| e.history())?))
}

/// The track overview: which bars each track plays in, and the sections.
fn overview(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(app.with_engine(|e| e.overview())?))
}

/// The song's sections.
fn sections(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(app.with_engine(|e| e.sections())?))
}
