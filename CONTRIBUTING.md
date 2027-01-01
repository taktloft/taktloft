<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Contributing to Taktloft

Thank you for looking. Taktloft is young and moves fast, so a few ground rules keep it easy to
review. [`README.md`](README.md) says what the project is; this file says how to work on it.

## Start with an issue

Planning lives in GitHub **issues and milestones**, not in Markdown files. Before you write
code, search the [issues](https://github.com/taktloft/taktloft/issues) for your topic; if there
is none, open one (the forms ask what you expect, what happens now and when it is done) and say
that you would like to work on it. That avoids two people building the same thing, or
something that doesn't fit the plan ([`docs/PLAN.md`](docs/PLAN.md), decisions in
[`docs/adr/`](docs/adr/README.md)).

If an issue has comments, read them all: later decisions there overrule the first text.

## Build and check

Setup and commands are in the [README](README.md#building). CI runs all checks on every pull
request, so you don't have to run everything first; to get the answer sooner, or to reproduce
a failure, run the whole check locally:

```sh
./build.sh check        # Windows: .\build.ps1 check
```

It formats, lints, runs the Rust tests and the browser tests, and checks the handbook and
licences. Its output goes to `target/check/<step>.log`; a failing step prints the lines that
matter.

## What CI does with your pull request

- **Checks** on Linux (the steps of `./build.sh check`; every browser test of `ui/scripts/`,
  in eight shards that run in parallel) and the tests on Windows. Windows also runs clippy and
  the browser tests every night, and the performance comparison runs then too. Fix what fails with a new commit.
- **Mutation testing** of the code you changed in `model`, `timing`, `playback`, `io-gp` and
  `document` (`scripts/mutants.mjs`, #630): each surviving mutant (a change to your code the
  tests still pass) is listed in the job summary and fails the job. Add a test that catches
  it, or, if it makes no observable difference, exclude it in `.cargo/mutants.toml` with the
  reason and say why in the pull request. The job stops after 15 minutes; the nightly run tests
  what is left.
- **Merge guard** (`merge-guard.yml`): the description closes an issue (`Closes #n`) that says
  when it is done ("Done when"), every commit is signed off by its author (below), and changes to
  CI, build scripts, licensing, the file formats or the audio thread, new `unsafe` code or more
  than 800 changed lines wait for the maintainer's approval.
- **Programs to try the change with:** CI comments on the pull request with links to the
  artifacts `taktloft-windows-exe` (unpack the folder, start `taktloft-desktop.exe`) and
  `taktloft-linux-appimage`, and edits that comment with every push (#638). The run's page
  lists them too; for a pull request from a fork that is the only place. They aren't installers and aren't signed; Windows asks once
  before it starts an unknown program.
- The first run of a pull request from a fork, if you haven't contributed before, waits until
  a maintainer approves it. It runs with a read-only token and no secrets.
- Releases (with installers) are made by the maintainer; you don't need to do anything for
  them.

## Pull requests

- Work on a branch (from your fork), never on `main`. Branch from `main`; one change per pull
  request.
- The description says what changes and why, and **`Closes #n`** for the issue it finishes.
- Don't force-push over a branch other people have fetched; add commits instead.
- Keep files small: `size-limits.toml` holds the limits, and `./build.sh check` enforces them.
  Split a file rather than raise a cap.

## Sign your commits (DCO)

Taktloft uses the [Developer Certificate of Origin](https://developercertificate.org/), not a
CLA. Add a `Signed-off-by` line to every commit with `git commit -s`; it says you wrote the
change or have the right to submit it under the project's licence.
If your tool commits for you in an environment that signs commits with its own identity (for
example a cloud coding session), keep that committer, but make yourself the author and add the
line yourself: `git commit --author="Name <email>" --trailer "Signed-off-by=Name <email>"`.
The merge guard checks that the sign-off carries the email of the commit's author (merge commits
are skipped).

## What a change needs

<!-- REUSE-IgnoreStart -->
- **Licence header.** Every new source file starts with SPDX lines:
  `SPDX-FileCopyrightText: 2026 Taktloft contributors` (use the year you create the file) and
  `SPDX-License-Identifier: GPL-3.0-or-later` (the handbook is `CC-BY-4.0`). You keep the
  copyright in your contribution; the shared line just means no one has to name individuals in
  every file. Code you copy from elsewhere keeps its own licence and notice;
  only GPL-compatible code and content (no non-commercial or no-derivatives licences).
<!-- REUSE-IgnoreEnd -->
- **Handbook.** A change users can see or feel (a command, shortcut, setting, behaviour, file
  format) is not done until the handbook (`handbook/`) describes it in English and German, and it adds a
  small file `handbook/changes/<issue>-<slug>.md` for the What's new page; see
  [`CLAUDE.md`](CLAUDE.md) for the details. Reference pages are generated by `tools/docgen`:
  change the code's metadata, not the page. The writing rules are in
  [`.claude/skills/handbook/`](.claude/skills/handbook/SKILL.md), for people too. If you don't
  write German, say so in the pull request and the maintainer adds it.
- **Messages.** No hard-coded user-visible text: strings go through the message catalog in
  `ui/messages/`, in English (the source) and German.
- **Tests.** New behaviour comes with a test (Rust unit tests, or a browser test in
  `ui/scripts/` for the interface, listed in `ui/scripts/uitests.mjs`). Interface changes
  also hold up in `ui/scripts/edges.mjs` (small windows, browser zoom, interface sizes).
- **No private material.** Never commit songs you don't have the right to share, recordings
  or screenshots of them. Screenshots in the repository show the built-in demo song only
  (`ui/scripts/screenshots.mjs`). `bench/corpus/` is git-ignored for that reason.

## Security

Report vulnerabilities privately, see [`SECURITY.md`](SECURITY.md).

## Licence

By contributing you agree that your contribution is licensed under the project's licence,
GPL-3.0-or-later (the handbook: CC-BY-4.0); see [`COPYING`](COPYING) and [`LICENSE`](LICENSE).
The name and logo are not licensed: [`TRADEMARKS.md`](TRADEMARKS.md).
