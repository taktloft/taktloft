---
updated: 2026-11-16
area: notation
---

# Breaking a score into systems (page view)

**Summary:** Notation programs fill a line with bars until the next does not fit, then stretch
the line's spacing to the full width; the last line is stretched only if it is fuller than a
threshold. MuseScore's "last system fill threshold" is the model; alphaTab has the same
setting. We do the same with a cap on the stretch factor.

**Used by:** `docs/PLAN.md` §11 (step 3, breaking), "Starting M1" step 11;
[ADR 0004](../docs/adr/0004-layout-and-rendering.md)

**Related:** [guitar-pro-user-complaints](guitar-pro-user-complaints.md) (complaint 5: layout
and line-break control is unintuitive); [music-fonts](music-fonts.md) (engraving defaults)

## Findings

- MuseScore: the style "Last system fill threshold" decides whether the last, partly filled
  system is stretched to the right margin; 0 % always stretches, 100 % never; one forum
  answer gives 30 % as the default. Users report it only applies to a partial last system and
  that a small stretch remains even at 100 %. **reported**: MuseScore handbook
  ("Systems and horizontal spacing") and forum threads found by search, checked 2026-11-16
  (handbook page itself not read).
- alphaTab has a display setting `lastSystemFillThreshold` (docs describe it as following
  Dorico/MuseScore). Its page layout takes the number of bars per system from `barsPerRow`
  (a fixed count) or from a per-system model layout; how it stretches is in a base class
  (`VerticalLayoutBase`) that we did not read. **reported**: alphaTab docs via search and
  `PageViewLayout.ts`, checked 2026-11-16.
- Our choice (judgement, not from a source): greedy filling on the columns' natural widths,
  each system's elastic spacing scaled to fit, at most 2× for full lines and 1.3× for the
  last one; clef and key repeat at every system start, the time signature only where it
  changes. Optimal breaking (Knuth-Plass style, even lines) is a later improvement.

## Dead ends

- alphaTab's `PageViewLayout.ts` alone does not show the justification; it lives in a base
  class (2026-11-16).

## Open questions

- Whether GP8 repeats the key signature courtesy at the end of the line before a key change
  (we draw the previous bar's key at the start and the change after it).
- How MuseScore chooses the fill threshold default in current versions (30 % is from an old
  forum comment).

## Changelog

- 2026-11-16: created while building the page view.
