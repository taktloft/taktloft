# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Shared helpers for the data preparation stages (see ../README.md)."""

import json
import os
import re
import sys
from pathlib import Path

import numpy as np

DATA = Path(os.environ.get("TAKTLOFT_DATA", "/work/data"))
OUT = Path(os.environ.get("TAKTLOFT_TRAINING", DATA / "Training"))
REPO = Path(__file__).resolve().parents[2]
SR = 44100

INSTRUMENTS = {
    "electric": "electric guitar, DI (pickup straight into the interface)",
    "bass": "electric bass, DI",
    "acoustic": "steel-string (western) acoustic guitar, two C414 mics (body, fret)",
}


def load_json(p):
    with open(p, encoding="utf-8") as f:
        return json.load(f)


def _plain(o):
    """numpy scalars and arrays as plain JSON values."""
    if isinstance(o, np.generic):
        return o.item()
    if isinstance(o, np.ndarray):
        return o.tolist()
    raise TypeError(type(o))


def save_json(p, obj, indent=1):
    p = Path(p)
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(p.suffix + ".tmp")
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(obj, f, ensure_ascii=False, indent=indent, default=_plain)
        f.write("\n")
    tmp.replace(p)


def config():
    return load_json(OUT / "config" / "sources.json")


def slug(text):
    """A file-name-safe lower-case slug."""
    text = text.replace("#U00e4", "ae").replace("#U00fc", "ue").replace("#U00f6", "oe")
    text = text.replace("ä", "ae").replace("ü", "ue").replace("ö", "oe").replace("ß", "ss")
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


def log(*args):
    print(*args, file=sys.stderr, flush=True)


def frames(x, size, hop):
    """Strided view of x as overlapping frames (no copy)."""
    n = 1 + max(0, (len(x) - size) // hop)
    return np.lib.stride_tricks.as_strided(
        x, shape=(n, size), strides=(x.strides[0] * hop, x.strides[0]), writeable=False
    )
