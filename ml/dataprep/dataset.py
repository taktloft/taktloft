# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Reference loader for the prepared dataset (numpy only; wrap it in a torch Dataset).

    from dataset import Segments
    ds = Segments("/work/data/Training/dataset", "electric", "train")
    ex = ds.example(0, seconds=4.0, fps=100, rng=np.random.default_rng(0))
    ex["audio"]      # float32, samples × channels, original level
    ex["roll"]       # dict of per-string frame arrays, see rasterize()

Note times in the segment files are seconds from the start of the audio file; "core" is the
part that the segment was cut for, the rest is context. Crops are drawn inside the core.
"""

import json
from pathlib import Path

import numpy as np
import soundfile as sf


class Segments:
    def __init__(self, root, instrument, split):
        self.root = Path(root)
        with open(self.root / instrument / f"{split}.jsonl", encoding="utf-8") as f:
            self.index = [json.loads(line) for line in f]

    def __len__(self):
        return len(self.index)

    def meta(self, i):
        p = self.root / self.index[i]["path"]
        with open(p.with_suffix(".json"), encoding="utf-8") as f:
            return json.load(f)

    def example(self, i, seconds=4.0, fps=100, rng=None, start=None):
        """A crop of `seconds` inside the segment's core (or from `start`), with its notes
        rasterized at `fps`. Notes that started before the crop and still sound are included."""
        m = self.meta(i)
        sr = m["sample_rate"]
        c0, c1 = m["core"]
        if start is None:
            hi = max(c0, c1 - seconds)
            start = c0 if rng is None else float(rng.uniform(c0, hi))
        a = int(round(start * sr))
        b = a + int(round(seconds * sr))
        audio, _ = sf.read(self.root / self.index[i]["path"], start=a, stop=b,
                           dtype="float32", always_2d=True)
        if len(audio) < b - a:
            audio = np.pad(audio, ((0, b - a - len(audio)), (0, 0)))
        notes = [dict(n, start=n["start"] - start, end=n["end"] - start)
                 for n in m["notes"] if n["end"] > start and n["start"] < start + seconds]
        return {"audio": audio, "notes": notes, "meta": m,
                "roll": rasterize(notes, m["strings"], seconds, fps)}


TECHNIQUES = ["palm_mute", "let_ring", "dead", "ghost", "vibrato", "hammer_from_previous",
              "tapped", "harmonic", "slide", "bend"]


def rasterize(notes, strings, seconds, fps, use_performed_onsets=False):
    """Per-string frame arrays ("guitarroll"-like, string 0 = lowest):

    pitch    (strings, frames) float: sounding MIDI pitch while the note is written to sound,
             0 = silent (bends are not applied here; see note["bend"])
    fret     (strings, frames) int: fret, -1 = silent
    onset    (strings, frames) float: 1 at the onset frame
    offset   (strings, frames) float: 1 at the written end frame
    tech     (strings, frames, len(TECHNIQUES)) float: technique flags while the note sounds
    """
    n = int(round(seconds * fps))
    pitch = np.zeros((strings, n), np.float32)
    fret = np.full((strings, n), -1, np.int16)
    onset = np.zeros((strings, n), np.float32)
    offset = np.zeros((strings, n), np.float32)
    tech = np.zeros((strings, n, len(TECHNIQUES)), np.float32)
    for note in sorted(notes, key=lambda x: x["start"]):
        s = note["string"]
        t_on = note.get("onset_performed", note["start"]) if use_performed_onsets else note["start"]
        i0 = int(np.floor(t_on * fps))
        i1 = int(np.ceil(note["end"] * fps))
        lo, hi = max(i0, 0), min(i1, n)
        if hi <= lo:
            continue
        pitch[s, lo:hi] = note["pitch"]
        fret[s, lo:hi] = note["fret"]
        flags = [bool(note.get(k)) for k in TECHNIQUES[:7]] + [
            "harmonic" in note, bool(note.get("slide_flags")), "bend" in note]
        tech[s, lo:hi] = np.array(flags, np.float32)
        if 0 <= i0 < n:
            onset[s, i0] = 1.0
        if 0 <= i1 - 1 < n:
            offset[s, i1 - 1] = 1.0
    return {"pitch": pitch, "fret": fret, "onset": onset, "offset": offset, "tech": tech,
            "fps": fps}
