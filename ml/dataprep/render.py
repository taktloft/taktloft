# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 6 (optional): synthetic companions from Taktloft's own waveguide guitar engine.

For every electric and bass segment, the segment's bars of its GP track are rendered as a DI
with `tonecheck render` (48 kHz, resampled to 44.1 kHz). The render is placed so that its
first bar starts where the segment's core starts, and written next to the segment as
`<id>.render.flac` (same length as the recording). The segment's JSON gets a "render" entry.

Uses (knowledge/neural-guitar-synthesis.md): GuitarFlow-style rendered input → real DI, or
pre-training on rendered pairs before fine-tuning on the real ones. Limits: the render
starts silent (notes ringing in from before the core are missing), it follows the tab's own
tempo (marked `tempo_mismatch_s` where that differs from the recording's clock), and the
acoustic guitar is skipped (the engine models electric strings and pickups).
"""

import json
import subprocess
import sys
import tempfile
from multiprocessing import Pool
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy.signal import resample_poly

from common import OUT, REPO, SR, config, load_json, log, save_json

EXE = REPO / "target" / "release" / "tonecheck"


def render_one(args):
    seg_json, gp, track_index, score_bars = args
    m = load_json(seg_json)
    first, last = m["bars"][0], m["bars"][-1]
    written = [b["bar"] for b in m["bars"]]
    if written != list(range(written[0], written[0] + len(written))):
        # Repeats or jumps inside the segment: the engine renders written bars in order.
        return m["id"], "skipped: bars not contiguous in the tab"
    gp_len = sum(score_bars[b["played"]]["score_end_s"] - score_bars[b["played"]]["score_start_s"]
                 for b in m["bars"])
    rec_len = m["core"][1] - m["core"][0]
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "r.wav"
        r = subprocess.run([str(EXE), "render", "--song", str(gp), "--track", str(track_index),
                            "--bars", f"{first['bar'] + 1}-{last['bar'] + 1}", "--wav", str(out)],
                           capture_output=True, text=True)
        if r.returncode != 0:
            return m["id"], f"failed: {r.stderr.strip()[:200]}"
        x, sr = sf.read(out, dtype="float32", always_2d=True)
    x = resample_poly(x[:, 0], SR, sr).astype(np.float32)
    n = int(round(m["duration"] * SR))
    y = np.zeros(n, np.float32)
    a = int(round(m["core"][0] * SR))
    k = min(len(x), n - a)
    y[a:a + k] = x[:k]
    path = seg_json.with_suffix(".render.flac")
    sf.write(path, y, SR, subtype="PCM_24")
    m["render"] = {"audio": path.name, "engine": "taktloft waveguide (tonecheck render)",
                   "starts_at": m["core"][0], "tempo_mismatch_s": round(gp_len - rec_len, 4),
                   "humanized": True}
    save_json(seg_json, m, indent=None)
    return m["id"], "ok"


def main():
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "tonecheck"], cwd=REPO,
                   check=True)
    only = sys.argv[1:]
    cfg = config()
    jobs = []
    scores = {}
    for instrument in [i for i, v in cfg["instruments"].items() if v.get("render")]:
        root = OUT / "dataset" / instrument
        if not root.exists():
            continue
        for jl in sorted(root.glob("*.jsonl")):
            for line in open(jl, encoding="utf-8"):
                e = json.loads(line)
                if only and e["song"] not in only:
                    continue
                song_dir = OUT / "songs" / e["song"]
                if e["song"] not in scores:
                    scores[e["song"]] = load_json(song_dir / "score.timed.json")
                score = scores[e["song"]]
                index = next(t["index"] for t in score["tracks"] if t["name"] == e["gp_track"])
                jobs.append((root / Path(e["path"]).with_suffix(".json").relative_to(instrument),
                             song_dir / "score.gp", index, score["bars"]))
    with Pool(8) as pool:
        results = pool.map(render_one, jobs, chunksize=4)
    bad = [r for r in results if r[1] != "ok"]
    log(f"rendered {len(results) - len(bad)} of {len(results)}")
    for r in bad[:20]:
        log(*r)
    # Renders of segments that no longer exist (or were skipped this time) are removed.
    for instrument in cfg["instruments"]:
        for p in (OUT / "dataset" / instrument).glob("*/*.render.flac"):
            if not p.with_name(p.name.replace(".render.flac", ".json")).exists():
                p.unlink()


if __name__ == "__main__":
    main()
