<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# layoutbench

Developer tool from spike S2 ([ADR 0004](../../docs/adr/0004-layout-and-rendering.md)): times
what lies between the document and the screen, in the engine alone, without a UI. Not part of
the app.

```sh
cargo build --release -p layoutbench
./target/release/layoutbench                       # the demo song
./target/release/layoutbench bench/corpus/*.gp     # one report per file, names not printed
./target/release/layoutbench --edits 5000 --repeat 20 song.gp
```

Always measure the release build.

| Line | What is measured |
|---|---|
| Song | Tracks, master bars (= columns), notes, staves drawn |
| Open | Guitar Pro import and building the document (as `docbench`) |
| First screen | The engine's first message: staves, offsets and the columns that fill `--width` staff spaces (default 200, a 1,600-pixel window at zoom 1); its size |
| Full layout | Every column, on all cores and on one |
| Items | Glyphs, quads and beat targets of the whole song; all columns encoded as one message |
| Edit | `--edits` fret changes on notes spread over the song, sent as the UI sends them (encoded commands): the engine's total, split into the document operation, layout and encoding, and the wall-clock time; median, 99th percentile and slowest |
| Edit message | Size of the answer to an edit |
