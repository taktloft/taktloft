// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rule: a counted file is at most its limit; a file over its limit is in the baseline with
//! exactly its size as cap, so it may shrink but never grow, and the cap follows it down.

use crate::config::Config;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
pub enum Problem {
    /// Over its limit and not in the baseline (a new file, or one that crossed the limit).
    OverLimit { path: String, size: u64, limit: u64 },
    /// In the baseline, but grew past its cap.
    OverCap {
        path: String,
        size: u64,
        cap: u64,
        limit: u64,
    },
    /// In the baseline and shrunk, but the cap wasn't lowered.
    CapTooHigh { path: String, size: u64, cap: u64 },
    /// In the baseline but no longer over its limit (or no longer counted).
    NoLongerOver {
        path: String,
        size: u64,
        limit: Option<u64>,
    },
    /// In the baseline but not a file any more.
    Missing { path: String },
}

/// About how many tokens a text of `bytes` bytes is (the rule of thumb of four bytes a token).
pub fn tokens(bytes: u64) -> u64 {
    bytes.div_ceil(4)
}

/// `files` maps every existing file to its size in bytes.
pub fn check(config: &Config, files: &BTreeMap<String, u64>) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (path, &size) in files {
        let cap = config.baseline.get(path).copied();
        match (config.limit_of(path), cap) {
            (Some(limit), None) if size > limit => problems.push(Problem::OverLimit {
                path: path.clone(),
                size,
                limit,
            }),
            (Some(limit), Some(cap)) if size > limit => {
                if size > cap {
                    problems.push(Problem::OverCap {
                        path: path.clone(),
                        size,
                        cap,
                        limit,
                    });
                } else if size < cap {
                    problems.push(Problem::CapTooHigh {
                        path: path.clone(),
                        size,
                        cap,
                    });
                }
            }
            (limit, Some(_)) => problems.push(Problem::NoLongerOver {
                path: path.clone(),
                size,
                limit,
            }),
            _ => {}
        }
    }
    for path in config.baseline.keys() {
        if !files.contains_key(path) {
            problems.push(Problem::Missing { path: path.clone() });
        }
    }
    problems
}

const SPLIT: &str =
    "Split the file along a topic into smaller files; don't raise the limit or the cap.";

/// `n` with a comma between thousands: 114093 -> "114,093".
fn num(n: u64) -> String {
    let digits = n.to_string().into_bytes();
    let groups: Vec<&str> = digits
        .rchunks(3)
        .rev()
        .map(|g| std::str::from_utf8(g).unwrap_or_default())
        .collect();
    groups.join(",")
}

fn sized(size: u64) -> String {
    format!("{} bytes (about {} tokens)", num(size), num(tokens(size)))
}

pub fn describe(problem: &Problem) -> String {
    match problem {
        Problem::OverLimit { path, size, limit } => format!(
            "{path}: {} is over its limit of {} bytes. {SPLIT}",
            sized(*size),
            num(*limit)
        ),
        Problem::OverCap {
            path,
            size,
            cap,
            limit,
        } => format!(
            "{path}: {} grew past its baseline cap of {} bytes (the limit is {}). {SPLIT}",
            sized(*size),
            num(*cap),
            num(*limit)
        ),
        Problem::CapTooHigh { path, size, cap } => format!(
            "{path}: {} shrank below its baseline cap of {} bytes. Lower the cap so the gain \
             can't be given back: cargo run -q -p sizecheck -- --update-baseline",
            sized(*size),
            num(*cap)
        ),
        Problem::NoLongerOver { path, size, limit } => format!(
            "{path}: {} is {}, so it doesn't need a baseline entry. Remove it: \
             cargo run -q -p sizecheck -- --update-baseline",
            sized(*size),
            match limit {
                Some(limit) => format!("within its limit of {} bytes", num(*limit)),
                None => "not counted any more".to_string(),
            }
        ),
        Problem::Missing { path } => format!(
            "{path}: baseline entry for a file that doesn't exist. Remove it: \
             cargo run -q -p sizecheck -- --update-baseline"
        ),
    }
}

/// The baseline after `--update-baseline`: caps lowered to the file's size, entries removed
/// that are stale. It never raises a cap and never adds a file.
pub fn updated_baseline(config: &Config, files: &BTreeMap<String, u64>) -> BTreeMap<String, u64> {
    let mut out = BTreeMap::new();
    for (path, &cap) in &config.baseline {
        let still_over = match (files.get(path), config.limit_of(path)) {
            (Some(&size), Some(limit)) if size > limit => Some(size),
            _ => None,
        };
        if let Some(size) = still_over {
            out.insert(path.clone(), cap.min(size));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(baseline: &str) -> Config {
        Config::parse(&format!(
            "[limits]\nsource = 100\n[kinds]\nsource = [\"rs\"]\n[exempt]\npaths = [\"vendor/\"]\n\
             [baseline]\n{baseline}"
        ))
        .unwrap()
    }

    fn files(list: &[(&str, u64)]) -> BTreeMap<String, u64> {
        list.iter().map(|(p, s)| (p.to_string(), *s)).collect()
    }

    #[test]
    fn small_files_and_other_kinds_pass() {
        let c = config("");
        assert!(
            check(
                &c,
                &files(&[("a.rs", 100), ("logo.png", 9999), ("vendor/x.rs", 9999)])
            )
            .is_empty()
        );
    }

    #[test]
    fn a_new_file_over_the_limit_fails() {
        let c = config("");
        assert_eq!(
            check(&c, &files(&[("a.rs", 101)])),
            [Problem::OverLimit {
                path: "a.rs".into(),
                size: 101,
                limit: 100
            }]
        );
    }

    #[test]
    fn a_baselined_file_may_neither_grow_nor_keep_a_high_cap() {
        let c = config("\"a.rs\" = 150\n");
        assert!(check(&c, &files(&[("a.rs", 150)])).is_empty());
        assert_eq!(
            check(&c, &files(&[("a.rs", 151)])),
            [Problem::OverCap {
                path: "a.rs".into(),
                size: 151,
                cap: 150,
                limit: 100
            }]
        );
        assert_eq!(
            check(&c, &files(&[("a.rs", 149)])),
            [Problem::CapTooHigh {
                path: "a.rs".into(),
                size: 149,
                cap: 150
            }]
        );
    }

    #[test]
    fn stale_entries_fail() {
        let c = config("\"a.rs\" = 150\n\"gone.rs\" = 200\n");
        let problems = check(&c, &files(&[("a.rs", 90)]));
        assert_eq!(
            problems,
            [
                Problem::NoLongerOver {
                    path: "a.rs".into(),
                    size: 90,
                    limit: Some(100)
                },
                Problem::Missing {
                    path: "gone.rs".into()
                },
            ]
        );
    }

    #[test]
    fn update_lowers_and_removes_but_never_raises_or_adds() {
        let c = config("\"a.rs\" = 150\n\"b.rs\" = 150\n\"c.rs\" = 150\n\"gone.rs\" = 150\n");
        let f = files(&[("a.rs", 120), ("b.rs", 200), ("c.rs", 50), ("new.rs", 300)]);
        let updated = updated_baseline(&c, &f);
        assert_eq!(updated.get("a.rs"), Some(&120));
        assert_eq!(updated.get("b.rs"), Some(&150));
        assert_eq!(updated.get("c.rs"), None);
        assert_eq!(updated.get("gone.rs"), None);
        assert_eq!(updated.get("new.rs"), None);
    }

    #[test]
    fn messages_say_what_to_do() {
        let m = describe(&Problem::OverCap {
            path: "a.rs".into(),
            size: 114_100,
            cap: 114_093,
            limit: 40_000,
        });
        assert!(m.contains("a.rs") && m.contains("114,100 bytes") && m.contains("28,525 tokens"));
        assert!(m.contains("Split the file") && m.contains("40,000"));
    }
}
