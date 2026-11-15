<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# tonecheck

Developer tool from spike S4 (plan §17, [ADR 0005](../../docs/adr/0005-guitar-sound.md)):
renders guitar and bass parts with the built-in physical model (`crates/guitar`), runs them
through a NAM amp model and a cabinet (`crates/amp`), measures CPU and tuning, and prepares the
blind listening test that decides whether the physical model is good enough. Not part of the
app.

```sh
cargo build --release -p tonecheck
./target/release/tonecheck etude --tab                         # the étude as ASCII tab
./target/release/tonecheck etude --out etude --amp amp.nam --ir cab.wav
./target/release/tonecheck render --song song.gp --track 2 --bars 9-12 --wav ours.wav --di ours-di.wav --amp amp.nam --ir cab.wav
./target/release/tonecheck amp --input recorded-di.wav --amp amp.nam --ir cab.wav --wav recorded-amp.wav
./target/release/tonecheck bench --amp amp.nam
./target/release/tonecheck tuning
./target/release/tonecheck shape string.svg --string 6                 # how a plucked string moves
./target/release/tonecheck abtest --out test --name lead --source taktloft=ours.wav --source gp8=gp8.wav
```

Everything runs at 48 kHz (what NAM models expect). WAV files are written as 32-bit float
stereo with both channels the same, so an amp model's output above 0 dBFS is kept, not
clipped; any WAV (16/24/32-bit, float, any rate) is read.

**Privacy:** renders and excerpts of corpus songs stay on the machine where they were made,
like the songs themselves. The étude is ours and may be shared.

## The amp chain options

| Option | |
|---|---|
| `--amp M.nam` | NAM amp model (48 kHz). Without it, the output is the DI signal |
| `--ir CAB.wav` | cabinet impulse response; default: a built-in stand-in (a filter shaped like a 4×12, not a captured cabinet) |
| `--no-cab` | no cabinet (for models that already include one; `tonecheck` says so if the model's metadata does) |
| `--trim dB` | more or less drive into the amp |
| `--pickup P` | `bridge-humbucker` (guitar default), `neck-humbucker`, and the five settings of a Strat-style set of single coils: `bridge-single`, `bridge-middle`, `middle-single`, `neck-middle`, `neck-single` |
| `--engine E` | which implementation runs the NAM model: `core` (NAM's C++ core, the default) or `rust` (`nam-rs`, as in the web version) |

Levels: the DI signal treats 0 dBFS as +12 dBu, so a hard strum peaks around −10 dBFS and a
single note around −18 dBFS, roughly what a humbucker gives an audio interface. A model that
records its capture level (`input_level_dbu`) is fed at the matching level; its output is
normalized to −18 dB with the loudness it records, as the NAM plugin's "normalize" does.

## Commands

**`etude`** renders each phrase of the built-in technique étude (`crates/guitar/src/etude.rs`:
clean arpeggio, strumming, palm-muted riff, lead with bends, slides, hammer-ons and vibrato,
natural harmonics, fingerstyle, strokes marked in the score (brushes, pick directions, a
rolled chord), a bass line, a 7-string riff). Playing is humanized as in `render` (ADR 0005,
"Humanizing and strumming"), so the same phrase differs from note to note. to `<phrase>-di.wav` and, with `--amp`,
`<phrase>-amp.wav`. `--tab` prints it as tab instead, to type it into Guitar Pro.

**`render`** plays a guitar or bass track of a `.gp` file: bars in order without repeats, the
first tempo of each tempo change (no ramps), first staff only, meter regions ignored. Prints
the engine's and the amp's cost per 128-frame block; `--di` also writes the signal before the
amp.

**`amp`** runs any recorded DI (a real guitar, or another program's export with its amp
switched off) through the same chain, so it can be compared with ours on equal terms.

**`bench`** measures, in 128-frame blocks on one thread: the engine on the étude, the engine
with all eight strings of an 8-string sounding, each `--amp` model on the étude's DI on both NAM
engines (with how far their outputs differ: about −43 dB on a WaveNet, from NAM core's fast
tanh), and the cabinet convolution (40 ms and 500 ms impulse responses). Allocations must be 0
(counted for Rust code; NAM core's own heap isn't seen by the counter, ADR 0005).

**`shape`** plucks a string of a 6-string guitar (`--string` 1 = high E … 6 = low E) and
draws its shape eight times, an eighth of a period apart, over the ideal plucked string's
(two kinks travelling in opposite directions), as an SVG with the correlation of each pair.

**`tuning`** plucks every string at frets 0, 5, 12, 17 and 24 (6- and 8-string guitar,
5-string bass) and prints how far the fundamental is from equal temperament, in cents.

**`abtest`** prepares one excerpt for the blind test. The first `--source` is the reference:
`--start`/`--end` (seconds) cut the excerpt from it, and the same passage is found in the
other sources by correlating their envelopes (so a whole-song export works). The search can
miss in amped high-gain audio, whose envelope is nearly flat: when you know where the excerpt
starts in a file, give it as `label=file.wav@SECONDS` and that file is cut there. All are
resampled to 48 kHz, mixed to mono, matched to −20 LUFS (BS.1770), faded in and out over
10 ms and written as `<name>__<label>.wav`, together with `abtest.html`. Run it once per
excerpt into the same folder.

## The listening test

Open `abtest.html` in a browser and choose all the `.wav` files. Each page plays one excerpt
from every source, in random order, as A, B, C…; the page reveals which was which only after
the last excerpt, then offers the results as JSON. It runs offline and uploads nothing.

The step-by-step procedure with Guitar Pro 8 (which sources to make, how many excerpts, who
listens) is part 4 of [`docs/windows-test-session.md`](../../docs/windows-test-session.md); the
go/no-go rule is in ADR 0005.
