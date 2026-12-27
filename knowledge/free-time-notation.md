---
updated: 2026-12-26
area: notation
---

# How free time is written

**Summary:** there is no single sign for free time (senza misura). Known ways are the words "Free
time" above the staff, FREE written downwards across the staff, a large X where the time signature
would be, or nothing at all. FREE downwards is described as the usual choice when a piece changes
into free time after a time signature. Guitar Pro 8 puts the time signature in parentheses and
dots the bar lines.

**Related:** [gp-file-format](gp-file-format.md) (`<FreeTime/>` in GPIF),
[guitar-pro-feature-gap](guitar-pro-feature-gap.md)

## Findings

- Ways to write it: no time signature; "Free time" above the staff with or without a time
  signature; FREE downwards across the staff, "mostly used when the piece changes to free time
  after having had a time signature"; a large X instead of the time signature; note heads without
  stems; "recitativo" or "parlando". **reported** (the article cites no source for the list):
  [Wikipedia, Free time (music)](https://en.wikipedia.org/wiki/Free_time_(music)), checked 2026-12-26
- Guitar Pro 8: "The bar lines are dotted, and the time signature is in parentheses."
  **verified**: [Bar Symbols in Guitar Pro 8](https://www.guitar-pro.com/docs/gp8/score/note/symbols/bars),
  checked 2026-12-26
- MusicXML 4.0: `<senza-misura>` in `<time>` says that no time signature is present; its text may
  name the symbol to show, "such as an X". **verified**:
  [W3C, senza-misura](https://www.w3.org/2021/06/musicxml40/musicxml-reference/elements/senza-misura/),
  checked 2026-12-26

## Dead ends

- Web search for an engraving rule by Dorico: only forum questions, no manual page (2026-12-26).

## Open questions

- What engraving handbooks (Gould, *Behind Bars*) recommend: not available online.

## Changelog

- 2026-12-26: created, for the owner's question in #750 how a free bar is best marked.
