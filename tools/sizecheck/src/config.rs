// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads `size-limits.toml`: a small subset of TOML, one `key = value` per line, arrays on one
//! line (so the Claude Code hook in `.claude/hooks/size-limit.sh` can read it with `grep`).

use std::collections::BTreeMap;

#[derive(Debug, Default, PartialEq)]
pub struct Config {
    /// Limit in bytes per kind of file.
    pub limits: BTreeMap<String, u64>,
    /// Per kind: extensions (`rs`) and path prefixes (`ui/messages/`). A prefix beats an extension.
    pub kinds: Vec<(String, Vec<String>)>,
    /// Paths that don't count: a prefix (ends with `/`) or one file.
    pub exempt: Vec<String>,
    /// Files over their limit today, each with its cap in bytes.
    pub baseline: BTreeMap<String, u64>,
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        let mut config = Config::default();
        let mut section = String::new();
        for (n, raw) in text.lines().enumerate() {
            let at = |msg: String| format!("size-limits.toml line {}: {msg}", n + 1);
            let line = strip_comment(raw).trim().to_string();
            if line.is_empty() {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name.trim().to_string();
                if !["limits", "kinds", "exempt", "baseline"].contains(&section.as_str()) {
                    return Err(at(format!("unknown section [{section}]")));
                }
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| at("expected `key = value`".into()))?;
            let key = unquote(key.trim()).map_err(&at)?;
            let value = value.trim();
            match section.as_str() {
                "limits" => {
                    config.limits.insert(key, parse_int(value).map_err(&at)?);
                }
                "kinds" => config.kinds.push((key, parse_array(value).map_err(&at)?)),
                "exempt" if key == "paths" => config.exempt = parse_array(value).map_err(&at)?,
                "exempt" => return Err(at("[exempt] only has `paths = [...]`".into())),
                "baseline" => {
                    config.baseline.insert(key, parse_int(value).map_err(&at)?);
                }
                _ => return Err(at("a key before any [section]".into())),
            }
        }
        for (kind, _) in &config.kinds {
            if !config.limits.contains_key(kind) {
                return Err(format!(
                    "size-limits.toml: kind `{kind}` has no [limits] entry"
                ));
            }
        }
        Ok(config)
    }

    /// The kind of file `path` counts as, or `None` when no limit applies to it.
    pub fn kind_of(&self, path: &str) -> Option<&str> {
        if self.is_exempt(path) {
            return None;
        }
        let by_prefix = self.kinds.iter().find(|(_, pats)| {
            pats.iter()
                .any(|p| p.ends_with('/') && path.starts_with(p.as_str()))
        });
        let by_extension = || {
            let ext = path.rsplit_once('.')?.1;
            self.kinds
                .iter()
                .find(|(_, pats)| pats.iter().any(|p| !p.ends_with('/') && p == ext))
        };
        by_prefix
            .or_else(by_extension)
            .map(|(kind, _)| kind.as_str())
    }

    pub fn is_exempt(&self, path: &str) -> bool {
        self.exempt
            .iter()
            .any(|e| path == e || (e.ends_with('/') && path.starts_with(e.as_str())))
    }

    /// The limit in bytes of a counted file.
    pub fn limit_of(&self, path: &str) -> Option<u64> {
        self.kind_of(path).map(|k| self.limits[k])
    }
}

/// The line without its `#` comment (a `#` inside quotes stays).
fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

fn unquote(s: &str) -> Result<String, String> {
    match s.strip_prefix('"') {
        Some(rest) => rest
            .strip_suffix('"')
            .map(str::to_string)
            .ok_or_else(|| format!("unterminated string {s}")),
        None => Ok(s.to_string()),
    }
}

fn parse_int(s: &str) -> Result<u64, String> {
    s.replace('_', "")
        .parse()
        .map_err(|_| format!("expected a whole number of bytes, found `{s}`"))
}

fn parse_array(s: &str) -> Result<Vec<String>, String> {
    let inner = s
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| format!("expected `[\"a\", \"b\"]` on one line, found `{s}`"))?;
    inner
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(unquote)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
# comment
[limits]
source = 40_000
markdown = 25000 # trailing comment

[kinds]
source = ["rs", "ts"]
markdown = ["md"]

[exempt]
paths = ["vendor/", "LICENSE.md"]

[baseline]
"src/big.rs" = 50000
"#;

    #[test]
    fn parses_every_section() {
        let c = Config::parse(SAMPLE).unwrap();
        assert_eq!(c.limits["source"], 40_000);
        assert_eq!(c.limits["markdown"], 25_000);
        assert_eq!(c.exempt, ["vendor/", "LICENSE.md"]);
        assert_eq!(c.baseline["src/big.rs"], 50_000);
    }

    #[test]
    fn classifies_files() {
        let c = Config::parse(SAMPLE).unwrap();
        assert_eq!(c.kind_of("a/b.rs"), Some("source"));
        assert_eq!(c.kind_of("docs/x.md"), Some("markdown"));
        assert_eq!(c.kind_of("vendor/x.rs"), None);
        assert_eq!(c.kind_of("LICENSE.md"), None);
        assert_eq!(c.kind_of("logo.png"), None);
        assert_eq!(c.kind_of("Makefile"), None);
    }

    #[test]
    fn a_path_prefix_beats_an_extension() {
        let c = Config::parse("[limits]\na = 1\nb = 2\n[kinds]\na = [\"json\"]\nb = [\"msgs/\"]\n")
            .unwrap();
        assert_eq!(c.kind_of("msgs/en.json"), Some("b"));
        assert_eq!(c.kind_of("other/en.json"), Some("a"));
    }

    #[test]
    fn rejects_mistakes() {
        assert!(Config::parse("[nope]\n").is_err());
        assert!(Config::parse("x = 1\n").is_err());
        assert!(Config::parse("[limits]\nsource = big\n").is_err());
        assert!(Config::parse("[kinds]\nsource = [\"rs\"]\n").is_err());
        assert!(Config::parse("[exempt]\nother = []\n").is_err());
    }
}
