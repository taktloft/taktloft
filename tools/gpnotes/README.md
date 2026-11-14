<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# gpnotes

Developer tool: exports the timed notes of a Guitar Pro 7/8 file as JSON, for preparing
training data for the learned DI model (`ml/README.md`). Not part of the app.

```sh
cargo build --release -p gpnotes
./target/release/gpnotes song.gp > song.notes.json        # every track
./target/release/gpnotes song.gp --tracks 1,3 --pretty    # some tracks, indented
```

The output (`"format": "taktloft-notes", "version": 1`) has the bars in playback order
(repeats, alternate endings and jumps expanded) with their start in seconds and quarter
notes, time signature, tempo and section, and per track the instrument, the tuning (lowest
string first) and the capo. For fretted tracks it also has every note: start and end in
seconds and quarter notes, string, fret, sounding pitch, voice, dynamic, chord size and
techniques (palm mute, let ring, dead, ghost, vibrato, legato, slides, bends, harmonics,
tapping, grace, accents). Ties are merged into the note they continue. Tempo ramps are linear in
score position. It uses the same importer as the app (`io-gp`), so the training data sees
what the app sees, including what the importer still skips (listed under `not_imported`).
