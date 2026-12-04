// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! No WebGL2 in the page (#423): on Linux, Taktloft starts again with software rendering.

#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

use tauri::{AppHandle, State};

use crate::AppState;

/// Tells Mesa which driver to load: `llvmpipe` draws without the graphics card. On the VM it
/// gives WebGL2 with 3D on and off; `LIBGL_ALWAYS_SOFTWARE=1` only with 3D on, and the two
/// together give none (knowledge/tauri-webview.md, 2026-12-04).
#[cfg(target_os = "linux")]
const DRIVER: (&str, &str) = ("MESA_LOADER_DRIVER_OVERRIDE", "llvmpipe");
/// Software rendering the user chose: Taktloft leaves it as it is.
#[cfg(target_os = "linux")]
const CHOSEN: [&str; 2] = [DRIVER.0, "LIBGL_ALWAYS_SOFTWARE"];
/// Set for a Taktloft started again by `software_rendering`: the process id it waits for.
#[cfg(target_os = "linux")]
const WAIT_FOR_PID: &str = "TAKTLOFT_WAIT_FOR_PID";

/// The page has no WebGL2 (#423), mostly a broken graphics driver (a VM with 3D switched on).
/// On Linux Mesa can draw without the graphics card: Taktloft starts again, once, with
/// `MESA_LOADER_DRIVER_OVERRIDE=llvmpipe` and the same arguments, and this one ends like `quit` (the
/// session brings the songs back). False if that can't help: the UI then says why the score
/// stays empty.
#[tauri::command(async)]
pub fn software_rendering(app: AppHandle, state: State<'_, AppState>) -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Some(chosen) = CHOSEN.iter().find(|v| std::env::var_os(v).is_some()) {
            eprintln!("no WebGL2, even with software rendering ({chosen})");
            return false;
        }
        // In an AppImage the program lives in a mount that goes away with this process.
        let program = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .or_else(|| std::env::current_exe().ok());
        let Some(program) = program else {
            return false;
        };
        let started = std::process::Command::new(&program)
            .args(std::env::args_os().skip(1))
            .env(DRIVER.0, DRIVER.1)
            .env(WAIT_FOR_PID, std::process::id().to_string())
            .spawn();
        if let Err(error) = started {
            eprintln!("no WebGL2; starting again with software rendering failed: {error}");
            return false;
        }
        eprintln!("no WebGL2 from the graphics driver: starting again with software rendering");
        crate::quit(app, state);
        true
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, state);
        false
    }
}

/// A Taktloft started again by `software_rendering` waits until the one before has ended,
/// which holds the single-instance lock until then (at most a few seconds).
#[cfg(target_os = "linux")]
pub fn wait_for_previous_instance() {
    let Some(pid) = std::env::var_os(WAIT_FOR_PID) else {
        return;
    };
    let alive = Path::new("/proc").join(pid);
    let deadline = Instant::now() + Duration::from_secs(10);
    while alive.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    eprintln!(
        "drawing with software rendering ({}={})",
        DRIVER.0, DRIVER.1
    );
}
