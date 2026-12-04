// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which German handbook pages are behind their English page (plan §18.1, check 6; #407).
//!
//! German pages are not edited with every feature: they are translated in one batch before 1.0.
//! Each German page records the English version it was translated from in a `source:` front
//! matter line, the (abbreviated) commit of the English page. `docgen check` lists the pages
//! whose English page changed since, with those commits, and `docgen mark` records a new source
//! once a page has been brought up to date.

use std::path::Path;

use anyhow::{Context as _, Result, bail};

use crate::git;

/// Where a German page stands against its English page.
#[derive(Debug, PartialEq, Eq)]
pub enum Gap {
    /// The German page has no `source:` line, so nothing says which English version it follows.
    NoSource,
    /// `source:` names a commit this repository doesn't have (a shallow clone, or a typo).
    UnknownSource(String),
    /// The English page changed after `source`: the commits since, newest first, as
    /// `<short id> <subject>`.
    Behind {
        source: String,
        commits: Vec<String>,
    },
    /// There is no English page at the same path.
    NoEnglishPage,
}

impl Gap {
    /// The report line for the German page `page` (relative to the docs folder, `de/` first).
    pub fn describe(&self, page: &str) -> String {
        match self {
            Gap::NoSource => format!("German page has no `source:` line: {page}"),
            Gap::UnknownSource(id) => {
                format!("German page names an unknown source commit {id}: {page}")
            }
            Gap::NoEnglishPage => format!("German page without an English page: {page}"),
            Gap::Behind { source, commits } => {
                let mut text = format!(
                    "German page is behind its English page: {page} (translated from {source}; \
                     English changed in {} commit{} since)",
                    commits.len(),
                    if commits.len() == 1 { "" } else { "s" }
                );
                for commit in commits {
                    text.push_str("\n    ");
                    text.push_str(commit);
                }
                text
            }
        }
    }
}

/// The docs folder as a path inside the repository, for `git log -- <path>`.
fn docs_in_repo(root: &Path, docs: &Path) -> String {
    docs.strip_prefix(root).map_or_else(
        |_| "handbook/src/content/docs".into(),
        |p| p.to_string_lossy().replace('\\', "/"),
    )
}

/// The value of the `source:` front matter line, if the page has one.
pub fn source_of(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("---\n")?;
    let (front, _) = rest.split_once("\n---")?;
    front
        .lines()
        .find_map(|line| line.strip_prefix("source:"))
        .map(str::trim)
        .filter(|id| !id.is_empty())
}

/// `text` with its `source:` line set to `id`: replaced, or added at the end of the front matter.
pub fn with_source(text: &str, id: &str) -> Result<String> {
    let rest = text
        .strip_prefix("---\n")
        .context("the page has no front matter")?;
    let end = rest
        .find("\n---")
        .context("the front matter is not closed")?;
    let (front, tail) = rest.split_at(end + 1);
    let mut lines: Vec<String> = front.lines().map(str::to_string).collect();
    let line = format!("source: {id}");
    match lines.iter_mut().find(|l| l.starts_with("source:")) {
        Some(existing) => *existing = line,
        None => lines.push(line),
    }
    Ok(format!("---\n{}\n{tail}", lines.join("\n")))
}

/// The German pages (not the generated ones, which always follow the code) that are behind
/// their English page or can't be compared. `german` holds paths relative to `docs`, starting
/// with `de/`.
pub fn gaps(root: &Path, docs: &Path, german: &[String]) -> Result<Vec<(String, Gap)>> {
    let docs_rel = docs_in_repo(root, docs);
    let mut out = Vec::new();
    for page in german {
        let english = page.strip_prefix("de/").unwrap_or(page);
        if !docs.join(english).exists() {
            out.push((page.clone(), Gap::NoEnglishPage));
            continue;
        }
        // Git on Windows may check the pages out with CRLF line endings.
        let text = std::fs::read_to_string(docs.join(page))
            .with_context(|| format!("reading {page}"))?
            .replace("\r\n", "\n");
        let Some(source) = source_of(&text) else {
            out.push((page.clone(), Gap::NoSource));
            continue;
        };
        let known = git(
            root,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{source}^{{commit}}"),
            ],
        );
        if known.is_err() {
            out.push((page.clone(), Gap::UnknownSource(source.to_string())));
            continue;
        }
        let range = format!("{source}..HEAD");
        let path = format!("{docs_rel}/{english}");
        let log = git(root, &["log", "--format=%h %s", &range, "--", &path])?;
        let commits: Vec<String> = log.lines().map(str::to_string).collect();
        if !commits.is_empty() {
            out.push((
                page.clone(),
                Gap::Behind {
                    source: source.to_string(),
                    commits,
                },
            ));
        }
    }
    Ok(out)
}

/// Record on each of `pages` that it follows the English page as of its last commit. A page is
/// named relative to the docs folder, with or without the leading `de/`.
pub fn mark(root: &Path, docs: &Path, pages: &[String]) -> Result<Vec<String>> {
    let docs_rel = docs_in_repo(root, docs);
    let mut marked = Vec::new();
    for page in pages {
        let english = page.strip_prefix("de/").unwrap_or(page);
        let german = docs.join("de").join(english);
        if !german.is_file() {
            bail!("no German page de/{english}");
        }
        let path = format!("{docs_rel}/{english}");
        let id = git(
            root,
            &["log", "-1", "--format=%h", "--abbrev=12", "--", &path],
        )?
        .trim()
        .to_string();
        if id.is_empty() {
            bail!("the English page {english} has no commit yet: commit it first");
        }
        let text = std::fs::read_to_string(&german)?.replace("\r\n", "\n");
        std::fs::write(&german, with_source(&text, &id)?)?;
        marked.push(format!("de/{english}: source {id}"));
    }
    Ok(marked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn reads_and_sets_the_source_line() {
        let page = "---\n# SPDX\ntitle: Titel\nsource: abc123\n---\n\nText\n";
        assert_eq!(source_of(page), Some("abc123"));
        assert_eq!(
            source_of("---\ntitle: x\n---\n\nsource: not front matter\n"),
            None
        );
        assert_eq!(source_of("no front matter\nsource: x\n"), None);

        let replaced = with_source(page, "def456").unwrap();
        assert_eq!(
            replaced,
            "---\n# SPDX\ntitle: Titel\nsource: def456\n---\n\nText\n"
        );
        let added = with_source("---\ntitle: x\nhero:\n  a: 1\n---\n\nText\n", "def456").unwrap();
        assert_eq!(
            added,
            "---\ntitle: x\nhero:\n  a: 1\nsource: def456\n---\n\nText\n"
        );
        assert!(with_source("no front matter\n", "x").is_err());
    }

    fn run(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    /// A page changes in English: the German page is behind with that commit, until `mark`.
    #[test]
    fn lists_pages_that_are_behind_and_mark_catches_them_up() {
        let root = std::env::temp_dir().join(format!("docgen-translations-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let docs = root.join("handbook/src/content/docs");
        std::fs::create_dir_all(docs.join("de")).unwrap();
        run(&root, &["init", "-q"]);
        let write = |path: &str, text: &str| std::fs::write(docs.join(path), text).unwrap();

        write("a.md", "---\ntitle: A\n---\n\nOne\n");
        write("b.md", "---\ntitle: B\n---\n\nOne\n");
        run(&root, &["add", "."]);
        run(&root, &["commit", "-q", "-m", "English pages"]);
        let first = run(&root, &["rev-parse", "--short=12", "HEAD"]);
        write(
            "de/a.md",
            &format!("---\ntitle: A\nsource: {first}\n---\n\nEins\n"),
        );
        write("de/b.md", "---\ntitle: B\n---\n\nEins\n");
        write("de/c.md", "---\ntitle: C\nsource: abc\n---\n\nEins\n");
        write("c.md", "---\ntitle: C\n---\n\nOne\n");
        write(
            "de/d.md",
            &format!("---\ntitle: D\nsource: {first}\n---\n\nEins\n"),
        );
        run(&root, &["add", "."]);
        run(&root, &["commit", "-q", "-m", "German pages"]);

        let german: Vec<String> = ["a", "b", "c", "d"]
            .iter()
            .map(|n| format!("de/{n}.md"))
            .collect();
        let found = gaps(&root, &docs, &german).unwrap();
        assert_eq!(
            found,
            [
                ("de/b.md".into(), Gap::NoSource),
                ("de/c.md".into(), Gap::UnknownSource("abc".into())),
                ("de/d.md".into(), Gap::NoEnglishPage),
            ]
        );

        write("a.md", "---\ntitle: A\n---\n\nOne, changed\n");
        run(&root, &["add", "."]);
        run(&root, &["commit", "-q", "-m", "Change page A"]);
        let found = gaps(&root, &docs, &german).unwrap();
        let (page, gap) = &found[0];
        assert_eq!(page, "de/a.md");
        let Gap::Behind { source, commits } = gap else {
            panic!("{gap:?}")
        };
        assert_eq!(source, &first);
        assert_eq!(commits.len(), 1);
        assert!(commits[0].ends_with(" Change page A"), "{commits:?}");
        assert!(
            gap.describe(page)
                .contains("English changed in 1 commit since")
        );

        mark(&root, &docs, &["a.md".into()]).unwrap();
        let after = gaps(&root, &docs, &german).unwrap();
        assert!(after.iter().all(|(page, _)| page != "de/a.md"), "{after:?}");
        assert!(mark(&root, &docs, &["nope.md".into()]).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
