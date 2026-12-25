---
updated: 2026-12-24
area: formats
---

# Fermatas, simile bars and tuplets in Guitar Pro files

**Summary:** GP7 and GP8 store fermatas on the **master bar** (a type, a place in quarter notes and
a length between 0 and 1), simile signs on the **bar of a staff**, and tuplets on the rhythm. What
the fermata's length means isn't documented, and no public parser plays it. A tuplet inside
another one is a `<SecondaryTuplet>` beside the `<PrimaryTuplet>`.

**Used by:** #175 (fermatas), #179 (simile bars), #181 (tuplets); `crates/io-gp/src/gpif/`,
`crates/io-gp/src/export/`

**Related:** [gp-file-format](gp-file-format.md) (the rest of GPIF, among it the pickup bar),
[playback-order](playback-order.md) (repeats and jumps)

"alphaTab" = [GpifParser.ts](https://github.com/CoderLine/alphaTab/blob/main/packages/alphatab/src/importer/GpifParser.ts),
`GpifWriter.ts`, `MidiFileGenerator.ts` and `Fermata.ts`, main, read 2026-12-24. "Test files" =
alphaTab's `fermata.gp`, `simile-mark.gp` and `tuplets.gp`, unpacked 2026-12-24. "Manual" = the
[GP8 user guide](https://static.guitar-pro.com/gp8/manual/Guitar-Pro-8-user-guide.pdf), read
2026-12-24.

## Findings

### Fermatas

- `<MasterBar>` holds `<Fermatas><Fermata><Type>Short|Medium|Long</Type><Offset>n/d</Offset>
  <Length>0.5</Length></Fermata></Fermatas>`, after `<Time>` and before `<Bars>`. **verified**:
  test files
- `Offset` counts **quarter notes** from the start of the bar (`1/2` is the second eighth).
  **verified**: the test file's fermatas then stand on its beats
- `Length` is between 0 and 1; 0, 0.21, 0.26, 0.5 and 1 occur, with every type. **verified**: test
  files. What it does isn't documented. **unverified**: how much longer Guitar Pro holds for a
  given length
- Short is drawn as a triangle, medium as the round sign, long as a square. alphaTab doesn't use
  fermatas in playback. **reported**: alphaTab
- The fermata is one symbol for all tracks; its window lets one choose the symbol "and the duration
  of the pause by adjusting the tempo". **verified**: Manual
- Taktloft reads and writes them, keeps `Length`, and plays its own lengths (#175).

### Simile signs

- `<Bar>` holds `<SimileMark>Simple|FirstOfDouble|SecondOfDouble</SimileMark>` between `<Clef>` and
  `<Voices>`; the bar's voices are empty (`-1 -1 -1 -1`). **verified**: test files
- alphaTab plays the previous bar for `Simple`, and the bar **two before** for each half of a
  double one; a simile bar after a simile bar repeats what that one played. **verified**: alphaTab
  (source)

### Tuplets

- `<Rhythm>` holds `<PrimaryTuplet num="3" den="2"/>`. alphaTab reads and writes nothing for a
  second level. **verified**: alphaTab (source), test files
- GP8 has nested n-tuplets and custom ones, given as n:m (5:3). **verified**: Manual and
  [its tuplet page](https://www.guitar-pro.com/docs/gp8/score/note/tuplet), 2026-12-24
- The second level is `<SecondaryTuplet num="5" den="4"/>` in the same `<Rhythm>`. **reported**:
  [gp-2-midi](https://github.com/gwaggott/gp-2-midi/blob/main/docs/formats.md) found it in two
  rhythms of real files; with both ratios multiplied, all 18,031 voices fill their bars
- The secondary one lies **inside** the primary one; one alone is a plain tuplet, and 1:1 means
  none. **reported**: [gp-editor](https://github.com/drakejin/gp-editor) (`gpif-duration.ts` and its
  test, whose document is written by hand), 2026-12-24.
  [oxiguitar](https://github.com/mateusrdp/oxiguitar) and
  [opentab](https://github.com/rmarsigli/opentab) name the element too. The length is the same
  either way round, only the brackets differ
- Taktloft reads and writes it so (#181).

## Dead ends

- The manuals of GP7 and GP8 and the online help
  ([symbols on a note](https://www.guitar-pro.com/docs/gp8/score/note/symbols/note)) don't say what
  a fermata's default length is (2026-12-24).

## Open questions

- What does `Length` do in GP8, and which value does a new fermata get? (Write one of each type,
  save, and compare the file and the time the bar takes.)
- Which of the two is the outer one in a file saved by GP8? (Open `docs/testing/m06/files/tuplets.gp`
  in GP8 and compare the brackets.)

## Changelog

- 2026-12-24: created for #175, #179 and #181.
- 2026-12-24: nested tuplets: the element and its order, from other projects (#181).
