---
updated: 2026-12-05
area: tooling
---

# GitHub Actions (CI)

**Summary:** the Free plan gives a private repository $12 of runner time a month (Linux
$0.006/min, so ≈ 2,000 Linux minutes). November's allowance ran out on 2026-11-17 (`ci.yml` ran
the Linux job on every commit of a pull request and again on every push to `main`). December's
is available, and on 2026-12-03 the owner decided: testing stays local, **CI runs only on `main`,
nightly, and only if `main` changed** since the last run that tested it (#359; plan §18). We use
`actions/upload-artifact` v7 with no workflow changes needed.

**Related:** [documentation-tooling](documentation-tooling.md) (GitHub Pages, also GitHub-hosted)

## Findings

**Billing**

- Billing model: each plan includes a monthly dollar amount of compute: Free (personal and
  organizations) $12, Pro and Team $18, Enterprise Cloud $300. Standard hosted runners on private
  repositories draw from it; standard runners on public repositories and self-hosted runners are
  free. **verified**: [product usage included](https://docs.github.com/en/billing/reference/product-usage-included),
  [Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions),
  via search summary of the docs, 2026-11-16
- Standard Linux 2-core: $0.006/min ($300 ≈ 50,000 Linux minutes). Windows and macOS have their
  own higher per-minute rates; the old 2× / 10× multipliers are no longer the unit. **verified**:
  same docs, 2026-11-16
- Windows 2-core $0.010/min, macOS $0.062/min, and the switch to a dollar allowance "since
  October 2026". **reported**: third-party price pages, e.g.
  [cicdcalculator](https://cicdcalculator.com/github-actions-free-tier), 2026-11-16; not read on
  GitHub's own rate table
- Storage: artifacts 500 MB on Free (1 GB on Pro); cache 10 GB per repository on all plans;
  overage $0.25/GB-month (artifacts) and $0.07/GB-month (cache). **verified**: Actions billing
  docs, 2026-11-16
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

**Staying within it (#359, decided 2026-12-03)**

- `ci.yml` runs on a nightly `schedule` and by hand, never on `push` or `pull_request`. A
  `changes` job (no checkout, a few API calls) decides whether the Linux job runs: it looks for
  the newest finished run of the workflow on `main` whose `linux` job passed or failed **and has
  steps** (workflow runs API, `branch=main&status=completed`, then the jobs API per run) and
  compares that run's `head_sha` with the commit being tested. The same sha means skip; otherwise
  the Docs-trailer check covers the commits since that sha. The job needs `actions: read`.
  **verified**: ran the gate script against our own run history on 2026-12-03 (same sha: skip;
  other sha: test, base = last tested commit; by hand: always test).
- **Dead end:** a run's own conclusion doesn't say whether it tested anything: a night without
  changes concludes `success` with the Linux job skipped, and a run with the budget spent
  concludes `failure` with no steps. Hence the check on the job's steps.
- Estimate for a month (**unverified**, to check against real usage after the first month, summing
  job times as on 2026-11-16, since the billing API is closed to us): at most 31 nightly Linux
  runs of ≈ 8 min ≈ $1.45; the gate job runs every night and bills one rounded-up minute
  (≈ $0.19 a month); one manual Windows run of ≈ 18 min ≈ $0.18 at the reported rate. The
  weekly link check (`links.yml`) adds about $0.02. Against $12 that leaves room for manual runs
  and the Release workflow.
- A scheduled workflow starts from the default branch (`main`) and tests its latest commit. Taken
  from GitHub's documentation from memory: **unverified**; the first nightly run after the merge
  of #359 shows it.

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

## Dead ends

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
