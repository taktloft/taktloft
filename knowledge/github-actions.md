---
updated: 2026-12-31
area: tooling
---

# GitHub Actions (CI)

**Summary:** the repository is **public since 2026-12-12** (#254), so standard GitHub-hosted
runners are free and the budget rules below no longer apply to it. On 2026-12-13 the owner
decided: **CI runs on every pull request** (Linux and Windows checks, plus a Windows exe and a
Linux AppImage to try, no installers; #536, #584), the **nightly run on `main` stays**, and a
**release published in the web interface builds the installers and attaches them** (#585).
Every browser test runs on every pull request, in parallel shards on one shared build (#628,
eight since #869). **A build cache decides how long a run takes** (#869): about 9 minutes with
one, 25 without. Slow checks that need no answer at once run nightly.
Until then (private repository, Free plan: $12 of runner time a month, Linux $0.006/min) CI ran
only nightly on `main`, and only if `main` changed (#359); November's allowance had run out on
2026-11-17 (`ci.yml` ran the Linux job on every commit of a pull request and again on every push
to `main`). We use `actions/upload-artifact` v7.

**Related:** [documentation-tooling](documentation-tooling.md) (GitHub Pages, also GitHub-hosted), [ai-code-trust](ai-code-trust.md) (CI as the merge gate for AI-written code), [rust-verification-tools](rust-verification-tools.md) (the mutants, ASan, Miri and Kani jobs)

## Findings

**Billing**

- Billing model: each plan includes a monthly dollar amount of compute: Free (personal and
  organizations) $12, Pro and Team $18, Enterprise Cloud $300. Standard hosted runners on private
  repositories draw from it; standard runners on public repositories and self-hosted runners are
  free ("The use of standard GitHub-hosted runners is free: In public repositories"; larger
  runners are billed even there). **verified**:
  [Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions),
  read 2026-12-13; [product usage included](https://docs.github.com/en/billing/reference/product-usage-included),
  via search summary, 2026-11-16
- Standard Linux 2-core: $0.006/min ($300 ≈ 50,000 Linux minutes). Windows and macOS have their
  own higher per-minute rates; the old 2× / 10× multipliers are no longer the unit. **verified**:
  same docs, 2026-11-16
- Windows 2-core $0.010/min, macOS $0.062/min, and the switch to a dollar allowance "since
  October 2026". **reported**: third-party price pages, e.g.
  [cicdcalculator](https://cicdcalculator.com/github-actions-free-tier), 2026-11-16; not read on
  GitHub's own rate table
- Storage: artifacts 500 MB on Free (1 GB on Pro); cache 10 GB per repository on all plans;
  overage $0.25/GB-month (artifacts) and $0.07/GB-month (cache). **verified**: Actions billing
  docs, 2026-11-16 and 2026-12-13. The page frames the artifact quota around private
  repositories and doesn't say whether a public repository's artifacts count: **unverified**
  (we keep pull-request artifacts 14 days anyway)
- Hosted-runner prices were cut by up to 39% from 2026-01-01; the planned $0.002/min platform
  charge for self-hosted runners (originally 2026-03-01) was postponed. **verified**:
  [GitHub changelog 2025-12-16](https://github.blog/changelog/2025-12-16-coming-soon-simpler-pricing-and-a-better-experience-for-github-actions/)
- Beyond the allowance usage is billed unless a budget with "Stop usage when budget limit is
  reached" is set. **verified**: product usage included docs, 2026-11-16. That an account with
  no payment method simply has its jobs blocked until the next month is the long-standing
  behaviour. **unverified** for the dollar model
- Our usage, 2026-11-09 to 2026-11-16 (repository created 2026-11-08, private): 102 Linux jobs,
  792 min (avg 7.8, max 35); 25 Windows jobs, 461 min (avg 18.4, max 57), each job rounded up to
  the minute. That is $4.75 Linux + about $4.61 Windows of the $12. **verified**: own
  measurement from the jobs API, 2026-11-16. `on: push` plus `on: pull_request` ran the Linux
  job twice for every commit on a PR branch, which is why #359 dropped both triggers.
- **The November allowance ran out on 2026-11-17 at about 00:20 UTC** (the 16th had ~20 PR runs
  of 6–8 min plus a 15-min release run). From then on every job failed within 2 s with zero
  steps and no runner name, `--log-failed` found no log, and annotations need a `checks:read`
  token (fine-grained PATs can't have it). **verified**: own runs, 2026-11-17 (e.g.
  43989424832), and 2026-12-03: such jobs have an empty `steps` list (runs 46162103620 to
  46182176824, 2026-11-28). The billing API returns 403 to our fine-grained token, so the cause
  is inferred from timing and spend, not read from GitHub. **reported**
- **The allowance was available again in December**: the runs on `main` of 2026-12-02 ran their
  steps and passed (e.g. 46994871561). **verified**: own runs, 2026-12-03

**Nightly-only CI while the repository was private (#359, 2026-12-03; superseded 2026-12-13)**

- `ci.yml` ran on a nightly `schedule` and by hand. A `changes` job (no checkout, a few API
  calls) looked for the newest finished run on `main` whose `linux` job passed or failed **and
  has steps** (runs API `branch=main&status=completed`, then the jobs API per run) and compared
  its `head_sha` with the commit being tested: same sha, skip. It stays in `ci.yml` for the
  nightly run; the job needs `actions: read`. **verified**: ran against our own run history on
  2026-12-03.
- **Dead end:** a run's own conclusion doesn't say whether it tested anything (a quiet night
  concludes `success` with the Linux job skipped; a spent budget concludes `failure` with no
  steps). Hence the check on the job's steps.
- Cost then (**unverified** estimate): ≈ $1.60 a month, later measured nearer $4 (one manual
  run took 20 min Linux and 44 min Windows, #359). Irrelevant now.
- The first scheduled run did not happen on 2026-12-04 (#359 comment): GitHub gives no
  guarantee for scheduled runs. Whether it was delayed or dropped was not settled in this note.

**Public repository (#536, #584, #585; decided 2026-12-13)**

- Pull requests: `on: pull_request`, never `pull_request_target`. For a fork's pull request
  "The GITHUB_TOKEN has read-only permissions" and, apart from the token, secrets are not
  passed to the runner. Dependabot pull requests count as fork pull requests. **verified**:
  [events that trigger workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows),
  read 2026-12-13
- Approval of a first run: the setting "Approval for running fork pull request workflows from
  contributors" has the options "Require approval for first-time contributors who are new to
  GitHub", "Require approval for first-time contributors" (the default) and "Require approval
  for all external contributors" (the one the owner wanted, #254). A maintainer with write
  access approves with "Approve workflows to run" in the pull request; a run waiting more than
  30 days expires. `pull_request_target` runs regardless of the setting. **verified**:
  [repository Actions settings](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/enabling-features-for-your-repository/managing-github-actions-settings-for-a-repository),
  [approving runs from forks](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/approve-runs-from-forks),
  read 2026-12-13. The settings aren't readable with our token (the Actions API paths are
  refused by the session's proxy): whether the owner set it is **unchecked**
- `on: release` types: `published`, `unpublished`, `created`, `edited`, `deleted`,
  `prereleased`, `released`. `created`, `edited` and `deleted` don't fire for draft releases;
  `prereleased` doesn't fire for a pre-release published from a draft, `published` does; to
  catch stable and pre-releases subscribe to `published`. `GITHUB_SHA` is the last commit in the
  tagged release, `GITHUB_REF` is `refs/tags/<tag_name>`. We use `published` (`release.yml`).
  **verified**: events page, read 2026-12-13. The page doesn't name the type fired when a
  non-pre-release draft is published; `published` is what it says to use, not yet seen working
  here
- Events created with `GITHUB_TOKEN` start no workflow run (except `workflow_dispatch` and
  `repository_dispatch`), so a release made by a workflow wouldn't start `release.yml`; one a
  person publishes in the web interface does. **verified**: events page, 2026-12-13
- Attaching files: `gh release upload TAG FILES --clobber` (replaces assets of the same name).
  The default `GITHUB_TOKEN` of a personal account's repository has read-only `contents`, so
  the `attach` job sets `permissions: contents: write` itself and the build jobs keep the
  read-only token. That `gh release upload` needs `contents: write` is **unverified** (not
  stated in the gh manual or the pages read). `gh run download $GITHUB_RUN_ID` fetches the
  run's artifacts and needs `actions: read`; used instead of `actions/download-artifact`
  because its major version matching upload-artifact v7 couldn't be read from this session
  (see dead ends). **unverified**: not run yet
- Artifacts are kept 90 days by default; `retention-days` takes 1 to 90 (the repository setting
  can lower the cap). We use 14 for pull-request builds. **verified**:
  [upload-artifact README and action.yml](https://github.com/actions/upload-artifact), 2026-12-13
- Cache: 10 GB per repository, oldest evicted first. A cache saved by a pull request is
  readable only by that pull request; caches saved on the default branch are readable by all.
  The Linux debug build's `target/` is about 12 GB (below), so each pull request saving its own
  would push main's out. Hence `Swatinem/rust-cache` has `save-if: event is not pull_request`
  and the nightly run builds every job (checks and both packages) to keep main's caches warm.
  The scope rule is **unverified** (from memory of the docs, not read); the effect is **unverified**
  until a few pull requests have run
- **Windows is slow when cold (measured 2026-12-13, run 49165256142, pull request #588):** with
  no build cache the `windows` job took 2083 s: clippy 11 m 50 s (about 426 crates), tests
  14 m 23 s (about 391 crates compiled again: clippy builds check artifacts, tests build the
  dev profile), browser tests about 5 min. The Linux job in the same run took 285 s for the same
  steps because it restored a 1.3 GB cache (exact key match) saved by an earlier nightly run;
  the Windows job reported "No cache found." because no run had ever saved one for the current
  `Cargo.lock`. The windows-exe release build of the app took 8 to 9 min cold. **verified**: own
  run logs. Hence a pull request runs only the tests on Windows; clippy and the browser tests
  run there in nightly and manual runs, which also save the cache. How fast a warm Windows run is:
  **unverified**, not measured yet
- Concurrency: a push to a pull request cancels its running checks
  (`cancel-in-progress` only for `pull_request`); nightly and by-hand runs aren't cancelled.
- The self-hosted runner (#173) must not be attached to a public repository: any pull request
  could run code on it (#173, #254).

**Disk space on the Linux runner (#432)**

- The nightly run of 2026-12-04 (47346636185) failed with `System.IO.IOException: No space left
  on device`. The jobs API shows that "Build and check" **passed** (10 min) and the runner died
  as the next step, `cargo-deny-action`, started: no conclusion for it or for the post-job steps
  (cache save), and the job log was not kept. So the disk filled during or at the end of the
  build, not in a test. The warm-cache run the day before took 5 min 50 s for the same step; 15
  commits had landed since, so this was probably a cold or partly cold build. **verified**: own
  runs, jobs API, 2026-12-05. A local debug `target/` of the workspace is 12 GB (8.6 GB in
  `deps/`). **verified**: `du`, 2026-12-05. Free disk on a 2-core hosted runner for a private
  repository: **unverified**, not measured; the CI job now prints `df` before and after the
  build to find out.
- Fix tried (not yet seen working): remove dotnet, Android SDK, GHC and CodeQL from the runner
  before the build, and build with `CARGO_PROFILE_DEV_DEBUG=line-tables-only` in CI only. On a
  small crate (`sizecheck`) line tables cut `target/` by about a fifth (14 MB to 11 MB); not
  measured on the whole workspace. **verified**: own build, 2026-12-05.

**`actions/upload-artifact`** (condensed 2026-12-03)

- We use v7 (latest release 7.0.2; it retries downloads on HTTP 429 and uses
  `@actions/artifact` 6.3.1). Going from v4 to v7 needed no workflow change: v4 targets Node 20
  (the runners force it onto Node 24 with a deprecation warning); v6 (December 2025) moved it to
  Node 24 and needs Actions runner 2.327.1 or later; v7 (February 2026) adds the input `archive`
  (default `true`; with `false` a single file is uploaded unzipped and `name` is ignored) and is
  ESM; v5 changed only `@actions/artifact`. **verified**:
  [releases](https://github.com/actions/upload-artifact/releases) and
  [action.yml](https://github.com/actions/upload-artifact/blob/main/action.yml), checked
  2026-11-12 (the year of release dates is inferred from release order);
  [GitHub changelog](https://github.blog/changelog/2025-09-19-deprecation-of-node-20-on-github-actions-runners/);
  our CI log, run 43094799370 (2026-11-11)
- v4 and later aren't supported on GHES (use v3.2.2). Artifacts are immutable: one name per run,
  and `overwrite: true` gives a new artifact ID. Zipping resets file permissions. **verified**:
  [README](https://github.com/actions/upload-artifact), checked 2026-11-12
- An upload can fail with `Failed to CreateArtifact … Unexpected token '<', "<!DOCTYPE "... is not
  valid JSON`. The artifact service returned HTML, each of the 5 attempts took about 2 minutes, and
  the step failed after about 10.5 minutes. Re-running the failed job is the fix. **verified**: own
  observation, CI run 43094799370, 2026-11-11

**Browser tests on hosted runners (#628, 2026-12-17)**

- `ubuntu-latest`'s `google-chrome` is "Google Chrome for Testing 158.0.8127.88"; the browser
  tests run on it (local sessions use Chromium). **verified**: run 50020630159, 2026-12-17.
- With a **debug** devserver (our engine crates unoptimized), 4 to 8 of 46 tests failed on the
  Linux runner and passed locally, different ones in each run. `playback.mjs` and `transport.mjs`
  failed in both runs (the music didn't get ahead of the cursor in time). With a **release**
  devserver all passed but one, which passed on its retry. **verified**: runs 50020626398,
  50020630159 (debug), 50023071527 (release), 2026-12-17.
- Time: building the UI, the release devserver and the test plugin with no cache for that key
  took 4 min 40 s (`uitest-build`). Each of four shards with 11 tests took 3.5–4.3 min, including
  about 1 min of set-up (npm ci, the artifact, the sounds, PulseAudio). All 46 tests in a row are
  about 17 min. **verified**: run 50023071527.
- A PulseAudio null sink (`pulseaudio -D`, `pactl load-module module-null-sink`, plus
  `libasound2-plugins` so that ALSA's default device reaches it) is enough for cpal's ALSA output:
  the playback tests play. **verified**: same runs.
- `actions/download-artifact@v5` downloads what `upload-artifact@v7` uploaded. It targets Node 20
  and runs on Node 24 with a deprecation warning. The downloaded devserver had lost its
  executable bit, so the job runs `chmod +x`. **verified**: same runs.
- The Windows runner (Edge, debug devserver, no audio device, no sounds): 44 tests in 21.5 min;
  26 passed, 12 skipped a part, 6 failed that pass on Linux (#652). **verified**: run
  50020630159.
- **`pull_request_target` is blocked by default in public repositories since 2026-12-02**
  (GitHub Free, Team and Enterprise Cloud; private and internal repositories are not affected),
  "unless an applicable Actions event policy explicitly allows them". The merge guard (#632)
  used it and every run ended as `startup_failure` after 0 s, with no jobs, so the required
  check `guard` was never reported and no pull request could be merged (#657). Its copies with
  `push` and `pull_request` triggers started and ran. An owner can allow the event again in
  Settings → Actions → Policies (an event policy, targeted at a workflow file); the session's
  token cannot read or change it. **reported**: [GitHub changelog, 2026-11-02](https://github.blog/changelog/2026-11-02-pull_request_target-blocked-by-default-december-2),
  read 2026-12-17; that the policy is the cause here is the best-supported explanation, the
  run's annotation is not readable through the API (**unverified**). The guard keeps
  `pull_request_target`; the owner allows it for `merge-guard.yml` with an Actions policy.
- A second check with the same name does not override a failing required one: on PR #658 a
  workflow added by the pull request reported a passing `guard` 90 s after the real `guard`
  failed; with every other check green the pull request stayed `blocked` (2026-12-17).
  **verified** (once, by `mergeable_state` of the REST API). So a guard on `pull_request_target`
  can't be faked by a pull request; one on `pull_request` can, by editing its workflow file.
- Why GitHub blocks it: the event runs with "elevated trust" (the base repository's token and
  its secrets), while `pull_request` runs with a read-only token and no secrets. The named
  attack is the "pwn request": a `pull_request_target` workflow checks out the pull request's
  head (or fetches it with `git fetch`, `gh pr checkout`, a fork's artifact) and then builds,
  tests or runs it. Safe use: never run the pull request's code, only read it as data (labels,
  triage, status checks); `actions/checkout` has `allow-unsafe-pr-checkout: true` for the rare
  deliberate case. For anything that needs no secrets GitHub recommends `pull_request`.
  **reported**: [Securely using pull_request_target](https://docs.github.com/en/actions/reference/security/securely-using-pull_request_target),
  read 2026-12-17 (page shows no date); the exact steps to allow the event are on the linked
  "Governing execution of GitHub Actions workflows" page, not read (**unverified**).
- `pull_request_target` runs the workflow file of the base branch, so a pull request can't
  change it; that was the reason for choosing it. **unverified**: from memory of GitHub's docs,
  not re-read.

**What makes a pull request's run slow (#869, measured 2026-12-30)**

- Median run 24.6 min (90 % within 34.5) over 71 successful runs, 23 to 30 December, without the
  milestone pull requests; about 9 min in a sample of 28 runs from 18 to 23 December. **verified**:
  own runs, jobs API.
- The difference is the build cache. `linux` with a full hit: 5 to 9 min; without: 22 min, of
  which clippy 5, the tests' build 7 to 10, docgen's build 2. `windows`: 4 to 6 against 19. The
  tests themselves run 1 to 2.5 min on Linux, 1.5 to 3 on Windows, so running fewer of them saves
  next to nothing. **verified**: job logs.
- `Swatinem/rust-cache`'s key holds the Rust version, environment variables, `Cargo.lock` and
  the members' `Cargo.toml`, **not the workspace's own** (profiles; `.github/actions/rust` adds it); a job that failed or was cancelled saves nothing (its default), and
  only `main`'s caches reach pull requests. Rust 1.101 (which `@stable` took from 2026-12-24 on)
  made every cache useless; the nightly run was the only one to save new ones and was skipped,
  failed or timed out for a week. Hence the pinned version and the run on a push that
  changes the key. Two more traps: the key holds **every installed** toolchain, also the runner image's,
  and an existing key is never saved again, so `cache-on-failure` can keep a half-empty cache for
  good (`config.ts`, `save.ts`, read 2026-12-31). **verified**: job logs ("No cache found"), the runs of 2026-12-24
  to 2026-12-30.
- On 2026-12-23 runs with a partial hit (another `Cargo.lock`) compiled all of about 1,000 crates
  again; on 2026-12-19 and 2026-12-30 partial hits worked. Cause **unknown**.
- 7 of 9 failures of the `windows` job came from random inputs of the property tests, not from
  Windows. `PROPTEST_RNG_SEED` fixes them (proptest 1.12, `test_runner/config.rs`).
  **verified**: job logs, proptest's source.

**Measuring speed on a shared machine (#174, 2026-12-23)**

- One program timed against itself 30 times (`tools/perfbench`, a shared 4-core cloud VM, other
  builds running part of the time): single runs of the same work differ by 20 to 50 %. The
  minimum of 12 rounds alone was still off by up to 33 %, the median of the ratios of
  neighbouring runs by up to 26 %. Requiring both to agree: at most 25 %, and 3 to 12 % in 95 of
  100 draws; with 6 rounds up to 37 % for measurements of 20 to 60 ms. **verified**: own
  measurement (random draws from the same 30 runs, so not independent). Hence `scripts/perf.mjs`
  fails at 25 % confirmed by a second set of rounds. A sleep of 15 ms put into the layout (17 ms)
  was found, nothing else was reported. How noisy GitHub's runners are: **unverified**, not
  measured yet; the job's artifact `performance` has every round.
- **Dead end:** one Cargo target directory for two checkouts of the workspace: Cargo gives the same
  crate in both the same name there, so building one checkout again used a build script's output
  of the other. Each side has its own directory.

## Dead ends

- The workflow-syntax and usage-limits pages: `usage-limits-billing-and-administration` was a
  404 on 2026-12-13, so the maximum artifact retention a public repository may set is unknown.
- `actions/download-artifact`: its release list can't be read from this session (GitHub access
  is scoped to this repository), so its latest major version is not known. v5 works with
  upload-artifact v7 (see above; 2026-12-17).

- The GitHub MCP tools can't list releases of `actions/upload-artifact`: this session is scoped
  to `strassan/taktloft`. The release pages were read on the web instead (2026-11-12).

- The billing usage API (`/users/{user}/settings/billing/usage`) returns 403 for the session's
  token; usage was summed from job start and end times instead (2026-11-16).

## Open questions

- GitHub's own per-minute rate for Windows 2-core under the dollar model, and the date the
  minutes-to-dollars switch took effect for Free accounts.

- Minimum runner version for v7. It doesn't matter on GitHub-hosted runners; it would for
  self-hosted ones.

## Changelog

- 2026-11-12: created (investigated the failed Windows upload in CI run 14 and moved CI from
  upload-artifact v4 to v7)
- 2026-11-16: billing on the Free plan (dollar allowance, rates, storage, self-hosted) and our
  first 8 days of usage
- 2026-11-17: the allowance ran out; how that looks in runs; owner merges on local checks meanwhile.
- 2026-12-03: December's allowance is available; the owner's decision for nightly-only CI on
  `main` (#359) with how the gate finds the last tested commit and a monthly estimate; spent-budget
  runs have no steps. Reviewed the whole note: summary rewritten, upload-artifact release history
  condensed into two findings, findings grouped.
- 2026-12-05: the Linux job ran out of disk on 2026-12-04 (#432): what the jobs API shows, the
  fix tried. Reviewed the whole note: nothing else outdated.
- 2026-12-13: the repository is public; CI on pull requests, packages to try, release
  attachments (#536, #584, #585) with the facts they rest on (fork rules, approval setting,
  release event types, retention, cache scope) and the cold-Windows measurement. Reviewed the
  whole note: the budget sections are marked as the private-repository era, the nightly-only
  section condensed to what is still used (the gate) and its dead end, the cost estimate
  dropped as obsolete.
- 2026-12-17: browser tests on hosted runners (#628): Chrome version, debug versus release
  devserver, shard times, the null sink, download-artifact v5, the Windows results;
  pull_request_target for the merge guard (#632). Reviewed the whole note: the download-artifact
  dead end corrected (v5 is in use), the summary says how pull requests run the browser tests.
- 2026-12-17: `pull_request_target` is blocked by default in public repositories (#657); why;
  a duplicate `guard` check doesn't satisfy the ruleset.
- 2026-12-19: linked [rust-verification-tools](rust-verification-tools.md)
- 2026-12-31: what makes a run slow, and the role of the build cache (#869). Reviewed the whole
  note: the summary's shard count and run time corrected; the billing facts are still unchecked
  since 2026-12-13.
- 2026-12-23: how noisy timing on a shared machine is, for the performance CI (#174). Not
  re-checked: the billing facts, unchecked since 2026-12-13.
