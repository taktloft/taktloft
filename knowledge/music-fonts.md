---
updated: 2026-12-25
area: notation, legal
---

# Music and text fonts for the score

**Summary:** The score is drawn with **Bravura 1.482** (Steinberg, SMuFL reference font, SIL
OFL 1.1 with Reserved Font Name "Bravura") for music symbols and **Noto Sans SemiBold 2.015**
or **Noto Serif SemiBold 2.015** (OFL 1.1) for tab numbers and text. All may be bundled unchanged with GPL software; an image
made from their outlines (our glyph atlas) is not itself under the OFL. SMuFL's metadata gives
every glyph's code point, and Bravura's metadata its bounding boxes, stem anchors and the
engraving defaults (line thicknesses) we use.

**Used by:** [ADR 0004](../docs/adr/0004-layout-and-rendering.md), `docs/PLAN.md` §8 (music
font), `crates/layout/fonts/README.md`, `crates/layout/src/glyph_list.rs`,
`crates/layout/src/column.rs` (engraving constants)

**Related:** [printing-and-pdf](printing-and-pdf.md) (embedding the fonts in PDF files), [msdf-glyph-atlas](msdf-glyph-atlas.md) (how the glyphs become an atlas),
[open-source-licences](open-source-licences.md) (licence compatibility),
[gp-file-format](gp-file-format.md) (drum staff positions from Guitar Pro files)

## Findings

### Bravura

- Latest release **bravura-1.482**, published 2026-08-24; assets `Bravura.otf` (889,228
  bytes), `Bravura.woff2`, `BravuraText.otf`, `Bravura.json` (metadata, 1.26 MB),
  `OFL.txt`, `OFL-FAQ.txt`, `FONTLOG.txt`. Repository licence OFL-1.1. **verified**: GitHub
  API `repos/steinbergmedia/bravura/releases/latest`, 2026-11-11
- Licence text: "Copyright © 2015, Steinberg Media Technologies GmbH, with Reserved Font
  Name "Bravura"", SIL Open Font License 1.1. **verified**: `OFL.txt` of the release,
  2026-11-11
- Units: SMuFL metadata is in staff spaces; the font's em is four staff spaces (Bravura's
  `unitsPerEm` is 1000, so 250 units per staff space). **verified**: `Bravura.json` and
  `ttf-parser`, 2026-11-11
- Engraving defaults from `Bravura.json` (staff spaces): staff line 0.13, stem 0.12, beam
  0.5, beam spacing 0.25, ledger line 0.16 with extension 0.4, thin bar line 0.16, thick 0.5,
  thin–thick separation 0.4, tie and slur mid 0.22 / ends 0.1. **verified**: `Bravura.json`
  1.482, 2026-11-11
- Bounding boxes (staff spaces, y up): noteheadBlack 0…1.18 × −0.5…0.5; gClef 0…2.684 ×
  −2.632…4.392; 6stringTabClef −0.012…1.632 × −2.992…3.056; flag8thUp 0…1.056 × −3.24…0.036
  (origin at the stem end). Stem anchors of noteheadBlack: stemUpSE (1.18, 0.168), stemDownNW
  (0, −0.168). **verified**: `Bravura.json` 1.482, 2026-11-11
- Code points used (all 67 checked against `glyphnames.json`): noteheads E0A0–E0B3,
  parentheses E0F5/E0F6, clefs E050/E052/E062/E064/E05C/E069, tab clefs E06D (6 string) and
  E06E (4 string), time signature digits E080–E089, accidentals E260–E264, rests E4E1–E4EB,
  flags E240–E24B, augmentation dot E1E7, tuplet digits E880–E889. **verified**: SMuFL
  `glyphnames.json` from the w3c/smufl repository, 2026-11-11
- Notation pass additions (2026-11-16): repeatDot E044, segno E047, coda E048, articulations
  E4A0–E4A5 and E4AC/E4AD, wiggleTrill EAA4, diamond noteheads E0D8/E0D9/E0DB (harmonics),
  arrowheads EB78/EB7C (bends); the text font also gets the en dash U+2013. Ties, slurs and
  bend arrows are drawn as chains of thin quads (renderer has no curves), 0.1 → 0.22 staff
  spaces thick. **reported**: code points copied from SMuFL's glyph names in the layout's
  glyph list; not re-checked against `glyphnames.json` on this date.
- Bravura has no tab clef for 7 strings; we scale the 6-string one. **verified**: SMuFL
  glyph list (only 4- and 6-string tab clefs), 2026-11-11

- Notation polish additions (2026-11-17): tremolo1–3 E220–E222 (slashes on a stem, centred on
  it) and ornamentTrill E566 ("tr"). Slap, pop and tap are the text letters S, P, T; fades are
  hairpins and the whammy curve is drawn from lines, so they need no glyph. **verified**: the
  glyphs rendered as expected in the page view (visual check, 2026-11-17); code points from
  SMuFL's glyph names, not re-checked against `glyphnames.json`.
- Chord diagrams (M3, 2026-11-20): fretboardFilledCircle E858 (dots), fretboardX E859 and
  fretboardO E85A (not played / open over a string); grid, nut and barre are drawn from lines.
  **verified**: code points checked against SMuFL's `glyphnames.json`, 2026-11-20
- Slashes and guitar techniques (#176, #185, 2026-12-25): slash noteheads E101 (quarter and shorter),
  E103 (half), E102 (whole), E10A (double whole); wide vibrato stroke EAB3; guitarGolpe E842. Whammy bar vibrato
  and pick scrapes are drawn from lines.
- Engraving rules applied for the marks (own decisions, from common practice, not
  researched against a style guide; **unverified**): tremolo slashes go on the stem on the
  notes' side of the beams (or flag); stem tips decide where they sit, so a beamed beat's
  slashes sit under its beam. Stems of tab rhythm marks carry smaller slashes.

### Noto Sans

- Noto Sans 2.015 (latest release of `notofonts/latin-greek-cyrillic`, 2024-11-20) ships only
  as a 117 MB zip; single hinted TTFs are in the `notofonts/notofonts.github.io` repository
  under `fonts/NotoSans/hinted/ttf/`. Licence OFL-1.1, "Copyright 2022 The Noto Project
  Authors", no Reserved Font Name in its `OFL.txt`. **verified**: GitHub API and the files,
  2026-11-11
- Kali has only Noto Sans Mono installed system-wide, not the proportional Noto Sans.
  **verified**: `fc-list`, 2026-11-11

### Noto Serif

- Noto Serif SemiBold 2.015 as a single static TTF (506,824 bytes, 1000 units per em) comes
  with the npm package `@expo-google-fonts/noto-serif` 0.4.2. Licence OFL-1.1, "Copyright 2022
  The Noto Project Authors", no Reserved Font Name in that line. **verified**: the font's name
  table and the package's licence file, 2026-12-24

### SIL Open Font License (FAQ shipped with Bravura)

- FAQ 1.1: fonts may be used to make graphics; "You remain the author and copyright holder of
  that newly derived graphic". Our glyph atlas is such a graphic. **verified**: `OFL-FAQ.txt`
  of bravura-1.482, 2026-11-11
- FAQ 1.4: selling software that bundles OFL fonts is allowed, unmodified or modified.
  FAQ 1.10: a font "bundled within a program" may be distributed without the OFL text, but
  including it is recommended. A mobile-app answer: include the copyright statement, licence
  notice and licence text, ideally mentioned in an About box. **verified**: `OFL-FAQ.txt`,
  2026-11-11
- FAQ 2.5 / 2.6: subsetting or "optimizing" a font makes it a Modified Version, which must not
  use the Reserved Font Name. So we ship Bravura unchanged and make the atlas separately.
  **verified**: `OFL-FAQ.txt`, 2026-11-11

### Guitar Pro drum positions

- A drum articulation's `StaffLine` is a staff position counted in steps (half staff spaces)
  below the top line of the five-line staff: snare (MIDI 38) 3 = C5, ride (51) 0 = top line,
  crash (49) −2 = first ledger line above, closed hi-hat (42) −1, kick (35) 8 = bottom line.
  **verified**: own analysis of the benchmark song's drum kit, 2026-11-11 (details in
  [gp-file-format](gp-file-format.md))

## Dead ends

- `raw.githubusercontent.com/steinbergmedia/bravura/master/redist/glyphnames.json` returns
  404; SMuFL's `glyphnames.json` is in `w3c/smufl` (`gh-pages/metadata/glyphnames.json`).
  (2026-11-11)

## Open questions

- Text in arbitrary scripts (section and track names, lyrics) needs glyphs beyond the
  Latin-1 set in the atlas: generate them on demand, or draw text another way (M1, ADR 0004).

## Changelog

- 2026-11-11: created in spike S2 (fonts for the score renderer, licences, SMuFL metadata)
- 2026-11-16: added the notation pass's code points and how curves are drawn
- 2026-11-17: tremolo and trill glyphs (notation polish); reviewed the note, nothing else outdated
- 2026-11-20: fretboard glyphs for chord diagrams (M3); reviewed the note, nothing outdated
- 2026-12-24: added Noto Serif; dropped the open question about font credits (the app and the
  handbook have them)
- 2026-12-25: slash noteheads, wide vibrato and golpe (#176, #185)
