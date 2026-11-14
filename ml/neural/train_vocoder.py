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
from data import INSTRUMENTS, ROOT, load_segments
from features import HOP, INSTRUMENT_IDS, features
from gan import Discriminators, MultiScaleMel, d_loss, fm_loss, g_loss
from source import excitation

WEIGHTS = {"electric": 0.5, "bass": 0.25, "acoustic": 0.25}


def tuning_of(meta, tunings):
    t = tunings.get(meta["instrument"], {})
    return t.get("takes", {}).get(f"{meta['song']}/{meta['take']}", t.get("median", 0.0))


class Crops:
    """Random crops of the recordings; with `source`, also the note features of the crop
    (crops start on a mel frame, so the features line up) and the take's tuning."""

    def __init__(self, split, seg_len, rng, source=False, tunings=None):
        self.seg_len, self.rng, self.source = seg_len, rng, source
        self.sets = {i: load_segments(i, split) for i in INSTRUMENTS}
        for v in self.sets.values():
            for s in v:
                if source:
                    n = len(s["audio"]) // HOP
                    s["feat"] = features(s["meta"]["notes"], n, performed=True).astype(np.float16)
                    s["tuning"] = tuning_of(s["meta"], tunings or {})
        self.lengths = {i: np.array([len(s["audio"]) for s in v], float) for i, v in self.sets.items()}

    def crop(self, inst):
        lens = self.lengths[inst]
        nf = self.seg_len // HOP
        for _ in range(20):
            k = self.rng.choice(len(lens), p=lens / lens.sum())
            s = self.sets[inst][k]
            a = s["audio"]
            if len(a) <= self.seg_len + HOP:
                continue
            f0 = int(self.rng.integers(0, (len(a) - self.seg_len) // HOP))
            x = a[f0 * HOP:f0 * HOP + self.seg_len]
            if np.sqrt(np.mean(x ** 2)) > 10 ** (-70 / 20):
                break
        feat = s["feat"][f0:f0 + nf] if self.source else None
        return x, feat, s.get("tuning", 0.0)

    def batch(self, n):
        insts = self.rng.choice(INSTRUMENTS, size=n, p=[WEIGHTS[i] for i in INSTRUMENTS])
        crops = [self.crop(i) for i in insts]
        x = np.stack([c[0] for c in crops])
        gain = 10 ** (self.rng.uniform(-3, 3, size=(n, 1)) / 20)  # small level augmentation
        y = torch.from_numpy((x * gain).astype(np.float32))
        if not self.source:
            return y, None, None, None
        return (y, torch.from_numpy(np.stack([c[1] for c in crops]).astype(np.float32)),
                torch.tensor([INSTRUMENT_IDS[i] for i in insts]),
                torch.tensor([c[2] for c in crops], dtype=torch.float32))


def degrade(m, amount):
    """What a generated mel looks like next to a real one: frame-to-frame noise and partials
    that aren't resolved. Per example: noise of up to `amount` nats, and in half of the
    examples a smear over neighbouring mel bands."""
    b = m.shape[0]
    sigma = torch.rand(b, 1, 1, device=m.device) * amount
    m = m + sigma * torch.randn_like(m)
    k = torch.tensor([0.25, 0.5, 0.25], device=m.device).view(1, 1, 3, 1)
    smeared = torch.nn.functional.conv2d(torch.nn.functional.pad(m[:, None], (0, 0, 1, 1), mode="replicate"), k)[:, 0]
    pick = (torch.rand(b, 1, 1, device=m.device) < 0.5).float()
    return pick * smeared + (1 - pick) * m


def val_set(seconds=3.0, per_inst=12, seed=7, tunings=None):
    rng = np.random.default_rng(seed)
    out = []
    for inst in INSTRUMENTS:
        segs = load_segments(inst, "val")
        for k in rng.choice(len(segs), size=min(per_inst, len(segs)), replace=False):
            a = segs[k]["audio"]
            nf = int(seconds * 44100) // HOP
            f0 = min(int(segs[k]["meta"]["core"][0] * 44100) // HOP, len(a) // HOP - nf)
            feat = features(segs[k]["meta"]["notes"], len(a) // HOP, performed=True)[f0:f0 + nf]
            out.append((inst, a[f0 * HOP:(f0 + nf) * HOP], feat,
                        tuning_of(segs[k]["meta"], tunings or {})))
    return out


@torch.no_grad()
def evaluate(gen, mel, msmel, vals, dev, source=False, smooth=0):
    """Copy synthesis of held-out crops: multi-scale mel distance from the clean mel, and
    (key ending in _degraded) from a degraded one (noise 0.3 nats, smeared), as a stand-in for
    the generated mels the vocoder really gets."""
    gen.eval()
    res = {}
    g = torch.Generator(device=dev).manual_seed(0)
    for inst, a, feat, tune in vals:
        x = torch.from_numpy(a).to(dev)[None]
        src = None
        if source:
            src = excitation(torch.from_numpy(feat)[None].to(dev),
                             torch.tensor([INSTRUMENT_IDS[inst]], device=dev),
                             torch.tensor([tune], device=dev))
        m = mel(x)
        noisy = m + 0.3 * torch.randn(m.shape, device=dev, generator=g)
        k = torch.tensor([0.25, 0.5, 0.25], device=dev).view(1, 1, 3, 1)
        noisy = torch.nn.functional.conv2d(torch.nn.functional.pad(noisy[:, None], (0, 0, 1, 1), mode="replicate"), k)[:, 0]
        for key, mm in ((inst, vocoder.smooth_low(m, smooth)),
                        (inst + "_degraded", vocoder.smooth_low(noisy, smooth))):
            y = (gen(mm, src) if source else gen(mm))[:, 0, : x.shape[1]]
            res.setdefault(key, []).append(msmel(y, x[:, : y.shape[1]]).item())
    gen.train()
    return {i: round(float(np.mean(v)), 4) for i, v in res.items()}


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
    ap.add_argument("--amp", action="store_true", help="fp16 autocast")
    ap.add_argument("--smooth-low", type=int, default=0,
                    help="blur the input mel below this band (vocoder.smooth_low), here and when "
                         "generating; stored in the model's config.json")
    ap.add_argument("--mel-noise", type=float, default=0.0,
                    help="degrade the input mel (noise up to this many nats, partials smeared "
                         "over neighbouring bands) so the vocoder learns to take pitch from the "
                         "source: generated mels are never as sharp as real ones")
    ap.add_argument("--source", action="store_true",
                    help="source-filter vocoder: the tab's pitches as excitation (source.py)")
    ap.add_argument("--freeze", type=int, default=0,
                    help="keep the input conv and the first N upsampling stages fixed (stage 0 "
                         "holds 93 M of the 122 M parameters; the later stages make the detail)")
    args = ap.parse_args()
    dev = "cuda"
    torch.backends.cudnn.benchmark = True
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    hcfg = json.loads((Path(args.init) / "config.json").read_text())
    hcfg["smooth_low"] = args.smooth_low
    (out / "config.json").write_text(json.dumps(hcfg, indent=1))

    if args.source:
        gen = vocoder.load_source(args.init, dev)
        # the new branches train without weight norm; the pretrained convs keep theirs
        for name, mod in gen.named_modules():
            if not name.startswith("source") and isinstance(mod, (torch.nn.Conv1d, torch.nn.ConvTranspose1d)):
                torch.nn.utils.parametrizations.weight_norm(mod)
        gen.train()
    else:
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
    # The new source branches learn from scratch: ten times the pretrained layers' rate.
    src_params = [p for n, p in gen.named_parameters() if n.startswith("source.")]
    base_params = [p for n, p in gen.named_parameters()
                   if p.requires_grad and not n.startswith("source.")]
    groups = [{"params": base_params, "lr": args.lr_g}]
    if src_params:
        groups.append({"params": src_params, "lr": 10 * args.lr_g})
    opt_g = torch.optim.AdamW(groups, args.lr_g, betas=(0.8, 0.99))
    opt_d = torch.optim.AdamW(disc.parameters(), args.lr_d, betas=(0.8, 0.99))
    scaler_g = torch.amp.GradScaler("cuda", enabled=args.amp)
    scaler_d = torch.amp.GradScaler("cuda", enabled=args.amp)
    step = 0
    state = out / "state.pt"
    if state.exists():
        st = torch.load(state, map_location=dev, weights_only=True)
        gen.load_state_dict(st["gen"]); disc.load_state_dict(st["disc"])
        opt_g.load_state_dict(st["opt_g"]); opt_d.load_state_dict(st["opt_d"])
        step = st["step"]
        print(f"resumed at step {step}", flush=True)

    rng = np.random.default_rng(step + 1)
    tunings = {}
    if args.source:
        tunings = json.loads((ROOT / "models" / "tuning.json").read_text())
    crops = Crops("train", args.seg, rng, source=args.source, tunings=tunings)
    vals = val_set(tunings=tunings)
    log = open(out / "log.jsonl", "a")
    if step == 0 and not args.bench:
        base = evaluate(gen, mel, msmel, vals, dev, args.source, args.smooth_low)
        print("pretrained val", base, flush=True)
        log.write(json.dumps({"step": 0, "val": base}) + "\n"); log.flush()
        best = sum(x for k, x in base.items() if k.endswith("_degraded") == bool(args.mel_noise))
    else:
        best = st.get("best", math.inf) if state.exists() else math.inf

    t0, acc = time.time(), {}
    while step < args.steps:
        y, feat, inst, tune = crops.batch(args.batch)
        y = y.to(dev)[:, None]
        with torch.no_grad():
            m = mel(y[:, 0])
            if args.mel_noise > 0:
                m = degrade(m, args.mel_noise)
            m = vocoder.smooth_low(m, args.smooth_low)
            src = (excitation(feat.to(dev), inst.to(dev), tune.to(dev)) if args.source else None)
        warm = step < args.d_warmup
        with torch.autocast("cuda", dtype=torch.float16, enabled=args.amp):
            if warm:
                with torch.no_grad():
                    y_hat = gen(m, src) if args.source else gen(m)
            else:
                y_hat = gen(m, src) if args.source else gen(m)
        y_hat = y_hat[..., : y.shape[-1]].float()

        opt_d.zero_grad(set_to_none=True)
        with torch.autocast("cuda", dtype=torch.float16, enabled=args.amp):
            r, _ = disc(y)
            f, _ = disc(y_hat.detach())
        ld = d_loss([o.float() for o in r], [o.float() for o in f])
        scaler_d.scale(ld).backward()
        scaler_d.unscale_(opt_d)
        torch.nn.utils.clip_grad_norm_(disc.parameters(), 500)
        scaler_d.step(opt_d)
        scaler_d.update()
        acc["d"] = acc.get("d", 0) + ld.item()

        if not warm:
            opt_g.zero_grad(set_to_none=True)
            lm = msmel(y_hat[:, 0], y[:, 0])
            with torch.autocast("cuda", dtype=torch.float16, enabled=args.amp):
                f, ff = disc(y_hat)
                with torch.no_grad():
                    _, fr = disc(y)
            la = g_loss([o.float() for o in f])
            lf = fm_loss([[x.float() for x in d] for d in fr], [[x.float() for x in d] for d in ff])
            lg = 15 * lm + la + 2 * lf
            scaler_g.scale(lg).backward()
            scaler_g.unscale_(opt_g)
            torch.nn.utils.clip_grad_norm_([p for p in gen.parameters() if p.requires_grad], 500)
            scaler_g.step(opt_g)
            scaler_g.update()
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
            v = evaluate(gen, mel, msmel, vals, dev, args.source, args.smooth_low)
            score = sum(x for k, x in v.items() if k.endswith("_degraded") == bool(args.mel_noise))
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
