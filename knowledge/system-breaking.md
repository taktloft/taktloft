---
updated: 2026-12-23
area: notation
---

# Breaking a score into systems (page view)

**Summary:** Notation programs fill a line with bars until the next does not fit, then stretch
the line's spacing to the full width; the last line is stretched only if it is fuller than a
threshold (MuseScore's "last system fill threshold"; alphaTab has the same setting). We choose
all breaks together instead (total fit), with a cap on the stretch factor and a cost for a
nearly empty last line.

**Used by:** `docs/PLAN.md` §11 (step 3, breaking); issues #147, #168;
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
- Our choice (judgement, not from a source): total fit over the song in the manner of
  Knuth and Plass's line breaking, the cost of a line being the square of its stretch, at most
  2× for full lines and 1.3× for the last one; clef and key repeat at every system start, the
  time signature only where it changes. How it is built: [ADR 0004](../docs/adr/0004-page-view.md) (#168).
- How far an edit's new breaks ripple (**verified**: our unit test on 1 song of random bar
  widths, 2026-12-23): in a third of the edits no other system changes, the median is 4
  systems, the longest tails about 45. With bars of a periodic width the old and the new breaks
  may never line up again.

## Dead ends

- alphaTab's `PageViewLayout.ts` alone does not show the justification; it lives in a base
  class (2026-11-16).

## Open questions

Unchecked since 2026-11-16:

- Whether GP8 repeats the key signature courtesy at the end of the line before a key change
  (we draw the previous bar's key at the start and the change after it).
- How MuseScore chooses the fill threshold default in current versions (30 % is from an old
  forum comment).

## Changelog

- 2026-12-23: total fit replaces greedy filling (#168); how far an edit ripples.
- 2026-11-16: created while building the page view.
