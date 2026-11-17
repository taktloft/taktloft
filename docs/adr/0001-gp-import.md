<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0001: Guitar Pro 7/8 import (spike S0)

- **Status:** accepted, 2026-11-09
- **Spike:** S0 (plan §17)
- **Code:** `crates/timing`, `crates/model`, `crates/io-gp`, `tools/gpstat`

## Context

S0 has to read GP7/8 files into Rust structs, print the numbers of plan §6 with a command-line
tool (`gpstat`) and generate the monster benchmark file, so that S1 and S2 have real scores to
test with. Exit criteria: the benchmark file is imported in **< 50 ms** and the counts match §6.

Format facts used here, with sources: [`knowledge/gp-file-format.md`](../../knowledge/gp-file-format.md).

## Decisions

1. **Crates.** `timing` (exact musical time), `model` (plain domain types, plan §9), `io-gp`
   (the importer) and `tools/gpstat`. The plan's `crates/time` is called `crates/timing`:
   a package named `time` would clash with the widely used crates.io crate `time`, which
   Tauri and others depend on.
2. **XML: `roxmltree`** (read-only DOM, MIT/Apache-2.0), not a streaming parser such as
   `quick-xml`. The DOM keeps the importer plain (look up children by name, read in any order),
   and parsing the 1.3 MB score takes ≈ 9 ms, a fifth of the S0 budget. If the import ever
   becomes the bottleneck of the 500 ms "import → first page" budget (§16), a streaming parser
   is the first thing to try.
3. **ZIP: the `zip` crate with only DEFLATE** (zlib-rs backend). Guitar Pro only uses DEFLATE;
   the default features would add bzip2, zstd, LZMA and AES.
4. **Two-pass import.** Pass 1 reads each GPIF list (rhythms, notes, beats, voices, bars) into
   templates keyed by their GPIF ID. Pass 2 walks the master bars and creates a new object with
   a new ID for **every reference**, which is where shared content becomes separate objects
   (§6, finding 2). A note's pitch is decided in pass 2, in the context of its track: Guitar Pro
   shares beats across tracks (241 beats in the benchmark file), so the same stored note can
   end up in a guitar and a drum track, where its numbers mean different things.
5. **Exact time.** Durations are `timing::Rational` in whole notes (i64, always in lowest
   terms). Tempo positions, which GPIF stores as a fraction of the bar, are rounded to a grid
   of 1/1920 of the bar.
6. **IDs are a placeholder.** `model::Id` is a counter, unique within a score. S1 decides the
   real scheme (likely the CRDT's own IDs).
7. **Three kinds of problems, three reactions.**
   - Broken structure (a reference to a missing object, an unknown note value, a malformed
     number or time signature): the import fails with a message that says where.
   - Content the importer doesn't support yet: counted in `FileInfo::not_imported`
     (e.g. `Beat/Whammy ×1`) and printed by `gpstat`. Layout-only content (stem directions,
     beaming, page headers, Guitar Pro's sound engine and view caches) is skipped silently.
   - Inconsistent content (a drum note without a drum piece, a stored MIDI pitch that doesn't
     match tuning + fret): imported as well as possible and counted in `FileInfo::warnings`.
8. **Monster generator edits the GPIF text.** It copies the XML of each element and changes
   only IDs and references, so content the importer doesn't know survives. Bars and voices are
   new objects; beats and notes stay shared, which is how Guitar Pro itself stores repeated
   content. Guitar Pro's view caches (`Content/ScoreViews`) are left out; `PartConfiguration`
   is rewritten for 28 tracks.

## Results

Measured on 2026-11-09 with `gpstat stats --repeat 50`, release build, from the file's bytes
in memory to the finished model (disk read not included). Machine: KVM virtual machine with 4
vCPUs of an AMD Ryzen 7 3800X, Kali Linux, rustc 1.99.1. On the Windows test machine (same
CPU, Windows 11, CI release build, `gpstat stats`, 20 runs; 2026-11-13) the import takes
**19.2 ms** (benchmark file: unzip 0.8 + XML 11.1 + model 7.2 ms) and **85 ms** (monster), with
the same counts.

| | Benchmark file | Monster (tracks ×4, bars ×2) |
|---|---|---|
| Tracks / master bars | 7 / 363 | 28 / 726 |
| Bars / beats / notes as displayed | 2,541 / 16,677 / **25,407** | 20,328 / 133,416 / **203,256** |
| Stored beats / notes | 904 / 406 | 904 / 406 |
| Score XML | 1.3 MB | 4.2 MB |
| Voices that fill their bar exactly | 1,553 of 1,553 | 12,424 of 12,424 |
| **Import, median of 50 runs** | **14.5 ms** (first run ≈ 16 ms) | **61 ms** (first run ≈ 67 ms) |
| of which unzip / parse XML / build model | 0.6 / 9.2 / 4.6 ms | 2.4 / 28.7 / 30.0 ms |

- **Exit criteria met:** every number of plan §6 is reproduced (tracks and tunings, time
  signatures, 39 sections, 6 tempo marks, 2,541 bars, 16,677 beats, 25,407 notes, 904 and 406
  stored, notes per track), and the import takes 14.5 ms against a budget of 50 ms.
- **Correctness checks on the real file:** every voice fills its bar exactly (so dots, tuplets
  and grace notes are read correctly), and for every fretted note the stored MIDI pitch equals
  tuning + fret (so string 0 is the lowest string).
- **Monster:** exactly 8 × the benchmark's notes. Importing 203,256 notes takes 61 ms of the
  1.5 s "import → first page" budget (§16).

## Consequences and open points

- **Not imported yet** (seen in the benchmark file): fades, hairpins, whammy bar, slap/pop,
  track transposition, lyrics, track automations (volume, pan and sound changes during the song; the starting volume and pan are imported since the mixer, 2026-11-16), the drum
  notation patch. Bends, accents and slides are kept as Guitar Pro's raw values. Each of these
  is a small addition when M1/M3 needs it; `gpstat` lists them for any file.
- **Paths only covered by the synthetic test fixture:** multi-staff tracks (piano), repeats,
  alternate endings, jumps, tempo units other than the quarter note, "-1" bar slots. The
  benchmark file has none of these. More real files (other Guitar Pro versions, a piano part,
  repeats) would make the corpus test much stronger. Since 2026-11-16 alphaTab's per-feature
  test files (MPL-2.0, `crates/io-gp/tests/alphatab/`) cover repeats, endings, multi-track
  layouts, tuplets and techniques in GP5, GP6 and GP7 files.
- **Guitar Pro 6 (`.gpx`, M1, 2026-11-16):** `src/gpx.rs` unpacks the BCFZ/BCFS container and
  hands its `score.gpif` to the same GPIF importer; GP6's track fields (`Instrument`,
  `GeneralMidi`) are read. All 35 test files import, and for 31 features that exist in both
  formats the music (bars, tunings, rhythms, pitches, ties) equals the GP7 file's. Drum parts
  stay empty: GP6 numbers drum notes by element and variation instead of a kit, and there is
  no test file with drums yet.
- **Guitar Pro 5 (`.gp5`, M1, 2026-11-16):** `src/gp5.rs` reads the binary format directly
  into the model, converting to GPIF's conventions (lowest string first, bend units, slide
  and accent bits). Drum tracks get Guitar Pro 7's default kit (one piece per General MIDI
  note). All 46 test files import; for 31 features the notes match the GP7 files (rests are
  spelled differently, so the test compares notes with their start times). Not imported yet:
  chord diagrams, beat texts, lyrics, mix table changes other than tempo, trills, tremolo
  picking, whammy bar, fingering. `.gp3`/`.gp4` are recognised and refused (later, owner
  2026-11-16).
- **Guitar Pro's sound (RSE, M1 step 5, 2026-11-16):** each instrument keeps the sound the
  file names as plain data (`model::GpSound`: sound bank patch, sound name, library path or
  effect category, pickup setting, effect chain ids; GP7–8 `Sounds/Sound`, GP6 track `RSE`,
  GP5 the effect preset's name and category) and the guitar engine's pickup derived from it
  (`model::Pickup`, `src/sound.rs`): a Strat's five-way settings, a two-humbucker guitar's
  neck and bridge. Still skipped: effect parameters, sound changes during the song (the first
  sound is kept; counted as `Track/Sounds (sound changes)`), GP6 bank changes, the per-beat
  pickup volume and tone, the mixer channel strip and master effects, GP5's RSE instrument
  numbers.
- **The monster's copies are identical to the originals.** A layout cache keyed by bar content
  (§11) would find every copy, so S2 must also benchmark the monster with that cache off.
- **Does Guitar Pro 8 open the monster?** Not tested (needs the Windows machine). If it does,
  its open time on the monster is a useful second GP8 baseline for §16.
- **For S1:** the importer produces plain structs in 15 ms, so the CRDT load decides most of
  the open-time budget. The model types in `crates/model` are the starting point; S1 decides
  the ID scheme and the CRDT granularity (§9, rule 8).
