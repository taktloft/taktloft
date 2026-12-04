// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Audio export of the open song (#157): the save dialog, the rendering thread, its status.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Instant;

use tauri::{AppHandle, Manager as _, State};
use tauri_plugin_dialog::DialogExt as _;

use crate::{AppState, with_workspace};

/// Starts an audio export of the open song (`options`: the parameters of
/// `player::export::request_from`, and `name`, the file name the save dialog suggests). Asks
/// where to save it first; answers `"cancelled"` if the user didn't say, else `"started"`. The
/// export renders on a thread of its own, with the player: `export_status` says how it goes,
/// `export_cancel` stops it. The music stops.
#[tauri::command(async)]
pub fn export_audio(
    app: AppHandle,
    state: State<'_, AppState>,
    options: std::collections::HashMap<String, String>,
) -> Result<String, String> {
    if let Ok(export) = state.export.lock()
        && export.as_ref().is_some_and(player::export::Job::is_running)
    {
        return Err("an export is running".into());
    }
    let (request, file_options, metronome_name) =
        player::export::request_from(|name| options.get(name).cloned())?;
    let (score, file) = with_workspace(&state, |ws| {
        (
            ws.engine.document().score().clone(),
            ws.file().map(Path::to_path_buf),
        )
    })?;
    let extension = file_options.format.extension();
    let suggested = options
        .get("name")
        .map(|n| n.trim())
        .filter(|n| !n.is_empty())
        .unwrap_or("song");
    let mut dialog = app
        .dialog()
        .file()
        .add_filter(
            format!("{} (.{extension})", file_options.format.label()),
            &[extension],
        )
        .set_file_name(format!("{suggested}.{extension}"));
    if let Some(dir) = file.as_deref().and_then(Path::parent) {
        dialog = dialog.set_directory(dir);
    }
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(path) = dialog.blocking_save_file().and_then(|p| p.into_path().ok()) else {
        return Ok("cancelled".into());
    };
    let target = player::export::Target {
        path: path.with_extension(extension),
        options: file_options,
        metronome_name,
    };
    let job = player::export::Job::new();
    if let Ok(mut export) = state.export.lock() {
        *export = Some(job.clone());
    }
    state.playing.store(false, Ordering::Relaxed);
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let started = Instant::now();
        let outcome = match state.player.lock() {
            Ok(mut session) => session.export_audio(&score, &request, &target, &job.progress),
            Err(e) => Err(player::Error::Export(e.to_string())),
        };
        match &outcome {
            Ok(files) => state.print(&format!(
                "export: {} file(s) in {:.2} s",
                files.len(),
                started.elapsed().as_secs_f64()
            )),
            Err(e) => state.print(&format!("export: {e}")),
        }
        job.finish(outcome);
    });
    Ok("started".into())
}

/// How the audio export goes, as JSON (`player::export::Job::status_json`; `{"state":"idle"}`
/// when none has run).
#[tauri::command]
pub fn export_status(state: State<'_, AppState>) -> String {
    state
        .export
        .lock()
        .ok()
        .and_then(|e| e.as_ref().map(player::export::Job::status_json))
        .unwrap_or_else(|| player::export::IDLE_JSON.to_string())
}

/// Cancels the audio export; its files are removed.
#[tauri::command]
pub fn export_cancel(state: State<'_, AppState>) {
    if let Ok(export) = state.export.lock()
        && let Some(job) = export.as_ref()
    {
        job.cancel();
    }
}
