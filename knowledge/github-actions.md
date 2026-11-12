---
updated: 2026-11-12
area: tooling
---

# GitHub Actions (CI)

**Summary:** `actions/upload-artifact` is at v7.0.2 (October 2026). v6 moved it to Node.js 24, and
v7 adds an `archive` input but keeps zipped uploads as the default, so going from v4 to v7 needs
no workflow changes for us. On 2026-11-11 a Windows upload failed because GitHub's artifact
service returned HTML pages instead of JSON. That was a service fault, fixed by re-running the job.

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

## Dead ends

- The GitHub MCP tools can't list releases of `actions/upload-artifact`: this session is scoped
  to `strassan/taktloft`. The release pages were read on the web instead (2026-11-12).

## Open questions

- Minimum runner version for v7. It doesn't matter on GitHub-hosted runners; it would for
  self-hosted ones.

## Changelog

- 2026-11-12: created (investigated the failed Windows upload in CI run 14 and moved CI from
  upload-artifact v4 to v7)
