// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding plugins on disk.
//!
//! The Windows desktop scans one bundle per disposable process. The in-process
//! scanner is also used by the workers and by other platforms.

use std::path::{Path, PathBuf};

use crate::{Error, Format, PluginInfo, clap, vst3};

fn env_paths(name: &str) -> Vec<PathBuf> {
    std::env::var_os(name)
        .map(|v| std::env::split_paths(&v).collect())
        .unwrap_or_default()
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// The standard plugin folders of this platform (CLAP spec "entry.h"; Steinberg's "Plug-in
/// Locations"), plus `CLAP_PATH` for CLAP.
pub fn default_paths(format: Format) -> Vec<PathBuf> {
    // An explicit catalog for reproducible plugin tests, without loading every
    // third-party binary installed on the developer's machine.
    if std::env::var_os("TAKTLOFT_PLUGIN_PATH_ONLY").is_some() {
        return env_paths("TAKTLOFT_PLUGIN_PATH_ONLY");
    }
    let mut paths = Vec::new();
    if format == Format::Clap {
        paths.extend(env_paths("CLAP_PATH"));
    }
    let dir = match format {
        Format::Clap => "CLAP",
        Format::Vst3 => "VST3",
    };
    if cfg!(windows) {
        if let Some(common) = std::env::var_os("COMMONPROGRAMFILES") {
            paths.push(PathBuf::from(common).join(dir));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            paths.push(
                PathBuf::from(local)
                    .join("Programs")
                    .join("Common")
                    .join(dir),
            );
        }
    } else if cfg!(target_os = "macos") {
        paths.push(PathBuf::from("/Library/Audio/Plug-Ins").join(dir));
        if let Some(home) = home() {
            paths.push(home.join("Library/Audio/Plug-Ins").join(dir));
        }
    } else {
        let lower = dir.to_lowercase();
        if let Some(home) = home() {
            paths.push(home.join(format!(".{lower}")));
        }
        paths.push(PathBuf::from("/usr/lib").join(&lower));
        paths.push(PathBuf::from("/usr/local/lib").join(&lower));
    }
    paths
}

fn extension(format: Format) -> &'static str {
    match format {
        Format::Clap => "clap",
        Format::Vst3 => "vst3",
    }
}

/// Plugin files (`.clap`) or bundles (`.vst3`) in and below `paths` (depth ≤ 6; hidden
/// folders and files are skipped).
pub fn find_bundles(paths: &[PathBuf], format: Format) -> Vec<PathBuf> {
    fn walk(dir: &Path, ext: &str, depth: u32, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            // Hidden folders hold no plugins to scan (a download being put together in
            // Taktloft's own plugin folder is one).
            if path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
            {
                continue;
            }
            let matches = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(ext));
            if matches {
                out.push(path);
            } else if path.is_dir() && depth < 6 {
                walk(&path, ext, depth + 1, out);
            }
        }
    }
    let mut found = Vec::new();
    for path in paths {
        let is_bundle = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension(format)));
        if is_bundle {
            found.push(path.clone());
        } else {
            walk(path, extension(format), 0, &mut found);
        }
    }
    found.dedup();
    found
}

/// Scans the default folders plus `extra` (folders or plugin files) for both formats.
/// Returns the plugins found and the files that failed to load. Scans on several threads, and
/// [`crate::Plugin::load`], take turns bundle by bundle.
pub fn scan(extra: &[PathBuf]) -> (Vec<PluginInfo>, Vec<(PathBuf, Error)>) {
    let mut plugins = Vec::new();
    let mut failures = Vec::new();
    for format in [Format::Clap, Format::Vst3] {
        let mut paths = default_paths(format);
        if std::env::var_os("TAKTLOFT_PLUGIN_PATH_ONLY").is_none() {
            paths.extend_from_slice(extra);
        }
        for bundle in find_bundles(&paths, format) {
            #[cfg(windows)]
            if crate::isolated::enabled() {
                match crate::isolated::scan(&bundle, format) {
                    Ok(list) => plugins.extend(list),
                    Err(e) => failures.push((bundle, e)),
                }
                continue;
            }
            // One bundle per turn, so that loading a plugin doesn't wait for the whole scan.
            let _turn = crate::loading();
            let result = match format {
                Format::Clap => clap::scan(&bundle),
                Format::Vst3 => vst3::scan(&bundle),
            };
            match result {
                Ok(list) => plugins.extend(list),
                Err(e) => failures.push((bundle, e)),
            }
        }
    }
    (plugins, failures)
}
