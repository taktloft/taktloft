---
updated: 2026-12-03
area: formats
---

# Guitar Pro file formats

**Summary:** Guitar Pro 7 and 8 save `.gp` files: a ZIP that holds the score as GPIF XML plus
GP's own view data (among it `PartConfiguration`, which notation each track shows; `.gp5` keeps
that in the track's staff flags). GPIF keeps each kind of object (master bars, bars, voices, beats, notes,
rhythms) in a flat list and links them by ID; identical **beats and notes** are stored once and
referenced many times, also across tracks, while bars and voices are not shared. A master bar
lists one bar **per staff**. Older versions use other containers (`.gpx`, `.gp3`–`.gp5`). The
format is not publicly documented; alphaTab's parser is the best public reference. Our importer
(spike S0) follows the facts below and reproduces every count of the benchmark file.

**Used by:** `docs/PLAN.md` §6 (benchmark findings), §13 (file formats), spike S0
([ADR 0001](../docs/adr/0001-gp-import.md), `crates/io-gp`), M1 step 5 (the guitar's pickup
from the track's RSE sound, `crates/io-gp/src/sound.rs`), M1 step 11 (the mixer's start
volume and pan, `crates/player/src/mix.rs`), #141 (notation per track,
`crates/io-gp/src/parts.rs`)

**Related:** [trademark-gp-abbreviation](trademark-gp-abbreviation.md) (the `.gp` extension is
one reason "GP" reads as Guitar Pro), [open-source-licences](open-source-licences.md),
[playback-order](playback-order.md) (how repeats, endings, jumps and triplet feel play)
(alphaTab's licence), [rust-crates](rust-crates.md) (the XML and ZIP crates we read it with),
[music-fonts](music-fonts.md) (how layout draws drum positions),
[guitar-physical-model](guitar-physical-model.md) (the engine that plays bends, slides and accents), [neural-guitar-synthesis](neural-guitar-synthesis.md) (the note fields exported for training data),
[sound-content-licences](sound-content-licences.md) (the amp captures and IRs an RSE amp id maps to)

Sources: "own analysis" = the benchmark file in `bench/corpus/` (GP 8.0.0, GPIF revision 13001),
examined with Python and with `gpstat`, 2026-11-08 and 2026-11-09. "alphaTab" =
[GpifParser.ts](https://github.com/CoderLine/alphaTab/blob/develop/packages/alphatab/src/importer/GpifParser.ts)
and its neighbours (`Gp7To8Importer.ts`, `PartConfiguration.ts`, `../model/Automation.ts`) on
the `develop` branch, read 2026-11-09 (commit not recorded). alphaTab's code is its authors'
reading of the format, so format facts known only from it are **reported**; facts we also saw
in the benchmark file are **verified**.

## Findings

### Container

- A GP8 `.gp` file is a ZIP; the score is `Content/score.gpif`. The benchmark file is 227 kB
  compressed, 1.3 MB of score XML. Other entries: `VERSION` ("7.0"), `meta.json`,
  `Content/BinaryStylesheet`, `PartConfiguration`, `LayoutConfiguration`, `Preferences.json`,
  `Stylesheets/*.gpss`, and `ScoreViews/*.gpsv` (GP's binary view cache, ~1.4 MB, not needed
  for the music). All entries use DEFLATE. **verified**: own analysis
- `Content/PartConfiguration` says which notation each track shows: big-endian u32 count of
  score views; per view a bool byte (multi-rest), a u32 count and one flag byte per track (bit 0
  standard notation, bit 1 tab, bit 2 slash, bit 3 numbered); then a u32 (active view). GP8
  writes one view of all tracks followed by one view per track. **verified**: alphaTab
  `PartConfiguration.ts` and own analysis (62 bytes = 8 views for 7 tracks, all flags 3).
  A flag byte of 0 counts as standard notation. **verified**: alphaTab `PartConfiguration.ts`
  at commit `9dc087c`, read 2026-12-03. The importer reads the first view's flags into each
  track's notation since 2026-12-03 (#141; slash and numbered are counted as not imported);
  `.gpx` files carry the same entry (see Guitar Pro 6 below)
- GPIF has no notation visibility of its own: tab vs. standard notation per track comes from
  `PartConfiguration`. **reported**: comment in alphaTab
- File history: `.gp` since GP7 (April 2017); `.gpx` in GP6 (2010, a compressed container
  holding GPIF, magic bytes `BCFZ`/`BCFS`); `.gp3`/`.gp4`/`.gp5` before that (binary formats,
  starting with "FICHIER GUITAR PRO"). **reported**:
  [docs.fileformat.com: GP file](https://docs.fileformat.com/audio/gp),
  [fileinfo.com: .GP](https://fileinfo.com/extension/gp), checked 2026-11-09; magic bytes
  **unverified** (from memory, used only for a friendlier error message)

### Structure and sharing

- Top level of `<GPIF>`: `GPVersion` (e.g. 8.0.0), `GPRevision` (13001, attributes `required`
  12024, `recommended` 13000), `Encoding`, `Score` (title etc. as CDATA, plus page layout),
  `MasterTrack`, `Tracks`, `MasterBars`, `Bars`, `Voices`, `Beats`, `Notes`, `Rhythms`,
  `ScoreViews`. **verified**: own analysis
- References are whitespace-separated ID lists: `MasterTrack/Tracks` (track order),
  `MasterBar/Bars`, `Bar/Voices` (four slots, `-1` = empty), `Voice/Beats`, `Beat/Notes`,
  and `Beat/Rhythm ref="…"`. **verified**: own analysis
- `MasterBar/Bars` has one entry **per staff**: tracks in master-track order, staves in order
  within a track (a piano with two `<Staff>` elements takes two entries); `-1` means no bar.
  **reported**: alphaTab `_buildModel` (all tracks in the benchmark file have one staff)
- **Sharing:** beats and notes are deduplicated, also across tracks (241 of the benchmark's 904
  beats are used in more than one track). Bars and voices are not: in the benchmark every bar and
  every voice ID is referenced exactly once (2,541 bars = 363 master bars × 7 tracks; 1,553
  voices stored and used). 904 stored beats are shown as 16,677, 406 stored notes as 25,407.
  **verified**: own analysis. alphaTab clones beats and notes on every reference but not bars
  or voices, which agrees. **verified**: alphaTab
- Rhythms are shared too: 12 `<Rhythm>` elements serve all 904 beats. **verified**: own analysis

### Master bars

- `<Time>` "N/D"; `<Key>` with `AccidentalCount` (negative = flats) and `Mode` (Major/Minor);
  `<Section>` with `Letter` and `Text` (CDATA, may contain surrounding newlines);
  `XProperties` hold beaming rules. **verified**: own analysis
- `<Repeat start="…" end="…" count="…">`; `<AlternateEndings>` is a list of pass numbers
  ("1 2"), which alphaTab turns into a bitmask; `<Directions>` with `<Target>` (Coda,
  DoubleCoda, Segno, SegnoSegno, Fine) and `<Jump>` (DaCapo…, DaSegno… — GP writes "DaSegno"
  for "Dal Segno", DaCoda, DaDoubleCoda); `<TripletFeel>` (NoTripletFeel, Triplet8th,
  Triplet16th, Dotted8th, Dotted16th, Scottish8th, Scottish16th); `<DoubleBar/>`,
  `<FreeTime/>`; `<Fermatas>`. **verified**: imported from alphaTab's test files (none occur
  in the benchmark); what they mean for playback is in [playback-order](playback-order.md)
- alphaTab clears the double-bar flag on the last master bar because GP sometimes sets it by
  mistake. **reported**: comment in alphaTab

### Tracks and staves

- `InstrumentSet/Type` names the instrument (electricGuitar, steelGuitar, electricBass,
  drumKit, leadSynthesizer, …). **verified**: own analysis
- Tuning is per staff: `Staves/Staff/Properties/Property[@name="Tuning"]/Pitches`, MIDI pitches
  **lowest string first** (drop-A 7-string: 33 40 45 50 55 59 64). `CapoFret`,
  `PartialCapoFret`, `PartialCapoStringFlags`, chord collections, and a `<Name>` element
  ("Standard" or empty) sit next to it. Drum kits carry a dummy tuning of zeros marked
  `<Flat/>`. **verified**: own analysis. alphaTab also accepts a track-level tuning that applies
  to all staves. **reported**: alphaTab
- MIDI program: `Sounds/Sound/MIDI/Program`. **verified**: own analysis
- The RSE sound of a track: `Sounds/Sound` (one per sound; a second one plus a `Sound`
  track automation switches sound during the song) has `Name` (the preset, e.g. "Overdrive",
  "Steel Reverb Pick"), `Path` (library path, e.g. "Stringed/Electric Guitars/Distortion
  Guitar"), `Role` (Factory/User), `MIDI/Program`, and `RSE/SoundbankPatch` (the sampled
  instrument), `RSE/Pickups/OverloudPosition` (pickup setting) with `Volumes` and `Tones`
  (always "1 1" seen), and `RSE/EffectChain` of up to six `Effect id="…"` with
  `Parameters` (next bullet). Track `RSE/ChannelStrip` holds mixer parameters (the bullet after
  next). **verified**: own
  analysis of the 49 GP7 test files and, aggregated, ~1,350 track sounds of the owner's
  private files (2026-11-16)
- The **mixer start values** of a GP7/8 track: `Track/RSE/ChannelStrip` has `Parameters`, 16
  space-separated values 0–1, and `Automations` with `Automation` entries (`Type`
  `DSPParam_<n>`, `Bar`, `Position`, `Value`). Index 11 is the **pan** (0.5 = centre in all 64
  tracks of the 49 test files: 0.0 to 1.0 left to right) and index 12 the **volume**
  fader (0–1; seen 0.58, 0.755, 0.76, 0.785, 0.795). Every track of the test files also has a
  bar 0 automation of `DSPParam_11` and `DSPParam_12`; its volume value is usually *not* the
  parameter's (parameter 0.795 with automation 0.72 or 0.67; 0.755 with 0.755), and the
  automation is what GP shows, so the importer takes the bar 0 automation and falls back to
  the parameter. **verified**: own analysis of the 49 GP7 test files, 2026-11-16 (that 11 is pan
  and 12 volume: as alphaTab reads them, recalled from its parser and not re-checked,
  **reported**; consistent with the centred 0.5 values and the matching automations 11 and 12). Not known: the
  fader's taper to decibels (GP doesn't document it); Taktloft uses the MIDI controller's
  square law with 0 dB at 0.8, **unverified**. Later automations of these two parameters
  (volume and pan changes during the song) are imported as automation lanes since 2026-11-21
  (volume relative to the start fader, `Linear` → linear ramp; [ADR 0008](../docs/adr/0008-automation-lanes.md)).
  No alphaTab `.gp` test file has such an automation after bar 0 (all 49 checked, 2026-11-21). GP5: the file's table of 4 ports
  × 16 channels holds per channel the program, then **volume** and **balance** bytes (0–16;
  a new channel has 13 and 8 = centre; alphaTab and TuxGuitar scale them, **reported**, from memory), then chorus,
  reverb, phaser, tremolo; a track points to its channel by port and channel number.
  **verified**: all GP5 test files read 13 and 8; `repeat-close.gp5` has 15 on its channel.
  GP6 `.gpx` and GP5 mixer values of other files were not checked.
- The RSE `EffectChain` has six `<Effect>` slots (empty ones are `<Effect />`); each used
  slot has an `id` and `<Parameters>`, space-separated values 0–1. Ids carry a family prefix:
  `A` amps, `E` stomps/EQ, `M` studio effects (also in `MasterTrack/RSE/Master`), `I01_VolumeAndPan`
  on the master. Ids seen in alphaTab's 222 public `.gp` test files: amps `A01_ComboTop30`
  (clean Strat preset), `A02_ComboAmericanClean` (jazz), `A05_StackBritishVintage` (with
  `E03_OverdriveScreamer`: "Overdrive Guitar" preset), `A06_StackBritishStack` (with
  `E03_OverdriveScreamer`: "Distortion Guitar" preset), `A10_StackClassic` (bass); stomps
  `E03_OverdriveScreamer`, `E15_ChorusEnsemble`, `E30_EqGEq` (guitar EQ), `E31_EqBEq` (bass
  EQ); studio `M01`–`M09`, `M13`. **verified**: own analysis of the test files, 2026-11-16.
  The preset `Path` is `Stringed/Electric Guitars/{Clean,Overdrive,Distortion,Jazz} Guitar`
  with GM programs 27, 29, 30, 26, but `Path` alone can mislead: `audio-generation.gp` has
  Path "Clean Guitar" with program 30 and the British Stack + Screamer chain. For
  clean/crunch/high-gain choose from the amp id (and a Screamer in front), then the program.
  What each amp's parameters mean (e.g. which value is gain) is not documented. Public sources
  name the slot count only: "up to 6 effects (pedals, amplifiers)" per track, 3 on the
  master. **verified**: [GP8 Track Sound docs](https://www.guitar-pro.com/docs/gp8/audio/soundsetup/sound-settings),
  2026-11-16. alphaTab reads only the sound's Name/Path/Role/MIDI and the channel strip's
  pan and volume, not the effect chain. **verified**: `GpifParser.ts` (`_parseSound`,
  `_parseRSE`), develop branch, 2026-11-16
- Sound banks seen (2026-11-16, same files): electric guitars Strat-Guitar (settings 0–4
  seen: 1, 2, 3, 4), Classic-Guitar (0, 2), Baritone-Guitar (2); basses Sting-Bass (2),
  Pre-Bass (0); acoustic D-Steel, Peacock-Steel, Concerto-Nylon, 5-Banjo (0); plus drum,
  synth, orchestral banks. Tracks often play a bank that doesn't match their instrument type
  (an "electricGuitar" track on D-Steel, a "steelGuitar" track on Classic-Guitar): the bank
  is what sounds. More effect ids in the private files (aggregate counts, 2026-11-16): amps
  `A08_StackModern`, `A12_SpeakerRotary`; stomps `E05_OverdriveBOverdrive`,
  `E08_DistortionDistoPlus`, `E10_DistortionMetal`, `E17_ChorusBChorus`, `E25_ReverbSpring`,
  `E27_CompressorSorr`, `E29_PitchWham`; studio `M11_DelayTapeDelay`, `M12_DelayDigitalDelay`.
  The most common guitar chain there is `E03_OverdriveScreamer`, `A06_StackBritishStack`,
  `E30_EqGEq`; basses `E05_OverdriveBOverdrive`, `E31_EqBEq`, `M06_DynamicAnalogDynamic`,
  `A10_StackClassic`. **verified**
- What each pickup number means isn't documented. Our reading, used by the importer
  (`crates/io-gp/src/sound.rs`): counted from the neck; a Strat's five-way switch 0 neck,
  1 neck + middle, 2 middle, 3 middle + bridge, 4 bridge; a two-pickup guitar 0 neck, 1 both,
  2 bridge. Evidence: our listener heard Classic-Guitar setting 2 as the bridge pickup
  ([guitar-physical-model](guitar-physical-model.md), "Pickups and brightness"); GP6's
  `Pickup id="1"` (one pickup, the middle of three) became setting 2 in the GP7 version of
  the same test file (lyrics-template), which fits "one pickup p = 2p" but can't tell neck
  from bridge. **unverified**
- Other track elements in the benchmark: Color ("r g b"), Transpose (Chromatic, Octave: guitars
  −1 octave, i.e. written an octave higher), Lyrics, Automations, RSE, MidiConnection,
  PlaybackState, AudioEngineState, SystemsLayout, NotationPatch. **verified**: own analysis

### Rhythms and beats

- `<NoteValue>`: Long, DoubleWhole, Whole, Half, Quarter, Eighth, 16th, 32nd, 64th, 128th,
  256th; `<AugmentationDot count="n"/>`; `<PrimaryTuplet num="3" den="2"/>` = 3 in the time of
  2. **verified**: own analysis (with this reading all 1,553 voices of the benchmark fill their
  bars exactly) and alphaTab (value names). alphaTab doesn't read a `SecondaryTuplet`.
  **reported**: alphaTab
- Grace beats (`<GraceNotes>` BeforeBeat or OnBeat) don't count toward the bar length.
  **verified**: own analysis (the bar sums only match without them)
- Beat elements seen: Dynamic (PPP…FFF), Rhythm, Notes (missing = rest), GraceNotes, Fadding
  (sic), Hairpin, Whammy (attributes), Tremolo, Wah, stem orientations, Properties
  (PrimaryPickupVolume, PrimaryPickupTone, Slapped, Popped). **verified**: own analysis and
  alphaTab's test files (`effects.gp`, 2026-11-17). No vendored test file has a `Hairpin`
  (2026-12-03), so that one must come from the benchmark (unchecked since 2026-11-17; see
  [Hairpins](#hairpins)). alphaTab also reads Chord, Arpeggio,
  FreeText, Legato, Ottavia, Lyrics, Slashed, DeadSlapped, Golpe, Timer, Brush, PickStroke,
  VibratoWTremBar, Barre, Rasgueado. **reported**: alphaTab
- Marks of a whole beat, as imported since 2026-11-17 (`model::BeatMarks`), from alphaTab's
  test files (`effects.gp`, `trills.gp`, `whammy-advanced.gp`, `other-effects.gp`):
  `<Tremolo>1/8|1/4|1/2</Tremolo>` is tremolo picking. The fractions are GP's labels, not the
  note values: alphaTab maps 1/4 to eighths (1 slash), 1/2 to sixteenths (2) and 1/8 to
  thirty-seconds (3) (**reported**, alphaTab's `GpifParser.ts` from memory, not re-read on
  this date; our mapping gives the same three values as the GP5 file of the same feature,
  but in another order, so the pairing is **unverified** against GP8's display).
  `<Fadding>FadeIn|FadeOut|VolumeSwell</Fadding>`; `<Whammy originValue= middleValue=
  destinationValue= originOffset= middleOffset1= middleOffset2= destinationOffset=/>` with
  the bend units (offsets 0–100, 100 = a whole tone; -100 = a dip of a whole tone);
  beat properties `Slapped` and `Popped` (`<Enable/>`); the note property `Tapped`;
  `<Wah>Open</Wah>`. On a **note**: `<Trill>61</Trill>`, the MIDI note it alternates with.
  Master bars hold `<Fermatas><Fermata><Type>Short</Type><Offset>1/2</Offset>
  <Length>0.26</Length>` (`fermata.gp`). **verified**: the test files, 2026-11-17
- In GP5, tremolo picking is a note effect (byte 1 = eighths, 2 = sixteenths, 3 =
  thirty-seconds: slashes), the trill two bytes (fret, period), and the beat effects hold the
  fade-in flag (0x10), slap/pop/tap (1, 2, 3) and the whammy curve (bend points).
  **reported**: alphaTab `Gp3To5Importer.ts` (the reading our `gp5.rs` follows), and checked
  by importing `effects.gp5`, `trills.gp5` and `tremolo.gp5`, 2026-11-17
- Not imported yet (2026-11-20): fermatas, wide vibrato, wah-wah, fingering, rasgueado,
  free text; in GP5 only the fade-in flag is read (alphaTab reads no other fade there).
  Chord diagrams and lyrics are imported since 2026-11-20/21 (next sections)
- Stroke marks on a beat: `<Property name="PickStroke"><Direction>Down|Up</Direction>` (pick
  direction), `<Property name="Brush"><Direction>Down|Up</Direction>` (a strum) with
  `XProperty id="687935489"` `<Int>` = the brush's length in MIDI ticks of 960 per quarter,
  from the first string to the last (alphaTab spreads it evenly over the notes), and a
  `<Arpeggio>Down|Up</Arpeggio>` beat element. Brushes in real files also carry
  `XProperty id="687935490"` with a float (0.18, 0.77 seen); its meaning is unknown.
  **verified**: own analysis of real files (2026-11-15) and alphaTab `GpifParser.ts`,
  `Beat.ts` ("duration of the brush between the notes in midi ticks"),
  `MidiFileGenerator.ts` `_fillBrushInfo`, main branch, checked 2026-11-15. Imported since
  2026-11-15 (`model::Stroke`)
- How alphaTab draws them: brush and arpeggio as a vertical arrow left of the chord, from the
  highest to the lowest note; an up-stroke's arrowhead at the bottom (pointing down), a
  down-stroke's at the top (pointing up), on standard and tab staves alike; arpeggios as a
  rotated vibrato wave, brushes as a straight line, and brushes only on the tab (the standard
  staff draws arpeggios only). Pick strokes are SMuFL `stringsDownBow` / `stringsUpBow` at
  grace-note size in an effect band above the staff. **reported**: alphaTab
  `ScoreBrushGlyph.ts`, `TabBrushGlyph.ts`, `PickStrokeGlyph.ts`, `PickStrokeEffectInfo.ts`,
  main branch, read 2026-12-03. Taktloft draws them the same way, brushes on both staves
  (#140)

### Notes

- Every note in the benchmark has `InstrumentArticulation`, `ConcertPitch`, `TransposedPitch`,
  `Fret`, `String` and `Midi` properties. `String` 0 is the **lowest** string: for every
  fretted note, `Midi` = tuning[String] + Fret. **verified**: own analysis (capo 0 everywhere,
  so whether `Midi` includes a capo is unknown)
- Pitch octaves: `<Pitch><Step>C</Step><Accidental/><Octave>3</Octave></Pitch>` is MIDI 36, so
  MIDI = 12 × Octave + pitch class (one octave lower than scientific pitch names). **verified**:
  own analysis
- Ties: `<Tie origin="…" destination="…"/>`; `destination="true"` marks a note that continues
  the previous one. alphaTab reads only the destination. **verified**: own analysis, alphaTab
- Effects as seen: `<LetRing/>`, `<Vibrato>Slight</Vibrato>`, `<Accent>4</Accent>` (bit
  flags), `<AntiAccent>Normal</AntiAccent>` (ghost note), properties PalmMuted, Muted, Slide
  (`Flags`), HopoOrigin/HopoDestination, Harmonic + HarmonicType (`HType`) + HarmonicFret
  (`HFret`), Bended + BendOrigin/Middle/Destination Offset/Value (`Float`). **verified**: own
  analysis
- Bend values are 25 per quarter tone (100 = a whole tone, i.e. semitones = value / 50);
  bend offsets are percent of the note's duration (0–100). Without middle offsets, alphaTab
  puts the middle value at half the note. **reported**: alphaTab
  [`GpifParser.ts`](https://github.com/CoderLine/alphaTab/blob/main/packages/alphatab/src/importer/GpifParser.ts)
  (`_bendPointValueFactor` = 1/25 per quarter tone, offsets scaled from 0–100), checked
  2026-11-11
- Slide `Flags` bits: 1 shift slide, 2 legato slide (both to the next note), 4 slide out
  downwards, 8 slide out upwards, 16 slide in from below, 32 slide in from above, 64 pick
  slide down, 128 pick slide up. **reported**: alphaTab `GpifParser.ts`, checked 2026-11-11
- `Accent` bits: 0x01 staccato, 0x04 heavy accent, 0x08 accent, 0x10 tenuto. **reported**:
  alphaTab `GpifParser.ts`, checked 2026-11-11. Used by `crates/guitar/src/score.rs` (S4)
- Drums: `InstrumentArticulation` is an index into the track's articulations, flattened in file
  order across all `InstrumentSet/Elements/Element/Articulations` (95 in the benchmark kit).
  Each articulation has Name, StaffLine, Noteheads, InputMidiNumbers, OutputMidiNumber,
  OutputRSESound. Drum notes also carry String 0 and a Fret equal to the MIDI number; both mean nothing.
  **verified**: alphaTab and own analysis. GP6-era files encode drums as `Element` +
  `Variation` note properties instead. **reported**: alphaTab
- Drums: `StaffLine` is the staff position in steps (half staff spaces) below the top line
  of the five-line staff: snare (MIDI 38) 3 = C5, ride (51) 0 = the top line, crash (49) −2 =
  the first ledger line above, closed hi-hat (42) −1, kick (35) 8 = the bottom line, toms
  (48, 47, 45, 43) 2, 4, 5, 6. Layout uses it as it is (`crates/layout`). **verified**: own
  analysis of the benchmark song's kit (the 21 articulations it uses), 2026-11-11

### Chord diagrams

Sources: alphaTab `Gp3To5Importer.ts` (`readChord`) and `GpifParser.ts`
(`_parseDiagramCollectionForStaff`, `_parseDiagramItemForChord`), develop branch, read
2026-11-20 (**reported**); checked by importing alphaTab's `chords` test file in GP5, GPX and
GP7, which give the same 8 chords on the same beats (**verified**, 2026-11-20, M3).

- **GPIF:** per staff, `Property name="DiagramCollection"` (and `ChordCollection`) with
  `Items/Item id name`. An item with `<Diagram stringCount fretCount baseFret barsStates>` has
  `<Fret string fret>` children (string 0 = lowest; fret relative to `baseFret`, 0 = open; a
  string without an entry is not played) and a `Fingering` of `<Position finger fret string>`.
  `ShowDiagram`, `ShowName`, `ShowFingering` are `Property` children with a `value`. An item
  without `<Diagram>` is a name only (`chord-no-diagram.gp`); its `<Chord>` child holds
  KeyNote, BassNote, Degree. The beat's `<Chord>n</Chord>` names the item id in either
  collection. alphaTab infers barres from a finger repeated on one fret; `barsStates` unused.
- **GP5:** beat flag 0x02, then a record: 1 header byte, 16 bytes, a 21-byte name field (plus
  length byte), 4 bytes, first fret (int32), 7 fret int32s **highest string first** (−1 = not
  played; frets absolute), barre count (byte), 5 barre frets, 5 starts, 5 ends, 7 omission
  bytes, 1 byte, 7 finger bytes (−2/−1 none, 0 thumb, 1–4 index–pinky), 1 show-fingering
  byte. No per-chord "show diagram" flag; we show a diagram when some fret is set.
- A track-level chord collection (GPIF) applies to every staff without its own (our reading).

### Lyrics

Sources: alphaTab at commit `5f50046a0e` (`model/Lyrics.ts`, `model/Track.ts` `applyLyrics`,
`Gp3To5Importer.ts` `readLyrics`, `GpifParser.ts`), read 2026-11-20/21 (**reported**); checked
with alphaTab's `beat-lyrics.gp`, `lyrics-null.gp`, `lyrics-template.gp`/`.gpx` (**verified**,
2026-11-21, M3).

- **GP5:** in the header, int32 track (1-based), then 5 × (int32 start bar, 1-based; int-sized
  string). The text is spread over the track's beats from the start bar: first voice, first
  staff, skipping rests and empty beats (alphaTab; we also skip grace and tied beats).
- **GPIF:** track `<Lyrics><Line><Text>…</Text><Offset>n</Offset></Line>…` (5 lines with
  their offsets, `lyrics-null.gp`) and per-beat `<Lyrics><Line>syllable</Line>…`
  (`beat-lyrics.gp`: "This", "is", "a", "test file"). alphaTab applies the track text only when
  no beat carries `<Lyrics>`.
- **Splitting** (alphaTab `Lyrics.ts`): whitespace separates syllables, a dash ends a syllable
  and stays on it, `+` becomes a space inside a syllable, `[…]` is a comment, a trailing `_` is
  cut; two spaces in a row give an empty syllable (a skipped beat).
- Dead end: `beat-text-lyrics.gp5` is alphaTab's "beat text as lyrics" option, not a GP5
  lyrics block; no GP5 lyrics fixture exists in the test data (our test splices one in).

### Tempo

- Tempo is a `MasterTrack/Automations/Automation` with Type `Tempo`, `Bar` (master bar index),
  `Position` (fraction of the bar, 0 = start), `Linear` (ramp) and `Value` "bpm unit", e.g.
  "107 2". **verified**: own analysis (6 tempo automations, all at position 0, unit 2)
- Unit codes 1–5 multiply the value by 0.5, 1, 1.5, 2, 3 to get quarter notes per minute, i.e.
  1 = eighth, 2 = quarter, 3 = dotted quarter, 4 = half, 5 = dotted half. A value without a unit
  is treated as code 1 (seen in GP6 files). **reported**: alphaTab `Automation.ts`; the unit
  names are our inference from the factors
- Tempo automations also have `<Visible>` and `<Text>` (CDATA, e.g. "Moderate").
  **verified**: the repository's alphaTab test files, 2026-12-03: 19 of 51 tempo automations
  have a text
- alphaTab reads `Text` into `automation.text` and `Visible` into `isVisible`. **reported**:
  alphaTab `GpifParser.ts`, main branch, read 2026-12-03
- Guitar Pro 5 has a tempo name in the header and in each mix table change; alphaTab reads
  both but loses them, and ignores the hide-tempo byte. **reported**: alphaTab
  `Gp3To5Importer.ts`, read 2026-12-03
- alphaTab draws a tempo mark as the text, a quarter-note glyph, then " = value", without
  checking `isVisible`. **reported**: alphaTab `BarTempoGlyph.ts`, read 2026-12-03. Taktloft
  imports the text from GP5–GP8 and draws it (#137)

### Hairpins

Source: alphaTab on GitHub, `main` branch at commit `9dc087c`, read 2026-12-03 (#136).

- **GPIF:** a beat carries `<Hairpin>Crescendo</Hairpin>` or `<Hairpin>Decrescendo</Hairpin>`;
  `GpifParser.ts` reads it and `GpifWriter.ts` writes the same element. **verified**: alphaTab
  source
- **GP3–5** files carry no hairpins: `Gp3To5Importer.ts` reads no crescendo. **verified**:
  alphaTab source
- alphaTab doesn't play hairpins: `MidiFileGenerator.ts` never reads `crescendo`. **verified**:
  alphaTab source
- alphaTab joins consecutive beats with the same hairpin into one, drawn from the first beat to
  the end of the last. **reported**: `CrescendoGlyph.ts`, `CrescendoEffectInfo.ts`
- None of the vendored alphaTab test files in `crates/io-gp/tests/alphatab/gp` contains a
  `Hairpin` element. **verified**: own check, 2026-12-03
- Taktloft imports hairpins from GP6–8, draws and edits them, and plays them as a velocity
  ramp to the next dynamic (#136); held notes don't swell yet (#390)

### Guitar Pro 6 (`.gpx`)

Sources: alphaTab `GpxFileSystem.ts`, `BitReader.ts`, `GpifParser.ts`, `PercussionMapper.ts`
at commit `5f50046a0e` (2026-11-12), read 2026-11-16; our own reading of alphaTab's 35 `.gpx`
test files with `crates/io-gp/src/gpx.rs`.

- **Container:** "BCFZ" + LZ77-style bit stream that unpacks to "BCFS"; or "BCFS" directly.
  The first 4 bytes after "BCFZ" are the unpacked length (little-endian). Bits are read from
  the most significant bit of each byte. Flag bit 1: a 4-bit width *n* (MSB first), then an
  *n*-bit offset back from the end and an *n*-bit length, both LSB first; copy
  `min(offset, length)` bytes. Flag bit 0: a 2-bit count (LSB first), then that many bytes.
  **verified** (all 35 test files unpack, and the music matches their `.gp` versions)
- **BCFS file system:** 4096-byte sectors counted from after the magic; from sector 1 on, a
  sector whose first word is 2 is a file entry: name at +4 (≤ 127 bytes, zero-terminated),
  size at +0x8C, zero-terminated list of data sectors at +0x94. Files in a test file:
  `score.gpif`, `misc.xml`, `BinaryStylesheet`, `PartConfiguration`, `LayoutConfiguration`.
  **verified**
- **Notation per track:** `GpxImporter.ts` reads `PartConfiguration` from the BCFS file system
  too, the same layout as in `.gp` (Container above). **verified**: alphaTab commit `9dc087c`,
  read 2026-12-03; our importer reads it since #141
- **GPIF differences in GP6** (revision 11686 in all test files): no `GPVersion` element;
  `Track/Instrument ref="…"` names the instrument (`s-gtr6`, `e-gtr6`, `a-bass4` in the test
  files) instead of `InstrumentSet`; `Track/GeneralMidi` holds `Program`, `Port`,
  `PrimaryChannel`, and `table="Percussion"` marks a drum track; `Track/PartSounding` holds
  the transposition (`TranspositionPitch` −12 for bass); track `RSE` holds `Bank` (the same
  sound bank names as GP7's `SoundbankPatch`), `BankChanges` (each with `Pickups`),
  `EffectChains` (four named chains, "Variation 2–4" usually empty, each a `Rail` of
  `Effect id`) and `Pickups` with two `Pickup id="…" volume tone` slots: the index of a
  sounding pickup or −1 (seen: `0 −1`, `1 −1`). **verified** for what the test files contain; drum tracks
  are **reported** (alphaTab): GP6 drum notes carry `Element` and `Variation` properties,
  which alphaTab maps to GP7 articulation IDs with a 17 × 3 table (e.g. element 15 = ride:
  middle 51, edge 93, bell 127). None of alphaTab's `.gpx` files has a drum track.

### Guitar Pro 5 (`.gp5`)

Source: alphaTab `Gp3To5Importer.ts` at commit `5f50046a0e`, read 2026-11-16 (**reported**);
our reader `crates/io-gp/src/gp5.rs` follows it and reads all 46 GP5 test files, and for 31
features the notes (start, duration, pitch, tie), bars and tunings equal the GP7 files'
(**verified**, 2026-11-16).

- **Header:** a byte length + 30-byte field "FICHIER GUITAR PRO v5.00" or "v5.10" (GP3/GP4
  use the same signature with v3.00/v4.06). Then texts (each: 32-bit field size, byte
  length, text) for title, subtitle, artist, album, words, music, copyright, tab author,
  instructions, notice lines; lyrics (track + 5 lines); 5.10 only: 19 bytes RSE master
  effect; page setup (28 bytes, 16-bit flags, 10 template texts); tempo name and tempo;
  64 MIDI channels × 12 bytes (program as int32 first); 19 int16 bar numbers of the
  navigation marks (Coda … Da Double Coda, -1 for none) + 4 bytes; bar and track counts.
  Text is in the Windows code page (we decode Windows-1252).
- **Master bar:** flags (0x01/0x02 time signature, 0x04 repeat start, 0x08 repeat count,
  0x20 marker with colour, 0x40 key signature, 0x80 double bar), 4 bytes of beam grouping
  when the time signature is set, alternate-ending bit mask, triplet feel, 1 byte.
- **Track:** flags (0x01 drums), name (40-byte field), string count + 7 int32 tunings
  **highest string first**, port, channel, effect channel, fret count, capo, colour, staff
  flags (0x01 tab, 0x02 standard notation: which notation the track shows; **verified**:
  alphaTab `Gp3To5Importer.ts` at commit `9dc087c`, read 2026-12-03, and alphaTab's test file
  `staves.gp5` gives both / standard only / tab only in our importer, #141), MIDI bank, clef mode (12 = bass), RSE bank (16 bytes: four int32, the RSE
  instrument as a General MIDI-like number (25, 29, 33, 40, 128 seen; −1 none), a 1, a 1,
  an effect number), 5.10: EQ (4 bytes) + two texts, the effect preset's name and category
  ("British Vintage - Screamer Overdrive" / "Amp Tones", "Acoustic - Default" / "Acoustic
  Tones", "Bass - Default" / "Bass Tones"). No pickup selector. **verified**: the 46 GP5 test
  files, 2026-11-16
- **Bars:** for each bar, for each track: one byte, then two voices, each a beat count and
  beats. An empty voice is a single beat whose status byte has bit 0x02 clear.
- **Beat:** flags (0x01 dotted, 0x02 chord, 0x04 text, 0x08 effects, 0x10 mix table, 0x20
  tuplet, 0x40 status), duration as int8 (−2 whole … 4 sixty-fourth), tuplet as int32 (3, 5,
  6, 7, 9–13), string bits (0x40 = first, highest string), int16 flags2 (beaming, ottava).
- **Mix table change** (beat flag 0x10): instrument (s8), RSE bank (16 bytes, ≥ 5.00), volume,
  balance, chorus, reverb, phaser, tremolo (s8 each, negative = unchanged), tempo name, tempo
  (int32); then one duration byte per set parameter ("in number of beats"), for the tempo also
  a hide-tempo byte (≥ 5.10); then a flags byte (≥ 4.00: "applies to all tracks" bits), wah type
  (≥ 5.00), two strings (≥ 5.10). alphaTab makes volume, balance, instrument and tempo
  automations, always linear, and ignores the duration. **reported**: alphaTab
  `Gp3To5Importer.ts`, main branch, read 2026-11-21. No reader defines the duration's unit:
  the dguitar GP4 format page says "in beats", TuxGuitar (`GP5InputStream.readMixChange`) and
  PyGuitarPro 0.11 (`readMixTableChangeDurations`, from its PyPI wheel) read and keep or skip it
  without converting, and none scales mix-change volume or balance (TuxGuitar's `×8 − 1` to
  0–127 applies to the channel table only). **reported**, read 2026-11-21. Our importer reads
  volume and balance as 0–16 and the duration as quarter notes (unit **unverified**; the same as
  beats in 4/4; a GP file with a ramp in 6/8 would settle it), and ignores the all-tracks flags.
- **Note:** flags (0x02 heavy accent, 0x40 accent, 0x04 ghost, 0x20 type: 2 tied, 3 dead,
  0x10 dynamic 1–8 = ppp–fff, default f, 0x80 fingering, 0x01 duration percent as f64), fret
  int8 (negative = dead), 1 byte of accidental spelling, effects (bend points with offsets
  0–60 and values 25 per quarter tone, grace note, tremolo picking, slide bits identical to
  GPIF's, harmonic type 1–5, trill). Drum notes store the General MIDI note as the fret;
  Guitar Pro 5 also offers a few Roland GS sounds (27–32).

### Test files

- **alphaTab's test data** (MPL-2.0, like the rest of the repository; **verified**:
  [LICENSE](https://github.com/CoderLine/alphaTab/blob/develop/LICENSE), read 2026-11-16) has
  one folder per format under `packages/alphatab/test-data/`: `guitarpro3` … `guitarpro8`,
  plus MusicXML, Capella and corrupt files. Per format there are small files, each showing one
  feature: repeats (`repeat-close*`), alternate endings, `directions` (Coda/Segno, GP5),
  `staves` and `layout-configuration-multi-track-*`, key and time signatures, tuplets, bends,
  slides, harmonics, chords, lyrics, percussion, plus a few whole pieces (`serenade`, `canon`,
  and `nightwish.gp5`, a transcription of a copyrighted song, which we leave out).
  Arrangements of real songs among them, to leave out: `canon` (Canon Rock, JerryC),
  `chord-name-overflow` (The Garden of Words), `serenade` (Suidakra, in GP5, GP6 and GP7) and
  `nightwish`. **verified** (titles read from the files, 2026-11-16)
  `guitarpro5`: 49 files of 1.5–128 KB; `guitarpro6`: 36 `.gpx` files incl.
  `file-system-compressed.gpx`; `guitarpro7`: 51 `.gp` files. **verified** (GitHub contents
  API, `develop`, 2026-11-16)

## Dead ends

- **Ultimate Guitar as a source of test files** (owner's suggestion, 2026-11-16): its Terms
  of Service grant access "for your personal, non-commercial use only" and forbid duplicating
  content "onto any physical medium, memory or device", except printing text tabs; content is
  licensed from publishers ("Why are songs licensed?"). `robots.txt` doesn't block tab pages
  for all agents, and the site answers plain requests (Cloudflare in front). Not usable for a
  commercial product's test corpus. **verified**:
  [Terms of Service](https://www.ultimate-guitar.com/about/tos.htm), §6, read 2026-11-16

- `https://raw.githubusercontent.com/CoderLine/alphaTab/develop/src/importer/GpifParser.ts`:
  404; the repository is now a monorepo, the parser is under `packages/alphatab/src/importer/`
  (2026-11-09)
- 2026-11-21: `raw.githubusercontent.com/CoderLine/alphaTab/develop/packages/alphatab/src/importer/Gp3To5Importer.ts`
  answered 404 to one fetch while the same path on `main` worked (the day before, `develop`
  worked for the chord reader): use `main` if `develop` fails
- `raw.githubusercontent.com/Perlence/PyGuitarPro/{master,main}/guitarpro/*.py`: 404
  (2026-11-21); `pip download pyguitarpro` (wheel 0.11) has the source
- Searching for how GP's RSE pickup settings are numbered found nothing beyond GP6's note
  that the sound bank list shows the pickup-selector position (search, 2026-11-15). Again
  2026-11-16: a GP6 support article's example names a "Strat guitar (MB pickup)", i.e.
  middle + bridge (search snippet of support.guitar-pro.com article 200738511; the page
  itself answers 403 to automated fetches); GP8's "Track Sound" docs page
  (guitar-pro.com/docs/gp8/audio/soundsetup/sound-settings) says a sound is a bank plus up to
  six effects and nothing about pickups; no list of sound banks with their pickups found
- Web searches for GPIF `EffectChain` ids and for a list of GP7/8 amp model names found
  nothing (only hardware manuals and Logic's amp names); the ids come from test files only
  (2026-11-16)

## Open questions

- Which GPIF revisions do GP7.0 through the latest GP8 write, and what changes between them?
  (needs files from other versions)
- Does `Midi` include the capo? (needs a file with a capo)
- Bend units, slide and accent bits are known from alphaTab only; confirm against what GP8
  shows for a file with each (the étude typed into GP8 in S4's listening test would do)
- What `XProperty 687935490` (a float on brushes) means
- `LayoutConfiguration` layout (24 bytes in the benchmark; not read by us or examined in
  alphaTab yet)
- Does GP8 open a file without `ScoreViews/*.gpsv` (as our monster generator writes)?
- How the RSE pickup settings are numbered (neck first?) and which pickups each sound bank
  has: switch the pickup selector of a Strat-Guitar and a Classic-Guitar track in GP8 and
  save (needs the Windows machine)
- GP's volume fader taper (0–1 to decibels) and what its 0 dB position is: move a fader in GP8
  to known dB values and save (needs the Windows machine)
- Which RSE amp ids exist beyond the five seen, and which parameter of each is gain?
  (needs GP8: one file per amp preset)

## Changelog

- 2026-11-08: benchmark file analysed (recorded in `docs/PLAN.md` §6 v0.3)
- 2026-11-09: moved into the vault, together with format facts from plan §3.7 and §13
- 2026-11-09: took over the file-history sources from trademark-gp-abbreviation
- 2026-11-09: spike S0: structure of GPIF from our own analysis and alphaTab's parser
  (references, sharing, staves, rhythms, notes, drums, tempo, PartConfiguration). Corrected:
  bars are **not** deduplicated, only beats and notes. Removed the unverified alphaTab licence
  line (verified in open-source-licences)
- 2026-11-11: drum `StaffLine` meaning (spike S2)
- 2026-11-11: bend units, slide flags and accent bits from alphaTab's parser (spike S4)
- 2026-11-15: PickStroke, Brush (with its length XProperty) and Arpeggio beat marks
- 2026-11-15: RSE sound bank patch and pickup setting
- 2026-11-16: test files (alphaTab's test data); Ultimate Guitar ruled out by its terms
- 2026-11-16: Guitar Pro 6 container and GPIF differences; real songs among the test files
- 2026-11-16: Guitar Pro 5 binary layout
- 2026-11-16: RSE effect chain ids and how to tell clean/crunch/high-gain (built-in amp, M1);
  linked to sound-content-licences
- 2026-11-16: RSE sound in all three formats (GP7 sounds and effect ids, GP6 track RSE,
  GP5 effect preset), sound banks and pickup settings seen in the test files and the private
  files; how the importer reads the pickup numbers (M1 step 5)
- 2026-11-16: mixer start values (GP7 ChannelStrip parameters and bar 0 automations, GP5
  channel table; mixer PR); the importer now reads them
- 2026-11-16: repeat and direction tags confirmed by the test files; playback order moved to
  its own note
- 2026-11-17: beat marks (tremolo picking, fade, whammy, slap/pop, trill, fermata) from the
  test files; the importer reads them (notation polish). Reviewed the note: beat elements
  bullet corrected (Tremolo is now seen, not only reported)
- 2026-11-20: chord diagrams in GPIF and GP5 (M3); the importer reads them. Reviewed the note:
  "not imported yet" list brought up to date; the rest is still current
- 2026-11-21: lyrics in GP5 and GPIF and alphaTab's splitting rules (M3); importer reads them
- 2026-11-21: GP5 mix table change layout; later GPIF volume/pan automations are imported as
  lanes (corrected the "not imported" line). Reviewed the note; nothing else outdated
- 2026-11-21: mix table duration unit and volume range checked in TuxGuitar, PyGuitarPro and the
  dguitar page: still undefined; PyGuitarPro raw-GitHub paths 404 (use the PyPI wheel).
  Reviewed the note; nothing else outdated
- 2026-12-03: tempo automation text and visibility (GPIF, GP5) and how alphaTab draws tempo
  marks (#137); how alphaTab draws brush, arpeggio and pick-stroke marks (#140). Reviewed the
  whole note: the "not imported yet" list and the rest are still current
- 2026-12-03: hairpins (#136): GPIF element, none in GP3–5, alphaTab neither plays them nor has
  a test file with one. The `PartConfiguration` bullet says the importer reads it now (#141).
  Reviewed the whole note: the beat-elements bullet now says no test file has a `Hairpin`;
  the "not imported yet" list is still current
- 2026-12-03: notation per track in all three formats (#141): `PartConfiguration` flag 0 =
  standard notation, `.gpx` carries `PartConfiguration`, GP5 staff flags 0x01 tab / 0x02
  standard (alphaTab commit `9dc087c`). Reviewed the whole note: nothing outdated found; the
  summary now names `PartConfiguration`
