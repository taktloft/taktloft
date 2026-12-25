---
updated: 2026-12-25
area: formats
---

# MuseScore files, and MusicXML between programs

**Summary:** `.mscz` is a ZIP with the score as `.mscx`, an undocumented XML that says music as
written: chords one after the other with MuseScore's own words for techniques. Versions 3 and 4
differ in details, 1 and 2 in the structure. Taktloft turns it into MusicXML and imports that.
MusicXML itself has media types but no named clipboard format.

**Used by:** `crates/io-mscz` (#160), `crates/io-musicxml` and the clipboard (#155)

**Related:** [gp-file-format](gp-file-format.md) (the other format with frets),
[open-source-licences](open-source-licences.md) (MuseScore is GPL-3.0-only: facts only, no code and
none of its test files here)

Sources: "3.2.3" = own observation of files saved and opened with MuseScore 3.2.3 (Debian's
`musescore3`), 2026-12-24. "4.4" = the reading and writing code and reference files of
[MuseScore v4.4.4](https://github.com/musescore/MuseScore/tree/v4.4.4), read 2026-12-24. No
MuseScore 4 ran here: what it saves is known from those files only.

## Findings

### Container and structure

- The ZIP's `META-INF/container.xml` names the `.mscx`; `Excerpts/` holds the parts, which repeat the
  score; 4.x adds `audiosettings.json` (its mixer), the style and view settings. **verified**: 3.2.3,
  4.4
- `<museScore version="3.01|4.x">` → `<Score>` → `<Part>` (its staves, `<Instrument>` with
  `<StringData>`, `<Drum>`s, channels) and `<Staff id>` with `<Measure>` → `<voice>` → chords, rests and
  everything else in reading order. `<location>` with `<fractions>` moves the place in the voice.
  **verified**: 3.2.3, 4.4
- Spanners (ties, slurs, glissandos, bends, voltas, palm mutes) stand at both ends, with the distance
  to the other as `<next>`/`<prev>` and a location (measures, fractions, notes). **verified**: 3.2.3, 4.4
- A measure with `multiMeasureRest` stands for the rests after it, which are in the file too: skip it.
  Bars that repeat the last are `RepeatMeasure` (3.x) or `MeasureRepeat` (4.x). **verified**: 4.4
- Tempo is in quarters per **second**. `KeySig` has the written key as `accidental` in 3.x, the
  sounding one as `concertKey` in 4.x. `tpc` counts fifths: 14 is C. **verified**: 3.2.3, 4.4
- MuseScore 3.2.3 drops a volta that ends at the end of the score when it opens the file. **verified**:
  3.2.3

### Strings and drums

- `string` 0 is the **highest** string; `StringData` lists tunings from low to high; `pitch` is what
  sounds. **verified**: 3.2.3, 4.4
- Files that 4.x made from Guitar Pro files have a `StringData` an octave above the notes when the
  instrument is written an octave higher: string plus fret isn't the pitch. **verified**: 4.4's
  reference files
- `<Drum pitch>` has a `line` in half spaces below the top line, as Guitar Pro has. **verified**: 4.4

### Octave signs

- Under an `Ottava` line (`8va`, `8vb`, `15ma`, `15mb`; the same in the notation and the linked tab staff)
  `pitch` is what is **written**: the sound is `pitch` + 12 per octave, and string and fret match the
  sound. **verified**: MuseScore 4.5.2's `note.cpp` and `stringdata.cpp`, 2026-12-25

### Techniques

- A dead note is `<ghost>` in 3.x and `<dead>` in 4.x, where a ghost note is one in brackets. **verified**:
  3.2.3, 4.4
- `<Bend>` has points: time 0 to 60 over the note, pitch 100 for a whole tone. From 4.2 on a
  `GuitarBend` spanner leads to a second note instead (types 0 to 3: bend, pre-bend, grace note bend,
  slight bend). **verified**: 4.4
- A harmonic can be a silent note with a diamond note above it and a line whose text says which kind
  (AH, PH, SH, TH, Fdbk). **verified**: 4.4
- `Arpeggio` `subtype`: 0 plain, 1 up, 2 down, 3 bracket, 4 up straight, 5 down straight. "Up" is from
  low to high, a down-stroke on a guitar. `glissandoShift` marks a slide that strikes the second note
  again. **verified**: 4.4
- The whammy bar line of 4.x has no curve in the file, not even when it came from a Guitar Pro file
  that has one. **verified**: 4.4's reference files

### Comparison with Guitar Pro

- MuseScore's reference files come in pairs with the `.gp`, `.gpx` and `.gp3` to `.gp5` files they were
  imported from. Notes, techniques, repeats, endings, jumps and tempos that Taktloft reads from both
  agree, apart from the whammy bar, the dynamics of rests and drum names. Of about 1,300 files, those
  of versions 1 and 2 are refused, the rest opens. **verified**: own comparison, 2026-12-24

### MusicXML

- Media types: `application/vnd.recordare.musicxml` (`.mxl`) and
  `application/vnd.recordare.musicxml+xml` (`.musicxml`). The page names no clipboard format.
  **verified**: [W3C MusicXML 4.0](https://www.w3.org/2021/06/musicxml40/tutorial/compressed-mxl-files/),
  2026-12-24
- What MuseScore 3.2.3 makes of MusicXML: it joins two `<rehearsal>` elements of one direction; it
  doesn't draw `<bend>`s; saved again, parts with notation and tab have some strings and frets worked
  out anew, and brush, let ring and palm mute marks and the swing of `<sound>` are gone. **verified**:
  3.2.3

## Dead ends

- A name for MusicXML on the clipboard: a web search found none (2026-12-24). MuseScore's own clipboard
  has its MSCX format (**reported**: [forum](https://musescore.org/en/node/295346)).

## Open questions

- Files saved by MuseScore 4 itself: does it write what its code and reference files say? (The owner's
  test, `docs/testing/m05/README.md`.)

## Changelog

- 2026-12-25: octave signs (#178). Rest unchecked since 2026-12-24.
- 2026-12-24: created for the import (#160), with what #155 found about MusicXML.
