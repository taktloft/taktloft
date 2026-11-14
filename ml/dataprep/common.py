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

# Built-in instruments; config "instruments" can change these or add more. "channels" groups
# several files of one performance into one take (file name contains the pattern, case
# insensitive): the acoustic guitar is recorded with two mics. "render": stage 6 renders a
# synthetic companion with the waveguide engine (electric and bass strings).
DEFAULT_INSTRUMENTS = {
    "electric": {"description": "electric guitar, DI (pickup straight into the interface)",
                 "render": True},
    "bass": {"description": "electric bass, DI", "render": True},
    "acoustic": {"description": "steel-string (western) acoustic guitar, two mics (body, fret)",
                 "channels": {"body": "body", "fret": "fret"}, "render": False},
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
    """The config (config/sources.json), normalized. Format: ../README.md, "Config"."""
    return normalize(load_json(OUT / "config" / "sources.json"))


def normalize(cfg):
    """Defaults filled in, every source an object with a "path"; errors for what can't
    work."""
    cfg = json.loads(json.dumps(cfg))  # a copy
    if cfg.get("version") != 2:
        raise SystemExit("config/sources.json: expected \"version\": 2 (see ml/README.md)")
    inst = {k: dict(v) for k, v in DEFAULT_INSTRUMENTS.items()}
    for name, v in cfg.get("instruments", {}).items():
        if not name.startswith("_"):
            inst[name] = {**inst.get(name, {"render": False}), **v}
    cfg["instruments"] = inst
    ids = set()
    for song in cfg["songs"]:
        if song["id"] in ids or "__" in song["id"]:
            raise SystemExit(f"song id {song['id']!r}: must be unique and must not contain '__'")
        ids.add(song["id"])
        song["sources"] = {
            i: [x if isinstance(x, dict) else {"path": x} for x in v]
            for i, v in song.get("sources", {}).items()}
        for i in song["sources"]:
            if i not in inst:
                raise SystemExit(f"{song['id']}: unknown instrument {i!r} (add it to "
                                 "\"instruments\")")
        song.setdefault("tracks", {})
        song.setdefault("clock", "tab")
        song.setdefault("shared_timeline", True)
    return cfg


def data_root(cfg):
    return Path(cfg.get("data_root", DATA))


def resolve(cfg, path):
    """A config path: absolute, or relative to the data root."""
    p = Path(path)
    return p if p.is_absolute() else data_root(cfg) / p


def is_bass_track(t):
    return 32 <= t.get("midi_program", 0) <= 39 or "bass" in t.get("gp_type", "").lower()


def is_acoustic_track(t):
    words = (t.get("gp_type", "") + " " + t.get("name", "")).lower()
    return any(w in words for w in ("steelguitar", "nylonguitar", "acoustic", "akustik"))


def guess_tracks(tracks, instrument):
    """GP tracks an instrument may be playing, when the config doesn't list them: bass tracks
    for "bass", acoustic ones for "acoustic", every other fretted guitar track otherwise."""
    fretted = [t for t in tracks if t["kind"] == "fretted" and t["notes"]]
    if instrument == "bass":
        pick = [t for t in fretted if is_bass_track(t)]
    elif instrument == "acoustic":
        pick = [t for t in fretted if is_acoustic_track(t)]
    else:
        pick = [t for t in fretted if not is_bass_track(t) and not is_acoustic_track(t)
                and "guitar" in t.get("gp_type", "").lower()]
    return [t["name"] for t in pick]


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
