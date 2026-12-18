// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `lintcheck`: clippy on the workspace, with a baseline for the stricter lints of #633.
//!
//! Runs `cargo clippy --workspace --all-targets` once. Every warning fails the check (as
//! `-D warnings` did), except the lints in [`COUNTED`]: those are counted per file and lint
//! and compared with `lint-baseline.json`, which holds the uses that were there before the
//! lints. A count may never grow; when one shrinks, lower it. Tests (`clippy.toml`), `tests/`,
//! `benches/`, `examples/`, build scripts and `tools/` may panic and aren't counted. Run by the
//! `clippy` step of `build.sh` and `build.ps1`.
//!
//! ```text
//! cargo run -q -p lintcheck                        # check
//! cargo run -q -p lintcheck -- --update-baseline   # lower counts, remove entries at zero
//! ```
//!
//! The baseline describes the code clippy sees on Linux, where CI runs it on every pull
//! request. Code for other systems differs (`cfg`), so there the counts are only reported.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use serde_json::Value;

const BASELINE: &str = "lint-baseline.json";
/// The lints with a baseline (without `clippy::`).
const COUNTED: [&str; 5] = [
    "unwrap_used",
    "expect_used",
    "indexing_slicing",
    "dbg_macro",
    "todo",
];
/// The system whose code the baseline counts.
const BASELINE_OS: &str = "linux";

/// Uses per file, then per lint.
type Counts = BTreeMap<String, BTreeMap<String, u64>>;

fn main() -> ExitCode {
    let mut update = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--update-baseline" => update = true,
            _ => {
                eprintln!("usage: lintcheck [--update-baseline]");
                return ExitCode::from(2);
            }
        }
    }
    match run(update) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("lintcheck: {message}");
            ExitCode::from(2)
        }
    }
}

/// Whether a file may panic: the lints don't count there.
fn exempt(path: &str) -> bool {
    path.starts_with("tools/")
        || path
            .split('/')
            .any(|c| matches!(c, "tests" | "benches" | "examples"))
        || path.ends_with("/build.rs")
}

#[derive(Default)]
struct Clippy {
    counts: Counts,
    /// The rendered messages of each counted file and lint, to show when a count grew.
    rendered: BTreeMap<(String, String), Vec<String>>,
    /// Every other warning or error: each fails the check.
    others: Vec<String>,
}

impl Clippy {
    fn add(&mut self, seen: &mut BTreeSet<String>, message: &Value) {
        let level = message["level"].as_str().unwrap_or_default();
        if level != "warning" && !level.starts_with("error") {
            return;
        }
        let rendered = message["rendered"].as_str().unwrap_or_default().to_owned();
        let code = message["code"]["code"].as_str().unwrap_or_default();
        let span = message["spans"].as_array().and_then(|spans| {
            spans
                .iter()
                .find(|s| s["is_primary"].as_bool() == Some(true))
        });
        // A lib's code is checked twice with --all-targets (the lib and its test build).
        let key = match span {
            Some(s) => format!(
                "{code} {} {} {}",
                s["file_name"], s["line_start"], s["column_start"]
            ),
            None => rendered.clone(),
        };
        if !seen.insert(key) {
            return;
        }
        let lint = code
            .strip_prefix("clippy::")
            .filter(|l| COUNTED.contains(l));
        let file = span
            .and_then(|s| s["file_name"].as_str())
            .map(|f| f.replace('\\', "/"));
        match (lint, file) {
            (Some(_), Some(file)) if exempt(&file) => {}
            (Some(lint), Some(file)) => {
                *self
                    .counts
                    .entry(file.clone())
                    .or_default()
                    .entry(lint.to_owned())
                    .or_default() += 1;
                self.rendered
                    .entry((file, lint.to_owned()))
                    .or_default()
                    .push(rendered);
            }
            _ => self.others.push(rendered),
        }
    }
}

fn clippy(root: &Path) -> Result<(Clippy, bool), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    // At most warnings, also where CI sets RUSTFLAGS=-D warnings: an error would stop the
    // crate's check (and its dependents'). This tool decides what fails.
    let mut child = Command::new(cargo)
        .args([
            "clippy",
            "--workspace",
            "--all-targets",
            "--message-format=json",
        ])
        .args(["--", "--cap-lints", "warn"])
        .current_dir(root)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("can't run cargo clippy: {e}"))?;
    let stdout = child.stdout.take().ok_or("no output from cargo clippy")?;
    let mut result = Clippy::default();
    let mut seen = BTreeSet::new();
    for line in BufReader::new(stdout).lines() {
        let line = line.map_err(|e| format!("reading cargo clippy: {e}"))?;
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if value["reason"] == "compiler-message" {
            result.add(&mut seen, &value["message"]);
        }
    }
    let status = child.wait().map_err(|e| format!("cargo clippy: {e}"))?;
    Ok((result, status.success()))
}

/// The files and lints over the baseline, and those under it: (file, lint, count, allowed).
type Diff = Vec<(String, String, u64, u64)>;

fn compare(counts: &Counts, baseline: &Counts) -> (Diff, Diff) {
    let allowed =
        |c: &Counts, f: &str, l: &str| c.get(f).and_then(|m| m.get(l)).copied().unwrap_or(0);
    let mut over = Diff::new();
    let mut under = Diff::new();
    for (file, lints) in counts {
        for (lint, &n) in lints {
            let cap = allowed(baseline, file, lint);
            if n > cap {
                over.push((file.clone(), lint.clone(), n, cap));
            }
        }
    }
    for (file, lints) in baseline {
        for (lint, &cap) in lints {
            let n = allowed(counts, file, lint);
            if n < cap {
                under.push((file.clone(), lint.clone(), n, cap));
            }
        }
    }
    (over, under)
}

fn run(update: bool) -> Result<bool, String> {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join(BASELINE))
        .map_err(|e| format!("can't read {BASELINE}: {e}"))?;
    let mut baseline: Counts =
        serde_json::from_str(&text).map_err(|e| format!("{BASELINE}: {e}"))?;
    let (clippy, success) = clippy(&root)?;

    for message in &clippy.others {
        print!("{message}");
    }
    let mut ok = clippy.others.is_empty() && success;
    if !success && clippy.others.is_empty() {
        println!(
            "cargo clippy failed; until it builds, counts below the baseline are not reported"
        );
    }

    let (over, under) = compare(&clippy.counts, &baseline);
    let here = std::env::consts::OS == BASELINE_OS;
    for (file, lint, n, cap) in &over {
        if here {
            for message in &clippy.rendered[&(file.clone(), lint.clone())] {
                print!("{message}");
            }
        }
        println!("{file}: {n} × clippy::{lint}, the baseline allows {cap}");
    }
    if !over.is_empty() && here {
        ok = false;
        println!(
            "\nAvoid the new ones: return an error, or where a panic is right say why with \
             #[expect(clippy::{}, reason = \"...\")]. {BASELINE} may only shrink (#633).",
            over[0].1
        );
    } else if !over.is_empty() {
        println!("(only reported: {BASELINE} counts the code clippy sees on {BASELINE_OS})");
    }

    // After a failed build the counts are incomplete: lowering the baseline then would be wrong.
    if here && success && !under.is_empty() {
        if update {
            for (file, lint, n, _) in &under {
                let lints = baseline.entry(file.clone()).or_default();
                if *n == 0 {
                    lints.remove(lint);
                } else {
                    lints.insert(lint.clone(), *n);
                }
            }
            baseline.retain(|_, lints| !lints.is_empty());
            let json = serde_json::to_string_pretty(&baseline).map_err(|e| e.to_string())?;
            std::fs::write(root.join(BASELINE), json + "\n")
                .map_err(|e| format!("can't write {BASELINE}: {e}"))?;
            println!("{BASELINE}: lowered {} count(s)", under.len());
        } else {
            for (file, lint, n, cap) in &under {
                println!("{file}: {n} × clippy::{lint}, the baseline still allows {cap}");
            }
            println!(
                "\nFewer than the baseline allows: lower it with \
                 `cargo run -q -p lintcheck -- --update-baseline` and commit {BASELINE}."
            );
            ok = false;
        }
    }

    if ok {
        let total: u64 = clippy.counts.values().flat_map(|l| l.values()).sum();
        println!(
            "lintcheck: no warnings; {total} uses of the baselined lints in {} files, within {BASELINE}",
            clippy.counts.len()
        );
    }
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(entries: &[(&str, &str, u64)]) -> Counts {
        let mut c = Counts::new();
        for (f, l, n) in entries {
            c.entry((*f).to_owned())
                .or_default()
                .insert((*l).to_owned(), *n);
        }
        c
    }

    #[test]
    fn counts_may_only_shrink() {
        let baseline = counts(&[("a.rs", "unwrap_used", 2), ("b.rs", "todo", 1)]);
        let now = counts(&[("a.rs", "unwrap_used", 3), ("c.rs", "dbg_macro", 1)]);
        let (over, under) = compare(&now, &baseline);
        assert_eq!(
            over,
            vec![
                ("a.rs".into(), "unwrap_used".into(), 3, 2),
                ("c.rs".into(), "dbg_macro".into(), 1, 0)
            ]
        );
        assert_eq!(under, vec![("b.rs".into(), "todo".into(), 0, 1)]);
    }

    #[test]
    fn tools_tests_and_build_scripts_may_panic() {
        assert!(exempt("tools/gpstat/src/main.rs"));
        assert!(exempt("crates/io-gp/tests/corpus.rs"));
        assert!(exempt("crates/layout/build.rs"));
        assert!(!exempt("crates/io-gp/src/gp5.rs"));
        assert!(!exempt("apps/desktop/src/main.rs"));
    }

    #[test]
    fn a_message_counts_once_and_others_fail() {
        let unwrap = serde_json::json!({
            "level": "warning", "rendered": "warning: used `unwrap()`\n",
            "code": { "code": "clippy::unwrap_used" },
            "spans": [{ "is_primary": true, "file_name": "crates/a/src/lib.rs", "line_start": 3, "column_start": 5 }]
        });
        let other = serde_json::json!({
            "level": "warning", "rendered": "warning: unused\n", "code": { "code": "unused_variables" },
            "spans": [{ "is_primary": true, "file_name": "crates/a/src/lib.rs", "line_start": 4, "column_start": 5 }]
        });
        let mut clippy = Clippy::default();
        let mut seen = BTreeSet::new();
        clippy.add(&mut seen, &unwrap);
        clippy.add(&mut seen, &unwrap);
        clippy.add(&mut seen, &other);
        assert_eq!(
            clippy.counts,
            counts(&[("crates/a/src/lib.rs", "unwrap_used", 1)])
        );
        assert_eq!(clippy.others, vec!["warning: unused\n".to_owned()]);
    }
}
