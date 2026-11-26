<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# kitbuild

Builds the Taktloft Rock Kit, the drum kit the installers ship, from the MuldjordKit3
download (ADR 0006).

```sh
cargo run --release -p kitbuild -- --zip MuldjordKit3.zip --out Taktloft_Rock_Kit.zip --stats
```

- `--zip`: the MuldjordKit3 download from DrumGizmo.org (2,536,576,789 bytes). Its SHA-256 is
  checked against `db94f910913185ee17c5abb77d285a27476dee979db0ccebdc7ed68404514c96`; any other
  file is refused.
- `--out`: the kit, an SFZ file with FLAC samples in a stored zip (about 16 MB), plus
  `CREDITS.md` (the CC BY 4.0 attribution and the list of changes) and `KEYMAP.md` (key,
  General MIDI note, piece).
- `--stats`: per instrument the hits kept, their seconds and bytes; fails if the zip is over
  60 MB.
- `--wav-dir DIR`: also writes every sample as a WAV file, to listen to.
- `--threads N`: default all cores. The output doesn't depend on it.

The recipe is in `src/recipe.rs`: the microphone mix (gain, pan, polarity), how many velocity
layers and alternating hits each instrument keeps, how long its tail may be, and which kit key
plays what. Keys are Guitar Pro 7's articulation numbers (rim shot 91, half-open hi-hat 92,
chokes 94-98 and 29, ...); where the source has no sample of its own (pedal hi-hat, half-open,
rim shot, side stick, ride edge, splash) a stand-in is made from other hits, and the choke keys
are empty regions that switch a cymbal's choke group off. Edit the tables to tune the sound,
then rebuild.

The build is reproducible: sorted zip entries, fixed time stamps, seeded dither, no dependence
on the thread count. Check a kit by rebuilding it and comparing the SHA-256 with the one pinned
in `apps/desktop/scripts/fetch-sounds.sh` (`kit_sha256`). When the recipe changes: rebuild,
publish the new zip as a release asset (`gh release upload`), and change the tag and the hash in
the script. The floating-point maths of the mix could differ in the last bit on other
platforms, so build the published kit on Linux.

The kit is published as the pre-release `kit-rock-1` of this repository (2026-11-26), the
release `fetch-sounds.sh` downloads it from. A new recipe gets a new tag (`kit-rock-2`, ...);
never replace the asset of a published tag, older installers pin its hash.

The mix values are a starting point, tuned by numbers and not yet by ear.
