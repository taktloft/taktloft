---
updated: 2026-12-05
area: formats
---

# Guitar Pro 6 and 5 file formats

**Summary:** Guitar Pro 6 (`.gpx`) wraps the same GPIF XML as `.gp` in a compressed container
("BCFZ" → "BCFS", a small sector file system) and an older GPIF revision (11686). Guitar Pro 5
(`.gp5`) is a binary format read field by field; GP3 and GP4 use the same signature with other
versions. Both are read from alphaTab's reading of the formats and checked against its test
files; our readers are `crates/io-gp/src/gpx.rs` and `gp5.rs`. GP7/8 `.gp` and the GPIF
structure are in [gp-file-format](gp-file-format.md); the sound (RSE) and mixer fields of all
three formats are in [gp-rse-sound](gp-rse-sound.md).

**Used by:** `docs/PLAN.md` §13 (file formats), `crates/io-gp` (`gpx.rs`, `gp5.rs`),
[ADR 0001](../docs/adr/0001-gp-import.md)

**Related:** [gp-file-format](gp-file-format.md), [gp-rse-sound](gp-rse-sound.md),
[playback-order](playback-order.md) (repeat and direction marks), [rust-crates](rust-crates.md)
(the XML and ZIP crates)

Split out of `gp-file-format` on 2026-12-05 (#405); history before that is in git.

## Guitar Pro 6 (`.gpx`)

Sources: alphaTab `GpxFileSystem.ts`, `BitReader.ts`, `GpifParser.ts`, `PercussionMapper.ts` at
commit `5f50046a0e` (2026-11-12), read 2026-11-16; our own reading of alphaTab's 35 `.gpx` test
files with `gpx.rs`.

- **Container:** "BCFZ" + LZ77-style bit stream that unpacks to "BCFS"; or "BCFS" directly. The
  4 bytes after "BCFZ" are the unpacked length (little-endian). Bits are read from the most
  significant bit of each byte. Flag bit 1: a 4-bit width *n* (MSB first), then an *n*-bit
  offset back from the end and an *n*-bit length, both LSB first; copy `min(offset, length)`
  bytes. Flag bit 0: a 2-bit count (LSB first), then that many bytes. **verified** (all 35 test
  files unpack, and the music matches their `.gp` versions)
- **BCFS file system:** 4096-byte sectors counted from after the magic; from sector 1 on, a
  sector whose first word is 2 is a file entry: name at +4 (≤ 127 bytes, zero-terminated), size
  at +0x8C, zero-terminated list of data sectors at +0x94. Files: `score.gpif`, `misc.xml`,
  `BinaryStylesheet`, `PartConfiguration`, `LayoutConfiguration`. **verified**
- **Notation per track:** `GpxImporter.ts` reads `PartConfiguration` from the BCFS file system,
  same layout as in `.gp` (see gp-file-format, "Container"). **verified**: alphaTab commit
  `9dc087c`, read 2026-12-03; our importer reads it since #141
- **GPIF differences** (revision 11686 in all test files): no `GPVersion`; `Track/Instrument
  ref="…"` (`s-gtr6`, `e-gtr6`, `a-bass4`) instead of `InstrumentSet`; `Track/GeneralMidi`
  holds `Program`, `Port`, `PrimaryChannel`, and `table="Percussion"` marks a drum track;
  `Track/PartSounding` holds the transposition (`TranspositionPitch` −12 for bass); the track
  `RSE` differs too (see gp-rse-sound). **verified** for what the test files contain. Drum
  tracks are **reported** (alphaTab): GP6 drum notes carry `Element` and `Variation`
  properties, mapped to GP7 articulation IDs with a 17 × 3 table (element 15 = ride: middle 51,
  edge 93, bell 127). None of alphaTab's `.gpx` files has a drum track.

## Guitar Pro 5 (`.gp5`)

Source: alphaTab `Gp3To5Importer.ts` at commit `5f50046a0e`, read 2026-11-16 (**reported**); our
reader `gp5.rs` follows it, reads all 46 GP5 test files, and for 31 features the notes (start,
duration, pitch, tie), bars and tunings equal the GP7 files' (**verified**, 2026-11-16).

- **Header:** a byte length + 30-byte field "FICHIER GUITAR PRO v5.00" or "v5.10" (GP3/GP4:
  v3.00/v4.06). Then texts (32-bit field size, byte length, text): title, subtitle, artist,
  album, words, music, copyright, tab author, instructions, notice lines; lyrics (track + 5
  lines); 5.10 only: 19 bytes RSE master effect; page setup (28 bytes, 16-bit flags, 10
  template texts); tempo name and tempo; 64 MIDI channels × 12 bytes (program as int32 first);
  19 int16 bar numbers of the navigation marks (Coda … Da Double Coda, −1 none) + 4 bytes; bar
  and track counts. Text is in the Windows code page (we decode Windows-1252).
- **Master bar:** flags (0x01/0x02 time signature, 0x04 repeat start, 0x08 repeat count, 0x20
  marker with colour, 0x40 key signature, 0x80 double bar), 4 bytes of beam grouping when the
  time signature is set, alternate-ending bit mask, triplet feel, 1 byte.
- **Track:** flags (0x01 drums), name (40-byte field), string count + 7 int32 tunings **highest
  string first**, port, channel, effect channel, fret count, capo, colour, staff flags (0x01
  tab, 0x02 standard notation; **verified**: alphaTab at commit `9dc087c` and `staves.gp5`:
  both / standard only / tab only, #141), MIDI bank, clef mode (12 = bass), RSE bank (16 bytes;
  see gp-rse-sound), 5.10: EQ (4 bytes) + two texts (effect preset name and category). No
  pickup selector. **verified**: the 46 test files, 2026-11-16
- **Bars:** per bar, per track: one byte, then two voices, each a beat count and beats. An empty
  voice is a single beat whose status byte has bit 0x02 clear.
- **Beat:** flags (0x01 dotted, 0x02 chord, 0x04 text, 0x08 effects, 0x10 mix table, 0x20
  tuplet, 0x40 status), duration as int8 (−2 whole … 4 sixty-fourth), tuplet as int32 (3, 5, 6,
  7, 9–13), string bits (0x40 = first, highest string), int16 flags2 (beaming, ottava).
- **Mix table change** (beat flag 0x10): instrument (s8), RSE bank (16 bytes, ≥ 5.00), volume,
  balance, chorus, reverb, phaser, tremolo (s8 each, negative = unchanged), tempo name, tempo
  (int32); then one duration byte per set parameter, for the tempo also a hide-tempo byte
  (≥ 5.10); then a flags byte (≥ 4.00: "applies to all tracks"), wah type (≥ 5.00), two strings
  (≥ 5.10). alphaTab makes volume, balance, instrument and tempo automations, always linear,
  and ignores the duration. **reported**: alphaTab, main branch, read 2026-11-21. No reader
  defines the duration's unit (dguitar's GP4 page says "in beats"; TuxGuitar's
  `GP5InputStream.readMixChange` and PyGuitarPro 0.11 read and skip or keep it unconverted;
  none scales mix-change volume or balance; **reported**, 2026-11-21). Our importer reads
  volume and balance as 0–16 and the duration as quarter notes (unit **unverified**; a GP file
  with a ramp in 6/8 would settle it) and ignores the all-tracks flags.
- **Note:** flags (0x02 heavy accent, 0x40 accent, 0x04 ghost, 0x20 type: 2 tied, 3 dead, 0x10
  dynamic 1–8 = ppp–fff, default f, 0x80 fingering, 0x01 duration percent as f64), fret int8
  (negative = dead), 1 byte of accidental spelling, effects (bend points with offsets 0–60 and
  values 25 per quarter tone, grace note, tremolo picking, slide bits identical to GPIF's,
  harmonic type 1–5, trill). Drum notes store the General MIDI note as the fret; GP5 also offers
  a few Roland GS sounds (27–32).
- Beat effects in GP5 (byte flags): tremolo picking is a note effect (1 = eighths, 2 =
  sixteenths, 3 = thirty-seconds: slashes), the trill two bytes (fret, period); beat effects
  hold the fade-in flag (0x10), slap/pop/tap (1, 2, 3) and the whammy curve (bend points).
  **reported**: alphaTab `Gp3To5Importer.ts`, checked by importing `effects.gp5`, `trills.gp5`,
  `tremolo.gp5`, 2026-11-17. Only the fade-in flag is imported (alphaTab reads no other fade).
- Chord diagrams and lyrics in GP5: see gp-file-format ("Chord diagrams", "Lyrics").

## Open questions

- Unit of the mix-table duration (see above).
- GP6 and GP5 mixer values of files other than the test files were not checked.

## Changelog

- 2026-12-05: split out of gp-file-format (#405); GP5 mix-table and note-effect text condensed.
