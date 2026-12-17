// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The handbook's generated pages and checks (plan §18.1).
//!
//! ```text
//! docgen write                 # rewrite the generated pages (reference, What's new), the
//!                              # UI's generated TypeScript (engine::typescript, #376) and the
//!                              # architecture map docs/architecture.md (#380) and the diagram of
//!                              # the developers page (#456)
//! docgen check [--strict]      # fail if they are out of date or a crate breaks its layer
//!                              # rules (ADR 0009); list German pages missing or behind
//! docgen mark PAGE...          # German PAGE follows its English page as of now (`source:`)
//! docgen release X.Y.Z         # move handbook/changes/*.md under a version of What's new
//! docgen trailers BASE [HEAD]  # fail if a commit changes the app without handbook or Docs: trailer
//! ```
//!
//! Generated pages are built from the code's own metadata (e.g. [`io_gp::FORMATS`]), so they
//! can't go stale: CI runs `docgen check` and fails when a page differs from what `write` would
//! produce.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, bail};
use clap::{Parser, Subcommand};

mod architecture;
mod diagram;
mod layers;
mod pages;
mod sound_types;
mod trailers;
mod translations;
mod whatsnew;

#[derive(Parser)]
#[command(about = "Generated handbook pages and handbook checks (plan §18.1)")]
struct Args {
    /// The repository's root folder (default: the one this tool was built in).
    #[arg(long)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Rewrite the generated pages and the UI's generated TypeScript files.
    Write,
    /// Release a version: move the entries in `handbook/changes/` under its heading on the
    /// What's new page and delete the files.
    Release {
        /// The version, such as 0.1.0.
        version: String,
        /// The release date (default: today, UTC), such as 2026-12-31.
        #[arg(long)]
        date: Option<String>,
    },
    /// Fail if a generated page or TypeScript file is out of date or a crate breaks the layer rules of ADR 0009.
    /// Also list the German handbook pages that are missing or behind their English page, and
    /// the app messages without a German text.
    Check {
        /// Fail on any of those gaps as well (for release builds, plan §18.1 check 6).
        #[arg(long)]
        strict: bool,
    },
    /// Record that German pages follow their English page as of its last commit: sets their
    /// `source:` front matter line. Run it after bringing a page up to date.
    Mark {
        /// Pages relative to the docs folder, such as how-to/enter-tab.md.
        #[arg(required = true)]
        pages: Vec<String>,
    },
    /// Fail if a commit in BASE..HEAD changes user-facing code, the range changes nothing in
    /// handbook/, and the commit has no `Docs:` trailer.
    Trailers {
        base: String,
        #[arg(default_value = "HEAD")]
        head: String,
    },
}

fn main() -> Result<()> {
    let args = Args::parse();
    let root = args
        .root
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let docs = root.join("handbook/src/content/docs");
    match args.command {
        Cmd::Write => write_pages(&root, &docs)?,
        Cmd::Mark { pages } => {
            for line in translations::mark(&root, &docs, &pages)? {
                println!("{line}");
            }
        }
        Cmd::Release { version, date } => {
            let date = date.unwrap_or_else(whatsnew::today);
            let moved = whatsnew::release(&root, &version, &date)?;
            println!("{moved} entries moved to {version} ({date})");
            write_pages(&root, &docs)?;
        }
        Cmd::Check { strict } => {
            let mut stale = Vec::new();
            for page in pages::generated(&root)? {
                let path = docs.join(&page.path);
                // Git on Windows may check the pages out with CRLF line endings.
                let current = std::fs::read_to_string(&path).map(|t| t.replace("\r\n", "\n"));
                if current.ok().as_deref() != Some(page.text.as_str()) {
                    stale.push(page.path);
                }
            }
            let metadata = cargo_metadata(&root)?;
            for (path, text) in repository_files(&root, &metadata)? {
                let current =
                    std::fs::read_to_string(root.join(&path)).map(|t| t.replace("\r\n", "\n"));
                if current.ok().as_deref() != Some(text.as_str()) {
                    stale.push(path);
                }
            }
            let mut gaps = 0;
            for page in pages::untranslated(&docs)? {
                println!("not translated into German yet: {page}");
                gaps += 1;
            }
            let german = pages::german_pages(&root, &docs)?;
            for (page, gap) in translations::gaps(&root, &docs, &german)? {
                println!("{}", gap.describe(&page));
                gaps += 1;
            }
            for message in pages::untranslated_messages(&root.join("ui"))? {
                println!("app message not translated into German yet: {message}");
                gaps += 1;
            }
            let layer_problems = layers::check(&metadata);
            if !layer_problems.is_empty() {
                bail!(
                    "crate layer rules (ADR 0009; layers in each Cargo.toml, rules in the \
                     workspace Cargo.toml):\n{}",
                    layer_problems.join("\n")
                );
            }
            println!("crate layers follow ADR 0009");
            if !stale.is_empty() {
                bail!(
                    "generated files are out of date: {}\nrun `cargo run -p docgen -- write` and commit the result",
                    stale.join(", ")
                );
            }
            println!("generated pages and TypeScript files are up to date");
            if strict && gaps > 0 {
                bail!("{gaps} German translation gaps (listed above); `--strict` fails on them");
            }
        }
        Cmd::Trailers { base, head } => {
            let range = format!("{base}..{head}");
            let ids = git(&root, &["rev-list", "--no-merges", &range])?;
            let mut commits = Vec::new();
            for id in ids.lines() {
                let files = git(
                    &root,
                    &["diff-tree", "--no-commit-id", "--name-only", "-r", id],
                )?;
                let message = git(&root, &["log", "-1", "--format=%B", id])?;
                commits.push(trailers::Commit {
                    id: id.to_string(),
                    files: files.lines().map(str::to_string).collect(),
                    message,
                });
            }
            let missing = trailers::missing_docs(&commits);
            if !missing.is_empty() {
                bail!(
                    "these commits change the app but neither the handbook nor a `Docs:` trailer \
                     says why no docs are needed (plan §18.1, check 4):\n{}",
                    missing.join("\n")
                );
            }
            println!("{} commits in {range}: handbook rule met", commits.len());
        }
    }
    Ok(())
}

/// The workspace at `root` as `cargo metadata` describes it.
fn cargo_metadata(root: &Path) -> Result<serde_json::Value> {
    // `cargo run` sets CARGO to the cargo that runs us.
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .current_dir(root)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .output()?;
    if !output.status.success() {
        bail!(
            "cargo metadata: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    serde_json::from_slice(&output.stdout).context("cargo metadata's JSON")
}

/// The UI's folder layers (`LAYERS` in `ui/scripts/import-layers.mjs`, #377), as JSON: the
/// table is JavaScript, so Node reads it, as it does for the import check.
fn ui_layers(root: &Path) -> Result<serde_json::Value> {
    let script = "import { pathToFileURL } from 'node:url';\n\
                  const { LAYERS } = await import(pathToFileURL(process.argv[1]).href);\n\
                  console.log(JSON.stringify(LAYERS));";
    let output = Command::new("node")
        .args(["--input-type=module", "-e", script])
        .arg(root.join("ui/scripts/import-layers.mjs"))
        .output()
        .context("running node to read ui/scripts/import-layers.mjs (is Node installed?)")?;
    if !output.status.success() {
        bail!(
            "reading ui/scripts/import-layers.mjs: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    serde_json::from_slice(&output.stdout).context("the UI layers' JSON")
}

/// The generated files outside the handbook, as (path relative to `root`, text): the UI's
/// TypeScript (#376, #444, #458), the architecture map (#380) and its diagram for the developers page (#456).
fn repository_files(root: &Path, metadata: &serde_json::Value) -> Result<Vec<(String, String)>> {
    let mut files: Vec<(String, String)> = engine::typescript::files()
        .into_iter()
        .map(|(path, text)| (path.to_string(), text))
        .collect();
    files.push((player::typescript::PATH.to_string(), sound_types::file()));
    files.push((
        downloads::typescript::PATH.to_string(),
        sound_types::decls_file(
            downloads::typescript::SOURCE,
            downloads::typescript::decls()
                .into_iter()
                .map(|d| (d.docs, d.decl)),
        ),
    ));
    files.push((
        workspace::typescript::PATH.to_string(),
        sound_types::decls_file(
            workspace::typescript::SOURCE,
            workspace::typescript::decls()
                .into_iter()
                .map(|d| (d.docs, d.decl)),
        ),
    ));
    let ui_layers = ui_layers(root)?;
    files.push((
        architecture::PATH.to_string(),
        architecture::page(metadata, &ui_layers),
    ));
    let (crates, ui) = architecture::bands(metadata, &ui_layers);
    files.push((diagram::PATH.to_string(), diagram::svg(&crates, &ui)));
    Ok(files)
}

fn write_pages(root: &Path, docs: &Path) -> Result<()> {
    for page in pages::generated(root)? {
        let path = docs.join(&page.path);
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(&path, &page.text).with_context(|| format!("writing {}", path.display()))?;
        println!("wrote {}", page.path);
    }
    for (path, text) in repository_files(root, &cargo_metadata(root)?)? {
        std::fs::write(root.join(&path), text).with_context(|| format!("writing {path}"))?;
        println!("wrote {path}");
    }
    Ok(())
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").current_dir(root).args(args).output()?;
    if !output.status.success() {
        bail!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(String::from_utf8(output.stdout)?)
}
