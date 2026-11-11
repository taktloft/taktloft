<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# docbench

Developer tool from spike S1 (plan §17, [ADR 0003](../../docs/adr/0003-document-store.md)):
times the document store (`crates/document`) on real songs. Not part of the app.

```sh
cargo build --release -p docbench
./target/release/docbench bench/corpus/*.gp
./target/release/docbench --repeat 20 --undo-steps 1000 song.gp
```

Always measure the release build: the debug build is many times slower.

For each Guitar Pro 7/8 file it prints, with nothing from the song except counts:

| Line | What is measured |
|---|---|
| Import | Guitar Pro import (as `gpstat`), and turning the imported score into a document: writing it into the store. Median of `--repeat` runs, and the very first run |
| Memory | How much the process grew from before the import to the open document (Linux only) |
| Save | Writing a snapshot: the first time (everything is encoded) and afterwards; its size with and without history |
| Open | Snapshot bytes → document with its read model, for both kinds of snapshot |
| Change a note | 1,000 fret changes on notes spread over the whole song, each timed from the operation to the updated read model: median, 99th percentile, slowest |
| Type a note | 1,000 times a new beat plus a note in it (two operations), in bar after bar |
| Undo / Redo | Up to `--undo-steps` steps in a row: the first, the median and the last, to show that undo doesn't get slower with depth. Then the usual case: open a file, change five notes, undo them |
| Insert / Delete a bar | A master bar in the middle of the song, 50 times |
| Paste | The first 32 bars of every staff pasted over 32 bars in the middle, as one undo step; then its undo and redo |
| Read model | Check: after all of this the read model equals a fresh read of the whole store (and how long that full read takes) |
| Save again | A snapshot including the history of the edits |
| Sync | All edits as one update for a second replica that was opened before them: size, time to write, time to merge; then one more note change on its own, which is what live editing sends; then one note change on each side before either has the other's (crossing); then about 1,000 offline note changes on one side against half as many on the same beats on the other, merged, with the number of overridden changes the merge reported (ADR 0003, decision 14). Check: both replicas show the same score |

`--save-snapshot <file>` writes the first file's snapshot to disk, to look at it or compress
it. It contains the song: keep it out of the repository.

The results of 2026-11-10 are in ADR 0003; the budgets they are compared with in plan §16.
