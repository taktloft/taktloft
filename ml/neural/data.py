# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Loading the prepared dataset (ml/README.md) into memory.

Every segment's audio is held as mono float32 at its original level (the acoustic guitar's
body and fret microphones are averaged, as a mix would). The whole album is about 5.4 h,
3.4 GB, which fits in RAM; reading FLAC per crop would be slower than training.
"""

import json
import os
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import soundfile as sf

ROOT = Path(os.environ.get("TAKTLOFT_TRAINING", "/work/data/Training"))
INSTRUMENTS = ["electric", "bass", "acoustic"]
SR = 44100


def index(instrument, split, root=ROOT):
    with open(root / "dataset" / instrument / f"{split}.jsonl", encoding="utf-8") as f:
        return [json.loads(line) for line in f]


def _load(args):
    root, row = args
    p = root / "dataset" / row["path"]
    audio, sr = sf.read(p, dtype="float32", always_2d=True)
    assert sr == SR, (p, sr)
    with open(p.with_suffix(".json"), encoding="utf-8") as f:
        meta = json.load(f)
    return {"audio": audio.mean(axis=1), "meta": meta, "row": row}


def load_segments(instrument, split, root=ROOT, limit=None):
    rows = index(instrument, split, root)[:limit]
    with ThreadPoolExecutor(8) as ex:
        return list(ex.map(_load, [(root, r) for r in rows]))
