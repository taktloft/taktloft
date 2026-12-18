# Taktloft: instructions for Claude

Taktloft is the product name (decided 2026-11-09). The repository is `taktloft` (renamed from
`gp-studio` on 2026-11-09). "GP Studio" was the working title; don't use it in new text.

Songs in `bench/corpus/` are private and git-ignored: never commit, quote or upload them.
That includes their file names, track names and section names; `gpstat` hides track names
unless given `--names`.

If this file (or any other Markdown file) describes the code differently from how the code is,
the code is right: follow the code, and correct the file in the same pull request (#634). The
rules for how to work stay rules.

## Before you start: say it back, and mock up UI changes (owner, 2026-12-17)

- **Say the request back first.** Before acting on a request, describe it back to the owner in
  your own words, then list your **top three assumptions** (the ones that would change the
  result most if wrong). Put both into the issue the work starts from, so the pull request can
  be checked against them. If an assumption is doubtful, ask before building (#626).
- **A UI change starts with at least three mock-ups**, genuinely different, and at least one
  of them thinks outside the box: rethink the task for the best experience (fewer steps,
  direct manipulation, no dialog at all) instead of rearranging the obvious layout. Put them
  into the issue (images under `docs/design/issues/<n>/`), say which you recommend and why, and
  build only once the owner's choice is in the issue. Every mock-up, and the built UI, must
  work in edge cases: the smallest and largest interface size, browser zoom and small windows
  (nothing cut off without a way to reach it, no overlap, controls still clickable); show
  those cases in the mock-ups and check them in the browser tests (#627, #629):
  `ui/scripts/edges.mjs` drives every panel and the main dialogs through window sizes ×
  interface sizes (320×256 up to 2560×1440, 80–200 %) and fails on controls that are cut off
  or covered; a new panel or dialog is added to it.

## GitHub issues are the ground truth (owner, 2026-11-28)

**Planning and project documentation live in GitHub issues and milestones**: what is to be
done, why, its status, order and priority, and open decisions. Markdown files never repeat
them (no task lists, status tables, milestone goals or lists of open questions in `.md` files);
they link to the issue instead (`#n`). If a Markdown file and an issue disagree, the issue is
right: correct or remove the Markdown, don't edit the issue to match it.

What stays in Markdown, because it isn't planning: lasting decisions and architecture
(`docs/PLAN.md`, `docs/adr/`), each with a link to the issue where it was decided; research
facts (`knowledge/`); the user handbook (`handbook/`); build and contributor instructions.

- **Labels and milestones** (plan §17): issues labelled `roadmap` with a priority
  (`priority: high/medium/low`), an `area: …` label and, for Guitar Pro parity items,
  `gp-parity`; open decisions are labelled `decision`. Milestones are named `Mnn` (two digits)
  in build order, so sorting by name gives the order; no "phases". New planned issues become
  sub-issues of their milestone's tracking issue (`epic`).
- **Every request in chat to fix a bug or build a feature starts as an issue.** Before writing
  code: search for an existing issue (`gh api -X GET search/issues -f q='repo:taktloft/taktloft
  is:issue <terms>'`); if there is none, create one (type Bug, Feature or Task; labels and
  milestone as above) that says what is expected, what happens now and when it is done. Then
  implement it on a branch and open a pull request whose description says `Closes #n`, so
  merging the pull request closes the issue. One pull request may close several issues; name
  each.
- **Read the whole issue before you start: its body and every comment.** Comments hold the
  owner's later decisions (a chosen mock-up, changed scope, a bug that is no longer one), and
  they overrule the body. Also follow the issues and branches the comments point to.
- **Keep the issue current while you work:** findings, changed scope and decisions go into the
  issue (body or comment), not only into the chat or the pull request. Work found along the way
  becomes its own issue.

## Code

- Rust workspace: `crates/*`, `tools/*`. Conventions in `docs/PLAN.md` §8; spike results as
  ADRs in `docs/adr/`.
- **CI runs the checks on every pull request** (see "Git" below), so you don't have to run all
  of them locally before pushing: build and test what you change while you work, push, and let
  CI run the rest. `./build.sh check` (Windows: `.\build.ps1 check`) is the same set, to
  reproduce a CI failure or when you want the answer sooner. It builds
  and type-checks the UI first (the desktop app embeds it) and checks its import rules
  (`ui/scripts/importrules.mjs`), then runs `cargo fmt --all`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (also
  imports every file in `bench/corpus/`), the docgen checks (also the crate layer rules of
  ADR 0009), `cargo deny check` and the browser tests against `tools/devserver` (ADR 0004).
  CI runs the same through the same scripts; keep `build.sh` and `build.ps1` in step.
- **Browser tests** (#628): `ui/scripts/uitests.mjs` runs them all, each against a fresh
  devserver (`./build.sh uitest`, or `node scripts/uitests.mjs keyboard panels` in `ui/` for a
  few). It lists every script in `ui/scripts/` as a test (with its devserver arguments) or as a
  helper or tool; a new script goes into that list, and a new test runs on every pull request.
  A test that fails on `main` and can't be fixed at once goes into `ui/scripts/quarantine.txt`
  with its issue; that list may only shrink (CI fails when a pull request adds a line).
- `build.sh` prints one line per step; each step's full output is in `target/check/<step>.log`.
  When a step fails it prints the lines that matter (errors, failed tests, the failing browser
  test) and the log's path: read that summary, then the log if you need more (`grep`, `tail`);
  don't re-run the check or add `--verbose` just to see more output (#406).
- File size limits (a session re-reads every file it has read): `size-limits.toml` holds the
  limits and the baseline of files that are over them; `build.sh check` runs the check
  (`tools/sizecheck`) and a hook warns after each edit (#404). Split a file, don't raise a cap.
- Screenshots and measurements of corpus songs stay on this machine: never commit or share
  them (`ui/scripts/screenshots.mjs` only takes the demo song).
<!-- REUSE-IgnoreStart -->
- Every new source file starts with SPDX lines (`SPDX-FileCopyrightText: <year> Taktloft
  contributors`, `SPDX-License-Identifier: GPL-3.0-or-later`), plan §4.2, #558. Never a
  personal name in the copyright line of a new file, and don't copy one from other files'
  headers. Existing files that carry one stay as they are (owner, 2026-12-13); don't change
  them.
<!-- REUSE-IgnoreEnd -->

## Git: branches and pull requests, never `main`

The repository is public (owner, 2026-12-12, #254). The ruleset "Protect main" makes GitHub
enforce part of these rules: changes reach `main` only through a pull request, merged by
squash (the only allowed method), and `main` can't be force-pushed or deleted. The rest holds
because you follow it. Agent sessions push with the owner's token, so GitHub can't tell your
pushes from the owner's.

- Never commit to or push to `main`. Work on a branch, push it and open a pull request; once
  checks pass, it is merged (see the next rule).
- **When you may merge your own pull request** (owner, 2026-11-16; risk-routed since
  2026-12-17, #632): only when all of these hold. Otherwise leave it open and say why. Pull
  requests into `neural-sound` follow the same rule.
  - CI on the pull request has passed (below), and the change does what it should (tried, not
    assumed).
  - The **merge guard** passed (`merge-guard.yml`, `scripts/mergeguard.mjs`): the description
    closes an issue, the branch contains the latest `main`, and the pull request is low-risk.
    It routes to the owner a pull request that touches CI, build or release scripts, `deny.toml`,
    `size-limits.toml`, licensing, `CLAUDE.md` or `.claude/`, the file formats (`io-native`,
    `io-gp`) or the audio thread (`crates/audio`), adds `unsafe` code, or changes more than 800
    lines (without generated files, lockfiles, tests and change notes). Those wait for the
    owner's label `owner-approved`. **Never set, or ask a tool to set, that label yourself**:
    you push with the owner's token, so GitHub can't tell your label from theirs; that is why
    this rule holds. A pull request too large for the cap is better split.
  - An **independent verifier** has checked it: a fresh session (preferably another model)
    runs the `verify-pr` skill (`.claude/skills/verify-pr/`), which checks the pull request
    against its issue's "Done when" and the restated assumptions without editing the branch,
    and comments its verdict. The verdict is advice, not a gate: weigh what it finds, fix
    what is right, and say in the pull request why you merge despite a finding.
- **CI runs on every pull request** (owner, 2026-12-13, #536; it is free for a public
  repository, so it replaces the local check of the private-repository time, #359).
  `ci.yml` runs the checks on Linux (`./build.sh check`'s steps; the browser tests in jobs of
  their own, `uitest-build` and four `uitest` shards running in parallel) and the tests on
  Windows (clippy and the browser tests on Windows only in the nightly run: a cold Windows
  build is slow), and builds a **Windows exe** (a folder with the sounds, artifact
  `taktloft-windows-exe`) and a **Linux AppImage** (`taktloft-linux-appimage`), no installers,
  for trying the change (#584). The nightly run on `main` stays, and runs the same when `main`
  has changed since the last run that tested it. Say in the pull request what you tried by
  hand. CI itself comments with the links to the artifacts (one comment, edited with every
  push, #638), so say what the owner can try there, but don't paste links. A push to a pull request
  cancels its running checks.
- **Releases are made by the owner** in GitHub's web interface: publishing one (the tag is
  its version, `v1.2.3`) builds the installers and attaches them (`release.yml`, #585).
  Don't publish a release or push a version tag unless asked.
- Never force-push, rewrite pushed history or delete remote branches. To fix a pushed commit,
  add a new commit.
- **Sign off every commit** (DCO, owner 2026-12-11, #501): a `Signed-off-by` trailer. This
  holds for agent sessions too, and it is what the pull request template's checklist asserts
  (`CONTRIBUTING.md`, "Sign your commits (DCO)"). **The commit's author and the sign-off carry
  the name of the person operating the agent** (owner, 2026-12-11), never the agent's: the DCO
  is that person's certification. The agent stays visible in the `Co-Authored-By` trailer.
  - **Who the person is:** the GitHub user the session's API token belongs to (`gh api user`).
    Name: its `name` (their natural name) if set, otherwise its `login`. Email: its public
    `email` if set, otherwise `<id>+<login>@users.noreply.github.com`; never use a private
    address. If `gh api user` gives no answer, ask.
  - **On the person's own machine** (their git identity is theirs): plain `git commit -s`.
  - **In a cloud session** (git identity `Claude <noreply@anthropic.com>`, commits signed with
    the session's key): leave the committer as it is, because the signature is only
    "Verified" on GitHub, and the session's stop hook only accepts it, for that committer
    email. Set the author and add the sign-off by hand; `-s` would write the *committer*
    (the agent) as the signer:

    ```bash
    git commit --author="Name <email>" --trailer "Signed-off-by=Name <email>" -m "…"
    ```

    Don't follow the stop hook's `--reset-author` advice for this: it would make the agent the
    author. Don't override `user.name`/`user.email` for the committer either.
  - If an unpushed commit lacks the sign-off, amend it (`git commit --amend`, with the
    options above in a cloud session); never rewrite pushed history for it.
- After opening a pull request, wait for its CI run and fix what fails with a new commit
  (never skip or weaken a check to get green). At the start of a session look at the latest
  nightly run on `main` (`gh run list --workflow ci.yml --branch main --limit 3`, `gh run
  view`) and, if it failed, fix it on a branch like any other change (or file an issue if it
  is more than a small fix).

## Neural sound experiment: branch `neural-sound`, not `main`

The learned guitar sound (a model that turns tab notes into a DI signal; plan §12.3) is
explored on the long-lived branch `neural-sound`, next to `main`. It is merged into `main` only
if it proves useful.

- Everything for it (`ml/`, `tools/gpnotes`, training code, models, experiments) goes on
  feature branches cut from `neural-sound`, with pull requests into `neural-sound`
  (`gh pr create --base neural-sound`), never into `main`. The rules above apply the same way.
- `main` carries on with the rest of Taktloft. To bring its changes into `neural-sound`, merge
  `main` into it through a pull request; never rebase or force-push either branch.
- Research for it goes into the vault as usual. Vault notes and plan entries can go to
  `main` too (so `main` knows what is being explored); code and experiment results stay on
  `neural-sound`.
- The training data is private, like `bench/corpus/`: the band's recordings, tabs and
  everything derived from them stay outside the repository. That includes the dataset, its
  config, reports, plots and audio, and song, track and member names in code or docs.

## Documentation: every user-facing change updates the handbook

Taktloft is for people who don't know it yet, so the user handbook (`handbook/`, set up at the
start of M01) is part of every feature. Details in `docs/PLAN.md` §18.1.

- A change that users can see or feel (command, shortcut, setting, behaviour, file format,
  server API, self-hosting) is not done until the handbook describes it, in the same commit.
- **How a handbook page is written** (owner, 2026-12-17, #644). Every time you edit a page,
  check the whole page against these rules, not just your change, and rework it if it breaks
  one:
  - **Answers first.** The page opens with what most readers came for (what it is, the
    common task, the key to press); details, special cases and options come after.
  - **Say each thing once.** A feature is explained on one page; other pages link there
    instead of repeating it.
  - **Only what is.** Describe Taktloft as it is now: no history ("now", "no longer", "since
    version …", "older versions", "a new version changed …") and nothing it doesn't do. The one
    exception is a feature on the roadmap: name it briefly and link its issue. History belongs
    in *What's new* alone.
  - **Users and developers apart.** User pages are for people who install and use Taktloft;
    building from source, the code, architecture and how the handbook is made go in the
    *Developers* section.
- Reference pages are generated (`tools/docgen`); change the code's metadata, not the
  generated page.
- **What's new: one small file per change** (#408). Add `handbook/changes/<issue>-<slug>.md`
  with the front matter `issue:`, `added:` (today, `YYYY-MM-DD`; add `THH:MM` UTC to order
  entries of one day) and optionally `area:`, then the entry's text as it should read on the
  page (no leading `- `), written like the entries on the page. The page
  `whats-new/index.md` is not in the repository (git-ignored): every handbook build writes it
  (`scripts/whats-new.mjs`, #665) from the entries and the release tags, so never edit or read
  it, and never move, rename or delete an entry when releasing. A fragment counts as a handbook
  change for the `Docs:` trailer check. Publishing a release in GitHub is all a release needs
  for the page: the new version becomes its first section.
- **A feature changes the English handbook only** (#407). Don't edit the German pages
  (`handbook/src/content/docs/de/`) with a feature, and don't ask for German in the `Docs:`
  trailer: they are brought up to date in one batch before 1.0 (M09, #255). Each German page's
  `source:` front matter line names the commit of the English page it follows; `docgen check`
  lists German pages that are missing or behind, with the English commits since (information in
  `build.sh check`; `--strict` fails on gaps, for release builds). After translating a page,
  `cargo run -p docgen -- mark <page>` records the new source. The app's messages
  (`ui/messages/de.json`) are separate: see the last bullet of this section.
- If a user-facing change really needs no docs, say why in a commit trailer:
  `Docs: none needed (<reason>)`.
- Never leave the handbook describing old behaviour: when you change behaviour, search the
  handbook for the old one.
- No hard-coded user-visible text in the app: every string goes through the message catalog
  (`ui/messages/`, Paraglide; English is the source; German is required from 1.0). Write English first; add German when
  you can, but never block on it before 1.0.

## Knowledge vault: update it whenever you do research

`knowledge/` is the project's research memory. Its conventions and index are in
`knowledge/README.md`.

**The repository is public (#254), so the vault is public too: never add sensitive information
to it** (owner, 2026-12-12, #546). That is: no business strategy or figures (pricing, costs,
revenue), no legal assessments (trademark analysis, naming candidates), no personal data, nothing
derived from private songs, recordings or training data, no credentials or local paths. Research
that needs any of that stays outside the repository; the plan records the decision only. When in
doubt, leave it out and ask.

A hook (`.claude/hooks/vault-reminder.sh`) adds a reminder after every
web search, web fetch and research subagent; act on it, don't ignore it.

**Research** means learning anything from outside this repository: web searches, reading web
pages, docs, specs, licences or other projects' source code, comparing tools and libraries,
checking names, domains, prices or trademarks, and measuring things (benchmarks, timing other
apps). Reading this repository's own code is not research.

Whenever you do research, in any task and however small:

1. **Before:** check the vault (index plus `grep -ri <term> knowledge/`). Start from what is
   already known; only look up what is missing, out of date or unverified.
2. **After, before you finish the task:** write what you learned into the vault, following
   `knowledge/README.md`: update the matching note or create one from `_template.md`, give
   every fact a source, a date and a confidence (verified / reported / unverified), record
   dead ends, and update the index.
3. **Whenever you edit a note, review the whole note**, not just your addition. Your call,
   no need to ask:
   - **Still current?** Correct facts that are outdated, contradicted or superseded (by your
     findings, the code or the plan), with a changelog line. Facts that could have changed
     and you can't check now get flagged as "unchecked since <date>", not deleted silently.
   - **Too long or too detailed?** If the note has grown long or is buried in detail that no
     longer matters for a decision, condense it to what's relevant: keep conclusions,
     numbers that decisions rest on, sources and dead ends; drop superseded intermediate
     results and step-by-step logs (git history keeps them). Shorten the index row too.
4. **Subagents:** their findings go into the vault too. Ask them to return sources and dates,
   then write the notes yourself.
5. **Facts in the vault, decisions in the plan, work in issues.** If the research changes or
   supports a decision, update `docs/PLAN.md` as well and link it to the note; if it changes
   planned work, update the issue.
6. **Report it:** end your reply by listing the vault notes you created or changed, and say
   which ones you corrected or condensed.
