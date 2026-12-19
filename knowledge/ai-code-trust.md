---
updated: 2026-12-19
area: tooling
---

# Trusting AI-written code (auto-merge with little human review)

**Summary:** The newest evidence (Oct–Dec 2026) points one way: AI judgement is not a gate. Agent-written
tests mostly don't verify (weak oracles, 100 % coverage with 0 % mutants killed), AI reviewers miss a
quarter to two thirds of planted flaws and can be steered by the code they review, and instruction files
are followed unevenly and override the code when stale. What holds up: deterministic gates the agent
cannot edit, mutation testing instead of coverage, an independent verifier with fresh context, small
changes routed by risk, and prose rules backed by checks. **Freshness rule (owner, 2026-12-17):** in this
field, sources older than three months count as background only; the date of each source is given.

**Related:** epic #625, [github-actions](github-actions.md) (CI setup), [ui-tooling](ui-tooling.md) (browser tests), [rust-verification-tools](rust-verification-tools.md) (mutation testing and the `unsafe` checks in CI)

## Current findings (published after 2026-09-17)

- **Agent tests verify little.** Eight agent-assisted industrial repositories: up to 30 % of assertions only
  check that a value exists; files with full line coverage killed no mutant; recommends mutation testing over
  coverage. **verified** (abstract): [arXiv 2612.22284](https://arxiv.org/abs/2612.22284), 2026-12-14, checked 2026-12-17
- **Generated regression tests lock in bugs.** 145 PRs (SciPy, Qiskit, pandas): 8–17 % of LLM-generated tests
  were fault-enforcing (they pass on the buggy code), only 2.4–4.8 % revealed faults; 83–91 % of the
  fault-enforcing ones still passed after later commits. **verified** (abstract): [arXiv 2610.11835](https://arxiv.org/abs/2610.11835), 2026-10-08, checked 2026-12-17
- **Self-written tests barely help the agent.** Audit of 1,000 AI-written unit tests: 9.6 % useful; a second-hand
  experiment over 111 tasks: 65.3 % success with self-written tests vs 66.2 % without; advises a separate
  verifier with fresh context. **reported** (vendor author): [Stack Overflow Blog](https://stackoverflow.blog/2026/11/13/your-coding-agent-shouldn-t-grade-its-own-homework/), 2026-11-13, checked 2026-12-17
- **AI reviewers miss flaws.** SecPRBench, 265 tasks: frontier models' recall 32.5–78.1 %; in 68 % of misses the
  reviewer named the right file but argued for the wrong mechanism. **verified** (abstract): [arXiv 2610.33509](https://arxiv.org/abs/2610.33509), 2026-10-24, checked 2026-12-17
- **AI reviewers can be steered.** Adaptive code revisions got vulnerable code past AI PR reviewers 2.5–12.5×
  more often than comment/text attacks; reviewers accepted fixes of reported problems and missed the
  remaining ones. **verified** (abstract): [arXiv 2610.05399](https://arxiv.org/abs/2610.05399), 2026-10-04, checked 2026-12-17
- **Stale instruction files override the code.** 320 runs (Claude Code, Codex CLI): 90.1 % of choices followed
  an outdated instruction file; one precedence sentence ("if the file and the code disagree, the code wins")
  raised code-following choices from 4.2 % to 91.4 % and test pass rate from 89.4 % to 100 %. **verified**
  (abstract): [arXiv 2610.30571](https://arxiv.org/abs/2610.30571), 2026-10-22, checked 2026-12-17
- **Instruction adherence is all-or-nothing per rule.** Some instruction kinds are followed consistently, others
  never; recommends rewriting the failing kinds and enforcing them outside the context file. **verified**
  (abstract): [arXiv 2611.13709](https://arxiv.org/abs/2611.13709), 2026-11-10, checked 2026-12-17
- **Census of agent instruction files.** 26.3 % of 22,854 active repositories have one (59.6 % of the most
  starred); 74 % of directives give no reason; four in five files are edited after creation. **verified**
  (abstract): [arXiv 2610.31715](https://arxiv.org/abs/2610.31715), 2026-10-22, checked 2026-12-17
- **Requirement clarification.** Benchmarks (SWE-Clar, interactive clarification assistants, spec-driven
  development) treat unrecovered implicit requirements as a main failure mode of agents; figures are
  preprint-level. **unverified** (search results only): [arXiv 2610.31854](https://arxiv.org/abs/2610.31854), [arXiv 2611.35585](https://arxiv.org/abs/2611.35585), checked 2026-12-17
- **Approval gates have holes.** Claude Approvals blocks a merge only as a required check; merges without a
  human still happen with zero seats, seats the author can fill, admitted bots or machine users; direct
  pushes get no check. Recommended seat rule: one human who is not a PR author. **verified**: [Claude Code docs](https://code.claude.com/docs/en/approvals-github-rules), no date on page, checked 2026-12-17
- **Rust verification with LLMs** stays research: Kani specs for unsafe Rust (KaPilot), Verus specs judged
  beyond verifier acceptance (VerusEval); no production adoption found. **reported**: [arXiv 2610.26464](https://arxiv.org/abs/2610.26464), [arXiv 2610.05132](https://arxiv.org/abs/2610.05132), checked 2026-12-17
- **Reflow:** WCAG reflow is tested as 1280 CSS px at 400 % zoom = 320 CSS px viewport; shrinking the window
  at 100 % is a common misapplication; browser-level zoom in WebDriver BiDi is only a proposal. **reported**:
  [accessible-data-interfaces](https://www.accessible-data-interfaces.com/testing-accessibility-for-data-uis/manual-accessibility-audits/zoom-and-reflow-testing-at-400-percent/), checked 2026-12-17

## Background (older than three months)

- Auto-merge in practice: Vercel merges 58 % of PRs in its largest monorepo without human review (risk-routed);
  Intercom 19 % auto-approved with a size cap. **reported**: [Vercel](https://vercel.com/blog/58-percent-of-prs-in-our-largest-monorepo-merge-without-human-review), [Intercom](https://intercom.com/blog/ai-is-approving-our-pull-requests-heres-how-we-made-it-safe), checked 2026-12-17
- Agent code erodes with iteration (SlopCodeBench, ~2026-03: erosion rose in 80 % of trajectories; prompt
  tweaks didn't slow it). Repositories with committed AI configuration had smaller increases in complexity
  and warnings (arXiv 2608.25241, 2026-08). **reported**: [arXiv 2603.24755](https://arxiv.org/abs/2603.24755), [arXiv 2608.25241](https://arxiv.org/abs/2608.25241), checked 2026-12-17
- Human-written context files gave ~4 % gain, generated ones hurt (arXiv 2602.11988, 2026-02). **reported**, checked 2026-12-17
- Architecture for agents: formal architecture descriptors (module boundaries, signatures, constraints) cut agent
  navigation effort by 33–44 % and behavioural variance by ~52 % (arXiv 2604.13108, 2026-04). **reported** (search
  summary): [arXiv 2604.13108](https://arxiv.org/abs/2604.13108); a practitioner write-up cites a benchmark where 13.3 % of
  test-passing patches were architecturally correct (no primary source found), checked 2026-12-17
- Mutation-guided LLM test generation at Meta (ACH, 2025): 73 % of tests accepted by engineers. **verified**
  (abstract): [arXiv 2501.12862](https://arxiv.org/abs/2501.12862), checked 2026-12-17

## Dead ends

- No independent, peer-reviewed precision benchmark for AI code reviewers from Oct–Nov 2026; the leaderboards
  found are vendor-run (2026-12-17).
- No production case study of LLM-written Kani/Verus proofs (2026-12-17).
- Search for property-based and differential testing as AI oracles found nothing specific (2026-12-17).
- No Oct–Dec 2026 study on codebase architecture or API design for agents; the newest found is from April–August
  2026 (2026-12-17).
- Intercom's post was only partly visible in search results (2026-12-17).

## Open questions

- Primary DORA 2026 figures on AI adoption and stability.

## Changelog

- 2026-12-17: created (research for the trust-in-AI-code review of this repository)
- 2026-12-17: rewritten around Oct–Dec 2026 primary sources; older sources moved to "Background" (owner's
  three-month freshness rule); METR 2025 and GitClear churn dropped as outdated secondary figures
- 2026-12-17: architecture-for-agents background and dead end added (codebase level of the review, epic #625)
- 2026-12-19: linked [rust-verification-tools](rust-verification-tools.md)
