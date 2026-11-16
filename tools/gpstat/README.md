<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# gpstat

Developer tool from spike S0 (plan §17): shows what a Guitar Pro 6–8 file contains, times our
import of it, and generates the monster benchmark file. Not part of the app.

```sh
cargo build --release
./target/release/gpstat stats bench/corpus/*.gp                # contents and import time
./target/release/gpstat stats --repeat 50 --names song.gp      # more runs, with track names
./target/release/gpstat monster song.gp bench/corpus/monster.gp  # tracks ×4, bars ×2
```

## `stats`

Prints the numbers of plan §6 for each file: tracks with instrument and tuning, master bars by
time signature, sections, repeats, tempo marks, bars/beats/notes as displayed and as stored,
and:

- **Bar check:** how many voices fill their bar exactly. On a clean file all of them do; a
  mistake in reading dots, tuplets or grace notes shows up here first.
- **Warnings:** inconsistencies in the file (e.g. a stored MIDI pitch that doesn't match
  tuning + fret).
- **Not imported:** everything the importer skipped, with counts. Run it over many files to
  see what the importer still lacks.
- **Import time:** from the file's bytes in memory to the finished model (the disk read is not
  included), median and minimum of `--repeat` runs, split into unzip, XML parse and model
  building.

Track names are only shown with `--names`, so the output can be pasted into documents and
issues without revealing a private song.

## `monster`

Copies every track `--tracks` times (default 4) and repeats all bars `--bars` times
(default 2): from the benchmark song (7 tracks, 363 bars, 25,407 notes) that gives 28 tracks,
726 bars and 203,256 notes. Bars and voices are new objects; beats and notes stay shared, as
Guitar Pro stores them. Guitar Pro's view caches (`Content/ScoreViews`) are left out and
`Content/PartConfiguration` is rewritten for the new number of tracks.

Write the result into `bench/corpus/` (git-ignored): it contains the original song.

## Corpus tests

`cargo test` imports every `.gp` file in `bench/corpus/` (see
`crates/io-gp/tests/corpus.rs`). To pin a file's numbers, put a `song.gp.counts` file next to
it:

```text
tracks = 7
master_bars = 363
bars = 2541
beats = 16677
notes = 25407
uneven_voices = 0
```
