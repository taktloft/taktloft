---
updated: 2026-12-25
area: formats
---

# Guitar Pro file formats

**Summary:** Guitar Pro 7 and 8 save `.gp` files: a ZIP that holds the score as GPIF XML plus
GP's own view data (among it `PartConfiguration`, which notation each track shows). GPIF keeps
each kind of object (master bars, bars, voices, beats, notes, rhythms) in a flat list and links
them by ID; identical **beats and notes** are stored once and referenced many times, also across
tracks, while bars and voices are not shared. A master bar lists one bar **per staff**. The
format is not publicly documented; alphaTab's parser is the best public reference. Our importer
(spike S0) follows the facts below and reproduces every count of the benchmark file. Older
versions (`.gpx`, `.gp3`–`.gp5`) are in [gp-legacy-formats](gp-legacy-formats.md); the sound and
mixer data of all versions in [gp-rse-sound](gp-rse-sound.md).

**Used by:** `docs/PLAN.md` §6 (benchmark findings), §13 (file formats), spike S0
([ADR 0001](../docs/adr/0001-gp-import.md), `crates/io-gp`), #141 (notation per track,
`crates/io-gp/src/parts.rs`)

**Related:** [gp-legacy-formats](gp-legacy-formats.md), [gp-rse-sound](gp-rse-sound.md),
[open-source-licences](open-source-licences.md) (alphaTab's licence),
[playback-order](playback-order.md) (repeats, endings, jumps, triplet feel),
[gpif-time-marks](gpif-time-marks.md) (fermatas, simile signs, nested tuplets),
[rust-crates](rust-crates.md) (XML and ZIP crates), [music-fonts](music-fonts.md) (drum
positions), [guitar-physical-model](guitar-physical-model.md) (the engine that plays bends,
slides and accents), [neural-guitar-synthesis](neural-guitar-synthesis.md) (note fields exported
for training data)

Sources: "own analysis" = the benchmark file in `bench/corpus/` (GP 8.0.0, GPIF revision 13001),
examined with Python and `gpstat`, 2026-11-08/09. "alphaTab" =
[GpifParser.ts](https://github.com/CoderLine/alphaTab/blob/develop/packages/alphatab/src/importer/GpifParser.ts)
and its neighbours (`Gp7To8Importer.ts`, `PartConfiguration.ts`, `../model/Automation.ts`),
`develop` branch, read 2026-11-09 (commit not recorded). Format facts known only from alphaTab
(its authors' reading) are **reported**; those we also saw in the benchmark file are
**verified**. Condensed 2026-12-05 (#405); the changelog is in git history.

## Findings

### Container

- A GP8 `.gp` file is a ZIP; the score is `Content/score.gpif` (benchmark: 227 kB compressed,
  1.3 MB XML). Other entries: `VERSION` ("7.0"), `meta.json`, `Content/BinaryStylesheet`,
  `PartConfiguration`, `LayoutConfiguration`, `Preferences.json`, `Stylesheets/*.gpss`,
  `ScoreViews/*.gpsv` (GP's binary view cache, ~1.4 MB, not needed for the music). All DEFLATE.
  **verified**: own analysis
- `Content/PartConfiguration` says which notation each track shows: big-endian u32 count of
  score views; per view a bool byte (multi-rest), a u32 count and one flag byte per track (bit 0
  standard notation, bit 1 tab, bit 2 slash, bit 3 numbered); then a u32 (active view). GP8
  writes one view of all tracks followed by one view per track (benchmark: 62 bytes = 8 views
  for 7 tracks, all flags 3). A flag byte of 0 counts as standard notation. **verified**:
  alphaTab `PartConfiguration.ts` at commit `9dc087c`, read 2026-12-03, and own analysis. The
  importer reads the first view's flags into each track's notation (#141, #176; numbered counts
  as not imported). GPIF has no notation visibility of its own.
- File history: `.gp` since GP7 (April 2017); `.gpx` in GP6 (2010; BCFZ/BCFS container);
  `.gp3`/`.gp4`/`.gp5` before (binary, "FICHIER GUITAR PRO"). **reported**:
  [docs.fileformat.com](https://docs.fileformat.com/audio/gp),
  [fileinfo.com](https://fileinfo.com/extension/gp), 2026-11-09

### Structure and sharing

- Top level of `<GPIF>`: `GPVersion` (8.0.0), `GPRevision` (13001; `required` 12024,
  `recommended` 13000), `Encoding`, `Score` (title etc. as CDATA, page layout), `MasterTrack`,
  `Tracks`, `MasterBars`, `Bars`, `Voices`, `Beats`, `Notes`, `Rhythms`, `ScoreViews`.
  **verified**: own analysis
- References are whitespace-separated ID lists: `MasterTrack/Tracks` (track order),
  `MasterBar/Bars`, `Bar/Voices` (four slots, `-1` = empty), `Voice/Beats`, `Beat/Notes`,
  `Beat/Rhythm ref="…"`. **verified**: own analysis
- `MasterBar/Bars` has one entry **per staff**: tracks in master-track order, staves in order
  within a track (a piano with two `<Staff>` takes two entries); `-1` = no bar. **reported**:
  alphaTab `_buildModel`
- **Sharing:** beats and notes are deduplicated, also across tracks (241 of the benchmark's 904
  beats are used in more than one track). Bars and voices are not (2,541 bars = 363 master bars
  × 7 tracks; 1,553 voices, each referenced once). 904 stored beats show as 16,677, 406 stored
  notes as 25,407; 12 `<Rhythm>` elements serve all 904 beats. **verified**: own analysis;
  alphaTab clones beats and notes on every reference but not bars or voices, which agrees

### Master bars

- `<Time>` "N/D"; `<Key>` with `AccidentalCount` (negative = flats) and `Mode`; `<Section>` with
  `Letter` and `Text` (CDATA, may have surrounding newlines); `XProperties` hold beaming rules.
  **verified**: own analysis
- `<Repeat start end count>`; `<AlternateEndings>` is a list of pass numbers ("1 2", a bitmask
  in alphaTab); `<Directions>` with `<Target>` (Coda, DoubleCoda, Segno, SegnoSegno, Fine) and
  `<Jump>` (DaCapo…, DaSegno… — GP writes "DaSegno" for "Dal Segno", DaCoda, DaDoubleCoda);
  `<TripletFeel>` (NoTripletFeel, Triplet8th, Triplet16th, Dotted8th, Dotted16th, Scottish8th,
  Scottish16th); `<DoubleBar/>`, `<FreeTime/>`; `<Fermatas>`
  ([gpif-time-marks](gpif-time-marks.md)). **verified**: alphaTab's test files (none in the
  benchmark); playback meaning in [playback-order](playback-order.md). alphaTab clears the
  double-bar flag on the last master bar because GP sometimes sets it by mistake. **reported**

### Tracks and staves

- `InstrumentSet/Type` names the instrument (electricGuitar, steelGuitar, electricBass, drumKit,
  leadSynthesizer, …); MIDI program in `Sounds/Sound/MIDI/Program`. **verified**: own analysis
- Tuning is per staff: `Staves/Staff/Properties/Property[@name="Tuning"]/Pitches`, MIDI pitches
  **lowest string first** (drop-A 7-string: 33 40 45 50 55 59 64). `CapoFret`,
  `PartialCapoFret`, `PartialCapoStringFlags`, chord collections and a `<Name>` ("Standard" or
  empty) sit next to it. Drum kits carry a dummy tuning of zeros marked `<Flat/>`. **verified**:
  own analysis. alphaTab also accepts a track-level tuning for all staves. **reported**
- The RSE sound, effect chain and mixer start values of a track: [gp-rse-sound](gp-rse-sound.md).
- Other track elements in the benchmark: Color ("r g b"), Transpose (Chromatic, Octave: guitars
  −1 octave, i.e. written an octave higher), Lyrics, Automations, RSE, MidiConnection,
  PlaybackState, AudioEngineState, SystemsLayout, NotationPatch. **verified**: own analysis

### Rhythms and beats

- `<NoteValue>`: Long, DoubleWhole, Whole, Half, Quarter, Eighth, 16th, 32nd, 64th, 128th,
  256th; `<AugmentationDot count="n"/>`; `<PrimaryTuplet num="3" den="2"/>` = 3 in the time of
  2. **verified**: own analysis (all 1,553 voices fill their bars exactly) and alphaTab (value
  names). Nested ones: [gpif-time-marks](gpif-time-marks.md). Grace beats (`<GraceNotes>` BeforeBeat or
  OnBeat) don't count toward the bar length (the bar sums only match without them).
- Beat elements seen: Dynamic (PPP…FFF), Rhythm, Notes (missing = rest), GraceNotes, Fadding
  (sic), Hairpin, Whammy (attributes), Tremolo, Wah, stem orientations, Properties
  (PrimaryPickupVolume, PrimaryPickupTone, Slapped, Popped). **verified**: own analysis and
  alphaTab's test files (`effects.gp`, 2026-11-17); no vendored test file has a `Hairpin`
  (2026-12-03), so it came from the benchmark (unchecked since 2026-11-17). alphaTab also reads
  Chord, Arpeggio, FreeText, Legato, Ottavia, Lyrics, Slashed, DeadSlapped, Golpe, Timer, Brush,
  PickStroke, VibratoWTremBar, Barre, Rasgueado. **reported**
- **Pickup bar:** an empty `<Anacrusis />` in `<MasterTrack>` marks the first bar; it keeps the
  full time signature and holds fewer beats. alphaTab places tempo changes in it by its actual
  length and counts the metronome from the end of a full bar. GP8's manual: with *Bar >
  Anacrusis* on, the first **and the last** bar aren't marked red when they are short. GP3 to GP6
  files have no such mark that we know. **verified**: alphaTab's `anacrusis.gp`,
  `GpifParser.ts`, `MidiFileGenerator.ts` (main) and the
  [GP8 user guide](https://static.guitar-pro.com/gp8/manual/Guitar-Pro-8-user-guide.pdf),
  2026-12-24. Imported and written since then (#399).
- **Marks of a whole beat** as imported since 2026-11-17 (`model::BeatMarks`), from alphaTab's
  `effects.gp`, `trills.gp`, `whammy-advanced.gp`, `other-effects.gp`: `<Tremolo>1/8|1/4|1/2
  </Tremolo>` is tremolo picking: the repeated value as a fraction of a quarter note, so 1/2 is
  eighths (1 slash), 1/4 sixteenths (2), 1/8 thirty-seconds (3). **verified**: the GP5 file of the
  same song (`effects.gp5`), which stores the note value, has 3, 2, 1 where `effects.gp` and
  `.gpx` have 1/8, 1/4, 1/2; alphaTab's `GpifParser.ts` and `GpifWriter.ts` agree (main,
  2026-12-24). `<Fadding>FadeIn|FadeOut|
  VolumeSwell</Fadding>`; `<Whammy originValue= middleValue= destinationValue= originOffset=
  middleOffset1= middleOffset2= destinationOffset=/>` in bend units (offsets 0–100; 100 = a
  whole tone, −100 = a dip); beat properties `Slapped` and `Popped` (`<Enable/>`); note property
  `Tapped`; `<Wah>Open</Wah>`. On a **note**: `<Trill>61</Trill>`, the MIDI note it alternates
  with (GP5 has a fret there). **verified**: the test files, 2026-11-17, against `effects.gp5`
  2026-12-24. Beat `<FreeText>` is imported since 2026-12-23
  (#138), master bar `<FreeTime/>` is drawn (#139). Slashes, wide vibrato, rasgueado, golpe, legato slurs and
  pick scrapes: [gpif-notation-marks](gpif-notation-marks.md). Not imported (2026-12-25): wah-wah,
  fingering.
- **Stroke marks:** `<Property name="PickStroke"><Direction>Down|Up</Direction>` (pick
  direction), `<Property name="Brush"><Direction>Down|Up</Direction>` (a strum) with
  `XProperty id="687935489"` `<Int>` = the brush's length in MIDI ticks of 960 per quarter, from
  the first string to the last (alphaTab spreads it evenly over the notes), and a
  `<Arpeggio>Down|Up</Arpeggio>` beat element. Brushes in real files also carry `XProperty
  id="687935490"` with a float (0.18, 0.77 seen). **verified**: own analysis
  of real files (2026-11-15) and alphaTab (`Beat.ts`, `MidiFileGenerator.ts _fillBrushInfo`,
  main, 2026-11-15; `GpifParser.ts`, main, 2026-12-23: reads 687935489 as the brush duration,
  not 687935490). Imported since 2026-11-15 (`model::Stroke`).
- **687935490 is very likely the stroke's position** against the beat: GP8's Brush and Arpeggio
  windows set "the duration" and "the position"
  ([manual](https://www.guitar-pro.com/docs/gp8/playeffects/harmonics-percussive-effects/rasgueado-brush-arpeggio),
  **reported**, 2026-12-23). That this property holds it, and which end is 0, is
  **unverified**; Taktloft reads 0 as "starts on the beat" (#367).
- How alphaTab draws them: brush and arpeggio as a vertical arrow left of the chord, an
  up-stroke's arrowhead at the bottom, a down-stroke's at the top, on standard and tab staves;
  arpeggios as a rotated vibrato wave, brushes as a straight line, and brushes only on the tab;
  pick strokes are SMuFL `stringsDownBow`/`stringsUpBow` at grace-note size in an effect band
  above the staff. **reported**: alphaTab `ScoreBrushGlyph.ts`, `TabBrushGlyph.ts`,
  `PickStrokeGlyph.ts`, main, 2026-12-03. Taktloft draws them the same way, brushes on both
  staves (#140).

### Notes

- Every note in the benchmark has `InstrumentArticulation`, `ConcertPitch`, `TransposedPitch`,
  `Fret`, `String` and `Midi` properties. `String` 0 is the **lowest** string: for every fretted
  note `Midi` = tuning[String] + Fret. **verified**: own analysis (capo 0 everywhere).
  With a capo `Midi` includes it. **reported**: alphaTab `GpifWriter.ts`, main, 2026-12-24
- Pitch octaves: `<Pitch><Step>C</Step><Accidental/><Octave>3</Octave></Pitch>` is MIDI 36, so
  MIDI = 12 × Octave + pitch class (one octave below scientific names). **verified**
- Ties: `<Tie origin destination>`; `destination="true"` marks a note that continues the
  previous one; alphaTab reads only the destination. **verified**
- Effects seen: `<LetRing/>`, `<Vibrato>Slight</Vibrato>`, `<Accent>4</Accent>` (bit flags),
  `<AntiAccent>Normal</AntiAccent>` (ghost note), properties PalmMuted, Muted, Slide (`Flags`),
  HopoOrigin/HopoDestination, Harmonic + HarmonicType (`HType`) + HarmonicFret (`HFret`), Bended
  + BendOrigin/Middle/Destination Offset/Value (`Float`). **verified**: own analysis
- **Bend values** are 25 per quarter tone (100 = a whole tone, semitones = value / 50); offsets
  are percent of the note's duration (0–100); without middle offsets alphaTab puts the middle
  value at half the note. **reported**: alphaTab `GpifParser.ts` (`_bendPointValueFactor`),
  2026-11-11
- **Slide `Flags`:** 1 shift slide, 2 legato slide (both to the next note), 4 slide out
  downwards, 8 out upwards, 16 in from below, 32 in from above, 64 pick slide down, 128 pick
  slide up. **`Accent` bits:** 0x01 staccato, 0x04 heavy accent, 0x08 accent, 0x10 tenuto.
  **reported**: alphaTab `GpifParser.ts`, 2026-11-11 (used by `crates/guitar/src/score.rs`)
- **Drums:** `InstrumentArticulation` indexes the track's articulations, flattened in file order
  across all `InstrumentSet/Elements/Element/Articulations` (95 in the benchmark kit); each has
  Name, StaffLine, Noteheads, InputMidiNumbers, OutputMidiNumber, OutputRSESound. Drum notes
  also carry String 0 and a Fret equal to the MIDI number, both meaningless. **verified**:
  alphaTab and own analysis. `StaffLine` is the position in half staff spaces below the top
  line: snare (38) 3 = C5, ride (51) 0 = top line, crash (49) −2, closed hi-hat (42) −1, kick
  (35) 8 = bottom line, toms (48, 47, 45, 43) 2, 4, 5, 6; layout uses it as is. **verified**:
  own analysis of the benchmark kit (21 articulations), 2026-11-11

### Chord diagrams

Sources: alphaTab `Gp3To5Importer.ts` (`readChord`) and `GpifParser.ts`
(`_parseDiagramCollectionForStaff`, `_parseDiagramItemForChord`), develop, read 2026-11-20
(**reported**); alphaTab's `chords` test file in GP5, GPX and GP7 gives the same 8 chords on the
same beats (**verified**, 2026-11-20).

- **GPIF:** per staff, `Property name="DiagramCollection"` (and `ChordCollection`) with
  `Items/Item id name`. An item with `<Diagram stringCount fretCount baseFret barsStates>` has
  `<Fret string fret>` children (string 0 = lowest; fret relative to `baseFret`, 0 = open; no
  entry = not played) and a `Fingering` of `<Position finger fret string>`. `ShowDiagram`,
  `ShowName`, `ShowFingering` are `Property` children with a `value`. An item without
  `<Diagram>` is a name only (`chord-no-diagram.gp`); its `<Chord>` child holds KeyNote,
  BassNote, Degree. The beat's `<Chord>n</Chord>` names the item id in either collection.
  alphaTab infers barres from a finger repeated on one fret; `barsStates` unused. A track-level
  collection applies to every staff without its own (our reading).
- **GP5:** beat flag 0x02, then a record: 1 header byte, 16 bytes, a 21-byte name field (plus
  length byte), 4 bytes, first fret (int32), 7 fret int32s **highest string first** (−1 = not
  played; absolute frets), barre count (byte), 5 barre frets, 5 starts, 5 ends, 7 omission
  bytes, 1 byte, 7 finger bytes (−2/−1 none, 0 thumb, 1–4 index–pinky), 1 show-fingering byte.
  No "show diagram" flag; we show a diagram when some fret is set.

### Lyrics

Sources: alphaTab at commit `5f50046a0e` (`model/Lyrics.ts`, `Track.ts applyLyrics`,
`Gp3To5Importer.ts readLyrics`, `GpifParser.ts`), read 2026-11-20/21 (**reported**); checked
with `beat-lyrics.gp`, `lyrics-null.gp`, `lyrics-template.gp`/`.gpx` (**verified**, 2026-11-21).

- **GP5:** in the header, int32 track (1-based), then 5 × (int32 start bar, 1-based; int-sized
  string). The text is spread over the track's beats from the start bar: first voice, first
  staff, skipping rests and empty beats (alphaTab; we also skip grace and tied beats).
- **GPIF:** track `<Lyrics><Line><Text>…</Text><Offset>n</Offset></Line>…` (5 lines) and
  per-beat `<Lyrics><Line>syllable</Line>…`. alphaTab applies the track text only when no beat
  carries `<Lyrics>`.
- **Splitting** (`Lyrics.ts`): whitespace separates syllables, a dash ends a syllable and stays
  on it, `+` becomes a space inside a syllable, `[…]` is a comment, a trailing `_` is cut; two
  spaces give an empty syllable (a skipped beat).
- Dead end: `beat-text-lyrics.gp5` is alphaTab's "beat text as lyrics" option, not a GP5 lyrics
  block; no GP5 lyrics fixture exists (our test splices one in).

### Tempo

- Tempo is a `MasterTrack/Automations/Automation` with Type `Tempo`, `Bar` (master bar index),
  `Position` (fraction of the bar), `Linear` (ramp) and `Value` "bpm unit", e.g. "107 2".
  **verified**: own analysis (6 automations, all at position 0, unit 2)
- Unit codes 1–5 multiply the value by 0.5, 1, 1.5, 2, 3 to get quarter notes per minute (1 =
  eighth, 2 = quarter, 3 = dotted quarter, 4 = half, 5 = dotted half); a value without a unit
  is code 1 (GP6 files). **reported**: alphaTab `Automation.ts`; the names are our inference
- Tempo automations also have `<Visible>` and `<Text>` (CDATA, e.g. "Moderate"): 19 of 51 in
  alphaTab's test files have a text (**verified**, 2026-12-03). alphaTab reads them
  (`GpifParser.ts`), draws a tempo mark as the text, a quarter-note glyph and " = value"
  without checking `isVisible` (`BarTempoGlyph.ts`), and loses the GP5 tempo names
  (`Gp3To5Importer.ts`; header and mix table). **reported**, read 2026-12-03. Taktloft
  imports the text from GP5–GP8 and draws it (#137).

### Hairpins

Source: alphaTab `main` at commit `9dc087c`, read 2026-12-03 (#136).

- **GPIF:** a beat carries `<Hairpin>Crescendo</Hairpin>` or `<Hairpin>Decrescendo</Hairpin>`;
  `GpifWriter.ts` writes the same. GP3–5 carry none. alphaTab doesn't play them
  (`MidiFileGenerator.ts` never reads `crescendo`) and joins consecutive beats with the same
  hairpin into one drawn mark (`CrescendoGlyph.ts`). **verified** (source); none of the
  vendored test files in `crates/io-gp/tests/alphatab/gp` has one (own check, 2026-12-03).
- Taktloft imports hairpins from GP6–8, draws, edits and plays them as a velocity ramp to the
  next dynamic (#136), along which held notes swell too (#390).

### Writing files (#161)

Taktloft's export (`crates/io-gp/src/export.rs`) follows the files above and alphaTab's
[GpifWriter.ts](https://github.com/CoderLine/alphaTab/blob/main/packages/alphatab/src/exporter/GpifWriter.ts),
main, read 2026-12-24. Nobody has opened a file of it in Guitar Pro yet.

- Archive: `VERSION` ("7.0"), `Content/score.gpif`, `Content/PartConfiguration`,
  `Content/LayoutConfiguration` and `Content/BinaryStylesheet` (a big-endian count of settings; 0 =
  the program's own). **reported**: alphaTab; **verified** as names in Guitar Pro's test files
- `LayoutConfiguration`: zoom as big-endian u32 (4 = 100 %), a byte for the view, one for voices drawn
  apart, two per track for whether it is shown. **reported**: alphaTab
- Every staff needs strings: a piano has a tuning too, made to fit its notes, and the
  `Instrument` of its `Tuning` is `Undefined`. **reported**: alphaTab
- Trill speed is `XProperty 688062467` of the note, in MIDI ticks (120 in `trills.gp`). **reported**:
  alphaTab. A `Tie` and a hammer-on stand on both of their notes. **verified**: the test files
- `ConcertPitch` is what sounds, `TransposedPitch` what is written: 12 higher for a guitar.
  **verified**: the test files

### Test files

- **alphaTab's test data** (MPL-2.0; **verified**: its
  [LICENSE](https://github.com/CoderLine/alphaTab/blob/develop/LICENSE), 2026-11-16) has one
  folder per format under `packages/alphatab/test-data/` (`guitarpro3` … `guitarpro8`, plus
  MusicXML, Capella, corrupt files): small files per feature (repeats, endings, directions,
  staves, key and time signatures, tuplets, bends, slides, harmonics, chords, lyrics,
  percussion) and a few whole pieces. `guitarpro5`: 49 files of 1.5–128 KB; `guitarpro6`: 36
  `.gpx` incl. `file-system-compressed.gpx`; `guitarpro7`: 51 `.gp` (GitHub contents API,
  2026-11-16). Arrangements of real songs among them, which we leave out: `canon`,
  `chord-name-overflow`, `serenade`, `nightwish`.

## Dead ends

- **Ultimate Guitar as a source of test files** (owner's suggestion, 2026-11-16): its Terms of
  Service allow "personal, non-commercial use only" and forbid copying content to any medium
  except printing text tabs; content is licensed from publishers. Not usable for a commercial
  product's corpus. **verified**: [Terms of Service](https://www.ultimate-guitar.com/about/tos.htm),
  §6, 2026-11-16
- `raw.githubusercontent.com/CoderLine/alphaTab/develop/src/importer/GpifParser.ts` is 404: the
  repository is a monorepo, the parser is under `packages/alphatab/src/importer/` (2026-11-09).
  `develop` answered 404 once for `Gp3To5Importer.ts` while `main` worked (2026-11-21): use
  `main` if `develop` fails. `raw.githubusercontent.com/Perlence/PyGuitarPro/…` is 404;
  `pip download pyguitarpro` (wheel 0.11) has the source.
- Pickup numbering and effect-chain ids: see [gp-rse-sound](gp-rse-sound.md).

## Open questions

- Which GPIF revisions do GP7.0 through the latest GP8 write, and what changes? (needs files
  from other versions)
- Does `Midi` include the capo in Guitar Pro's own files, as in alphaTab's? (needs one with a capo)
- Bend units, slide and accent bits are known from alphaTab only; confirm against GP8 with a
  file for each (the étude typed into GP8 would do).
- Is `XProperty 687935490` the stroke's position, and which way does it count? (Two GP8 files with
  the position at either end. Dead end: a web search for the number, 2026-12-23.)
- Does Guitar Pro 8 open the files we write (#161), and what does it say about the parts we
  leave at a guess (effect settings, headers)? Only a person with the program can tell.
- Does GP8 open a file without `ScoreViews/*.gpsv` (as our monster generator writes)?

## Changelog

- 2026-11-08/09: benchmark file analysed; moved into the vault; spike S0 structure (bars are
  **not** deduplicated, only beats and notes).
- 2026-11-11 to 11-21: drum `StaffLine`, bend, slide and accent units, stroke marks, beat marks,
  chord diagrams, lyrics (M3), test files, Ultimate Guitar ruled out.
- 2026-12-03: tempo text and visibility (#137), alphaTab's brush drawing (#140), hairpins
  (#136), notation per track (#141).
- 2026-12-05: condensed (#405). The GP6 and GP5 layouts moved to
  [gp-legacy-formats](gp-legacy-formats.md), the sound and mixer data to
  [gp-rse-sound](gp-rse-sound.md); the dated per-day log is in git history.
- 2026-12-23: held notes swell under a hairpin (#390). Only that line checked.
- 2026-12-24: free text and free time imported (#138, #139), the stroke's position (#367). Rest
  reviewed; alphaTab's code unchecked since the dates given.
- 2026-12-24: tremolo picking and trills corrected (#743): the fractions had been noted from memory,
  two of them swapped, and a trill's MIDI note was read as a fret.
- 2026-12-24: writing files (#161), the capo in `Midi`. The part on importing not checked again.
- 2026-12-24: pickup bars (#399); fermatas moved to [gpif-time-marks](gpif-time-marks.md) (#175).
  Only those entries checked.
- 2026-12-25: slashes and guitar techniques are imported (#176, #185), see [gpif-notation-marks](gpif-notation-marks.md).
