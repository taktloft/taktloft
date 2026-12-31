# Taktloft: instructions for Claude

Taktloft is the product name (decided 2026-11-09). The repository is `taktloft` (renamed from
`gp-studio` on 2026-11-09). "GP Studio" was the working title; don't use it in new text.

Songs in `bench/corpus/` are private and git-ignored: never commit, quote or upload them.
That includes their file names, track names and section names; `gpstat` hides track names
unless given `--names`.

If this file (or any other Markdown file) describes the code differently from how the code is,
the code is right: follow the code, and correct the file in the same pull request (#634). The
rules for how to work stay rules.

## How a task runs: confirm first, then through to the end (owner, 2026-12-18, #670)

The owner's confirmation comes at the start; after that the work runs through to a merged (or
owner-routed) pull request without the owner having to step in.

1. **Say the request back first, in chat.** Before acting on a request, describe it back to the
   owner in your own words and list your **top three assumptions** (the ones that would change
   the result most if wrong) (#626). Don't create an issue, branch or code yet: wait until the
   owner has confirmed them in chat or corrected them, and told you to go ahead.
2. **Then the issue.** Create the issue (or update the existing one, see "GitHub issues are the
   ground truth") with the confirmed restatement, the confirmed assumptions and what "done"
   means, so the pull request can be checked against them.
3. **Then build, if asked.** Implement it when the owner asked for that, in the first request
   or in the confirmation; otherwise stop at the issue.
4. **Then see the pull request through without waiting to be asked:**
   - Subscribe to its activity (`subscribe_pr_activity`) as soon as it is open, and fix every
     CI failure with a new commit until CI passes.
   - If the merge rule (see "Git") needs an independent verifier, start it yourself once CI
     has passed (the merge guard fails until `owner-approved` where it routes to the owner;
     that doesn't count): a fresh session (`create_session`, preferably another model than yours) told
     to run the `verify-pr` skill on the pull request. Watch the pull request for its verdict
     comment, fix what is right, and say in the pull request why you leave any finding. The
     verifier posts with the owner's token, so its comment may not arrive as a pull request
     event: also check its session (`get_session`) with a `send_later` check-in.
   - Merge when the merge rule allows it; otherwise say what it waits for (`owner-approved`).

The owner's other checkpoints stay: mock-ups for UI changes (below) and `owner-approved` for
pull requests the merge guard routes to the owner.

### UI changes: mock-ups first (owner, 2026-12-17)

**A UI change starts with at least three mock-ups**, genuinely different, and at least one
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
- **Every request in chat to fix a bug or build a feature starts as an issue**, created once
  the owner has confirmed your restatement (see "How a task runs"). Before writing code:
  search for an existing issue (`gh api -X GET search/issues -f q='repo:taktloft/taktloft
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
  and type-checks and lints the UI first (the desktop app embeds it), checks its import rules
  (`ui/scripts/importrules.mjs`) and runs its unit tests, then runs `cargo fmt --all`,
  clippy (`tools/lintcheck`: every warning fails), `cargo test --workspace` (also
  imports every file in `bench/corpus/`), the docgen checks (also the crate layer rules of
  ADR 0009), `cargo deny check` and the browser tests against `tools/devserver` (ADR 0004).
  CI runs the same through the same scripts; keep `build.sh` and `build.ps1` in step.
- **Stricter lints, with a baseline that only shrinks** (#633): clippy's `unwrap_used`,
  `expect_used`, `dbg_macro`, `todo` (outside tests and `tools/`) and `indexing_slicing` (in
  `crates/io-*`); in `ui/`, `noUncheckedIndexedAccess` and oxlint against unhandled promises.
  The older uses are counted per file in `lint-baseline.json` and `ui/lint-baseline.json`:
  never raise a count or add a file; when you remove uses, lower it (`--update-baseline`, see
  the handbook's build page). Where a panic is right, say why:
  `#[expect(clippy::unwrap_used, reason = "...")]`. Pure logic in `ui/src` gets Vitest tests
  next to it (`*.test.ts`, run by the `ui` step).
- **Property tests** (#636, `proptest`; generated scores in `crates/testgen`): the native
  format's round trip, Guitar Pro → native, edits and undo on the document, and the tempo
  map's conversions. A change that touches one of these invariants adds or extends a
  property, not only examples.
- **Browser tests** (#628): `ui/scripts/uitests.mjs` runs them all, each against a fresh
  devserver (`./build.sh uitest`, or `node scripts/uitests.mjs keyboard panels` in `ui/` for a
  few). It lists every script in `ui/scripts/` as a test (with its devserver arguments) or as a
  helper or tool; a new script goes into that list, and a new test runs on every pull request.
  A test that fails on `main` and can't be fixed at once goes into `ui/scripts/quarantine.txt`
  with its issue; that list may only shrink (CI fails when a pull request adds a line).
- **Property tests in CI** get the same inputs on every pull request and new ones in the
  nightly run (#869), which prints the failing input; repeat it with `PROPTEST_RNG_SEED=<run id>`.
- **Mutation testing** (#630): the CI job `mutants` (`scripts/mutants.mjs`, runs locally too)
  mutates the code a pull request changes in `model`, `timing`, `playback`, `io-gp` and
  `document` and lists the survivors (mutants the tests still pass) in its job summary. On a
  pull request it stops after 15 minutes; the nightly run tests all of them (#869). A
  survivor fails the job: fix it with a test that fails on it, or, if the mutant makes no
  observable difference, exclude it in `.cargo/mutants.toml` with the reason and explain it in
  the pull request (an exclusion needs the owner: the merge guard routes that file).
- `build.sh` prints one line per step; each step's full output is in `target/check/<step>.log`.
  When a step fails it prints the lines that matter (errors, failed tests, the failing browser
  test) and the log's path: read that summary, then the log if you need more (`grep`, `tail`);
  don't re-run the check or add `--verbose` just to see more output (#406).
- New `unsafe` code (plan §8) gets tool coverage in the same pull request (#631): tests the
  sanitizer or Miri job of `.github/workflows/unsafe.yml` runs, and for pure index, length or
  pointer arithmetic behind it a small Kani harness (`#[cfg(kani)] mod proofs`).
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
  2026-12-17, #632): only when all of these hold. Otherwise leave it open and say why.
  - CI on the pull request has passed (below), and the change does what it should (tried, not
    assumed).
  - The **merge guard** passed (`merge-guard.yml`, `scripts/mergeguard.mjs`): the description
    closes an issue, the branch contains the latest `main`, and the pull request is low-risk.
    It routes to the owner a pull request that touches CI, build or release scripts, `deny.toml`,
    `size-limits.toml`, `.cargo/mutants.toml`, licensing, `CLAUDE.md` or `.claude/`, the file formats (`io-native`,
    `io-gp`, and the score encoding in `crates/document/src/codec/`) or the audio thread (`crates/audio`), adds `unsafe` code, or changes more than 800
    lines (without generated files, lockfiles, tests and change notes). Those wait for the
    owner's label `owner-approved`. **Never set, or ask a tool to set, that label yourself**:
    you push with the owner's token, so GitHub can't tell your label from theirs; that is why
    this rule holds. A pull request too large for the cap is better split.
  - An **independent verifier** has checked it: a fresh session (preferably another model),
    which you start yourself (step 4 of "How a task runs"), runs the `verify-pr` skill
    (`.claude/skills/verify-pr/`). It checks the pull request against its issue's "Done when"
    and the confirmed assumptions without editing the branch, and comments its verdict. The
    verdict is advice, not a gate: weigh what it finds, fix what is right, and say in the pull
    request why you merge despite a finding.
- **CI runs on every pull request** (owner, 2026-12-13, #536; it is free for a public
  repository, so it replaces the local check of the private-repository time, #359).
  `ci.yml` runs the checks on Linux (`./build.sh check`'s steps; the browser tests in jobs of
  their own, `uitest-build` and eight shards running in parallel) and the tests on
  Windows, and builds a **Windows exe** (a folder with the sounds, artifact
  `taktloft-windows-exe`) and a **Linux AppImage** (`taktloft-linux-appimage`), no installers,
  for trying the change (#584). The nightly run on `main` runs the same when `main`
  has changed since the last run that tested it, and what pull requests don't wait for (#869):
  clippy and the browser tests on Windows, `perf`, the mutants a pull request didn't get to,
  random inputs for the property tests, and the security advisories (a pull request checks those
  only when it changes the dependencies). Pull requests build on the caches of `main`; the Rust
  version is pinned in `rust-toolchain.toml`, and updating it is a pull request of its own. Say in the pull request what you tried by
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
- After opening a pull request, subscribe to it and fix what CI reports with a new commit
  (never skip or weaken a check to get green); see "How a task runs". At the start of a
  session look at the latest nightly run on `main` (`gh run list --workflow ci.yml --branch
  main --limit 3`, `gh run view`) and, if it failed, fix it on a branch like any other change
  (or file an issue if it is more than a small fix).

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

## Which rules are checked (#634)

A rule that a check enforces fails the build or the merge guard when it is broken; a new check
gets a row here. `guard` is the merge guard (`scripts/mergeguard.mjs`), `check` a step of
`build.sh check`.

| Rule | Check |
| --- | --- |
| Pull request closes an issue that has a "Done when"; branch contains `main` | guard |
| `owner-approved` for risky paths, `unsafe`, over 800 lines | guard; `unsafe.yml` (#683) |
| Sign-off and author are the operator, not the agent | guard; DCO app (trailer present) |
| German pages only in the translation batch (#255) | guard |
| Only through pull requests, squash, no force-push to `main` | ruleset "Protect main" |
| No corpus file names in changes (local only) | check `corpusnames` |
| SPDX lines | check `reuse` |
| File size limits | check `sizecheck` |
| Crate layer rules; generated reference pages current | check `docgen` |
| Handbook or `Docs:` trailer with user-facing changes | check `docgen` (`docgen trailers`) |
| Browser tests listed; quarantine only shrinks; UI edge cases | check `uitest` (`uitests.mjs`, `edges.mjs`) |
| Lint baselines only shrink | check `clippy` (`lintcheck`), `ui` (`typecheck.mjs`), #678 |
| Changed code is tested | CI `mutants` (#681) |
| Changed drawings are shown (`crates/engine/tests/golden/`) | check `test` (#169) |
| Not clearly slower than the last tested `main` | nightly `perf` (`scripts/perf.mjs`, #174, #869) |

Prose on purpose, because they need judgement or happen outside the repository: confirm
first and the issue workflow, mock-ups, issues as ground truth, seeing the pull request
through, the verifier, never setting `owner-approved`, releases, no force-push to branches,
the product name, corpus track and section names and screenshots, no personal names in new
copyright lines, a property for a touched invariant, `build.sh`/`build.ps1` in step, how
handbook pages are written, the message catalog, the knowledge vault (a hook reminds), the
nightly run.
