---
updated: 2026-12-29
area: formats
---

# Clefs, octave signs, slashes and guitar techniques in Guitar Pro files

**Summary:** GP7 and GP8 store a clef's octave as `<Ottavia>` on the **bar of a staff** and an 8va
over notes as `<Ottavia>` on each **beat**. Both say only how notes are written: frets, pitches and
playback stay. The clef's octave counts on top of the track's usual writing.

Slashes are a flag of the track's view and an empty element on the beat. Golpe, rasgueado,
whammy bar vibrato and the legato slur stand on the beat, wide vibrato and the pick scrape on the note.

**Used by:** #177 (clefs), #178 (octave signs), #176 (slashes), #185 (guitar techniques); `crates/io-gp/src/gpif/beats.rs`,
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
  guitar cancels it: the notes stand where they sound. Guitar Pro 8 draws a guitar's clef without any 8,
  and this one with an 8 above. **verified**: `docs/testing/m06/files/clefs.gp`, bar 6 (owner, 2026-12-28)

### Slashes and guitar techniques, GP7 and GP8

"Test files" here = alphaTab's `beat-slash.gp`, `golpe.gp`, `rasgueado.gp`, `slash.gp`, `pick-slide.gp`
and `tremolo-vibrato.gp`, 2026-12-25; "manual" = the
[GP8 user guide](https://static.guitar-pro.com/gp8/manual/Guitar-Pro-8-user-guide.pdf), 2026-12-25.

- Slash staff: bit 2 of a track's flag in `PartConfiguration` ([gp-file-format](gp-file-format.md)).
  GP8 draws one line above the standard staff, one slash per beat, stems up. **reported**: manual
- `<Beat>`, right before `<Notes>`: `<Slashed />` (the notes stay in the file),
  `<Golpe>Finger|Thumb</Golpe>`, `<Legato origin="true" destination="false" />` (each beat of a slur but
  the last has the origin, each but the first the destination). **verified**: test files
- Beat properties: `Rasgueado` with `<Rasgueado>ii_1</Rasgueado>` (18 patterns: fingers, `_1` even,
  `_2` short short long) and `VibratoWTremBar` with `<Strength>Slight|Wide</Strength>`. **verified**:
  test files. The stroke directions of *ppp* are our guess: **unverified**
- Note: `<Vibrato>Slight|Wide</Vibrato>`; in `Slide`'s `<Flags>`, 64 = pick scrape down,
  128 = up. **verified**: test files; [alphaTab](https://github.com/CoderLine/alphaTab)'s importer, 2026-12-29.
  Taktloft plays down as falling in pitch, towards the neck (#841)
- `<Whammy>` counts 100 a whole tone, so a quarter tone is 25. **reported**: alphaTab
- Guitar Pro plays golpes, but no pick scrapes ("only there for notation sake"). **reported**: manual
- alphaTab draws a finger's golpe as an asterisk above the staff, a thumb's below; Guitar Pro's online
  manual says above for both. **reported**

### GP3 to GP5

- Beat flags: 0x02 is a vibrato of the whole beat (GP3 also 0x01), read as slight whammy bar vibrato as
  alphaTab does; `flags2` 0x01 in GP4 and GP5 is a rasgueado without its fingers, read as `ii_1`.
  **reported**: alphaTab. **unverified**: what Guitar Pro 8 makes of them
- Octave signs, in GP5 only: bits of the beat's int16 `flags2`: 0x10 = 8va, 0x20 = 8vb, 0x40 = 15ma, 0x100 = 15mb. **verified**:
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

- What do GP3 to GP5 beat vibratos and rasgueados look like in Guitar Pro 8, how does it draw a thumb's
  golpe, and which way go the strokes of *ppp*?

## Changelog

- 2026-12-25: slashes and guitar techniques added (#176, #185).
- 2026-12-25: created for #177 and #178.
- 2026-12-28: a guitar's clefs in Guitar Pro 8 (#823). Only that part reviewed.
- 2026-12-29: the pick scrape's directions corrected: down is towards the neck (#841). Only that part reviewed.
