# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Objective checks of the flow model on the held-out songs (no ears needed).

For fixed 6 s crops of validation segments, generate mels from the notes and compare with the
real recording's mel: level (mean dB difference), spectral balance in three bands
(< 300 Hz, 0.3–3 kHz, > 3 kHz), and how well the frame energy follows the real one over time
(correlation of the per-frame level: notes in the right place, attacks and decays). A
generative model shouldn't copy the one real performance, so the plain L1 is only a guide.

    python3 evaluate.py MODELS/flow-v1 [--cfg 1 2 3] [--steps 32] [--written]
"""

import argparse
import json
from pathlib import Path

import librosa
import numpy as np
import torch

import vocoder
from data import INSTRUMENTS, load_segments
from features import HOP, INSTRUMENT_IDS, MAX_PERFORMERS, N_FEAT, SR, features, tone
from flow import FlowModel

N = 517  # frames, 6 s


def crops(performers, per_inst=16, seed=3):
    rng = np.random.default_rng(seed)
    h = json.loads((Path("/work/data/Training/models/bigvgan_v2_44khz_128band_512x") / "config.json").read_text())
    mel = vocoder.Mel(h).cuda()
    out = []
    for inst in INSTRUMENTS:
        segs = [s for s in load_segments(inst, "val") if len(s["audio"]) // HOP >= N]
        with torch.no_grad():
            mels = [mel(torch.from_numpy(s["audio"]).cuda()[None])[0].cpu().numpy() for s in segs]
        by_take = {}
        for s, m in zip(segs, mels):
            by_take.setdefault(s["meta"]["take"], []).append(m)
        tones = {k: tone(v) for k, v in by_take.items()}
        for k in rng.choice(len(segs), size=min(per_inst, len(segs)), replace=False):
            s = segs[k]
            n_all = len(s["audio"]) // HOP
            o = int(rng.integers(0, n_all - N + 1))
            with torch.no_grad():
                m = mel(torch.from_numpy(s["audio"]).cuda()[None])[0, :, o:o + N].cpu().numpy()
            out.append({"inst": inst, "mel": m, "notes": s["meta"]["notes"], "offset": o,
                        "tone": tones[s["meta"]["take"]],
                        "n_all": n_all, "perf": performers.index(s["meta"]["performer"])})
    return out


def band_db(m, lo, hi, freqs):
    sel = (freqs >= lo) & (freqs < hi)
    return 20 * np.log10(np.exp(m[sel]).mean() + 1e-9)


def frame_db(m):
    return 20 * np.log10(np.exp(m).sum(axis=0) + 1e-9)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("model")
    ap.add_argument("--cfg", type=float, nargs="+", default=[2.0])
    ap.add_argument("--steps", type=int, default=32)
    ap.add_argument("--temperature", type=float, nargs="+", default=[1.0])
    ap.add_argument("--written", action="store_true", help="written onsets instead of performed")
    args = ap.parse_args()
    d = Path(args.model)
    cfg = json.loads((d / "config.json").read_text())
    model = FlowModel(N_FEAT, dim=cfg["dim"], blocks=cfg["blocks"], n_perf=MAX_PERFORMERS,
                      prior=cfg.get("prior", False), tone_dim=cfg.get("tone_dim", 0)).cuda().eval()
    model.load_state_dict(torch.load(d / "ema.pt", map_location="cuda", weights_only=True))
    st = np.load(d / "mel_stats.npz")
    mean = torch.from_numpy(st["mean"]).cuda()[None, :, None]
    std = torch.from_numpy(st["std"]).cuda()[None, :, None]
    freqs = librosa.mel_frequencies(n_mels=128, fmin=0, fmax=SR / 2)
    items = crops(cfg["performers"])
    for c, temp in [(c, t) for c in args.cfg for t in args.temperature]:
        res = {i: {"level": [], "low": [], "mid": [], "high": [], "corr": [], "l1": []}
               for i in INSTRUMENTS}
        g = torch.Generator(device="cuda").manual_seed(0)
        for it in items:
            f = features(it["notes"], it["n_all"], performed=not args.written)[it["offset"]:it["offset"] + N]
            x = model.sample(torch.from_numpy(f)[None].cuda(),
                             torch.tensor([INSTRUMENT_IDS[it["inst"]]]).cuda(),
                             torch.tensor([it["perf"]]).cuda(),
                             torch.from_numpy(it["tone"])[None].cuda() if cfg.get("tone_dim") else None,
                             steps=args.steps, cfg=c, temperature=temp, generator=g)
            fake = (x * std + mean)[0].cpu().numpy()
            real = it["mel"]
            r = res[it["inst"]]
            fr, rr = frame_db(fake), frame_db(real)
            r["level"].append(fr.mean() - rr.mean())
            for name, lo, hi in (("low", 0, 300), ("mid", 300, 3000), ("high", 3000, 22050)):
                r[name].append(band_db(fake, lo, hi, freqs) - band_db(real, lo, hi, freqs))
            loud = rr > rr.max() - 60
            r["corr"].append(np.corrcoef(fr[loud], rr[loud])[0, 1] if loud.sum() > 10 else np.nan)
            r["l1"].append(np.abs(np.maximum(fake, -11.5) - np.maximum(real, -11.5)).mean())
        print(f"cfg {c} T {temp}: " + "; ".join(
            f"{i}: level {np.mean(v['level']):+.1f} dB, bands {np.mean(v['low']):+.1f}/"
            f"{np.mean(v['mid']):+.1f}/{np.mean(v['high']):+.1f} dB, envelope r "
            f"{np.nanmean(v['corr']):.2f}, L1 {np.mean(v['l1']):.2f}" for i, v in res.items()),
            flush=True)


if __name__ == "__main__":
    main()
