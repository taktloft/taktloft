---
updated: 2026-12-17
area: tooling
---

# Trusting AI-written code (auto-merge with little human review)

**Summary:** Evidence on AI-written code is mixed: more throughput, more instability and review load. The
consensus for merging with little review is to enforce deterministic gates (not AI judgement), keep the
author's tests independent of the author, route changes by risk, cap the size of a change, and widen
autonomy only as measured outcomes allow. Most sources are vendor blogs; only a few are primary.

**Related:** [github-actions](github-actions.md) (CI setup)

## Findings

- Agent-written tests often have weak oracles; an empirical study of 86,156 test-file patches from agent PRs found strong-oracle rates varying widely between agents. **reported** (paper seen via search, not read): [arXiv 2606.18168](https://arxiv.org/html/2606.18168v1), checked 2026-12-17
- An agent grading its own homework: tests written for its own patch often accept wrong implementations. **reported**: [Stack Overflow Blog, 2026-11-13](https://stackoverflow.blog/2026/11/13/your-coding-agent-shouldn-t-grade-its-own-homework/), checked 2026-12-17
- Remedy: acceptance criteria fixed before coding, the agent may not edit them; independent deterministic filters. **reported**: [harness-engineering playbook](https://lipingtababa.github.io/harness-engineering-playbook/en/chapters/03b-collusion.html), checked 2026-12-17
- Mutation-guided LLM test generation at Meta (ACH): 9,095 mutants, 571 tests, 73 % accepted by engineers. **verified** (abstract): [arXiv 2501.12862](https://arxiv.org/abs/2501.12862), checked 2026-12-17
- Rust verification: Kani (bounded model checking, easy to adopt) and Verus (full proofs, needs expertise); LLM proof generation (AutoVerus, VeriStruct) works on research prototypes, not shown in production. **reported**: [AutoVerus](https://arxiv.org/html/2409.13082v3), checked 2026-12-17
- Auto-merge in practice: Vercel merges 58 % of PRs in its largest monorepo without human review (low-risk auto-approved, high-risk need a human); Intercom reports 19 % auto-approved and a 150-line cap (the cap is a third party's account). **reported**: [Vercel](https://vercel.com/blog/58-percent-of-prs-in-our-largest-monorepo-merge-without-human-review), [Intercom](https://intercom.com/blog/ai-is-approving-our-pull-requests-heres-how-we-made-it-safe), checked 2026-12-17
- Throughput vs. quality: METR 2025 found experienced developers 19 % slower with AI while believing 20 % faster; GitClear reports churn doubling (vendor); Faros/Harness report more review time. **unverified** (secondary blogs): [overview](https://dev.to/code-board/code-churn-doubled-while-we-were-celebrating-ai-speed-gains-2d0f), checked 2026-12-17

## Dead ends

- Search for property-based and differential testing as AI oracles found nothing specific (2026-12-17).
- Intercom's post was only partly visible in search results; its safety design is known second-hand (2026-12-17).

## Open questions

- Independent evidence on how well a second AI reviewer catches defects.
- Primary DORA 2025/2026 figures.

## Changelog

- 2026-12-17: created (research for the trust-in-AI-code review of this repository)
