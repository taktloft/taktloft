---
updated: 2026-11-19
area: competitors
---

# Guitar Pro 8 speed on the benchmark song

**Summary:** On the band's benchmark song (7 tracks, 363 bars, ~25k notes; described in
`docs/PLAN.md` §6), Guitar Pro 8 takes about 3.5 s to open the file and about 1 s to show each
note edit, even with "play sound during editing" switched off. Scrolling and starting playback
are fine. The edit lag suggests GP8 re-processes the whole score on every edit, but that is not
proven.

**Used by:** `docs/PLAN.md` §0 (TL;DR), §6 (benchmark), §16 (performance budgets)

**Related:** [guitar-pro-feature-gap](guitar-pro-feature-gap.md) (GP8's full feature set and what we lack), [guitar-pro-user-complaints](guitar-pro-user-complaints.md) (reviewers rarely
mention speed, because their files are small), [guitar-pro-8-interface](guitar-pro-8-interface.md) (GP8's screen layout)

## Findings

- **Open time ~3.5 s**, with GP8 already running, opening the file from its start page.
  **verified**: own measurement (owner, 2026-11-08)
- **Input lag ~1 s per note change**, the same with "play sound during editing" switched off.
  **verified**: own measurement (owner, 2026-11-08)
- Scrolling and playback start are not a problem. **verified**: owner's experience
  (2026-11-08)
- One second for a single note in a 25k-note song, with sound switched off, means GP8 most
  likely re-processes the whole score (layout and/or its playback model) on every edit.
  **unverified**: inference from the two measurements; the check below would confirm it
- The file is moderate in size (1.3 MB of score XML), so the slowness comes from how GP8
  processes the score, not from the amount of data. **unverified**: inference

## Open questions

- **5-minute check:** in a *copy* of the file, delete all tracks but one (or all bars after
  bar 40) and time a note edit again. If the lag shrinks roughly in proportion, GP8's cost per
  edit grows with song size. Comparing page view with screen view shows whether layout is the
  cause.
- GP8 version and computer used for the timing were not recorded; note them when re-measuring.

## Changelog

- 2026-11-08: measured by the owner (recorded in `docs/PLAN.md` §6 v0.3)
- 2026-11-09: moved into the vault
- 2026-11-19: linked to guitar-pro-8-interface
- 2026-11-25: linked to guitar-pro-feature-gap; reviewed, nothing outdated
