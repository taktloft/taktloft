# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 1: collect the recordings listed in config/sources.json.

A source is a zip file, a folder (searched recursively), a single audio file, or a glob
pattern; audio is anything libsndfile reads (WAV, FLAC, AIFF, …). Each file becomes one channel
of one take. Takes are grouped by the instrument's "channels" patterns (e.g. the body and
fret mics of one acoustic performance); without them, every file is its own take.

Writes OUT/staging/<song>/<instrument>/<take>[--<channel>].wav: a byte-for-byte copy of
44.1 kHz WAVs, everything else decoded and resampled to 44.1 kHz (24-bit). Writes
OUT/staging/inventory.json. Sources are only read, never changed.
"""

import fnmatch
import glob
import hashlib
import re
import shutil
import sys
import zipfile
from math import gcd
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy.signal import resample_poly

from common import OUT, SR, config, load_json, log, resolve, save_json, slug

# Words that say nothing about the take ("Guitar DI 2" → "guitar-2").
STOP_WORDS = {"di"}
AUDIO = ("*.wav", "*.wave", "*.flac", "*.aif", "*.aiff", "*.ogg")


def is_audio(name):
    base = name.rsplit("/", 1)[-1]
    return (not base.startswith("._") and "__MACOSX" not in name
            and any(fnmatch.fnmatch(base.lower(), pat) for pat in AUDIO))


def source_files(cfg, src):
    """(label, size, opener) for every audio file of a source; opener() gives a binary file."""
    path = str(resolve(cfg, src["path"]))
    exclude = src.get("exclude", [])
    paths = sorted(glob.glob(path)) if any(c in path for c in "*?[") else [path]
    if not paths:
        raise SystemExit(f"source not found: {src['path']}")
    for p in map(Path, paths):
        if p.is_dir():
            files = sorted(f for f in p.rglob("*") if f.is_file() and is_audio(f.name))
            items = [(str(f.relative_to(p)), f) for f in files]
        elif p.suffix.lower() == ".zip":
            z = zipfile.ZipFile(p)
            for info in z.infolist():
                if info.is_dir() or not is_audio(info.filename):
                    continue
                if any(fnmatch.fnmatch(info.filename, x) for x in exclude):
                    continue
                yield (f"{p.name}:{info.filename}", f"{info.file_size}:{info.CRC}",
                       lambda z=z, info=info: z.open(info))
            continue
        elif p.is_file():
            items = [(p.name, p)]
        else:
            raise SystemExit(f"source not found: {p}")
        for label, f in items:
            if any(fnmatch.fnmatch(label, x) for x in exclude):
                continue
            st = f.stat()
            yield (f"{p.name}/{label}" if p.is_dir() else label,
                   f"{st.st_size}:{int(st.st_mtime)}", lambda f=f: open(f, "rb"))


def take_and_channel(cfg, instrument, label, performer):
    """Take id and channel name from a file name. The channel pattern (if any) is cut out of
    the name, so the files of one performance share a take id."""
    stem = label.rsplit("/", 1)[-1].rsplit(":", 1)[-1].rsplit(".", 1)[0]
    stem = stem.split(" - ")[-1]  # DAW exports: "<project> - <track>"
    channel = None
    for name, pattern in (cfg["instruments"][instrument].get("channels") or {}).items():
        m = re.search(re.escape(pattern), stem, re.IGNORECASE)
        if m:
            channel = name
            stem = stem[: m.start()] + " " + stem[m.end():]
            break
    words = slug(stem)
    for junk in cfg.get("take_name_strip", []):
        words = words.replace(junk, "")
    words = "-".join(w for w in words.split("-") if w and w not in STOP_WORDS) or "take"
    take = f"{performer}-{words}" if performer else words
    return take, channel or "di"


def stage(opener, dest):
    """Copy, then decode and resample if it isn't a 44.1 kHz WAV. Returns facts about it."""
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_suffix(".part")
    with opener() as src, open(tmp, "wb") as dst:
        shutil.copyfileobj(src, dst, 1 << 20)
    info = sf.info(tmp)
    facts = {"source_rate": info.samplerate, "source_format": info.format,
             "channels": info.channels, "resampled": False}
    if info.samplerate != SR or info.format != "WAV":
        x, sr = sf.read(tmp, dtype="float32", always_2d=True)
        if sr != SR:
            g = gcd(SR, sr)
            x = resample_poly(x, SR // g, sr // g, axis=0).astype(np.float32)
            facts["resampled"] = True
        sf.write(dest, x, SR, subtype="PCM_24", format="WAV")
        tmp.unlink()
    else:
        tmp.replace(dest)
    return facts


def main():
    only = sys.argv[1:]
    cfg = config()
    inv_path = OUT / "staging" / "inventory.json"
    previous = {e["path"]: e for e in load_json(inv_path)} if inv_path.exists() else {}
    inventory = [e for e in previous.values() if only and e["song"] not in only]
    for song in cfg["songs"]:
        if only and song["id"] not in only:
            continue
        seen = {}
        for instrument, sources in song["sources"].items():
            for src in sources:
                performer = slug(src.get("performer", ""))
                for label, key, opener in source_files(cfg, src):
                    take, channel = take_and_channel(cfg, instrument, label, performer)
                    # Two files with the same name in different sources: number them.
                    base, n = take, 2
                    while (instrument, take, channel) in seen:
                        take, n = f"{base}-{n}", n + 1
                    seen[(instrument, take, channel)] = label
                    name = take if channel == "di" else f"{take}--{channel}"
                    dest = OUT / "staging" / song["id"] / instrument / f"{name}.wav"
                    rel = str(dest.relative_to(OUT))
                    old = previous.get(rel)
                    if old and old.get("source_key") == key and dest.exists():
                        inventory.append(old)
                        continue
                    log("extract", song["id"], instrument, take, channel)
                    facts = stage(opener, dest)
                    h = hashlib.sha1()
                    with open(dest, "rb") as f:
                        for chunk in iter(lambda: f.read(1 << 22), b""):
                            h.update(chunk)
                    inventory.append({
                        "song": song["id"], "instrument": instrument, "take": take,
                        "channel": channel, "performer": performer, "path": rel,
                        "source": label, "source_key": key, **facts, "sha1": h.hexdigest(),
                    })
    save_json(inv_path, inventory)
    log(f"{len(inventory)} files")


if __name__ == "__main__":
    main()
