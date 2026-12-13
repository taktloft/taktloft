// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The "What's new" page, built from one small file per change (plan §18.1, #408).
//!
//! A change adds `handbook/changes/<issue>-<slug>.md`: a few front matter fields, then the
//! entry's text as it should read on the page. [`page`] puts the files under "Not released
//! yet", newest first, and the released versions below. `docgen release X.Y.Z` moves the files
//! into `handbook/changes/released/X.Y.Z.md`, so a feature never has to open the page itself.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, bail};

use crate::pages::Page;

/// Where the entries of the next release live, relative to the repository root.
const CHANGES: &str = "handbook/changes";
/// Where `docgen release` puts them, relative to [`CHANGES`].
const RELEASED: &str = "released";

// The generated page's SPDX header, written as text: not this file's licence.
// REUSE-IgnoreStart
const HEADER: &str = "# SPDX-FileCopyrightText: 2026 Andreas Strasser\n\
                      # SPDX-License-Identifier: CC-BY-4.0\n";
// REUSE-IgnoreEnd

/// One change that is not released yet.
#[derive(Debug, PartialEq, Eq)]
pub struct Fragment {
    /// The file name without `.md`.
    pub name: String,
    /// The issue it closes. Optional only so that entries from before this scheme fit.
    pub issue: Option<u32>,
    /// A free label for grouping later. Not shown yet.
    pub area: Option<String>,
    /// `YYYY-MM-DD`, or `YYYY-MM-DDTHH:MM` (UTC) to order entries of one day. Newest first.
    pub added: String,
    /// The entry as it reads on the page, without the leading `- `.
    pub text: String,
}

/// A released version: its entries, already rendered.
#[derive(Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub date: String,
    pub entries: String,
}

/// Front matter `key: value` lines (comments and blank lines skipped) and the text after it.
fn split_front_matter<'a>(what: &str, text: &'a str) -> Result<(Vec<(&'a str, &'a str)>, &'a str)> {
    let rest = text
        .strip_prefix("---\n")
        .with_context(|| format!("{what}: must start with a `---` front matter block"))?;
    let (front, body) = rest
        .split_once("\n---\n")
        .or_else(|| rest.strip_suffix("\n---").map(|front| (front, "")))
        .with_context(|| format!("{what}: the front matter block is not closed by `---`"))?;
    let mut fields = Vec::new();
    for line in front.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once(':')
            .with_context(|| format!("{what}: front matter line `{line}` is not `key: value`"))?;
        fields.push((key.trim(), value.trim()));
    }
    Ok((fields, body.trim()))
}

fn is_added(s: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (date, time) = match s.split_once('T') {
        Some((date, time)) => (date, Some(time)),
        None => (s, None),
    };
    let date: Vec<&str> = date.split('-').collect();
    let date_ok = matches!(date.as_slice(), [y, m, d]
        if y.len() == 4 && m.len() == 2 && d.len() == 2 && date.iter().all(|p| digits(p)));
    let time_ok = time.is_none_or(|t| {
        matches!(t.split_once(':'), Some((h, m))
            if h.len() == 2 && m.len() == 2 && digits(h) && digits(m))
    });
    date_ok && time_ok
}

pub fn parse_fragment(name: &str, text: &str) -> Result<Fragment> {
    let what = format!("{CHANGES}/{name}.md");
    let (fields, body) = split_front_matter(&what, text)?;
    let (mut issue, mut area, mut added) = (None, None, None);
    for (key, value) in fields {
        match key {
            "issue" => {
                issue = Some(
                    value
                        .parse()
                        .with_context(|| format!("{what}: `issue: {value}` is not a number"))?,
                );
            }
            "area" => area = Some(value.to_string()),
            "added" => {
                if !is_added(value) {
                    bail!("{what}: `added: {value}` is not YYYY-MM-DD or YYYY-MM-DDTHH:MM");
                }
                added = Some(value.to_string());
            }
            other => bail!("{what}: unknown front matter field `{other}` (issue, area, added)"),
        }
    }
    let added = added.with_context(|| format!("{what}: needs `added: YYYY-MM-DD`"))?;
    if body.is_empty() {
        bail!("{what}: the entry has no text");
    }
    if body.starts_with("- ") {
        bail!("{what}: write the entry's text without the leading `- `; docgen adds it");
    }
    Ok(Fragment {
        name: name.to_string(),
        issue,
        area,
        added,
        text: body.to_string(),
    })
}

/// The fragments in `handbook/changes/`, newest first: `added` descending, then file name.
pub fn read_fragments(root: &Path) -> Result<Vec<Fragment>> {
    let dir = root.join(CHANGES);
    let mut fragments = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(fragments);
    };
    for entry in entries {
        let path = entry?.path();
        if !path.is_file() || path.extension().is_none_or(|e| e != "md") {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|n| n.to_str())
            .context("a file name that is not text")?;
        // Git on Windows may check the files out with CRLF line endings.
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?
            .replace("\r\n", "\n");
        fragments.push(parse_fragment(name, &text)?);
    }
    fragments.sort_by(|a, b| b.added.cmp(&a.added).then_with(|| a.name.cmp(&b.name)));
    Ok(fragments)
}

/// The released versions in `handbook/changes/released/`, highest version first.
pub fn read_releases(root: &Path) -> Result<Vec<Release>> {
    let dir = root.join(CHANGES).join(RELEASED);
    let mut releases = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(releases);
    };
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "md") {
            continue;
        }
        let what = path.display().to_string();
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {what}"))?
            .replace("\r\n", "\n");
        let (fields, body) = split_front_matter(&what, &text)?;
        let field = |key: &str| {
            fields
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
                .with_context(|| format!("{what}: needs `{key}:`"))
        };
        releases.push(Release {
            version: field("version")?,
            date: field("date")?,
            entries: body.to_string(),
        });
    }
    releases.sort_by_key(|r| std::cmp::Reverse(version_key(&r.version)));
    Ok(releases)
}

/// `1.2.10` as numbers, so that it sorts after `1.2.9`.
fn version_key(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

/// One entry as a Markdown list item: `- ` before the first line, two spaces before the rest.
fn bullet(text: &str) -> String {
    let mut out = String::new();
    for (i, line) in text.lines().enumerate() {
        out.push_str(if i == 0 { "- " } else { "\n" });
        if i > 0 && !line.is_empty() {
            out.push_str("  ");
        }
        out.push_str(line);
    }
    out
}

/// The entries as the page shows them. A blank line between entries keeps the list "loose",
/// as the page has always been rendered.
fn entries_markdown(fragments: &[Fragment]) -> String {
    fragments
        .iter()
        .map(|f| bullet(&f.text))
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn page(fragments: &[Fragment], releases: &[Release]) -> Page {
    let mut text = format!(
        "---\n{HEADER}# Generated by tools/docgen from handbook/changes: add a file there, not a line here.\n\
         title: What's new\ndescription: Changes in each version of Taktloft.\n---\n\n\
         ## Not released yet\n\n"
    );
    if fragments.is_empty() {
        text.push_str("Nothing yet.\n");
    } else {
        text.push_str(&entries_markdown(fragments));
        text.push('\n');
    }
    for release in releases {
        text.push_str(&format!(
            "\n## {} ({})\n\n{}\n",
            release.version, release.date, release.entries
        ));
    }
    Page {
        path: "whats-new/index.md".into(),
        text,
    }
}

pub fn generated(root: &Path) -> Result<Page> {
    Ok(page(&read_fragments(root)?, &read_releases(root)?))
}

/// Move the fragments under the heading of `version` and delete them. Returns their number.
pub fn release(root: &Path, version: &str, date: &str) -> Result<usize> {
    let numeric = version.split('.').count() == 3
        && version
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    if !numeric {
        bail!("`{version}` is not a version like 1.2.3");
    }
    if !is_added(date) || date.contains('T') {
        bail!("`{date}` is not a date like 2026-12-31");
    }
    let fragments = read_fragments(root)?;
    if fragments.is_empty() {
        bail!("{CHANGES} holds no entries: nothing to release");
    }
    let released = root.join(CHANGES).join(RELEASED);
    let file = released.join(format!("{version}.md"));
    if file.exists() {
        bail!(
            "{} exists: version {version} is released already",
            file.display()
        );
    }
    std::fs::create_dir_all(&released)?;
    std::fs::write(
        &file,
        format!(
            "---\n{HEADER}version: {version}\ndate: {date}\n---\n\n{}\n",
            entries_markdown(&fragments)
        ),
    )?;
    for fragment in &fragments {
        std::fs::remove_file(root.join(CHANGES).join(format!("{}.md", fragment.name)))?;
    }
    Ok(fragments.len())
}

/// Today's date in UTC, as `YYYY-MM-DD`.
pub fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    civil_date(i64::try_from(secs / 86_400).unwrap_or(0))
}

/// The date `days` after 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fragment(name: &str, added: &str, text: &str) -> Fragment {
        Fragment {
            name: name.into(),
            issue: None,
            area: None,
            added: added.into(),
            text: text.into(),
        }
    }

    #[test]
    fn parses_a_fragment() {
        let text = "---\n# SPDX-FileCopyrightText: x\nissue: 164\narea: import\nadded: 2026-12-04T07:20\n---\n\n**Whammy bars.** Text\nover two lines.\n";
        let f = parse_fragment("164-whammy", text).unwrap();
        assert_eq!(f.issue, Some(164));
        assert_eq!(f.area.as_deref(), Some("import"));
        assert_eq!(f.added, "2026-12-04T07:20");
        assert_eq!(f.text, "**Whammy bars.** Text\nover two lines.");
    }

    #[test]
    fn rejects_mistakes_with_the_file_named() {
        let bad = [
            ("no front matter", "text\n"),
            ("---\nadded: 2026-12-04\n---\n", "no text"),
            ("---\nadded: 04.12.2026\n---\n\ntext\n", "bad date"),
            (
                "---\nissue: x\nadded: 2026-12-04\n---\n\ntext\n",
                "bad issue",
            ),
            (
                "---\nadded: 2026-12-04\nfoo: 1\n---\n\ntext\n",
                "unknown field",
            ),
            ("---\nissue: 1\n---\n\ntext\n", "no added"),
            ("---\nadded: 2026-12-04\n---\n\n- text\n", "leading bullet"),
        ];
        for (text, why) in bad {
            let err = parse_fragment("1-x", text).unwrap_err().to_string();
            assert!(err.contains("handbook/changes/1-x.md"), "{why}: {err}");
        }
    }

    #[test]
    fn page_lists_newest_first_as_a_bullet_list() {
        let mut fragments = vec![
            fragment("2-old", "2026-12-03", "Old."),
            fragment("9-new", "2026-12-04", "New,\nwrapped."),
            fragment("1-same-day-b", "2026-12-04", "B."),
        ];
        fragments.sort_by(|a, b| b.added.cmp(&a.added).then_with(|| a.name.cmp(&b.name)));
        let page = page(&fragments, &[]);
        assert!(
            page.text
                .ends_with("## Not released yet\n\n- B.\n\n- New,\n  wrapped.\n\n- Old.\n")
        );
        assert!(page.text.contains("# Generated by tools/docgen"));
    }

    #[test]
    fn a_time_orders_entries_of_one_day() {
        let dir = temp_root("order");
        std::fs::create_dir_all(dir.join(CHANGES)).unwrap();
        for (name, added) in [
            ("1-a", "2026-12-04T09:00"),
            ("2-b", "2026-12-04T10:00"),
            ("3-c", "2026-12-05"),
        ] {
            let text = format!("---\nadded: {added}\n---\n\n{name}\n");
            std::fs::write(dir.join(CHANGES).join(format!("{name}.md")), text).unwrap();
        }
        let names: Vec<String> = read_fragments(&dir)
            .unwrap()
            .into_iter()
            .map(|f| f.name)
            .collect();
        assert_eq!(names, ["3-c", "2-b", "1-a"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn release_moves_the_entries_under_the_version() {
        let dir = temp_root("release");
        std::fs::create_dir_all(dir.join(CHANGES)).unwrap();
        for (name, text) in [("1-a", "First."), ("2-b", "Second,\nwrapped.")] {
            let file = format!("---\nissue: 1\nadded: 2026-12-04\n---\n\n{text}\n");
            std::fs::write(dir.join(CHANGES).join(format!("{name}.md")), file).unwrap();
        }
        assert_eq!(release(&dir, "0.1.0", "2026-12-20").unwrap(), 2);
        assert!(read_fragments(&dir).unwrap().is_empty());
        // A second release brings its own entries on top.
        std::fs::write(
            dir.join(CHANGES).join("3-c.md"),
            "---\nadded: 2026-12-21\n---\n\nThird.\n",
        )
        .unwrap();
        assert!(release(&dir, "0.1.0", "2026-12-22").is_err());
        assert_eq!(release(&dir, "0.1.10", "2026-12-22").unwrap(), 1);
        std::fs::write(
            dir.join(CHANGES).join("4-d.md"),
            "---\nadded: 2026-12-23\n---\n\nFourth.\n",
        )
        .unwrap();
        assert_eq!(release(&dir, "0.1.9", "2026-12-24").unwrap(), 1);

        let page = generated(&dir).unwrap();
        assert!(page.text.contains("## Not released yet\n\nNothing yet.\n"));
        let at = |needle: &str| page.text.find(needle).unwrap_or_else(|| panic!("{needle}"));
        assert!(at("## 0.1.10 (2026-12-22)") < at("## 0.1.9 (2026-12-24)"));
        assert!(at("## 0.1.9") < at("## 0.1.0 (2026-12-20)"));
        assert!(
            page.text
                .ends_with("## 0.1.0 (2026-12-20)\n\n- First.\n\n- Second,\n  wrapped.\n")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn release_refuses_nonsense() {
        let dir = temp_root("refuse");
        std::fs::create_dir_all(dir.join(CHANGES)).unwrap();
        assert!(
            release(&dir, "0.1.0", "2026-12-20").is_err(),
            "nothing to release"
        );
        std::fs::write(
            dir.join(CHANGES).join("1-a.md"),
            "---\nadded: 2026-12-04\n---\n\nText.\n",
        )
        .unwrap();
        assert!(release(&dir, "v1", "2026-12-20").is_err());
        assert!(release(&dir, "1.0.0", "20.12.2026").is_err());
        assert_eq!(
            read_fragments(&dir).unwrap().len(),
            1,
            "nothing was removed"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dates_come_out_right() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(20_000), "2024-10-04");
        assert_eq!(civil_date(11_016), "2000-02-29");
    }

    fn temp_root(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("docgen-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }
}
