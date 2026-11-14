# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Train the notes → mel flow model (flow.py) on the prepared dataset.

One model for all three instruments (instrument and player are conditioning), so the small
bass and acoustic sets borrow from the electric one. Crops of 4 s inside the verified part of
each segment (its core, plus the context where that is the same verified part); electric
half of each batch, bass and acoustic a quarter each. The mel is the vocoder's
(vocoder.Mel), normalised per bin with the training set's mean and deviation, kept at the
recording's level. Training uses the onsets found in the audio; the written ones are used
when generating from a tab.

    python3 train_flow.py --out MODELS/flow-v1 [--steps 60000]
"""

import argparse
import json
import math
import time
from pathlib import Path

import numpy as np
import torch

import vocoder
from data import INSTRUMENTS, index, load_segments
from features import INSTRUMENT_IDS, MAX_PERFORMERS, N_FEAT, TONE_DIM, features, tone
from flow import FlowModel

WEIGHTS = {"electric": 0.5, "bass": 0.25, "acoustic": 0.25}
CROP = 344  # frames, 3.99 s


def prepare(split, mel, dev, performers):
    out = {}
    for inst in INSTRUMENTS:
        items = []
        for s in load_segments(inst, split):
            a = s["audio"]
            with torch.no_grad():
                m = mel(torch.from_numpy(a).to(dev)[None])[0].cpu().numpy()
            n = m.shape[1]
            meta = s["meta"]
            f = features(meta["notes"], n, performed=True)
            fps = 44100 / 512
            c0, c1 = meta["core"]
            lo = c0 - (1.0 if meta.get("context_before_clean") else 0.0)
            hi = c1 + (1.0 if meta.get("context_after_clean") else 0.0)
            lo, hi = max(int(lo * fps), 0), min(int(hi * fps), n)
            if hi - lo < CROP:
                pad = (CROP - (hi - lo) + 1) // 2
                lo, hi = max(lo - pad, 0), min(hi + pad, n)
            if n < CROP:
                continue  # shorter than one crop (a few segments at the end of a take)
            items.append({"mel": m.astype(np.float16), "feat": f.astype(np.float16),
                          "range": (lo, hi), "inst": INSTRUMENT_IDS[inst],
                          "perf": performers.index(meta["performer"]), "id": meta["id"],
                          "take": (meta["song"], meta["take"])})
        # Tone profile per take, from all of its segments (as a reference recording would be)
        by_take = {}
        for it in items:
            by_take.setdefault(it["take"], []).append(it["mel"])
        tones = {k: tone(v) for k, v in by_take.items()}
        for it in items:
            it["tone"] = tones[it["take"]]
        out[inst] = items
        print(f"{split} {inst}: {len(items)} segments, {len(tones)} takes", flush=True)
    return out


class Sampler:
    def __init__(self, sets, rng):
        self.sets, self.rng = sets, rng
        self.w = {i: np.array([max(it["range"][1] - it["range"][0] - CROP, 1) for it in v], float)
                  for i, v in sets.items()}

    def batch(self, n):
        insts = self.rng.choice(INSTRUMENTS, size=n, p=[WEIGHTS[i] for i in INSTRUMENTS])
        mels, feats, ii, pp, tt = [], [], [], [], []
        for inst in insts:
            w = self.w[inst]
            it = self.sets[inst][self.rng.choice(len(w), p=w / w.sum())]
            lo, hi = it["range"]
            n_fr = it["mel"].shape[1]
            o = int(self.rng.integers(lo, max(hi - CROP, lo) + 1))
            o = min(o, n_fr - CROP)
            mels.append(it["mel"][:, o:o + CROP])
            feats.append(it["feat"][o:o + CROP])
            ii.append(it["inst"]); pp.append(it["perf"]); tt.append(it["tone"])
        return (torch.from_numpy(np.stack(mels).astype(np.float32)),
                torch.from_numpy(np.stack(feats).astype(np.float32)),
                torch.tensor(ii), torch.tensor(pp), torch.from_numpy(np.stack(tt)))


def mel_stats(sets):
    acc = np.zeros(128); acc2 = np.zeros(128); n = 0
    for v in sets.values():
        for it in v:
            m = it["mel"].astype(np.float64)
            acc += m.sum(1); acc2 += (m ** 2).sum(1); n += m.shape[1]
    mean = acc / n
    return mean.astype(np.float32), np.sqrt(acc2 / n - mean ** 2).astype(np.float32)


def plot(path, real, fake, title):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    fig, ax = plt.subplots(2, 1, figsize=(14, 6), sharex=True)
    for a, m, name in ((ax[0], real, "real"), (ax[1], fake, "generated")):
        a.imshow(m, origin="lower", aspect="auto", vmin=-11.5, vmax=-1.0)
        a.set_title(f"{title}: {name}")
    plt.tight_layout()
    plt.savefig(path, dpi=60)
    plt.close(fig)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--vocoder-config", default="/work/data/Training/models/bigvgan_v2_44khz_128band_512x")
    ap.add_argument("--steps", type=int, default=60000)
    ap.add_argument("--batch", type=int, default=16)
    ap.add_argument("--lr", type=float, default=2e-4)
    ap.add_argument("--every", type=int, default=2500)
    ap.add_argument("--dim", type=int, default=384)
    ap.add_argument("--blocks", type=int, default=12)
    ap.add_argument("--amp", action="store_true", help="fp16 autocast (Turing tensor cores)")
    ap.add_argument("--no-prior", action="store_true", help="without the harmonic prior (v1)")
    ap.add_argument("--dropout", type=float, default=0.05)
    ap.add_argument("--no-tone", action="store_true", help="without the take's tone profile (v1, v2)")
    args = ap.parse_args()
    dev = "cuda"
    torch.backends.cudnn.benchmark = True
    out = Path(args.out)
    (out / "samples").mkdir(parents=True, exist_ok=True)
    h = json.loads((Path(args.vocoder_config) / "config.json").read_text())
    mel = vocoder.Mel(h).to(dev)

    # Player ids: the names stay in the (private) model folder, never in the code.
    cfg_path = out / "config.json"
    if cfg_path.exists() and "performers" in json.loads(cfg_path.read_text()):
        performers = json.loads(cfg_path.read_text())["performers"]
    else:
        performers = sorted({r["performer"] for i in INSTRUMENTS for s in ("train", "val")
                             for r in index(i, s)})
    assert len(performers) <= MAX_PERFORMERS, performers
    train = prepare("train", mel, dev, performers)
    val = prepare("val", mel, dev, performers)
    stats_path = out / "mel_stats.npz"
    if stats_path.exists():
        st = np.load(stats_path); mean, std = st["mean"], st["std"]
    else:
        mean, std = mel_stats(train)
        np.savez(stats_path, mean=mean, std=std)
    mean_t = torch.from_numpy(mean).to(dev)[None, :, None]
    std_t = torch.from_numpy(std).to(dev)[None, :, None]
    cfg = {"n_feat": N_FEAT, "dim": args.dim, "blocks": args.blocks,
           "vocoder_config": h, "crop": CROP, "performers": performers,
           "prior": not args.no_prior, "dropout": args.dropout,
           "tone_dim": 0 if args.no_tone else TONE_DIM}
    cfg_path.write_text(json.dumps(cfg))

    kw = dict(dim=args.dim, blocks=args.blocks, n_perf=MAX_PERFORMERS, prior=not args.no_prior,
              dropout=args.dropout, tone_dim=0 if args.no_tone else TONE_DIM)
    model = FlowModel(N_FEAT, **kw).to(dev)
    ema = FlowModel(N_FEAT, **kw).to(dev).eval()
    ema.load_state_dict(model.state_dict())
    for p in ema.parameters():
        p.requires_grad_(False)
    opt = torch.optim.AdamW(model.parameters(), args.lr, betas=(0.9, 0.99), weight_decay=0.01)
    print(f"model {sum(p.numel() for p in model.parameters()) / 1e6:.1f}M params", flush=True)

    scaler = torch.amp.GradScaler("cuda", enabled=args.amp)
    step = 0
    ck = out / "state.pt"
    if ck.exists():
        st = torch.load(ck, map_location=dev, weights_only=True)
        model.load_state_dict(st["model"]); ema.load_state_dict(st["ema"])
        opt.load_state_dict(st["opt"]); step = st["step"]
        print(f"resumed at {step}", flush=True)

    rng = np.random.default_rng(1234 + step)
    sampler = Sampler(train, rng)
    vrng = np.random.default_rng(99)
    vbatches = [Sampler(val, vrng).batch(16) for _ in range(6)]
    log = open(out / "log.jsonl", "a")

    def lr_at(s):
        warm = 1000
        if s < warm:
            return args.lr * s / warm
        p = (s - warm) / max(args.steps - warm, 1)
        return args.lr * (0.1 + 0.9 * 0.5 * (1 + math.cos(math.pi * min(p, 1.0))))

    @torch.no_grad()
    def val_loss(net):
        g = torch.Generator(device=dev).manual_seed(0)
        tot = 0.0
        for m, f, i, p, tn in vbatches:
            x1 = (m.to(dev) - mean_t) / std_t
            torch.manual_seed(0)
            tot += net.loss(x1, f.to(dev), i.to(dev), p.to(dev), tn.to(dev), p_uncond=0.0).item()
        return tot / len(vbatches)

    t0, acc = time.time(), 0.0
    while step < args.steps:
        m, f, i, p, tn = sampler.batch(args.batch)
        x1 = (m.to(dev, non_blocking=True) - mean_t) / std_t
        for g in opt.param_groups:
            g["lr"] = lr_at(step)
        with torch.autocast("cuda", dtype=torch.float16, enabled=args.amp):
            loss = model.loss(x1, f.to(dev), i.to(dev), p.to(dev), tn.to(dev))
        opt.zero_grad(set_to_none=True)
        scaler.scale(loss).backward()
        scaler.unscale_(opt)
        torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
        scaler.step(opt)
        scaler.update()
        with torch.no_grad():
            d = min(0.999, (1 + step) / (10 + step))
            for pe, pm in zip(ema.parameters(), model.parameters()):
                pe.mul_(d).add_(pm.detach(), alpha=1 - d)
        acc += loss.item()
        step += 1
        if step % 100 == 0:
            print(f"step {step} loss {acc / 100:.4f} lr {lr_at(step):.2e} "
                  f"{(time.time() - t0) / 100:.3f}s/step", flush=True)
            acc, t0 = 0.0, time.time()
        if step % args.every == 0 or step == args.steps:
            vl, vle = val_loss(model), val_loss(ema)
            log.write(json.dumps({"step": step, "val": vl, "val_ema": vle}) + "\n"); log.flush()
            print(f"val step {step}: {vl:.4f} (ema {vle:.4f})", flush=True)
            torch.save({"model": model.state_dict(), "ema": ema.state_dict(),
                        "opt": opt.state_dict(), "step": step}, ck)
            torch.save(ema.state_dict(), out / "ema.pt")
            # Samples of held-out songs: 8 s per instrument, written to disk as mels + plots.
            gen = torch.Generator(device=dev).manual_seed(step)
            for inst in INSTRUMENTS:
                it = val[inst][len(val[inst]) // 3]
                n = min(it["mel"].shape[1], 690)
                fe = torch.from_numpy(it["feat"][:n].astype(np.float32))[None].to(dev)
                x = ema.sample(fe, torch.tensor([it["inst"]], device=dev),
                               torch.tensor([it["perf"]], device=dev),
                               torch.from_numpy(it["tone"])[None].to(dev), generator=gen)
                fake = (x * std_t + mean_t)[0].cpu().numpy()
                np.save(out / "samples" / f"{step:06d}_{inst}.npy", fake)
                plot(out / "samples" / f"{step:06d}_{inst}.png", it["mel"][:, :n].astype(np.float32),
                     fake, f"{inst} {it['id']} step {step}")


if __name__ == "__main__":
    main()
