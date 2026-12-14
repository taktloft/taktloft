// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which release an update comes from (#252): the newest one of the user's channel.
//!
//! The **tag** says what a release is, not GitHub's "pre-release" box: `v1.2.3` is an official
//! release, `v1.2.3-rc.1` (anything after a hyphen) a pre-release. The official channel offers
//! official releases only; the pre-release channel offers the newest of both, so a user who
//! tries pre-releases moves on to the official release that follows them.
//!
//! A release is offered once it carries `latest.json`, the update manifest the Release
//! workflow makes and signs (`.github/workflows/release.yml`); a release without one (the
//! drum kit's `kit-rock-1`, a release from before updates) or still being built is skipped, so
//! the previous one stays on offer. The list comes from GitHub's API, so this logic is plain
//! functions over its JSON.

use semver::Version;
use serde::Deserialize;
use std::cmp::Ordering;

/// The repository whose releases are the updates.
pub const REPOSITORY: &str = "taktloft/taktloft";

/// The update manifest's file name on a release.
pub const MANIFEST: &str = "latest.json";

/// The release list's address: the newest 50 releases, which is far more than one channel
/// ever needs to look back.
pub fn releases_url() -> String {
    // A debug build can look at another list (a local server) to try the whole path.
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("TAKTLOFT_UPDATE_RELEASES_URL") {
        return url;
    }
    format!("https://api.github.com/repos/{REPOSITORY}/releases?per_page=50")
}

/// A release that can be updated to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub version: Version,
    /// The release's manifest (`latest.json`): what the updater is pointed at.
    pub manifest: String,
}

#[derive(Deserialize)]
struct Listed {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// The version a tag names: `v1.2.3` or `v1.2.3-rc.1`, nothing else (so `kit-rock-1` is none).
pub fn parse_tag(tag: &str) -> Option<Version> {
    let version = Version::parse(tag.strip_prefix('v')?).ok()?;
    version.build.is_empty().then_some(version)
}

/// Whether `candidate` comes after `current`. Semantic versioning's order, except that digits
/// inside a pre-release part count as numbers: `pre10` is after `pre2`, which semver (it
/// compares such a part as text) gets the other way round.
pub fn is_newer(candidate: &Version, current: &Version) -> bool {
    precedence(candidate, current) == Ordering::Greater
}

fn precedence(a: &Version, b: &Version) -> Ordering {
    (a.major, a.minor, a.patch)
        .cmp(&(b.major, b.minor, b.patch))
        .then_with(|| match (a.pre.is_empty(), b.pre.is_empty()) {
            // A release is after its pre-releases.
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => pre_order(a.pre.as_str(), b.pre.as_str()),
        })
}

/// Dot-separated parts one by one; the shorter list is first when the rest is equal.
fn pre_order(a: &str, b: &str) -> Ordering {
    let mut a = a.split('.');
    let mut b = b.split('.');
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = part_order(x, y);
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// One part: all digits is a number and comes before text; text is compared in runs of
/// letters (as text) and runs of digits (as numbers).
fn part_order(a: &str, b: &str) -> Ordering {
    let number = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
    match (number(a), number(b)) {
        (true, true) => return digits_order(a, b),
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        (false, false) => {}
    }
    let (mut a, mut b) = (runs(a), runs(b));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (
                    x.as_bytes()[0].is_ascii_digit(),
                    y.as_bytes()[0].is_ascii_digit(),
                ) {
                    (true, true) => digits_order(x, y),
                    _ => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// Numbers of any length: without leading zeros, the longer one is greater.
fn digits_order(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

/// The runs of digits and of other characters of a part (`pre10` → `pre`, `10`).
fn runs(part: &str) -> impl Iterator<Item = &str> {
    let mut rest = part;
    std::iter::from_fn(move || {
        let first = rest.chars().next()?;
        let digit = first.is_ascii_digit();
        let end = rest
            .find(|c: char| c.is_ascii_digit() != digit)
            .unwrap_or(rest.len());
        let (run, tail) = rest.split_at(end);
        rest = tail;
        Some(run)
    })
}

/// The newest release of the channel in GitHub's list (`prereleases`: the pre-release channel).
/// None when no release qualifies; an error when the list isn't what GitHub answers.
pub fn newest(listing: &str, prereleases: bool) -> Result<Option<Release>, String> {
    let listed: Vec<Listed> = serde_json::from_str(listing)
        .map_err(|e| format!("the list of releases is not readable: {e}"))?;
    let mut best: Option<Release> = None;
    for release in listed {
        if release.draft {
            continue;
        }
        let Some(version) = parse_tag(&release.tag_name) else {
            continue;
        };
        if !prereleases && !version.pre.is_empty() {
            continue;
        }
        let Some(manifest) = release.assets.iter().find(|a| a.name == MANIFEST) else {
            continue;
        };
        if best.as_ref().is_none_or(|b| is_newer(&version, &b.version)) {
            best = Some(Release {
                tag: release.tag_name,
                version,
                manifest: manifest.browser_download_url.clone(),
            });
        }
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn a_tag_with_a_hyphen_is_a_prerelease_and_other_tags_are_no_versions() {
        assert_eq!(parse_tag("v1.2.3"), Some(v("1.2.3")));
        assert_eq!(parse_tag("v0.1.0-pre2"), Some(v("0.1.0-pre2")));
        assert_eq!(parse_tag("v1.2.3-rc.1"), Some(v("1.2.3-rc.1")));
        for tag in ["1.2.3", "kit-rock-1", "v1.2", "v1.2.3+build", "latest", ""] {
            assert_eq!(parse_tag(tag), None, "{tag}");
        }
    }

    #[test]
    fn the_order_follows_semver_and_counts_digits_in_prerelease_parts_as_numbers() {
        let order = [
            "0.1.0-alpha",
            "0.1.0-pre1",
            "0.1.0-pre2",
            "0.1.0-pre10",
            "0.1.0-rc.1",
            "0.1.0-rc.2",
            "0.1.0-rc.10",
            "0.1.0",
            "0.1.1-pre1",
            "0.1.1",
            "0.2.0",
            "1.0.0",
            "1.10.0",
        ];
        for (i, a) in order.iter().enumerate() {
            for (j, b) in order.iter().enumerate() {
                assert_eq!(
                    is_newer(&v(a), &v(b)),
                    i > j,
                    "{a} is newer than {b}: {}",
                    i > j
                );
            }
        }
    }

    #[test]
    fn numeric_parts_come_before_text_and_a_longer_list_after_a_shorter() {
        assert!(is_newer(&v("1.0.0-rc.1"), &v("1.0.0-rc")));
        assert!(is_newer(&v("1.0.0-beta"), &v("1.0.0-1")));
        assert!(is_newer(&v("1.0.0-2"), &v("1.0.0-1")));
        assert!(is_newer(&v("1.0.0-10"), &v("1.0.0-9")));
        assert!(!is_newer(&v("1.0.0-pre2"), &v("1.0.0-pre2")));
        assert!(is_newer(&v("1.0.0-pre2a"), &v("1.0.0-pre2")));
    }

    fn listing() -> String {
        let release = |tag: &str, draft: bool, manifest: bool| {
            let assets = if manifest {
                format!(
                    r#"[{{"name":"Taktloft_x.exe","browser_download_url":"https://x/{tag}/x.exe"}},
                        {{"name":"latest.json","browser_download_url":"https://x/{tag}/latest.json"}}]"#
                )
            } else {
                r#"[{"name":"Taktloft_x.exe","browser_download_url":"https://x/y"}]"#.into()
            };
            format!(r#"{{"tag_name":"{tag}","draft":{draft},"prerelease":true,"assets":{assets}}}"#)
        };
        format!(
            "[{}]",
            [
                release("kit-rock-1", false, true),
                release("v0.2.0-pre10", false, true),
                release("v0.2.0-pre9", false, true),
                release("v0.2.0-pre11", false, false),
                release("v0.2.0-pre12", true, true),
                release("v0.1.0", false, true),
                release("v0.0.9", false, true),
            ]
            .join(",")
        )
    }

    #[test]
    fn the_official_channel_offers_official_releases_by_their_tag() {
        // GitHub's own "pre-release" box is on for every entry above: only the tag counts.
        let release = newest(&listing(), false).unwrap().unwrap();
        assert_eq!(release.tag, "v0.1.0");
        assert_eq!(release.manifest, "https://x/v0.1.0/latest.json");
        assert!(release.version.pre.is_empty());
    }

    #[test]
    fn the_prerelease_channel_offers_the_newest_of_both_that_has_a_manifest() {
        let release = newest(&listing(), true).unwrap().unwrap();
        // Not pre11 (no manifest yet) or pre12 (a draft), and pre10 is after pre9.
        assert_eq!(release.tag, "v0.2.0-pre10");
        assert!(!release.version.pre.is_empty());
        // An official release that follows the pre-releases wins.
        let with_official = listing().replace("v0.1.0\"", "v0.2.0\"");
        assert_eq!(newest(&with_official, true).unwrap().unwrap().tag, "v0.2.0");
    }

    #[test]
    fn no_qualifying_release_is_no_update_and_a_wrong_answer_is_an_error() {
        assert_eq!(newest("[]", true).unwrap(), None);
        assert_eq!(
            newest(r#"[{"tag_name":"v1.0.0","assets":[]}]"#, false).unwrap(),
            None
        );
        assert!(newest(r#"{"message":"API rate limit exceeded"}"#, false).is_err());
    }
}
