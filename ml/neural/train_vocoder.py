# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fine-tune the vocoder (mel → DI waveform) on the band's recordings, as a GAN.

Starts from a BigVGAN-v2 checkpoint (generator only; the discriminators start fresh and are
trained alone for the first --d-warmup steps, so that the generator isn't pushed around by a
judge that knows nothing yet). Losses as in BigVGAN-v2: multi-scale log-mel L1 ×15, LSGAN,
feature matching ×2. Validation: copy synthesis of fixed held-out crops (multi-scale mel
distance), the pretrained model's score is printed first as the bar to beat.

    python3 train_vocoder.py --init MODELS/bigvgan_v2_44khz_128band_512x --out MODELS/vocoder-ft
"""

import argparse
import json
import math
import shutil
import time
from pathlib import Path

import numpy as np
import torch

import vocoder
from data import INSTRUMENTS, load_segments
from gan import Discriminators, MultiScaleMel, d_loss, fm_loss, g_loss

WEIGHTS = {"electric": 0.5, "bass": 0.25, "acoustic": 0.25}


class Crops:
    def __init__(self, split, seg_len, rng):
        self.seg_len, self.rng = seg_len, rng
        self.sets = {i: [s["audio"] for s in load_segments(i, split)] for i in INSTRUMENTS}
        self.lengths = {i: np.array([len(a) for a in v], float) for i, v in self.sets.items()}

    def crop(self, inst):
        lens = self.lengths[inst]
        for _ in range(20):
            k = self.rng.choice(len(lens), p=lens / lens.sum())
            a = self.sets[inst][k]
            if len(a) <= self.seg_len:
                continue
            o = self.rng.integers(0, len(a) - self.seg_len)
            x = a[o:o + self.seg_len]
            if np.sqrt(np.mean(x ** 2)) > 10 ** (-70 / 20):
                return x
        return x

    def batch(self, n):
        insts = self.rng.choice(INSTRUMENTS, size=n, p=[WEIGHTS[i] for i in INSTRUMENTS])
        x = np.stack([self.crop(i) for i in insts])
        gain = 10 ** (self.rng.uniform(-3, 3, size=(n, 1)) / 20)  # small level augmentation
        return torch.from_numpy((x * gain).astype(np.float32))


def val_set(seconds=3.0, per_inst=12, seed=7):
    rng = np.random.default_rng(seed)
    out = []
    for inst in INSTRUMENTS:
        segs = load_segments(inst, "val")
        for k in rng.choice(len(segs), size=min(per_inst, len(segs)), replace=False):
            a = segs[k]["audio"]
            n = int(seconds * 44100) // 512 * 512
            c0 = int(segs[k]["meta"]["core"][0] * 44100)
            out.append((inst, a[c0:c0 + n] if c0 + n <= len(a) else a[-n:]))
    return out


@torch.no_grad()
def evaluate(gen, mel, msmel, vals, dev):
    gen.eval()
    res = {i: [] for i in INSTRUMENTS}
    for inst, a in vals:
        x = torch.from_numpy(a).to(dev)[None]
        y = gen(mel(x))[:, 0, : x.shape[1]]
        res[inst].append(msmel(y, x[:, : y.shape[1]]).item())
    gen.train()
    return {i: float(np.mean(v)) for i, v in res.items()}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--init", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--steps", type=int, default=40000)
    ap.add_argument("--batch", type=int, default=4)
    ap.add_argument("--seg", type=int, default=16384)
    ap.add_argument("--lr-g", type=float, default=2e-5)
    ap.add_argument("--lr-d", type=float, default=1e-4)
    ap.add_argument("--d-warmup", type=int, default=2000)
    ap.add_argument("--every", type=int, default=1000)
    ap.add_argument("--bench", action="store_true", help="time 20 steps and exit")
    ap.add_argument("--freeze", type=int, default=0,
                    help="keep the input conv and the first N upsampling stages fixed (stage 0 "
                         "holds 93 M of the 122 M parameters; the later stages make the detail)")
    args = ap.parse_args()
    dev = "cuda"
    torch.backends.cudnn.benchmark = True
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    shutil.copy(Path(args.init) / "config.json", out / "config.json")

    gen = vocoder.load(args.init, dev).add_weight_norm().train()
    if args.freeze:
        frozen = [gen.conv_pre] + [gen.ups[i] for i in range(args.freeze)] + [
            gen.resblocks[i * gen.num_kernels + j] for i in range(args.freeze)
            for j in range(gen.num_kernels)]
        for mod in frozen:
            for p in mod.parameters():
                p.requires_grad_(False)
        print(f"training {sum(p.numel() for p in gen.parameters() if p.requires_grad) / 1e6:.1f} M "
              "generator parameters", flush=True)
    disc = Discriminators().to(dev)
    mel = vocoder.Mel(gen.h).to(dev)
    msmel = MultiScaleMel().to(dev)
    opt_g = torch.optim.AdamW([p for p in gen.parameters() if p.requires_grad], args.lr_g,
                              betas=(0.8, 0.99))
    opt_d = torch.optim.AdamW(disc.parameters(), args.lr_d, betas=(0.8, 0.99))
    step = 0
    state = out / "state.pt"
    if state.exists():
        st = torch.load(state, map_location=dev, weights_only=True)
        gen.load_state_dict(st["gen"]); disc.load_state_dict(st["disc"])
        opt_g.load_state_dict(st["opt_g"]); opt_d.load_state_dict(st["opt_d"])
        step = st["step"]
        print(f"resumed at step {step}", flush=True)

    rng = np.random.default_rng(step + 1)
    crops = Crops("train", args.seg, rng)
    vals = val_set()
    log = open(out / "log.jsonl", "a")
    if step == 0 and not args.bench:
        base = evaluate(gen, mel, msmel, vals, dev)
        print("pretrained val", base, flush=True)
        log.write(json.dumps({"step": 0, "val": base}) + "\n"); log.flush()
        best = sum(base.values())
    else:
        best = st.get("best", math.inf) if state.exists() else math.inf

    t0, acc = time.time(), {}
    while step < args.steps:
        y = crops.batch(args.batch).to(dev)[:, None]
        with torch.no_grad():
            m = mel(y[:, 0])
        warm = step < args.d_warmup
        if warm:
            with torch.no_grad():
                y_hat = gen(m)
        else:
            y_hat = gen(m)
        y_hat = y_hat[..., : y.shape[-1]]

        opt_d.zero_grad(set_to_none=True)
        r, _ = disc(y)
        f, _ = disc(y_hat.detach())
        ld = d_loss(r, f)
        ld.backward()
        torch.nn.utils.clip_grad_norm_(disc.parameters(), 500)
        opt_d.step()
        acc["d"] = acc.get("d", 0) + ld.item()

        if not warm:
            opt_g.zero_grad(set_to_none=True)
            lm = msmel(y_hat[:, 0], y[:, 0])
            f, ff = disc(y_hat)
            with torch.no_grad():
                _, fr = disc(y)
            la, lf = g_loss(f), fm_loss(fr, ff)
            lg = 15 * lm + la + 2 * lf
            lg.backward()
            torch.nn.utils.clip_grad_norm_([p for p in gen.parameters() if p.requires_grad], 500)
            opt_g.step()
            for k, v in (("mel", lm), ("adv", la), ("fm", lf)):
                acc[k] = acc.get(k, 0) + v.item()
        step += 1
        if args.bench and step == 20:
            torch.cuda.synchronize()
            print(f"{(time.time() - t0) / 20:.3f} s/step, max mem "
                  f"{torch.cuda.max_memory_allocated() / 2**30:.2f} GB", flush=True)
            return
        if step % 100 == 0:
            msg = {k: round(v / 100, 4) for k, v in acc.items()}
            print(f"step {step} {msg} {(time.time() - t0) / 100:.2f}s/step", flush=True)
            acc, t0 = {}, time.time()
        if step % args.every == 0:
            v = evaluate(gen, mel, msmel, vals, dev)
            score = sum(v.values())
            log.write(json.dumps({"step": step, "val": v}) + "\n"); log.flush()
            print(f"val step {step} {v} {'(best)' if score < best else ''}", flush=True)
            if score < best and not warm:
                best = score
                torch.save(gen.plain_state_dict(), out / "generator.pt")
            torch.save({"gen": gen.state_dict(), "disc": disc.state_dict(),
                        "opt_g": opt_g.state_dict(), "opt_d": opt_d.state_dict(),
                        "step": step, "best": best}, state)
            torch.save(gen.plain_state_dict(), out / "generator_last.pt")


if __name__ == "__main__":
    main()
