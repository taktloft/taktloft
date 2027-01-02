// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which German handbook pages are behind their English page (plan §18.1, check 6; #407, #944).
//!
//! A German page changes in the same pull request as its English page (#941). Each German page
//! records the English version it was written from in a `source:` front matter line: git's blob
//! id of the English page's text (abbreviated). A blob id depends on the text only, so it
//! survives a squash merge and needs no history. `docgen check` lists the pages whose English
//! page has another text now, and `docgen mark` records the new one once a page has been brought
//! up to date.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, bail};

/// Where a German page stands against its English page.
#[derive(Debug, PartialEq, Eq)]
pub enum Gap {
    /// The German page has no `source:` line, so nothing says which English version it follows.
    NoSource,
    /// The English page's text isn't the one `source` names any more.
    /// `readable`: this clone has that text, so git can show what changed.
    Behind {
        source: String,
        english: String,
        readable: bool,
    },
    /// There is no English page at the same path.
    NoEnglishPage,
}

impl Gap {
    /// The report line for the German page `page` (relative to the docs folder, `de/` first).
    pub fn describe(&self, page: &str) -> String {
        match self {
            Gap::NoSource => format!("German page has no `source:` line: {page}"),
            Gap::NoEnglishPage => format!("German page without an English page: {page}"),
            Gap::Behind {
                source,
                english,
                readable: true,
            } => format!(
                "German page is behind its English page: {page} (see what changed: \
                 git diff {source} {english})"
            ),
            Gap::Behind { source, .. } => format!(
                "German page is behind its English page: {page} (git doesn't have the English \
                 text {source} here: compare the two pages)"
            ),
        }
    }
}

/// The docs folder as a path inside the repository, for the `git diff` a report names.
fn docs_in_repo(root: &Path, docs: &Path) -> String {
    docs.strip_prefix(root).map_or_else(
        |_| "handbook/src/content/docs".into(),
        |p| p.to_string_lossy().replace('\\', "/"),
    )
}

/// Git's blob id of `text`, abbreviated to 12 digits. The same for LF and CRLF line endings.
fn version_of(root: &Path, text: &str) -> Result<String> {
    let mut git = Command::new("git")
        .current_dir(root)
        .args(["hash-object", "--no-filters", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("running git hash-object")?;
    git.stdin
        .take()
        .context("git's input")?
        .write_all(text.replace("\r\n", "\n").as_bytes())?;
    let out = git.wait_with_output()?;
    let id = String::from_utf8(out.stdout)?;
    match id.get(..12) {
        Some(short) if out.status.success() => Ok(short.to_string()),
        _ => bail!("git hash-object failed"),
    }
}

/// Whether `id` names a file's text in this clone. Not for the id of a commit (older `source:`
/// lines), or a text that was never committed or that a shallow clone left out.
fn has_text(root: &Path, id: &str) -> bool {
    Command::new("git")
        .current_dir(root)
        .args(["cat-file", "blob", id])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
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
        let now = version_of(root, &std::fs::read_to_string(docs.join(english))?)?;
        if source != now {
            out.push((
                page.clone(),
                Gap::Behind {
                    source: source.to_string(),
                    english: format!("{docs_rel}/{english}"),
                    readable: has_text(root, source),
                },
            ));
        }
    }
    Ok(out)
}

/// Record on each of `pages` that it follows the English page as it is now. A page is
/// named relative to the docs folder, with or without the leading `de/`.
pub fn mark(root: &Path, docs: &Path, pages: &[String]) -> Result<Vec<String>> {
    let mut marked = Vec::new();
    for page in pages {
        let english = page.strip_prefix("de/").unwrap_or(page);
        let german = docs.join("de").join(english);
        if !german.is_file() {
            bail!("no German page de/{english}");
        }
        let english_text = std::fs::read_to_string(docs.join(english))
            .with_context(|| format!("reading the English page {english}"))?;
        let id = version_of(root, &english_text)?;
        let text = std::fs::read_to_string(&german)?.replace("\r\n", "\n");
        std::fs::write(&german, with_source(&text, &id)?)?;
        marked.push(format!("de/{english}: source {id}"));
    }
    Ok(marked)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// A page changes in English: the German page is behind until `mark`, whatever git's history.
    #[test]
    fn lists_pages_that_are_behind_and_mark_catches_them_up() {
        let root = std::env::temp_dir().join(format!("docgen-translations-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let docs = root.join("handbook/src/content/docs");
        std::fs::create_dir_all(docs.join("de")).unwrap();
        let write = |path: &str, text: &str| std::fs::write(docs.join(path), text).unwrap();

        write("a.md", "---\ntitle: A\n---\n\nOne\n");
        write("b.md", "---\ntitle: B\n---\n\nOne\n");
        write("de/a.md", "---\ntitle: A\n---\n\nEins\n");
        write("de/b.md", "---\ntitle: B\n---\n\nEins\n");
        write("de/d.md", "---\ntitle: D\nsource: abc\n---\n\nEins\n");
        mark(&root, &docs, &["a.md".into()]).unwrap();

        let german: Vec<String> = ["a", "b", "d"]
            .iter()
            .map(|n| format!("de/{n}.md"))
            .collect();
        let others = [
            ("de/b.md".to_string(), Gap::NoSource),
            ("de/d.md".to_string(), Gap::NoEnglishPage),
        ];
        assert_eq!(gaps(&root, &docs, &german).unwrap(), others);

        // Line endings don't count as a change (Git on Windows).
        write("a.md", "---\r\ntitle: A\r\n---\r\n\r\nOne\r\n");
        assert_eq!(gaps(&root, &docs, &german).unwrap(), others);

        write("a.md", "---\ntitle: A\n---\n\nOne, changed\n");
        let found = gaps(&root, &docs, &german).unwrap();
        let (page, gap) = &found[0];
        assert_eq!(page, "de/a.md");
        // Nothing is committed, so git can't show the first text.
        assert!(
            !gap.describe(page).contains("git diff"),
            "{}",
            gap.describe(page)
        );
        // The blob id git itself gives the first text.
        let first = version_of(&root, "---\ntitle: A\n---\n\nOne\n").unwrap();
        let git = |args: &[&str]| {
            let status = Command::new("git").current_dir(&root).args(args).status();
            assert!(status.unwrap().success());
        };
        git(&["init", "-q"]);
        write("first.md", "---\ntitle: A\n---\n\nOne\n");
        git(&["add", "handbook/src/content/docs/first.md"]);
        let (_, gap) = &gaps(&root, &docs, &german).unwrap()[0];
        assert!(
            gap.describe(page)
                .contains(&format!("git diff {first} handbook/src/content/docs/a.md")),
            "{}",
            gap.describe(page)
        );

        mark(&root, &docs, &["de/a.md".into()]).unwrap();
        assert_eq!(gaps(&root, &docs, &german).unwrap(), others);
        assert!(mark(&root, &docs, &["nope.md".into()]).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The recorded id is git's own, so `git diff <id>` finds the text.
    #[test]
    fn a_version_is_gits_blob_id() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(version_of(root, "hello\n").unwrap(), "ce013625030b");
        assert_eq!(version_of(root, "hello\r\n").unwrap(), "ce013625030b");
    }
}
