# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Harmonics-to-noise check of the vocoders on held-out passages.

Energy within ±2.5 % of the partials of every held note (from the tab) against the energy
elsewhere between 40 Hz and 3 kHz, in dB, median over 186 ms frames: the real recording, the
pretrained vocoder's copy synthesis, and the generated audio (performed timing, temperature
0.5) through each vocoder. Noise between partials is what made the first renders sound
raspy, the bass most.

    python3 hnr_check.py FLOW_DIR NAME=VOCODER_DIR [NAME=VOCODER_DIR ...]
"""
import sys, json, numpy as np, torch
from render import Renderer
from data import ROOT, load_segments
from features import features, frame_times, NAMES, HOP, SR
from features import tone as tone_fn
import vocoder
P, H = NAMES.index("pitch"), NAMES.index("has_pitch"); HELD = NAMES.index("held")
def hnr(audio, feats, lo=40, hi=3000):
    """energy within ±2.5 % of the partials of all held notes / energy elsewhere (40 Hz–3 kHz), dB, median over 186 ms frames"""
    n = 8192; out = []
    for c in range(0, len(audio) - n, n // 2):
        fr = (c + n // 2) // HOP
        if fr >= len(feats): break
        f = feats[fr]; held = f[:, HELD] > 0
        if not held.any(): continue
        X = np.abs(np.fft.rfft(audio[c:c + n] * np.hanning(n))) ** 2; fq = np.fft.rfftfreq(n, 1 / SR)
        band = (fq >= lo) & (fq <= hi); mask = np.zeros_like(band)
        for s in np.nonzero(held)[0]:
            f0 = 440 * 2 ** ((f[s, P] * 24 + 60 - 69) / 12)
            for k in range(1, 40):
                mask |= np.abs(fq - k * f0) <= 0.025 * k * f0
        e_in, e_out = X[band & mask].sum(), X[band & ~mask].sum()
        if e_in + e_out > 1e-9: out.append(10 * np.log10((e_in + 1e-12) / (e_out + 1e-12)))
    return np.median(out) if out else np.nan
dev = "cuda"
vocs = dict(a.split("=", 1) for a in sys.argv[2:])
rs = {k: Renderer(sys.argv[1], v) for k, v in vocs.items()}
PRE = next(iter(vocs.values()))  # the first one's copy synthesis is reported as "copy"
h = json.load(open(PRE + "/config.json")); mel = vocoder.Mel(h).to(dev)
tun = json.load(open(ROOT / "models" / "tuning.json"))
copy_voc = vocoder.load(PRE, dev)
rng = np.random.default_rng(5)
for inst in ["electric", "bass", "acoustic"]:
    segs = load_segments(inst, "val")
    by = {}
    for s in segs:
        by.setdefault(s["meta"]["take"], []).append(s)
    tones = {k: tone_fn([mel(torch.from_numpy(x["audio"]).to(dev)[None])[0].detach().cpu().numpy() for x in v]) for k, v in by.items()}
    res = {"real": [], "copy": [], **{k: [] for k in vocs}}
    for k in rng.choice(len(segs), size=8, replace=False):
        s = segs[k]; m = s["meta"]; secs = len(s["audio"]) / SR
        f_np = features(m["notes"], len(s["audio"]) // HOP, performed=True)
        res["real"].append(hnr(s["audio"], f_np))
        perf = m["performer"]; tn = tones[m["take"]]; tu = tun[inst]["takes"].get(f"{m['song']}/{m['take']}", tun[inst]["median"])
        with torch.no_grad():
            cs = copy_voc(mel(torch.from_numpy(s["audio"]).to(dev)[None]))[0, 0].cpu().numpy()
        res["copy"].append(hnr(cs, f_np))
        for name, r in rs.items():
            y = r.render(m["notes"], secs, inst, perf, tone=tn, tuning=tu, seed=1, performed=True, temperature=0.5)
            res[name].append(hnr(y, f_np))
    print(inst, {k: round(float(np.nanmean(v)), 1) for k, v in res.items()}, flush=True)
