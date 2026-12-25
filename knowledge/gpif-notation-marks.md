---
updated: 2026-12-25
area: formats
---

# Clefs and octave signs in Guitar Pro files

**Summary:** GP7 and GP8 store a clef's octave as `<Ottavia>` on the **bar of a staff** and an 8va
over notes as `<Ottavia>` on each **beat**. Both say only how notes are written: frets, pitches and
playback stay. The clef's octave counts on top of the track's usual writing.

**Used by:** #177 (clefs), #178 (octave signs); `crates/io-gp/src/gpif/beats.rs`,
`crates/io-gp/src/export/music.rs`, `crates/io-gp/src/gp5/beats.rs`

**Related:** [gp-file-format](gp-file-format.md) (the rest of GPIF),
[gpif-time-marks](gpif-time-marks.md), [music-fonts](music-fonts.md)

"alphaTab" = [GpifParser.ts](https://github.com/CoderLine/alphaTab/blob/main/packages/alphatab/src/importer/GpifParser.ts),
`GpifWriter.ts` and `Gp3To5Importer.ts`, main, read 2026-12-25. "Test files" = alphaTab's
`ottavia.gp` and `ottavia.gp5`, unpacked 2026-12-25.

## Findings

### GP7 and GP8

- `<Bar>`: `<Clef>G2|F4|C3|C4|Neutral</Clef>`, then `<Ottavia>8va|8vb|15ma|15mb</Ottavia>`, then
  `<Voices>`. **verified**: test files
- `<Beat>`: the same `<Ottavia>` after the stem orientations and right before `<Notes>`, on every beat
  under the sign; there is no start or end. **verified**: test files
- The clef's octave is added to the track's `<Transpose>` (a guitar has −1 octave there), so 8va on a
  guitar gives a plain treble clef. **reported**: alphaTab. **unverified**: in Guitar Pro 8

### GP5

- Bits of the beat's int16 `flags2`: 0x10 = 8va, 0x20 = 8vb, 0x40 = 15ma, 0x100 = 15mb. **verified**:
  test files and alphaTab
- A clef has no octave of its own. **reported**: alphaTab reads none

### MusicXML

- `<pitch>` is what sounds (but for `<transpose>`) also under an `<octave-shift>`; `type="down"` is 8va,
  `size` is 8 or 15. **verified**:
  [octave-shift](https://www.w3.org/2021/06/musicxml40/musicxml-reference/elements/octave-shift/),
  2026-12-25
- A clef's octave is `<clef-octave-change>`; programs write a guitar with it, with
  `<octave-change>` in `<transpose>`, or both. Taktloft adds the two for guitars and basses.
  **verified**: own import tests

## Open questions

- What does Guitar Pro 8 show for an 8va or 8vb clef on a guitar? (Open
  `docs/testing/m06/files/clefs.gp` in GP8 and look at bar 6.)

## Changelog

- 2026-12-25: created for #177 and #178.
