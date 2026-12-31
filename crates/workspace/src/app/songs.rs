// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The song commands: the tabs, opening and saving, the session and the recent files.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::Value;

use super::{App, Asked, Failure, OpenError, Reply, Request, SaveAsk, SaveKind, file_name, lock};
use crate::{LastSessionSongs, SessionDir, Tabs, Workspace};

type Answer = Result<Reply, Failure>;

/// Reads a song (a Taktloft file or a Guitar Pro file). The key says which file's old
/// settings (before the native format) a Guitar Pro song may take over.
pub(super) fn read_song(
    path: &Path,
    session: Option<&SessionDir>,
) -> Result<(Workspace, Option<player::SongKey>), OpenError> {
    let name = file_name(path);
    let bytes = std::fs::read(path).map_err(|e| unreadable(&name, e))?;
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let song = Workspace::open(&bytes, &path, session).map_err(|e| open_error(&name, &e))?;
    let key = player::SongKey {
        path: path.display().to_string(),
        hash: player::hash_bytes(&bytes),
    };
    Ok((song, Some(key)))
}

fn unreadable(name: &str, error: impl ToString) -> OpenError {
    OpenError {
        kind: "unreadable",
        name: name.to_string(),
        detail: error.to_string(),
    }
}

fn open_error(name: &str, error: &crate::Error) -> OpenError {
    OpenError {
        kind: match error {
            crate::Error::Engine(e) if e.is_newer_format() => "newer",
            _ => "unsupported",
        },
        name: name.to_string(),
        detail: error.to_string(),
    }
}

/// The tabs as JSON, with the song in front.
fn tabs_json(app: &App, tabs: &Tabs) -> Answer {
    Ok(Reply::JsonText(app.with_song(|song| tabs.json(song))?))
}

/// Runs `f` with the tabs; waits until the song is loaded.
fn with_tabs(app: &App, f: impl FnOnce(&mut Tabs) -> Answer) -> Answer {
    drop(app.front());
    let mut tabs = lock(&app.tabs);
    let tabs = tabs
        .as_mut()
        .ok_or_else(|| Failure::Internal("no song yet".into()))?;
    f(tabs)
}

/// What was opened at start: `{"name", "error", "restored", "restored_songs", "missing"}`;
/// waits until it is open. (Nothing is restored at start any more, the start page offers it:
/// `restored` is always false.)
pub fn start_file(app: &Arc<App>, _: &Request) -> Answer {
    drop(app.front());
    let start = lock(&app.start);
    Ok(Reply::Value(serde_json::json!({
        "name": if start.error.is_none() { start.name.clone() } else { None },
        "error": start.error,
        "restored": false,
        "restored_songs": 0,
        "missing": [],
    })))
}

/// The songs of the window, in tab order: `{"active": id, "songs": [{"id","name","file",
/// "imported","dirty"}, ...]}`.
pub fn songs(app: &Arc<App>, _: &Request) -> Answer {
    with_tabs(app, |tabs| tabs_json(app, tabs))
}

/// Puts `song` in a new tab in front. An unchanged new song or demo gives up its tab.
fn add_song(app: &Arc<App>, tabs: &mut Tabs, song: Workspace) -> Result<(), Failure> {
    app.leave_song();
    if let Some(old) = app.with_song(|front| tabs.add(front, song))? {
        old.discard();
    }
    app.enter_song();
    Ok(())
}

/// A new, empty song in a new tab (`track`: the name of its guitar track, in the user's
/// language; `stylesheet`: the user's default stylesheet as JSON, if they saved one; the
/// devserver sends it as the body). Answers with the tabs.
pub fn new_song(app: &Arc<App>, request: &Request) -> Answer {
    let track = request.text("track").unwrap_or_else(|| "Guitar".into());
    let stylesheet = request.json_text("stylesheet");
    let stylesheet = (!stylesheet.trim().is_empty()).then_some(stylesheet.as_str());
    with_tabs(app, |tabs| {
        let song = Workspace::blank_with_stylesheet(&track, stylesheet, app.session.get());
        add_song(app, tabs, song)?;
        tabs_json(app, tabs)
    })
}

/// The demo song in a new tab. Answers with the tabs.
pub fn demo_song(app: &Arc<App>, _: &Request) -> Answer {
    with_tabs(app, |tabs| {
        add_song(app, tabs, app.demo())?;
        tabs_json(app, tabs)
    })
}

/// The songs of the last session that the start page can restore:
/// `{"songs": [{"name","kind","unsaved"}]}`.
pub fn last_session(app: &Arc<App>, _: &Request) -> Answer {
    let answer = match app.session.get() {
        Some(dir) => lock(&app.last).songs(dir),
        None => LastSessionSongs {
            songs: Vec::new(),
            after_update: false,
        },
    };
    Ok(Reply::JsonText(
        serde_json::to_string(&answer).map_err(|e| Failure::Internal(e.to_string()))?,
    ))
}

/// Restores the songs of the last session in tabs (unsaved changes from their journals).
/// Answers with the tabs and `"missing"`: the songs that couldn't come back.
pub fn restore_session(app: &Arc<App>, _: &Request) -> Answer {
    with_tabs(app, |tabs| {
        let dir = app
            .session
            .get()
            .ok_or_else(|| Failure::NotFound("no session".into()))?;
        let (restored, missing) = lock(&app.last).restore(dir);
        if !restored.is_empty() {
            app.leave_song();
            if let Some(old) = app.with_song(|front| tabs.add_restored(front, restored))? {
                old.discard();
            }
            app.enter_song();
        }
        let mut answer = app.with_song(|front| tabs.answer(front))?;
        answer.missing = Some(missing);
        Ok(Reply::JsonText(
            serde_json::to_string(&answer).map_err(|e| Failure::Internal(e.to_string()))?,
        ))
    })
}

/// Brings the tab `id` to the front. Answers with the tabs.
pub fn switch_song(app: &Arc<App>, request: &Request) -> Answer {
    let id = request.text("id").unwrap_or_default();
    with_tabs(app, |tabs| {
        match app.with_song(|front| (front.id() == id, tabs.song(front, &id).is_some()))? {
            (_, false) => return Err(Failure::NotFound("no such song".into())),
            (true, true) => {}
            (false, true) => {
                app.leave_song();
                app.with_song(|front| tabs.switch(front, &id))?;
                app.enter_song();
            }
        }
        tabs_json(app, tabs)
    })
}

/// Closes the tab `id`; refuses with `unsaved` if the song has unsaved changes, unless
/// `discard` (the UI asks first). After the last tab the window shows the start page.
/// (`track` is no longer used; the UI still sends it.) Answers with the tabs.
pub fn close_song(app: &Arc<App>, request: &Request) -> Answer {
    let id = request.text("id").unwrap_or_default();
    let discard = request.flag("discard").unwrap_or(false);
    with_tabs(app, |tabs| {
        let in_front = app.with_song(|front| front.id() == id)?;
        if in_front {
            // The player's changes count as changes of the song.
            app.save_player(&mut lock(&app.player));
        }
        let dirty = app
            .with_song(|front| tabs.song(front, &id).map(|s| s.engine.is_dirty()))?
            .ok_or_else(|| Failure::NotFound("no such song".into()))?;
        if dirty && !discard {
            return Err(Failure::Unsaved);
        }
        if in_front {
            app.leave_song();
        }
        let closed = app.with_song(|front| tabs.close(front, &id, super::placeholder))?;
        if let Some(closed) = closed {
            closed.song.discard();
            if closed.switched {
                app.enter_song();
            }
        }
        tabs_json(app, tabs)
    })
}

/// Moves the tab `id` to position `to`. Answers with the tabs.
pub fn move_song(app: &Arc<App>, request: &Request) -> Answer {
    let id = request.text("id").unwrap_or_default();
    let to = request.number("to").unwrap_or(0.0) as usize;
    with_tabs(app, |tabs| {
        if !app.with_song(|front| tabs.move_to(front, &id, to))? {
            return Err(Failure::NotFound("no such song".into()));
        }
        tabs_json(app, tabs)
    })
}

/// Brings the tab of the file at `path` to the front, if one is open.
fn switch_to_file(app: &Arc<App>, tabs: &mut Tabs, path: &Path) -> Result<bool, Failure> {
    let Some(id) = app.with_song(|front| tabs.find_file(front, path))? else {
        return Ok(false);
    };
    if app.with_song(|front| front.id() != id)? {
        app.leave_song();
        app.with_song(|front| tabs.switch(front, &id))?;
        app.enter_song();
    }
    Ok(true)
}

/// Puts a song just read in a new tab in front; what it says about its mixer and plugins
/// (or, for a Guitar Pro file, what was saved for it before the native format) goes into
/// the player.
fn add_opened(
    app: &Arc<App>,
    tabs: &mut Tabs,
    mut song: Workspace,
    key: Option<player::SongKey>,
) -> Result<(), Failure> {
    app.leave_song();
    {
        let mut player = lock(&app.player);
        song.open_in_player(&mut player, app.settings.get().map(PathBuf::as_path), key);
        app.set_in_player(song.id());
    }
    if let Some(old) = app.with_song(|front| tabs.add(front, song))? {
        old.discard();
    }
    let number = app.latest_open.fetch_add(1, Ordering::SeqCst) + 1;
    app.prepare_playback(number);
    Ok(())
}

/// Opens the song at `path` in a new tab and brings it to the front (a song that is open
/// already just comes to the front); stops playback and adds it to the recent files. An
/// unchanged new song or demo gives up its tab. Answers `{"name"}`: the file name, for the
/// window title when the song has no title.
pub fn open_path(app: &Arc<App>, path: &Path) -> Answer {
    let name = file_name(path);
    let internal = |e: Failure| Failure::Open(unreadable(&name, format!("{e:?}")));
    drop(app.front());
    let mut tabs = lock(&app.tabs);
    let tabs = tabs
        .as_mut()
        .ok_or_else(|| Failure::Open(unreadable(&name, "no song yet")))?;
    if !switch_to_file(app, tabs, path).map_err(internal)? {
        let (song, key) = read_song(path, app.session.get()).map_err(Failure::Open)?;
        add_opened(app, tabs, song, key).map_err(internal)?;
    }
    app.remember(path);
    Ok(Reply::Value(serde_json::json!({ "name": name })))
}

/// `open_path` with the argument `path`.
pub fn open_path_command(app: &Arc<App>, request: &Request) -> Answer {
    let path = PathBuf::from(request.text("path").unwrap_or_default());
    open_path(app, &path)
}

/// Opens a song from its bytes (the body; `name`: its file name), for a host whose UI has no
/// paths (a browser). The file is kept in the session folder, so a restart and the recent
/// files can open it again. The same file again brings its tab to the front.
pub fn open_bytes(app: &Arc<App>, request: &Request) -> Answer {
    let name = request.text("name").unwrap_or_default();
    let body = request.body();
    let file = Path::new(&name)
        .file_name()
        .map_or_else(|| "song".into(), |n| n.to_owned());
    let uploads = app.session.get().map(|dir| dir.path().join("uploads"));
    let path = uploads
        .as_ref()
        .map_or_else(|| PathBuf::from(&file), |dir| dir.join(&file));
    drop(app.front());
    let mut tabs = lock(&app.tabs);
    let tabs = tabs
        .as_mut()
        .ok_or_else(|| Failure::Internal("no song yet".into()))?;
    let is_open = |tabs: &Tabs, path: &Path| app.with_song(|front| tabs.find_file(front, path));
    // The same file again: its tab comes to the front, unless it is a different file under
    // the same name.
    if is_open(tabs, &path)?.is_some() && std::fs::read(&path).is_ok_and(|on_disk| on_disk == body)
    {
        switch_to_file(app, tabs, &path)?;
        return Ok(Reply::Empty);
    }
    let path = match &uploads {
        Some(dir) => {
            let _ = std::fs::create_dir_all(dir);
            // A different file under the name of an open one gets a name of its own.
            let mut path = path.clone();
            let mut n = 1;
            while is_open(tabs, &path)?.is_some() {
                n += 1;
                let stem = Path::new(&file)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy();
                let ext = Path::new(&file).extension().map(|e| e.to_string_lossy());
                path = dir.join(match ext {
                    Some(ext) => format!("{stem} ({n}).{ext}"),
                    None => format!("{stem} ({n})"),
                });
            }
            if std::fs::write(&path, body).is_err() {
                PathBuf::from(&file)
            } else {
                path
            }
        }
        None => path,
    };
    let song = Workspace::open(body, &path, app.session.get())
        .map_err(|e| Failure::Open(open_error(&name, &e)))?;
    let key = player::SongKey {
        path: format!("upload:{name}"),
        hash: player::hash_bytes(body),
    };
    add_opened(app, tabs, song, Some(key))?;
    // Only an upload kept in the session folder can be opened again from the list.
    if uploads.is_some() {
        app.remember(&path);
    }
    Ok(Reply::Empty)
}

/// The name to suggest for a song that has no file yet: its title, else the name of the file
/// it was imported from, else "song".
fn suggested_name(song: &Workspace) -> String {
    let title = song.engine.document().score().meta.title.clone();
    if !title.trim().is_empty() {
        return title.trim().to_string();
    }
    Path::new(&song.name())
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "song".into())
}

/// Whether both paths lead to one file, also through a linked folder or in another spelling.
fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Saves the song: to its file, else (or with `asNew`, or a `name`) where the host says
/// (the save dialog). A Guitar Pro song is saved as a Taktloft file; the original is never
/// written to. Answers `{"status": "saved" | "cancelled" | "exists", "name", "path"}`.
///
/// `exists`: the file belongs to another song, and nobody has asked the user yet (the name got
/// its extension after the save dialog, or there was no dialog); nothing is saved. The same
/// request with `replace` then replaces it (#881).
pub fn save(app: &Arc<App>, request: &Request) -> Answer {
    // The plugins' state is part of the file. (The song first: `App::start` loads it with the
    // player held.)
    drop(app.front());
    app.save_player(&mut lock(&app.player));
    let chosen = request.text("name");
    let as_new = request.flag("asNew").unwrap_or(false) || chosen.is_some();
    let (file, suggested, id) = app.with_song(|song| {
        let file = song.file().map(Path::to_path_buf);
        (file, suggested_name(song), song.id().to_string())
    })?;
    let answered = Asked::answered(&app.save_asked, request, &id);
    let mut asked = answered.is_some();
    let target = match (&file, as_new) {
        _ if answered.is_some() => answered.map(|asked| asked.path),
        (Some(path), false) => Some(path.clone()),
        _ => {
            let ask = SaveAsk {
                kind: SaveKind::Song,
                suggested: &suggested,
                chosen: chosen.as_deref(),
                extension: super::NATIVE_EXTENSION,
                label: "Taktloft",
                folder: file.as_deref().and_then(Path::parent),
            };
            match app.host.save_path(&ask)? {
                Some(path) => {
                    asked = app.has_asked(SaveKind::Song, &path, &crate::native_path(&path));
                    Some(path)
                }
                None => {
                    return Ok(Reply::Value(serde_json::json!({
                        "status": "cancelled", "name": "", "path": "",
                    })));
                }
            }
        }
    };
    if let Some(path) = target.as_deref().map(crate::native_path)
        && !asked
        && path.exists()
        && !file.is_some_and(|own| same_file(&own, &path))
        // Another program's file is refused below, whatever the user says.
        && crate::sniff_native(&path)
    {
        let answer = serde_json::json!({
            "status": "exists",
            "name": file_name(&path),
            "path": path.display().to_string(),
        });
        *lock(&app.save_asked) = Some(Asked {
            song: id,
            path,
            files: Vec::new(),
        });
        return Ok(Reply::Value(answer));
    }
    // The autosave thread writes the file; this thread waits for it without holding the song.
    let handle = app
        .with_song(|song| song.begin_save(target.as_deref()))?
        .map_err(|e| Failure::Save(e.to_string()))?;
    let (info, revision) = handle.wait().map_err(|e| Failure::Save(e.to_string()))?;
    app.with_song(|song| {
        song.finish_save(&info, revision);
        // Under another name the song keeps its view; losing that is not worth an error.
        let _ = song.keep_data(app.song_data.get());
    })?;
    app.remember(&info.path);
    Ok(Reply::Value(serde_json::json!({
        "status": "saved",
        "name": file_name(&info.path),
        "path": info.path.display().to_string(),
    })))
}

/// The open song as JSON: `{"id","name","file","imported","dirty"}`.
pub fn song_info(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(app.with_song(|song| song.info_json())?))
}

/// The view the last session kept, as JSON (`null` if none).
pub fn view_state(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(app.with_song(|song| {
        song.view_state()
            .map_or("null".to_string(), |v| v.to_string())
    })?))
}

/// The song, its view in the last session and what is remembered about it
/// ([`crate::SongData`]) in one: `{"song": …, "view": {…}|null, "data": {…}}`.
pub fn session_state(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(app.with_song(|song| {
        let view = song
            .view_state()
            .map_or("null".to_string(), |v| v.to_string());
        let data = Value::Object(song.data(app.song_data.get()).clone());
        format!(
            r#"{{"song":{},"view":{view},"data":{data}}}"#,
            song.info_json()
        )
    })?))
}

/// What the UI remembers of the song's view (`view`: opaque JSON), for the next start.
pub fn set_view_state(app: &Arc<App>, request: &Request) -> Answer {
    let view: Value = serde_json::from_str(&request.json_text("view"))
        .map_err(|e| Failure::Invalid(e.to_string()))?;
    app.with_song(|song| song.set_view(view))?;
    Ok(Reply::Empty)
}

/// What is remembered about the song for the person using it, by key: `{"view": …}`.
pub fn song_data(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::Value(app.with_song(|song| {
        Value::Object(song.data(app.song_data.get()).clone())
    })?))
}

/// Remembers `value` (JSON; null forgets it) about the song under `key`. The song doesn't
/// change by it.
pub fn set_song_data(app: &Arc<App>, request: &Request) -> Answer {
    let key = request.text("key").unwrap_or_default();
    if key.is_empty() {
        return Err(Failure::Invalid("no key".into()));
    }
    let value: Value = serde_json::from_str(&request.json_text("value"))
        .map_err(|e| Failure::Invalid(e.to_string()))?;
    app.with_song(|song| song.set_data(app.song_data.get(), &key, value))?
        .map_err(|e| Failure::Internal(e.to_string()))?;
    Ok(Reply::Empty)
}

/// The recent files, the last opened first: `[{"path","name","folder","opened","exists"}]`.
pub fn recent_files(app: &Arc<App>, _: &Request) -> Answer {
    Ok(Reply::JsonText(app.recent.get().map_or_else(
        || "[]".to_string(),
        crate::RecentFiles::json,
    )))
}

/// Takes `path` out of the recent files. Answers with the list.
pub fn forget_recent(app: &Arc<App>, request: &Request) -> Answer {
    if let Some(recent) = app.recent.get() {
        let _ = recent.forget(Path::new(&request.text("path").unwrap_or_default()));
    }
    recent_files(app, request)
}
