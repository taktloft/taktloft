---
updated: 2026-11-09
area: formats
---

# Guitar Pro file formats

**Summary:** Guitar Pro 7 and 8 save `.gp` files: a ZIP that holds the score as GPIF XML plus
GP's own view data. Identical bars, beats and notes are stored once and referenced by ID, so a
file can show far more notes than it stores. Older versions use other containers (`.gpx`,
`.gp3`–`.gp5`). The format is not publicly documented.

**Used by:** `docs/PLAN.md` §6 (benchmark findings), §13 (file formats), spike S0

**Related:** [trademark-gp-abbreviation](trademark-gp-abbreviation.md) (the `.gp` extension is
one reason "GP" reads as Guitar Pro)

## Findings

- A GP8 `.gp` file is a ZIP; the score inside is GPIF XML. The benchmark file is GPIF revision
  13001: 227 KB compressed, 1.3 MB of score XML. **verified**: own analysis of the benchmark
  file, 2026-11-08
- **Deduplication:** identical bars, beats and notes are stored once and referenced by ID. In
  the benchmark file, 904 stored beats are shown as 16,677 beats, and 406 stored notes as
  25,407 notes. An importer must expand them into separate objects, or editing one bar would
  change every identical copy. **verified**: own analysis, 2026-11-08
- GP8 also stores its own view and layout data in `ScoreViews/*.gpsv` (binary, ~1.4 MB in the
  benchmark file). It isn't needed to read the music. **verified**: own analysis, 2026-11-08
- File history: `.gp` since GP7 (April 2017); `.gpx` in GP6 (2010, a compressed container
  holding GPIF); `.gp3`/`.gp4`/`.gp5` before that (binary formats). **reported**:
  [docs.fileformat.com: GP file](https://docs.fileformat.com/audio/gp),
  [fileinfo.com: .GP](https://fileinfo.com/extension/gp), checked 2026-11-09
- The GP7/8 format is undocumented and changes between versions, so writing it is risky.
  **unverified**: from plan v0.3, source not recorded
- alphaTab (MPL-2.0) reads GP files and is a useful reference implementation; MPL applies only
  to the files it covers, so it fits every business model. **unverified**: from plan v0.3,
  source not recorded; check alphaTab's licence file and supported versions

## Open questions

- Which GPIF revisions do GP7.0 through the latest GP8 write, and what changes between them?
- How does GPIF encode the things our model needs most: tunings for 7/8-string guitars, drum
  pieces, tempo ramps, sections?

## Changelog

- 2026-11-08: benchmark file analysed (recorded in `docs/PLAN.md` §6 v0.3)
- 2026-11-09: moved into the vault, together with format facts from plan §3.7 and §13
- 2026-11-09: took over the file-history sources from trademark-gp-abbreviation
