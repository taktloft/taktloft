---
updated: 2026-12-14
area: tooling
---

# The DCO check on pull requests (dcoapp/app)

**Summary:** The "DCO" check on our pull requests is the `dcoapp/app` GitHub app. It fails every
pull request commit that has no `Signed-off-by` line matching its author. A "remediation commit"
can fix an unsigned commit without rewriting history, but only if the repository's default branch
has `.github/dco.yml` with remediation switched on; ours has no such file, so a remediation commit
changes nothing here (#252, PR 603). On PR 603 the owner fixed it by amending the commit and force-pushing.

**Related:** [open-source-licences](open-source-licences.md) (the licence the sign-off is for)

## Findings

- Sign-off line is matched by `/^Signed-off-by: (.*) <(.*)>\s*$/gim`; name and email must equal the commit's author (the case is ignored). **verified**: [dcoapp/app lib/dco.js](https://raw.githubusercontent.com/dcoapp/app/main/lib/dco.js), read 2026-12-14
- Individual remediation is used only when `.github/dco.yml` on the default branch has `allowRemediationCommits: individual: true`. The line is `/^I, (.*) <(.*)>, hereby add my Signed-off-by to this commit: (.*)\s*$/gim`: a comma after the email, the full 40-character sha (no short sha), no trailing spaces. The remediation commit's author must equal the unsigned commit's author. **verified**: same file, 2026-12-14
- The remediation commit is itself checked, so it needs its own `Signed-off-by`. **reported**: reading of the code, not stated in the README (2026-12-14)
- The check's failure text ("There is one commit incorrectly signed off") suggests `git rebase --signoff` and a force-push; our rules forbid rewriting pushed history, so the way out is a new branch with a signed-off commit. **verified**: check output on PR 603, 2026-12-14

## Dead ends

- Two remediation commits on PR 603 (first with the wrong email, then the right one) left the check at "action required": remediation isn't enabled for the repository (2026-12-14).
- What worked: the owner amended the unsigned commit with a sign-off and force-pushed the PR branch (their call; agent sessions don't rewrite pushed history). The check then passed (2026-12-14).

## Open questions

- Whether to add `.github/dco.yml` with `allowRemediationCommits` to `main`; it only helps pull requests opened after it is merged, since the app reads the default branch.

## Changelog

- 2026-12-14: created, after a commit without sign-off reached PR 603.
