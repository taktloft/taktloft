---
updated: 2026-11-17
area: tooling
---

# GitHub Actions (CI)

**Summary:** `actions/upload-artifact` is at v7.0.2 (October 2026). v6 moved it to Node.js 24, and
v7 adds an `archive` input but keeps zipped uploads as the default, so going from v4 to v7 needs
no workflow changes for us. On 2026-11-11 a Windows upload failed because GitHub's artifact
service returned HTML pages instead of JSON. That was a service fault, fixed by re-running the job.

**Billing (2026-11-16):** the Free plan's allowance for private repositories is now $12 of compute
a month, not 2,000 minutes with OS multipliers; standard Linux is $0.006/min, so $12 = 2,000 Linux
minutes. Our CI used about 790 Linux and 460 Windows minutes in its first 8 days (≈ $9.40 at the
reported Windows rate). **The allowance ran out on 2026-11-17 at about 00:20 UTC** (the 16th had
~20 PR runs of 6–8 min plus a 15-min release run): since then every job fails within 2 s with
no steps and no runner. The owner decided to merge on local checks until a self-hosted runner
exists (CLAUDE.md).

**Related:** [documentation-tooling](documentation-tooling.md) (GitHub Pages, also GitHub-hosted)

## Findings

- Latest `actions/upload-artifact` release: v7.0.2. It retries downloads on HTTP 429 (honouring
  Retry-After) and uses `@actions/artifact` 6.3.1. **verified**:
  [releases](https://github.com/actions/upload-artifact/releases), checked 2026-11-12. The year of
  the release dates is inferred from release order; the page shows only day and month.
- v4 targets Node.js 20. The runners now force it onto Node 24 and warn that Node 20 is
  deprecated. **verified**: our CI log, run 43094799370 (2026-11-11);
  [GitHub changelog](https://github.blog/changelog/2025-09-19-deprecation-of-node-20-on-github-actions-runners/)
- v5 (October 2025): `@actions/artifact` 4.0.0. It is labelled breaking, though its notes say it is
  "not a breaking change per-se". It still runs on Node 20 by default. **verified**: releases page,
  checked 2026-11-12
- v6 (December 2025): `runs.using: node24` and needs Actions runner 2.327.1 or later. It also fixes
  the `punycode` deprecation warning. **verified**: releases page, checked 2026-11-12
- v7 (February 2026): new input `archive` (default `true`). With `false`, one file is uploaded
  unzipped and `name` is ignored. The package is now ESM; inputs are otherwise unchanged. The
  release notes don't give a minimum runner version. `action.yml` on `main` says `node24`.
  **verified**: [action.yml](https://github.com/actions/upload-artifact/blob/main/action.yml),
  checked 2026-11-12
- v4 and later aren't supported on GHES (use v3.2.2). Artifacts are immutable: one name per run,
  and `overwrite: true` gives a new artifact ID. Zipping resets file permissions. **verified**:
  [README](https://github.com/actions/upload-artifact), checked 2026-11-12
- An upload can fail with `Failed to CreateArtifact … Unexpected token '<', "<!DOCTYPE "... is not
  valid JSON`. The artifact service returned HTML, each of the 5 attempts took about 2 minutes, and
  the step failed after about 10.5 minutes. Re-running the failed job is the fix. **verified**: own
  observation, CI run 43094799370, 2026-11-11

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
- What an exhausted allowance looks like: the run is created, each job ends as `failure` after
  ~2 s with zero steps and no runner name, `--log-failed` finds no log, and annotations need a
  `checks:read` token (fine-grained PATs can't have it). **verified**: own runs, 2026-11-17
  (e.g. 43989424832). The billing API returns 403 to our fine-grained token, so the cause is
  inferred from timing and spend, not read from GitHub. **reported**
- Beyond the allowance usage is billed unless a budget with "Stop usage when budget limit is
  reached" is set. **verified**: product usage included docs, 2026-11-16. That an account with
  no payment method simply has its jobs blocked until the next month is the long-standing
  behaviour. **unverified** for the dollar model
- Hosted-runner prices were cut by up to 39% from 2026-01-01; the planned $0.002/min platform
  charge for self-hosted runners (originally 2026-03-01) was postponed. **verified**:
  [GitHub changelog 2025-12-16](https://github.blog/changelog/2025-12-16-coming-soon-simpler-pricing-and-a-better-experience-for-github-actions/)
- Our usage, 2026-11-09 to 2026-11-16 (repository created 2026-11-08, private): 102 Linux jobs,
  792 min (avg 7.8, max 35); 25 Windows jobs, 461 min (avg 18.4, max 57), each job rounded up to
  the minute. That is $4.75 Linux + about $4.61 Windows of the $12. **verified**: own
  measurement from the jobs API, 2026-11-16. `on: push` plus `on: pull_request` runs the Linux
  job twice for every commit on a PR branch.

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
