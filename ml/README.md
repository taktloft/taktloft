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

## Adding a song

What you need: the Guitar Pro file the parts were played from, and the recordings. A source
is a zip, a folder (searched recursively), a single file or a glob, in any format libsndfile
reads (WAV, FLAC, AIFF, …) and at any sample rate (everything is resampled to 44.1 kHz).
Recordings are best exported from the start of the session, so they all share one timeline;
loose clips that start anywhere work too (`--clips`).

```sh
cargo build --release -p gpnotes -p tonecheck
cd ml/dataprep
python3 new_song.py --id s14 --gp "Tabs/14. New/New.gp" \
    --source electric="Recording/new/Guitar 1/"@koller \
    --source electric=Recording/new/guitar2.zip@adrian \
    --source bass="Recording/new/Bass DI.flac" \
    [--studio-one Recording/new/project.zip] [--clips] [--val]
python3 run.py s14            # all stages for that song; the dataset index is rebuilt
python3 run.py --plots        # or everything, with spot-check plots
```

`new_song.py` lists the tab's tracks and picks the ones each instrument may be playing: bass
tracks for bass, acoustic tracks for acoustic, and the other guitar tracks for electric. It
shows how the files group into takes and writes the entry into `config/sources.json`. Check
the picked tracks; if one is wrong, edit `tracks` in the config. After the run,
`reports/summary.md` has a table of every take: how many of its bars it plays, how many
matched the tab, and how many made it into segments. A take that matches under half of its
bars plays something other than the tab, or the wrong tracks are listed for it.

The pipeline only reads the sources. All its output goes to `$TAKTLOFT_TRAINING` (default
`/work/data/Training`); relative source paths are relative to the config's `data_root`
(default `$TAKTLOFT_DATA`, `/work/data`). Needs Python 3.11 with numpy, scipy and soundfile
(matplotlib for `--plots`). `align.py` takes about 25 minutes for the whole album on 12 cores;
everything else takes a few minutes.

### Config (`config/sources.json`, private)

```json
{
 "version": 2,
 "data_root": "/work/data",
 "instruments": {"acoustic": {"channels": {"body": "Body", "fret": "Fret"}}},
 "take_name_strip": ["c414-"],
 "track_name_hints": {"koller": "lukas"},
 "splits": {"val": {"electric": ["s12"], "bass": ["s12", "s07"], "acoustic": ["s12"]}},
 "songs": [
  {"id": "s03",
   "gp": "Tabs/03. Der Wald/Der Wald.gp",
   "sources": {"electric": [{"path": "Recording/_EDITED/03_Der_Wald/…Koller_EDITED.zip",
                             "performer": "koller", "exclude": ["*old*"]}],
               "bass": ["Recording/_EDITED/03_Der_Wald/…Bass_EDITED.zip"]},
   "tracks": {"electric": ["Lukas Lead", "Lukas Rhythm"], "bass": ["Felix Bass"]},
   "clock": {"studio_one": "Recording/00_Studio One Albumrecording/03_….zip"},
   "shared_timeline": true,
   "bar_offset": 0}
 ]
}
```

| key | meaning |
|---|---|
| `instruments` | built in: `electric`, `bass`, `acoustic`. Add others, or change these: `description`, `channels` (files of one performance, told apart by a word in their names, become the channels of one take; the acoustic default is body and fret mics), and `render` (stage 6) |
| `take_name_strip` | text to drop from file names when making take ids (names, song titles) |
| `track_name_hints` | performer → a word in the GP track names of their parts; breaks ties when two players' tracks have the same notes |
| `splits` | held-out songs per split and instrument; everything else is train |
| `songs[].tracks` | GP tracks an instrument may be playing; left out: guessed as in `new_song.py` |
| `songs[].clock` | `"tab"` (default: the tab's own tempo map) or `{"studio_one": …}` (a project zip or `.song`: its tempo map; use it when the tab was edited after recording) |
| `songs[].shared_timeline` | `false` for loose clips: each is placed in the song on its own (by its pitches) |
| `songs[].bar_offset` | override: the recordings start this many bars before the tab's bar 1. Normally detected |

## How the alignment works

1. **Clock and start.** `gpnotes` gives every note its position in quarter notes and its time on
   the tab's tempo map. With a Studio One project as the clock, `timebase.py` converts the
   positions with the project's tempo map instead; on this album, tabs were edited after
   recording (a tempo change moved, ramps stored as steps). Where the recordings start relative
   to the tab's bar 1 (a count-in, bars before the tab) is detected. Every take's semitone
   profile is matched against its instrument's written notes at every offset from −60 to
   +120 s, and the curves of all takes are summed. The best offset is refined on onsets, then
   snapped to the beat on a project clock. On the album, this finds all nine songs' starts
   (two projects start 6 bars before the tab).
2. **Offset per take and bar.** The recorded arrangement can differ from the tab: bars added
   or left out, one player's part a bar or two away from another's. So every take is tried at
   bar shifts of −8…+8; each shift's offset is refined within ±150 ms on onset strength
   (spectral flux at the written onsets). A Viterbi path over the bars then picks one shift per
   bar: one point per verified bar, minus 4 per change of shift. The shift therefore only
   changes where the arrangement does. Loose clips (`shared_timeline: false`) are first placed
   anywhere in the song by the same pitch matching, then treated the same way.
3. **Verification per bar**, for every take:
   - *active*: the level is above the take's own noise floor.
   - *which track*: the semitone profile of the audio (FFT 16384, harmonics 1–8 weighted
     1/√h) is compared with the written notes of each candidate GP track (cosine). The profile
     must also fit better than the same notes shifted by ±1–2 semitones ("contrast"), and
     audio onsets must match written onsets (F1 ≥ 0.5, ±50 ms).
   - *transposition*: the best shift (−7…+7) is voted over all well-filled bars. Anything other
     than 0 needs a majority and must verify clearly more bars (×1.5) than the tab as written.
     Single-note lines easily confuse a note with its fifth. Takes that fit only transposed
     (another capo or tuning: the fingering is unknown) are left out.
   - *active* uses a noise gate 12 dB above the take's quietest 5 %, but never more than 30 dB
     under its peak (a clip may contain no silence at all).
4. **Segmentation** (`segment.py`) also requires that the take is audible during ≥ 60 % of
   the first 0.5 s of the written notes (a chord's tail or a lone matching onset is not
   enough), only uses bars that lie completely inside the recording, and uses every stretch
   of audio once: where two tab bars claim it (repeated riffs), the better match keeps it.

Bars that fail any check are not used. Accepted bars match note for note, in pitch and time
(spot-check plots in `reports/spot-checks/`, written notes drawn over a semitone
spectrogram; `*.clicks.flac` has the take on the left channel and a tick per written onset
on the right).

## Dataset layout

```
Training/
  config/sources.json          hand-curated source list (private)
  staging/                     the recordings as 44.1 kHz WAVs + inventory.json (can be deleted,
                               stage 1 rebuilds it; unchanged sources are not copied again)
  songs/<song>/                score.gp, score.notes.json, score.timed.json, timebase.json,
                               alignment.json
  dataset/
    electric/ bass/ acoustic/
      train.jsonl  val.jsonl   one line per segment (index)
      train/  val/             <song>__<take>__<NNN>.flac + .json
                               (+ .render.flac: synthetic companion, stage 6)
  reports/summary.md, stats.json, spot-checks/   (summary: per instrument and per take)
```

### A segment

- **Audio** (`.flac`): 44.1 kHz, 24-bit, **original level** (never normalized: the amp after
  the DI depends on input level). One channel per recorded file (and per channel of a
  multichannel file), named in `channels`: `["di"]` for electric and bass, `["body", "fret"]`
  for the album's acoustic (two mics on one performance).
- **Extent:** about 8 s of whole bars (4–12 s; segments end at section starts), plus up to
  1 s of context before and after. `core` gives the cut-out bars in seconds within the file.
  `context_before_clean` / `context_after_clean` say whether the neighbouring bars are the same
  verified part.
- **Notes** (`.json`, `notes`): every note of the matched GP track that sounds anywhere in the
  file, also those that started before it. Times are in seconds from the file start.

| field | meaning |
|---|---|
| `start`, `end` | written onset and end on the recording's clock, plus the take's offset |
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

`render.py` renders every segment of the instruments with `"render": true` (electric and
bass) with Taktloft's own waveguide engine (`tonecheck render`, DI, no amp) into `<id>.render.flac`. The file has the same length,
and the render starts at the segment's `core`. It is useful as GuitarFlow-style input
(rendered tab → real DI) or for pre-training. Limits: notes ringing in from before the core
are missing; the engine plays the tab's tempo (`render.tempo_mismatch_s` says how far that is
from the recording's clock over the core); its level is not the recording's; timing and
velocity are humanized. Acoustic segments get no render; nor do segments whose bars are not
consecutive in the tab (repeats inside the segment).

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
