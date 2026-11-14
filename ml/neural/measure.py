# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Measurements of recordings that the tab can't tell: how a take is tuned.

    python3 measure.py tuning      # → $TAKTLOFT_TRAINING/models/tuning.json (private)

Tuning: for isolated single notes held ≥ 0.35 s (no bend, vibrato, slide, harmonic or palm
mute, nothing else sounding), the peaks of partials 1–3 (bass: 2–4) against equal
temperament at A440, in cents; the median over a take's notes. Takes with fewer than 5 such
notes get their instrument's median.
"""

import json
import sys
from collections import defaultdict

import numpy as np

from data import INSTRUMENTS, ROOT, SR, load_segments
from features import sounding_pitch


def note_offsets(segments, instrument):
    """Cents per measurable note of the given segments (dicts with audio and meta)."""
    out = []
    for s in segments:
        notes, a = s["meta"]["notes"], s["audio"]
        for n in notes:
            if (n.get("chord_size", 1) != 1 or n.get("bend") or n.get("vibrato")
                    or n.get("slide_flags") or n.get("harmonic") or n.get("palm_mute")):
                continue
            on = n.get("onset_performed") or n["start"]
            if n["end"] - on < 0.35:
                continue
            if any(m is not n and m["start"] < on + 0.35 and m["end"] > on + 0.05 for m in notes):
                continue
            x = a[int((on + 0.05) * SR): int((on + 0.35) * SR)]
            if len(x) < 8000 or np.sqrt(np.mean(x ** 2)) < 1e-4:
                continue
            f0 = 440 * 2 ** ((sounding_pitch(n) - 69) / 12)
            nfft = 1 << 17
            spec = np.abs(np.fft.rfft(x * np.hanning(len(x)), nfft))
            fr = np.fft.rfftfreq(nfft, 1 / SR)
            cents = []
            for k in ((2, 3, 4) if instrument == "bass" else (1, 2, 3)):
                target = k * f0
                sel = (fr > target * 2 ** (-0.4 / 12)) & (fr < target * 2 ** (0.4 / 12))
                if sel.sum() >= 3:
                    cents.append(1200 * np.log2(fr[sel][np.argmax(spec[sel])] / target))
            if cents:
                out.append(float(np.median(cents)))
    return out


def take_tuning(segments, instrument, fallback=0.0):
    c = note_offsets(segments, instrument)
    return float(np.median(c)) if len(c) >= 5 else fallback


def tuning():
    result = {}
    for inst in INSTRUMENTS:
        by_take = defaultdict(list)
        for split in ("train", "val"):
            for s in load_segments(inst, split):
                by_take[f"{s['meta']['song']}/{s['meta']['take']}"].append(s)
        per = {k: note_offsets(v, inst) for k, v in by_take.items()}
        all_c = [c for v in per.values() for c in v]
        med = float(np.median(all_c)) if all_c else 0.0
        result[inst] = {"median": round(med, 2),
                        "takes": {k: round(float(np.median(v)) if len(v) >= 5 else med, 2)
                                  for k, v in per.items()}}
        print(f"{inst}: median {med:+.1f} cents over {len(all_c)} notes", flush=True)
    path = ROOT / "models" / "tuning.json"
    path.write_text(json.dumps(result, indent=1))
    print("wrote", path)


if __name__ == "__main__":
    {"tuning": tuning}[sys.argv[1]]()
