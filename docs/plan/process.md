<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Taktloft plan: roadmap rules, platforms, documentation and risks (§17, §18, §20)

Part of [`docs/PLAN.md`](../PLAN.md); same section numbers. Planning itself lives in GitHub
issues and milestones, not here.

## 17. Roadmap: on GitHub

The roadmap is kept in **GitHub milestones and issues**, not in this file (owner, 2026-11-27).

**Milestones.** One naming scheme for everything: `Mnn` with two digits, numbered in the
order they are built, so **sorting by name gives the build order** (on GitHub, in the project
board and here). M01–M03 are done; there are no "phases" any more. Each milestone has a
tracking issue, labelled `epic`, whose sub-issues are its work items and show its progress.

The milestones, their goals, tracking issues and progress are on GitHub
([milestones](https://github.com/taktloft/taktloft/milestones?sort=title&direction=asc)); this
file doesn't list them.

A new milestone between two others takes the next free number and the others move up, so the
order stays visible; rename the GitHub milestone and its tracking issue together.

**Earlier names** (2026-11-27), for ADRs, vault notes and closed issues that use them:

| Earlier | Now |
|---|---|
| Phase 0, spikes S0–S4 | the spikes before M01 |
| M1, M2, M3 | M01, M02, M03 |
| M4 Interop & output | M05 |
| M4.5 Parity: notation and tools | M06 Notation & tools |
| M5 Sound v2 | M07 Sound for every instrument |
| M6 / M6a Audio track (GP level) | M08 Parity gate (the audio track moved to M11, #172) |
| Release readiness | M09 |
| Phase 2a Cloud songs | M10 |
| M6b Audio tracks v2 | M11 |
| Phase 2b Live | M12 |
| Phase 3 Recording & mixing | M13 |
| Later | M99 |

On 2026-12-03 **M04 Clean architecture** was inserted (#371) and M04–M12 moved up to M05–M13;
the column above shows the names since then.

**Labels**
- `roadmap`: every planning item (filter: `is:issue is:open label:roadmap`).
- `priority: high` / `priority: medium` / `priority: low`: **high** blocks its milestone (in the
  parity milestones: needed for the parity gate; Guitar Pro users would leave without it);
  **medium** belongs in the milestone but may slip past M10; **low** is nice to have.
  Change a priority by relabelling the issue. (In #97 these were P1, P2, P3.)
- `gp-parity`: an item from the Guitar Pro 8 gap list of #97; its ID (N1, S8, F4 …) starts the
  title. Facts: [`guitar-pro-feature-gap`](../../knowledge/guitar-pro-feature-gap.md).
- `area: …`: notation, editing, layout & print, import/export, playback, sound, audio tracks,
  collaboration, server, release, infra, docs.
- `decision`: needs an answer from the owner (§21). `owner check`: only the owner can do it
  (listening, Windows, the band's files). `epic`: a milestone's tracking issue.
- Issue types: **Feature** (new capability), **Task** (work that isn't a feature: checks,
  decisions, infrastructure), **Bug**.

**Project board:** [Taktloft roadmap](https://github.com/users/strassan/projects/1) holds every
`roadmap` issue, with the views *Roadmap* (all open items), *Milestones* (the tracking issues
with their progress), *Priority: high / medium / low* (for going through the items one by one
and relabelling them), *Decisions & owner checks* and a *Board* by status. Grouping a view (for
example by milestone) is set in the web UI; the API can't set it.

**Working with it** (owner, 2026-11-28, #309):
- **Issues are the ground truth.** Work, its status, order and priority, and open decisions
  exist only in issues and milestones. Markdown files (this plan, ADRs, vault, READMEs) link to
  them and don't copy them; where they disagree, the issue is right and the file is corrected.
- **Every change starts as an issue**, also one asked for in chat: create it (or find the
  existing one) before the work starts, implement it on a branch, and open a pull request with
  `Closes #n`, so merging closes the issue.
- New planned work becomes an issue with `roadmap`, a priority, an area and a milestone (and a
  sub-issue of the milestone's tracking issue); add it to the project board. An issue's body
  says what Guitar Pro or the plan expects, what exists now and when it is done; findings and
  changes of scope go into the issue. A lasting decision it rests on is recorded in §1 with a
  link to the issue. When an issue is closed, its pull request has updated the handbook (§18.1).

**History** (details in git history and the ADRs): the spikes S0 (GP import), S3 (audio and
plugins), S1 (document store), S2 (layout and rendering), S4 (guitar sound) ran 2026-11-09 to
11-16 (ADRs 0001–0005). **M01 Player** done 2026-11-19 (owner); **M02 Editor core** built
2026-11-20 (modular panels, editing, drum grid, native format, session restore, tabs; ADRs 0006,
0007); **M03 Notation depth** built 2026-11-21 (all GP techniques with playback, chords, lyrics,
grooves, polymeter editing, copy/paste v2, automation; ADR 0008). Their owner checks: #124.


## 18. Platforms, CI, testing and documentation

- **Windows (first):** manual test sessions on the Windows test machine (WASAPI/ASIO, plugins,
  WebView2, keyboard layouts). Code signing before the first public release (#250).
- **Linux (second):** the development machine. Needs `libasound2-dev` (cpal links ALSA), `libdbus-1-dev` (rtkit, #321),
  WebKitGTK 4.1 and GTK 3 development packages, and Node for the UI. WebKitGTK meets the
  keystroke budget even drawing in software; its webview takes about 0.8 s to start.
- **macOS (later):** no Mac available; the code stays portable (#291).
- **CI (public repository, #536):** GitHub-hosted runners are free for public repositories
  ([`github-actions`](../../knowledge/github-actions.md)), so CI is the gate. Every pull request
  runs the checks on Linux (`./build.sh check`'s steps; every browser test, in parallel
  shards, #628) and the tests on Windows, and builds a Windows exe (sounds in the folder) and a Linux AppImage, no installers,
  to try the change (#584). The same runs on `main` after every merge, because
  a pull request is merged without the latest `main` in it and two green ones can break together
  (owner, 2026-12-31, #893; a merge queue is the next step if that happens more than about once a
  month), and nightly, when `main` has changed since the last run that tested it. **Only nightly** (owner, 2026-12-31, #869), so a pull request
  waits about a quarter of an hour: the browser tests on Windows (clippy there also after a merge), the performance
  comparison, the mutants a pull request didn't get to in 15 minutes, random inputs for the
  property tests (fixed ones on a pull request; `PROPTEST_RNG_SEED=<run id>` repeats a failure), new security advisories. A slowdown or a
  surviving mutant may be found a day later; a functional bug may not, so every browser test runs
  on every pull request. The Rust version is pinned (`rust-toolchain.toml`). Publishing a release in the web interface builds the installers
  and attaches them to it (#585). macOS later. A self-hosted runner (#173) isn't used: on a
  public repository anyone's pull request could run code on it.
- **Tests:** Rust unit and property tests; the corpus import test; Playwright suites through
  `tools/devserver` (keyboard layouts, editing, panels, page view, sounds, sessions, UI size);
  golden rendering tests (`crates/engine/tests/golden.rs`, #169).
- **Performance** (#174): every night `scripts/perf.mjs` runs `tools/perfbench` with
  `main` and with the last `main` it tested, on one GitHub runner in turns, on generated songs of both budget
  sizes; a clear slowdown fails. It can't see the window (drawing, cold start), the audio device
  or the disk: `ui/scripts/measure.mjs` and the Windows test session measure those. `docbench`
  and `layoutbench` take a real song apart.

### 18.1 Documentation (decided 2026-11-09)

Readers are new to Taktloft: band members, many Guitar Pro users, some not technical (tooling:
[`documentation-tooling`](../../knowledge/documentation-tooling.md)).

**Rule: a user-facing change is not done until the handbook describes it**, in the same commit
or pull request (`CLAUDE.md`).

**Contents:** getting started; coming from Guitar Pro ("Guitar Pro" only descriptively); how-tos,
one task per page; reference (commands, shortcuts, settings, techniques, formats),
**generated from the code** where possible; self-hosting; developer docs; what's new, English
only, **generated at build time from one file per change** in `handbook/changes/` and the
release tags (#408, #665; format: `handbook/README.md`).

**How a page is written** (#644, #942): the rules are the `handbook` skill
(`.claude/skills/handbook/`), based on [`handbook-writing`](../../knowledge/handbook-writing.md).
In short: for someone new to Taktloft; one page, one purpose; answers first, details after; short
sentences, numbered steps, every term explained; each thing explained once and linked from elsewhere; only what Taktloft
does now (history only in what's new; missing features only as a link to their roadmap issue);
user and developer content apart. Guitar Pro parity gaps are collected on one page that links
to the open `gp-parity` issues, so users can vote and comment.

**Tooling:** Starlight (Astro, MIT) in `handbook/`, content CC-BY-4.0. **Hosting:** GitHub Pages at
docs.taktloft.com (#256), one folder per release plus `/next/` for `main` (`handbook.yml`, #595);
pricing and sign-up pages are on the service's own site.

**Languages:** **0.1.0 ships in English and German**, app and handbook (owner, 2027-01-01, #941). Every UI string goes through Paraglide (`ui/messages/<locale>.json`); Rust reports
what happened and the UI words it; numbers and dates follow the locale; layouts leave room for
German. **A change updates both languages in the same pull request**, as soon as the German
handbook is written new (#944). German is written from the finished English page, not translated
word by word. Each German page records the English version it follows (`source:`), and `docgen
check` lists those behind. The *Developers* pages are in English only (#952).

**CI checks:**
1. The handbook builds with links and anchors checked (`starlight-links-validator`); lychee
   checks external ones weekly. ✔
2. Generated pages are current (`tools/docgen`). ✔
3. Coverage: every user-facing command links to a handbook page (#257).
4. Docs trailer: a change to user-facing code without `handbook/` changes needs
   `Docs: none needed (<reason>)` (`docgen trailers`). ✔
5. Example songs in `handbook/examples/` open in tests (#257).
6. Translations: `docgen check` lists gaps; `--strict` fails on them (on every pull request from
   #944 on). ✔
7. Demo-song screenshots (`ui/scripts/screenshots.mjs`), prose linter (`scripts/prose.mjs` measures
   pages; not in CI, #257).

CI can't judge whether text is good and still true: pull requests that change behaviour
are read against their handbook page.

## 20. Risks

| Risk | Mitigation |
|---|---|
| Scope: GP8 parity is many person-years for one developer | Priority labels are the scope control: only `priority: high` blocks the paid release; every milestone ships a usable app |
| Parity first delays the first income | The gate is four checks, not "everything"; a free release after M05 is possible (#172) |
| Sample libraries: licence, size, sound | Only CC0/MIT/CC-BY/PD; GM fallback stays; packs pinned and credited; listening before committing (#207) |
| Code written faster than it can be reviewed | Tests, benchmarks, clippy; ADRs; plain code (§8) |
| Guitar sound not convincing | Model accepted after five blind tests; tuning in M07 (#213); fallback sampled DI, VSTi path, own NAM captures |
| VST3/CLAP hosting edge cases | 38 plugins load on Windows; Windows process isolation (#293); fallback C++ shim |
| Licence mistake | `cargo-deny`, npm licence check, `reuse lint`, origin notes (§4.2) |
| Someone hosts a rival service | AGPL server, trademark, being the maintained original |
| macOS deferred | Platform code isolated; occasional macOS CI build |
| Webview performance and memory (WebKitGTK) | Measured within budget even in software; Electron is the fallback |
| Dependence on Loro | Only its core is used, behind `crates/document`; undo is ours; convergence test on every change; Automerge fallback |
| Engraving below MuseScore/Dorico | Tab-first; SMuFL; skylines (#167); golden tests (#169) |
| GP format changes | Corpus tests; alphaTab reference; MusicXML path |
| Plugin crashes lose work | Continuous autosave; session restore; isolation later |
| Running a paid service alone | Managed Postgres and storage; boring tech; merchant of record |
| Name conflict found late | Trademark search before domains and release (#252); runners-up kept in the vault |
| Speed matters less to casual tab users | Lead with "for bands": speed is the reason to switch, sharing the reason to stay |
