# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Prepare a blind listening test: real DI against the learned model and the physical model.

Excerpts are 8 bars from held-out songs (the validation split, never trained on), cut from
the recorded take where all 8 bars passed verification, so the recording plays what the tab
says. Sources per excerpt:

- real: the recorded DI (acoustic: body and fret microphones mixed)
- neural: the learned model from the tab alone (written timing with a player's spread)
- taktloft: the physical model (`tonecheck render`), electric and bass only

Each is tested as DI and through an amp and cabinet chosen for the part (clean, crunch or
high gain). Before the amp every source is matched to the real DI's loudness, so all drive
the amp alike; `tonecheck abtest` then matches the outputs to −20 LUFS.

    python3 listening.py pick   OUT --spec riff:electric:rhythm --spec bass:bass ... [--seed 1]
    python3 listening.py render OUT --flow MODELS/flow-v1 --vocoder MODELS/vocoder-ft
    python3 listening.py build  OUT --chains chains.json

OUT and everything in it are private (recordings of the band).
"""

import argparse
import json
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np
import soundfile as sf

from data import ROOT, SR, index

BARS = 8
PRE = 2.0  # s rendered before the excerpt (notes ringing in), not played in the test
TAIL = 0.6  # s after the last bar
TONECHECK = Path(__file__).resolve().parents[2] / "target" / "release" / "tonecheck"
MODELS = ROOT / "models"


def runs_of(instrument):
    """Contiguous verified bar runs in validation takes: [(key, [bar dicts with times on the
    take's timeline], [segment metas])]."""
    groups = defaultdict(list)
    for r in index(instrument, "val"):
        m = json.loads((ROOT / "dataset" / r["path"]).with_suffix(".json").read_text())
        groups[(m["song"], m["take"], m["gp_track"], m["take_offset_s"])].append(m)
    out = []
    for key, segs in groups.items():
        bars = []
        for m in segs:
            for b in m["bars"]:
                bars.append(dict(b, t0=b["start"] + m["source_offset_s"],
                                 t1=b["end"] + m["source_offset_s"]))
        bars.sort(key=lambda b: b["played"])
        cur = []
        for b in bars:
            if cur and b["played"] != cur[-1]["played"] + 1:
                out.append((key, cur, segs))
                cur = []
            cur.append(b)
        if cur:
            out.append((key, cur, segs))
    return [r for r in out if len(r[1]) >= BARS]


def take_audio(song, instrument, take):
    inv = json.loads((ROOT / "staging" / "inventory.json").read_text())
    files = [e for e in inv if e["song"] == song and e["instrument"] == instrument
             and e["take"] == take]
    chans = [sf.read(ROOT / e["path"], dtype="float32", always_2d=True)[0].mean(axis=1)
             for e in files]
    n = min(len(c) for c in chans)
    return np.mean([c[:n] for c in chans], axis=0), files[0]["performer"]


def take_tone(segment_metas):
    """features.tone of the given segments' recordings."""
    import torch

    import vocoder
    from features import tone

    h = json.loads((MODELS / "bigvgan_v2_44khz_128band_512x" / "config.json").read_text())
    mel = vocoder.Mel(h)
    mels = []
    for m in segment_metas:
        a, _ = sf.read(ROOT / "dataset" / m["instrument"] / m["split"] / m["audio"],
                       dtype="float32", always_2d=True)
        with torch.no_grad():
            mels.append(mel(torch.from_numpy(a.mean(axis=1))[None])[0].numpy())
    return tone(mels)


def take_tuning(segment_metas, instrument):
    """measure.take_tuning of the given segments (instrument median when too few notes)."""
    from measure import take_tuning as tt

    segs = []
    for m in segment_metas:
        a, _ = sf.read(ROOT / "dataset" / m["instrument"] / m["split"] / m["audio"],
                       dtype="float32", always_2d=True)
        segs.append({"audio": a.mean(axis=1), "meta": m})
    path = MODELS / "tuning.json"
    fallback = json.loads(path.read_text())[instrument]["median"] if path.exists() else 0.0
    return tt(segs, instrument, fallback)


def pick(args):
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(args.seed)
    chosen = []
    for spec in args.spec:
        name, instrument, *filt = spec.split(":")
        cands = []
        for key, bars, segs in runs_of(instrument):
            song, take, track, _ = key
            text = f"{take} {track}".lower()
            if all(f.lower() in text for f in filt):
                for i in range(len(bars) - BARS + 1):
                    cands.append((key, bars[i:i + BARS], segs))
        if not cands:
            sys.exit(f"{spec}: no run of {BARS} verified bars")
        key, bars, segs = cands[rng.integers(len(cands))]
        song, take, track, offset = key
        t0, t1 = bars[0]["t0"], bars[-1]["t1"]
        r0 = t0 - PRE
        # Notes of the whole take around the excerpt (segments overlap in their context).
        seen, notes = set(), []
        for m in segs:
            for n in m["notes"]:
                s = n["start"] + m["source_offset_s"]
                k = (n["string"], round(s, 3))
                if k in seen or s > t1 + TAIL or n["end"] + m["source_offset_s"] < r0 - 3:
                    continue
                seen.add(k)
                rec = dict(n, start=s - r0, end=n["end"] + m["source_offset_s"] - r0)
                if n.get("onset_performed") is not None:
                    rec["onset_performed"] = n["onset_performed"] + m["source_offset_s"] - r0
                notes.append(rec)
        notes.sort(key=lambda n: (n["start"], n["string"]))
        audio, performer = take_audio(song, instrument, take)
        a, b = int(round(r0 * SR)), int(round((t1 + TAIL) * SR))
        real = audio[max(a, 0):b]
        if a < 0:
            real = np.concatenate([np.zeros(-a, np.float32), real])
        d = out / name
        d.mkdir(exist_ok=True)
        sf.write(d / "real-di.wav", real, SR, subtype="FLOAT")
        # Tone prompt: the take's other verified passages, never the excerpt's own bars.
        played = {b["played"] for b in bars}
        others = [m for m in segs if not played & {b["played"] for b in m["bars"]}]
        tone_vec = take_tone(others) if others else None
        tune = take_tuning(others, instrument) if others else 0.0
        score = json.loads((ROOT / "songs" / song / "score.timed.json").read_text())
        gp_index = next(t["index"] for t in score["tracks"] if t["name"] == track)
        tab_bars = [score["bars"][b["played"]]["bar"] + 1 for b in bars]
        info = {"name": name, "instrument": instrument, "song": song, "take": take,
                "performer": performer, "gp_track": track, "gp_track_index": gp_index,
                "played_bars": [b["played"] for b in bars], "tab_bars": tab_bars,
                "take_start_s": round(t0, 4), "pre_s": PRE, "length_s": round(t1 - t0 + TAIL, 4),
                "seconds": len(real) / SR,
                "palm_muted_share": round(np.mean([bool(n.get("palm_mute")) for n in notes]), 2),
                "tone": None if tone_vec is None else [float(v) for v in tone_vec],
                "tuning_cents": round(tune, 2),
                "tone_from_segments": [m["id"] for m in others],
                "notes": notes}
        (d / "excerpt.json").write_text(json.dumps(info))
        chosen.append({k: v for k, v in info.items() if k != "notes"})
        print(f"{name}: {instrument} {song} {take} ({track}) bars {tab_bars[0]}–{tab_bars[-1]}, "
              f"{t1 - t0:.1f} s, palm-muted {info['palm_muted_share']:.0%}")
    (out / "excerpts.json").write_text(json.dumps(chosen, indent=1))


def render(args):
    from render import Renderer

    out = Path(args.out)
    renderers = {}

    def renderer(instrument):
        voc = args.vocoder_for.get(instrument, args.vocoder)
        if voc not in renderers:
            renderers[voc] = Renderer(args.flow, voc)
        return renderers[voc]

    for d in sorted(p for p in out.iterdir() if (p / "excerpt.json").exists()):
        info = json.loads((d / "excerpt.json").read_text())
        if not args.skip_neural:
            render_neural(renderer(info["instrument"]), d, info, args)
        if info["instrument"] in ("electric", "bass"):
            song = ROOT / "songs" / info["song"] / "score.gp"
            bars = f"{info['tab_bars'][0]}-{info['tab_bars'][-1]}"
            cmd = [str(TONECHECK), "render", "--song", str(song),
                   "--track", str(info["gp_track_index"]), "--bars", bars,
                   "--wav", str(d / "taktloft-raw.wav"), "--di", str(d / "taktloft-di.wav")]
            if info["instrument"] == "electric" and args.pickups.get(info["name"]):
                cmd += ["--pickup", args.pickups[info["name"]]]
            subprocess.run(cmd, check=True, capture_output=True)
        print("rendered", d.name, flush=True)


def render_neural(r, d, info, args):
    t = info.get("tone")
    tune = info.get("tuning_cents", 0.0)
    y = r.render(info["notes"], info["seconds"], info["instrument"], info["performer"], tone=t,
                 tuning=tune, seed=args.seed, cfg=args.cfg, steps=args.steps,
                 temperature=args.temperature)
    sf.write(d / "neural-di.wav", y, SR, subtype="FLOAT")
    if args.performed:
        y = r.render(info["notes"], info["seconds"], info["instrument"], info["performer"],
                     tone=t, tuning=tune, seed=args.seed, cfg=args.cfg, steps=args.steps,
                 performed=True, temperature=args.temperature)
        sf.write(d / "neural-performed-di.wav", y, SR, subtype="FLOAT")


def lufs(x, sr):
    """Integrated loudness (ITU-R BS.1770, K-weighting, gated), mono."""
    from scipy.signal import lfilter, resample_poly

    if sr != 48000:
        x = resample_poly(x, 160, 147) if sr == 44100 else x
    b1, a1 = [1.53512485958697, -2.69169618940638, 1.19839281085285], [1, -1.69065929318241, 0.73248077421585]
    b2, a2 = [1.0, -2.0, 1.0], [1, -1.99004745483398, 0.99007225036621]
    y = lfilter(b2, a2, lfilter(b1, a1, x))
    n, hop = 19200, 4800
    z = np.array([np.mean(y[i:i + n] ** 2) for i in range(0, max(len(y) - n, 1), hop)])
    l = -0.691 + 10 * np.log10(z + 1e-20)
    z = z[l > -70]
    rel = -0.691 + 10 * np.log10(np.mean(z) + 1e-20) - 10
    z = z[-0.691 + 10 * np.log10(z + 1e-20) > rel]
    return -0.691 + 10 * np.log10(np.mean(z) + 1e-20)


def cabinet_only(src, ir_path, dst):
    """A cabinet (or body) impulse response alone, for the bass and the acoustic guitar
    (there are no bass or acoustic amp captures). 48 kHz, like tonecheck's amp chain."""
    from scipy.signal import fftconvolve, resample_poly

    def to48(x, sr):
        if sr == 48000:
            return x
        from math import gcd
        g = gcd(48000, sr)
        return resample_poly(x, 48000 // g, sr // g)

    x, sr = sf.read(src, dtype="float64", always_2d=True)
    h, hsr = sf.read(ir_path, dtype="float64", always_2d=True)
    y = fftconvolve(to48(x.mean(axis=1), sr), to48(h.mean(axis=1), hsr))[: int(len(x) / sr * 48000)]
    sf.write(dst, y.astype(np.float32), 48000, subtype="FLOAT")


def build(args):
    out = Path(args.out)
    chains = json.loads(Path(args.chains).read_text())
    (out / "test-di").mkdir(exist_ok=True)
    (out / "test-amp").mkdir(exist_ok=True)
    levels = {}
    for d in sorted(p for p in out.iterdir() if (p / "excerpt.json").exists()):
        info = json.loads((d / "excerpt.json").read_text())
        name = d.name
        real, _ = sf.read(d / "real-di.wav", dtype="float32")
        a, b = int(PRE * SR), int((PRE + info["length_s"]) * SR)
        ref = lufs(real[a:b], SR)
        sources = {"real": d / "real-di.wav", "neural": d / "neural-di.wav"}
        if (d / "taktloft-di.wav").exists():
            sources["taktloft"] = d / "taktloft-di.wav"
        levels[name] = {"real_lufs": round(ref, 2)}
        matched = {}
        for label, p in sources.items():
            x, sr = sf.read(p, dtype="float32")
            if label == "taktloft":  # starts at the excerpt's first bar
                seg, start = x, 0.0
            else:
                seg, start = x[a:b], PRE
            l = lufs(seg if label != "taktloft" else x[: int(info["length_s"] * sr)], sr)
            gain = 10 ** ((ref - l) / 20)
            levels[name][f"{label}_lufs_before"] = round(l, 2)
            mp = d / f"{label}-di-matched.wav"
            sf.write(mp, x * gain, sr, subtype="FLOAT")
            matched[label] = (mp, start)
        chain = chains[name]
        amped = {}
        for label, (mp, start) in matched.items():
            ap = d / f"{label}-amp.wav"
            if chain.get("amp"):
                cmd = [str(TONECHECK), "amp", "--input", str(mp), "--wav", str(ap),
                       "--amp", chain["amp"]]
                if chain.get("ir"):
                    cmd += ["--ir", chain["ir"]]
                if chain.get("trim"):
                    cmd += ["--trim", str(chain["trim"])]
                r = subprocess.run(cmd, check=True, capture_output=True, text=True)
                levels[name]["chain"] = r.stdout.splitlines()[0] if r.stdout else ""
            else:
                cabinet_only(mp, chain["ir"], ap)
                levels[name]["chain"] = f"cabinet only: {Path(chain['ir']).name}"
            amped[label] = (ap, start)
        for kind, srcs in (("di", matched), ("amp", amped)):
            cmd = [str(TONECHECK), "abtest", "--out", str(out / f"test-{kind}"), "--name", name,
                   "--start", f"{srcs['real'][1]:.4f}",
                   "--end", f"{srcs['real'][1] + info['length_s']:.4f}"]
            for label, (p, start) in srcs.items():
                cmd += ["--source", f"{label}={p}" + ("" if label == "real" else f"@{start:.4f}")]
            subprocess.run(cmd, check=True)
    (out / "levels.json").write_text(json.dumps(levels, indent=1))
    print(json.dumps(levels, indent=1))


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("pick")
    p.add_argument("out")
    p.add_argument("--spec", action="append", required=True,
                   help="name:instrument[:filter…] (filters match take or GP track names)")
    p.add_argument("--seed", type=int, default=1)
    p = sub.add_parser("render")
    p.add_argument("out")
    p.add_argument("--flow")
    p.add_argument("--vocoder")
    p.add_argument("--seed", type=int, default=0)
    p.add_argument("--cfg", type=float, default=2.0)
    p.add_argument("--steps", type=int, default=32)
    p.add_argument("--temperature", type=float, default=0.667)
    p.add_argument("--performed", action="store_true")
    p.add_argument("--pickups", type=json.loads, default={})
    p.add_argument("--skip-neural", action="store_true", help="only the physical model")
    p.add_argument("--vocoder-for", type=json.loads, default={},
                   help='per instrument, e.g. {"acoustic": "MODELS/bigvgan_v2_44khz_128band_512x"}')
    p = sub.add_parser("build")
    p.add_argument("out")
    p.add_argument("--chains", required=True)
    args = ap.parse_args()
    {"pick": pick, "render": render, "build": build}[args.cmd](args)


if __name__ == "__main__":
    main()
