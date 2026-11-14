<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Learned DI model: data preparation

Exploration (2026-11-14, plan §12.3): a small generative model that turns the notes of a tab
into a realistic DI signal for electric guitar or bass, or into the mic signal of a steel-string
acoustic guitar. Everything after the DI (amp, cabinet, effects) stays with the plugin chain.
This folder holds the code that turns the band's album recordings into training data. **The
target is always the real recording** (the edited DI or mic signal): the tab only says which
notes are played, and synthetic audio (our engine's renders, stage 6) is at most an extra
input or a pre-training aid, never what the model is measured against. Guitar Pro's own
audio is not used. The
data itself is private and never enters the repository. What the research says about such
models, and why the data is cut the way it is, is in
[`knowledge/neural-guitar-synthesis.md`](../knowledge/neural-guitar-synthesis.md).

## Sources (outside the repository)

- `Recording/_EDITED/*.zip`: the hand-edited stems, on time. One WAV per take, 44.1 kHz,
  24-bit, mono, each exported from the start of its song's Studio One project.
- `Recording/00_Studio One Albumrecording/*.zip`: the projects. Only their tempo maps are used
  (the clock the band recorded to).
- `Tabs/<song>/*.gp`: the Guitar Pro files the parts were played from.

The pipeline only reads these; all its output goes to `$TAKTLOFT_TRAINING`
(default `/work/data/Training`).

## Running it

```sh
cargo build --release -p gpnotes
cd ml/dataprep
python3 extract.py     # 1  edited WAVs → Training/staging/, inventory.json
python3 scores.py      # 2  tabs → songs/<song>/score.notes.json (tools/gpnotes)
python3 timebase.py    # 2b tab times → the project's clock: score.timed.json
python3 align.py       # 3  per take and bar: playing? which GP track? on time? alignment.json
python3 segment.py     # 4  verified bars → dataset/<instrument>/<split>/…
python3 verify.py --plots   # 5 checks, reports/summary.md, spot-check plots and click tracks
python3 render.py      # 6  optional: synthetic DI of each electric/bass segment (waveguide engine)
python3 verify.py      # again, to check the renders
```

`align.py` takes about 25 minutes on 12 cores (run it with `OMP_NUM_THREADS=2`); everything
else takes a few minutes.

Needs Python 3.11 with numpy, scipy, soundfile (and matplotlib for `--plots`).
`config/sources.json` in the data folder says which zips belong to which song and instrument,
which GP tracks each instrument may be playing, which tab file goes with the recording, and how
many bars the project starts before the tab's bar 1 (`bar_offset`). It is hand-curated and
private.

## How the alignment works

1. **Clock.** `gpnotes` gives every note its position in quarter notes. `timebase.py` converts
   positions to seconds with the Studio One tempo map, not the tab's. Tabs were edited after
   recording (a tempo change moved, ramps stored as steps), and some projects start a few bars
   before the tab does (`bar_offset`).
2. **Offset per take and bar.** The recorded arrangement can differ from the tab: bars added
   or left out, one player's part a bar or two away from another's. So every take is tried at
   bar shifts of −8…+8; each shift's offset is refined within ±150 ms on onset strength
   (spectral flux at the written onsets). A Viterbi path over the bars then picks one shift per
   bar: one point per verified bar, minus 4 per change of shift. The shift therefore only
   changes where the arrangement does. A coarse search over −5…+30 s on the activity pattern
   is kept as a check.
3. **Verification per bar**, for every take:
   - *active*: the level is above the take's own noise floor.
   - *which track*: the semitone profile of the audio (FFT 16384, harmonics 1–8 weighted
     1/√h) is compared with the written notes of each candidate GP track (cosine). The profile
     must also fit better than the same notes shifted by ±1–2 semitones ("contrast"), and
     audio onsets must match written onsets (F1 ≥ 0.5, ±50 ms).
   - *transposition*: the best shift (−7…+7) is voted over all well-filled bars; anything other
     than 0 needs a majority. Takes that fit only transposed (another capo or tuning: the
     fingering is unknown) are left out.
4. **Segmentation** (`segment.py`) also requires that the take is audible during ≥ 60 % of
   the first 0.5 s of the written notes (a chord's tail or a lone matching onset is not
   enough), and uses every stretch of audio only once.

Bars that fail any check are not used. Accepted bars match note for note, in pitch and time
(spot-check plots in `reports/spot-checks/`, written notes drawn over a semitone
spectrogram; `*.clicks.flac` has the take on the left channel and a tick per written onset
on the right).

## Dataset layout

```
Training/
  config/sources.json          hand-curated source list (private)
  staging/                     extracted WAVs + inventory.json (can be deleted, stage 1 rebuilds)
  songs/<song>/                score.gp, score.notes.json, score.timed.json, timebase.json,
                               alignment.json
  dataset/
    electric/ bass/ acoustic/
      train.jsonl  val.jsonl   one line per segment (index)
      train/  val/             <song>__<take>__<NNN>.flac + .json
                               (+ .render.flac: synthetic companion, stage 6)
  reports/summary.md, stats.json, spot-checks/
```

### A segment

- **Audio** (`.flac`): 44.1 kHz, 24-bit, **original level** (never normalized: the amp after
  the DI depends on input level). Electric and bass: one channel (DI). Acoustic: two channels,
  `["body", "fret"]`, the two C414s of one performance.
- **Extent:** about 8 s of whole bars (4–12 s; segments end at section starts), plus up to
  1 s of context before and after. `core` gives the cut-out bars in seconds within the file.
  `context_before_clean` / `context_after_clean` say whether the neighbouring bars are the same
  verified part.
- **Notes** (`.json`, `notes`): every note of the matched GP track that sounds anywhere in the
  file, also those that started before it. Times are in seconds from the file start.

| field | meaning |
|---|---|
| `start`, `end` | written onset and end on the project clock, plus the take's offset |
| `onset_performed` | the strongest audio onset within ±40 ms of `start`, if any |
| `string` | 0 = lowest string (the `tuning` list is lowest first) |
| `fret`, `pitch` | fret, and sounding MIDI pitch (tuning + capo + fret + `transpose_vs_tab`) |
| `chord_size`, `voice` | notes in the same beat; GP voice 0–3 |
| `dynamic` | `ppp` … `fff` as written |
| `palm_mute`, `let_ring`, `dead`, `ghost`, `vibrato`, `tapped` | techniques (true if present) |
| `hammer_from_previous`, `hammer_to_next` | legato: this note is not picked / the next one isn't |
| `slide_flags` | GP bits: 1 shift, 2 legato, 4 out down, 8 out up, 16 in from below, 32 in from above |
| `bend` | four points (offset % of the note, value: 100 = whole tone) |
| `harmonic` | `{kind, fret}` |
| `grace` | `before` / `on` the beat |
| `accent_flags` | GP bits: 0x01 staccato, 0x04 heavy accent, 0x08 accent, 0x10 tenuto |
| `tied_bars` | the note is tied over this many bar lines (ties are merged into one note) |

Segment metadata adds `song`, `take`, `performer`, `gp_track`, `tuning`, `capo`, `strings`
(6, 7 or 5), `bar_shift` and `take_offset_s` (where the tab bars sit in the take), `bars`
(with `section`, tempo and the alignment scores per bar: pitch fit, onset F1, coverage,
median onset deviation), `peak_dbfs`, `rms_dbfs` and, after stage 6, `render`.

Note that the GP track decides `strings`: the acoustic guitar sometimes plays a part tabbed
for a 7-string, so its segments can have 7 strings even though the instrument has 6. The
lowest string is then unused or the notes are on the other six.

### Synthetic companions (stage 6)

`render.py` renders every electric and bass segment's bars with Taktloft's own waveguide
engine (`tonecheck render`, DI, no amp) into `<id>.render.flac`. The file has the same length,
and the render starts at the segment's `core`. It is useful as GuitarFlow-style input
(rendered tab → real DI) or for pre-training. Limits: notes ringing in from before the core
are missing; the engine plays the tab's tempo (`render.tempo_mismatch_s` says how far that is
from the recording's clock over the core); its level is not the recording's; timing and
velocity are humanized. Acoustic segments get no render.

## Splits

By song, not at random. The songs repeat riffs and the guitar parts are double- and
quad-tracked, so a random split would put the same riff, played the same day, into both
sets. `config/sources.json` (`splits`) names the held-out songs per instrument; the rest is
train. Validation is about 8–10 % of each instrument. Before reporting final numbers, choose
a test song the same way.

Double-tracked takes of one part are separate segments (different performances of the same
notes): useful variety for the model, but count them as one when estimating how much
*different* music there is.

## Using it

`dataprep/dataset.py` is a numpy reference loader. It draws a random crop inside a segment's
core and rasterizes the notes per string (pitch, fret, onset, offset and technique flags at a
chosen frame rate, like the "guitarroll" of Kim et al.), with or without the performed
onsets. Wrap it in a torch `Dataset` for training.
