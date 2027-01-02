---
updated: 2027-01-01
area: notation
---

# Instrument abbreviations (short names of tracks)

**Summary:** The RISM instrument abbreviations are a cataloguing vocabulary for describing the
scoring of a work in a library catalogue, not a convention for the staff labels of an engraved
score. They are lowercase, without a full stop and Italian-derived, and they have no entry for
most General MIDI sounds. Taktloft's default short names therefore follow the usual orchestral
and band abbreviations (*Vln.*, *Vc.*, *Tpt.*, *E.Gtr.*); RISM was only cross-checked.

**Used by:** issue #573 (Add Track dialog: short name), `ui/messages/gm.en.json` (`gmShort…` keys)

**Related:** [german-music-terminology](german-music-terminology.md) (German terms for the UI)

## Findings

- RISM's list is "the standardized list of abbreviations used by RISM to designate instruments,
  including vocal instruments". Families (*strings*, *brasses*) are in English; individual
  instruments are abbreviated from their Italian name; voices are capitals (`S`, `A`, `T`, `B`,
  `V`), non-vocal instruments lowercase. Regional instruments not on the list are written out in
  full in their language. **verified**: [RISM Cataloging Guidelines, 10.1 Instrument
  abbreviations](https://guidelines.rism.info/abbreviations.html), read 2026-12-13
- Examples from the list: `vl`, `vla`, `vlc`, `cb`, `fl`, `fl.picc`, `ob`, `cl`, `fag`,
  `saxofono` (with `s-`, `a-`, `t-`, `bariton-` prefixes), `cor`, `tr`, `trb`, `tb` (tuba),
  `timp`, `arp` (harp), `guit`, `electric-guit`, `b-electric-guit`, `batt` (drum kit), `pf`,
  `org`, `cemb`, `accordion`. Additions follow the instrument (`vl conc`, `ob d'amore`, `cl in A`).
  **verified**: same page, 2026-12-13
- The list has nothing for synth leads, pads or effects, and none for several ethnic and
  percussive General MIDI sounds (steel drums, melodic tom, reverse cymbal, the sound effects),
  and it is written for scores of the 16th to 19th century (*cor di bassetto*, *serpentone*).
  Comparison with Taktloft's 129 catalogue entries: own reading of the page, 2026-12-13.
  **verified**
- Conventions in printed scores (staff labels after the first system) are a different set:
  capitalised, with a full stop, in the language of the score (English *Vln., Vc., Cb., Bsn.,
  Hn., Tpt., Tbn., Tba., Timp., Pno.*; German *Vl., Vc., Kb., Fg., Hr., Trp., Pos., Pk.*). Taktloft's
  choice follows these; sources not checked one by one. **unverified**: general engraving
  practice (Gould, *Behind Bars*; MuseScore's and Guitar Pro's defaults); confirm against one of
  them before the list is published as a reference.

- The German short names are in `ui/messages/gm.de.json` (#944): the score conventions above where
  there is one, otherwise Taktloft's own (*A-Git.*, *E-Git.*, *Bs.*, *Dr.*). **unverified** against
  printed German band scores.

## Dead ends

- `opac.rism.info/scoring-abbreviations` is behind an Anubis proof-of-work bot check; automated
  fetches get the challenge page, not the list (2026-12-13). The same list is published on
  `guidelines.rism.info`, which was readable.
- Web search summaries did not show the table, only that it exists (2026-12-13).

## Changelog

- 2027-01-01: German short names added; the names are now in `ui/messages/gm.*.json` (#944)
- 2026-12-13: created (is RISM the right standard for the default short names, #573?)
