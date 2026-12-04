// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! `sizecheck`: file size limits with a baseline that only shrinks (#404).
//!
//! Reads `size-limits.toml` at the repository root and checks every file git knows (tracked, or
//! new and not ignored) against it. Run by `build.sh check` and `build.ps1 check`.
//!
//! ```text
//! cargo run -q -p sizecheck                    # check
//! cargo run -q -p sizecheck -- --update-baseline   # lower caps, remove stale entries
//! ```

mod check;
mod config;

use check::{Problem, check, describe, updated_baseline};
use config::Config;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const CONFIG: &str = "size-limits.toml";

fn main() -> ExitCode {
    let mut update = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--update-baseline" => update = true,
            _ => {
                eprintln!("usage: sizecheck [--update-baseline]");
                return ExitCode::from(2);
            }
        }
    }
    match run(update) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("sizecheck: {message}");
            ExitCode::from(2)
        }
    }
}

fn run(update: bool) -> Result<bool, String> {
    let root = repo_root()?;
    let text = std::fs::read_to_string(root.join(CONFIG))
        .map_err(|e| format!("can't read {CONFIG}: {e}"))?;
    let mut config = Config::parse(&text)?;
    let files = scan(&root, &config)?;

    if update {
        let updated = updated_baseline(&config, &files);
        let changes = rewrite_baseline(&text, &updated);
        if changes != text {
            std::fs::write(root.join(CONFIG), &changes)
                .map_err(|e| format!("can't write {CONFIG}: {e}"))?;
        }
        for (path, cap) in &config.baseline {
            match updated.get(path) {
                Some(new) if new < cap => println!("{path}: cap {cap} -> {new}"),
                None => println!("{path}: entry removed"),
                _ => {}
            }
        }
        config.baseline = updated;
    }

    let problems = check(&config, &files);
    if problems.is_empty() {
        let counted = files.keys().filter(|p| config.kind_of(p).is_some()).count();
        println!(
            "sizecheck: {counted} files checked, {} of them over their limit but within their baseline cap",
            config.baseline.len()
        );
        return Ok(true);
    }
    println!(
        "sizecheck: {} problem{} (limits and baseline: {CONFIG})\n",
        problems.len(),
        if problems.len() == 1 { "" } else { "s" }
    );
    for problem in &problems {
        println!("{}\n", describe(problem));
    }
    if problems
        .iter()
        .any(|p| matches!(p, Problem::OverCap { .. }))
        && update
    {
        println!("--update-baseline never raises a cap.");
    }
    Ok(false)
}

fn repo_root() -> Result<PathBuf, String> {
    let out = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|e| format!("can't run git: {e}"))?;
    if !out.status.success() {
        return Err("not inside a git repository".into());
    }
    Ok(PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
}

/// Every file git knows (tracked, or new and not ignored) that exists, with its size.
fn scan(root: &Path, config: &Config) -> Result<BTreeMap<String, u64>, String> {
    let out = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(root)
        .output()
        .map_err(|e| format!("can't run git: {e}"))?;
    if !out.status.success() {
        return Err("git ls-files failed".into());
    }
    let mut files = BTreeMap::new();
    for raw in out.stdout.split(|&b| b == 0).filter(|p| !p.is_empty()) {
        let path = String::from_utf8_lossy(raw).into_owned();
        let full = root.join(&path);
        let size = if config.kind_of(&path).is_some() {
            std::fs::read(&full).ok().map(|bytes| text_size(&bytes))
        } else {
            std::fs::metadata(&full)
                .ok()
                .filter(|m| m.is_file())
                .map(|m| m.len())
        };
        // A tracked file that was deleted in the working tree has no size: it doesn't exist.
        if let Some(size) = size {
            files.insert(path, size);
        }
    }
    Ok(files)
}

/// Bytes, but a Windows line ending counts as one (git's autocrlf must not change the size).
fn text_size(bytes: &[u8]) -> u64 {
    let crlf = bytes.windows(2).filter(|w| w == b"\r\n").count();
    (bytes.len() - crlf) as u64
}

/// `text` (the config file) with the `[baseline]` entries replaced by `updated`; everything else,
/// comments included, stays.
fn rewrite_baseline(text: &str, updated: &BTreeMap<String, u64>) -> String {
    let mut out = String::new();
    let mut in_baseline = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_baseline = trimmed.starts_with("[baseline]");
        } else if in_baseline && trimmed.starts_with('"') {
            let key = trimmed
                .trim_start_matches('"')
                .split('"')
                .next()
                .unwrap_or("");
            if let Some(cap) = updated.get(key) {
                out.push_str(&format!("\"{key}\" = {cap}\n"));
            }
            continue;
        }
        out.push_str(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crlf_counts_as_one_byte() {
        assert_eq!(text_size(b"a\r\nb\r\n"), 4);
        assert_eq!(text_size(b"a\nb\n"), 4);
    }

    #[test]
    fn rewriting_keeps_comments_and_other_sections() {
        let text =
            "[limits]\nsource = 1\n# why\n[baseline]\n# note\n\"a.rs\" = 10\n\"b.rs\" = 20\n";
        let updated = BTreeMap::from([("a.rs".to_string(), 8)]);
        assert_eq!(
            rewrite_baseline(text, &updated),
            "[limits]\nsource = 1\n# why\n[baseline]\n# note\n\"a.rs\" = 8\n"
        );
    }
}
