// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Check 4 of plan §18.1: a change to user-facing code updates the handbook in the same pull
//! request, or says in a `Docs:` commit trailer why it needs no docs.

/// Paths whose changes users can see or feel (plan §18.1, check 4).
const USER_FACING: &[&str] = &["crates/engine/", "ui/", "apps/", "server/"];

pub struct Commit {
    pub id: String,
    pub files: Vec<String>,
    pub message: String,
}

/// The commits that break the rule, as "id subject" lines. A range that changes anything in
/// `handbook/` passes as a whole: the docs may come in a commit of their own.
pub fn missing_docs(commits: &[Commit]) -> Vec<String> {
    let touches_handbook = commits
        .iter()
        .any(|c| c.files.iter().any(|f| f.starts_with("handbook/")));
    if touches_handbook {
        return Vec::new();
    }
    commits
        .iter()
        .filter(|c| {
            c.files
                .iter()
                .any(|f| USER_FACING.iter().any(|p| f.starts_with(p)))
        })
        .filter(|c| !c.message.lines().any(|line| line.starts_with("Docs: ")))
        .map(|c| {
            let subject = c.message.lines().next().unwrap_or("");
            format!("{} {subject}", &c.id[..c.id.len().min(10)])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(files: &[&str], message: &str) -> Commit {
        Commit {
            id: "0123456789abcdef".into(),
            files: files.iter().map(|f| f.to_string()).collect(),
            message: message.into(),
        }
    }

    #[test]
    fn user_facing_change_needs_handbook_or_trailer() {
        let bare = commit(&["ui/src/main.ts"], "UI: new button\n");
        assert_eq!(missing_docs(&[bare]), ["0123456789 UI: new button"]);

        let trailer = commit(
            &["crates/engine/src/lib.rs"],
            "Engine: refactor\n\nDocs: none needed (internal refactor)\n",
        );
        assert!(missing_docs(&[trailer]).is_empty());

        let with_docs = [
            commit(&["ui/src/main.ts"], "UI: new button\n"),
            commit(
                &["handbook/src/content/docs/x.md"],
                "Handbook: the button\n",
            ),
        ];
        assert!(missing_docs(&with_docs).is_empty());
    }

    /// A What's new fragment (`handbook/changes/`, #408) is a handbook change.
    #[test]
    fn a_changes_fragment_counts_as_a_handbook_change() {
        let with_fragment = [
            commit(&["ui/src/main.ts"], "UI: new button\n"),
            commit(&["handbook/changes/12-new-button.md"], "Handbook: entry\n"),
        ];
        assert!(missing_docs(&with_fragment).is_empty());
    }

    #[test]
    fn other_paths_need_nothing() {
        let c = commit(&["crates/io-gp/src/lib.rs", "docs/PLAN.md"], "Importer\n");
        assert!(missing_docs(&[c]).is_empty());
    }
}
