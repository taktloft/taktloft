# Taktloft: instructions for Claude

Taktloft is the product name (decided 2026-11-09). The repository and some paths are still
called `gp-studio` until the owner renames them; use "Taktloft" in new text.

The plan, decisions and open questions are in `docs/PLAN.md`. Songs in `bench/corpus/` are
private and git-ignored: never commit, quote or upload them.

## Knowledge vault: update it whenever you do research

`knowledge/` is the project's research memory. Its conventions and index are in
`knowledge/README.md`. A hook (`.claude/hooks/vault-reminder.sh`) adds a reminder after every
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
3. **Subagents:** their findings go into the vault too. Ask them to return sources and dates,
   then write the notes yourself.
4. **Facts in the vault, decisions in the plan.** If the research changes or supports a
   decision, update `docs/PLAN.md` as well and link it to the note.
5. **Report it:** end your reply by listing the vault notes you created or changed.
