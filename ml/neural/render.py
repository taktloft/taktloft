# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Notes → DI audio with the trained models: flow model (notes → mel), then the vocoder.

    from render import Renderer
    r = Renderer(flow_dir, vocoder_dir)
    audio = r.render(notes, seconds, instrument="electric", performer="player1", tone=t)

`notes` are note records as in the dataset (times in seconds from the start of the output).
`tone` is the tone profile of a reference recording of the instrument (features.tone), for
models trained with it; `tuning` its tuning in cents (measure.py), for the source-filter
vocoder. By default the written onsets are used, moved by a little random timing like a
player's (per onset, so a chord stays together; the spread is what the recordings show:
7 ms for electric, 10 ms bass, 12 ms acoustic). `performed=True` uses the notes'
onset_performed instead (copying a recorded performance's timing). The output is at the
recordings' level.
"""

import json
from pathlib import Path

import numpy as np
import torch

import vocoder
from features import HOP, INSTRUMENT_IDS, MAX_PERFORMERS, N_FEAT, SR, features
from flow import FlowModel
from source import excitation

TIMING_SD = {"electric": 0.007, "bass": 0.010, "acoustic": 0.012}


class Renderer:
    def __init__(self, flow_dir, vocoder_dir, device="cuda", ema=True):
        self.dev = device
        flow_dir = Path(flow_dir)
        cfg = json.loads((flow_dir / "config.json").read_text())
        self.performers = cfg["performers"]
        self.flow = FlowModel(N_FEAT, dim=cfg["dim"], blocks=cfg["blocks"],
                              n_perf=MAX_PERFORMERS, prior=cfg.get("prior", False),
                              tone_dim=cfg.get("tone_dim", 0)).to(device).eval()
        sd = torch.load(flow_dir / ("ema.pt" if ema else "state.pt"), map_location=device,
                        weights_only=True)
        self.flow.load_state_dict(sd if ema else sd["model"])
        st = np.load(flow_dir / "mel_stats.npz")
        self.mean = torch.from_numpy(st["mean"]).to(device)[None, :, None]
        self.std = torch.from_numpy(st["std"]).to(device)[None, :, None]
        vocoder_dir = Path(vocoder_dir)
        gen = vocoder_dir / "generator.pt"
        self.source = gen.exists() and any(
            k.startswith("source.") for k in torch.load(gen, map_location="cpu", weights_only=True))
        self.voc = (vocoder.load_source(vocoder_dir, device) if self.source
                    else vocoder.load(vocoder_dir, device))

    def timing(self, notes, instrument, rng):
        sd = TIMING_SD.get(instrument, 0.008)
        by_onset = {}
        shift = {}
        for n in notes:
            key = round(n["start"], 3)
            if key not in by_onset:
                by_onset[key] = float(np.clip(rng.normal(0, sd), -2 * sd, 2 * sd))
            shift[id(n)] = by_onset[key]
        return shift

    def features(self, notes, seconds, instrument, seed=0, performed=False, humanize=True):
        rng = np.random.default_rng(seed)
        n_frames = int(seconds * SR) // HOP
        shift = None if performed or not humanize else self.timing(notes, instrument, rng)
        f = features(notes, n_frames, performed=performed, shift=shift)
        return torch.from_numpy(f)[None].to(self.dev)

    @torch.no_grad()
    def mel(self, feats, instrument, performer, tone=None, seed=0, steps=32, cfg=2.0,
            temperature=0.667):
        g = torch.Generator(device=self.dev).manual_seed(seed)
        x = self.flow.sample(feats, torch.tensor([INSTRUMENT_IDS[instrument]], device=self.dev),
                             torch.tensor([self.performers.index(performer)], device=self.dev),
                             None if tone is None else torch.tensor(tone, device=self.dev)[None],
                             steps=steps, cfg=cfg, temperature=temperature, generator=g)
        return x * self.std + self.mean

    @torch.no_grad()
    def vocode(self, mel, src=None):
        # in pieces of ~12 s with 1 s overlap, crossfaded, to bound GPU memory
        n = mel.shape[-1]
        piece, ov = 1024, 86
        out = np.zeros(n * HOP, np.float32)
        weight = np.zeros(n * HOP, np.float32)
        start = 0
        while start < n:
            a, b = max(start - ov, 0), min(start + piece, n)
            mm = vocoder.smooth_low(mel[..., a:b], self.voc.h.get("smooth_low", 0))
            y = (self.voc(mm, src[..., a * HOP:b * HOP]) if src is not None
                 else self.voc(mm))[0, 0].cpu().numpy()
            w = np.ones(len(y), np.float32)
            fade = ov * HOP
            if a > 0:
                w[:fade] = np.linspace(0, 1, fade)
            if b < n:
                w[-fade:] = np.linspace(1, 0, fade)
            out[a * HOP:a * HOP + len(y)] += y * w
            weight[a * HOP:a * HOP + len(y)] += w
            start = b
        return out / np.maximum(weight, 1e-6)

    def render(self, notes, seconds, instrument, performer, tone=None, tuning=0.0, seed=0,
               performed=False, humanize=True, steps=32, cfg=2.0, temperature=0.667):
        f = self.features(notes, seconds, instrument, seed, performed, humanize)
        m = self.mel(f, instrument, performer, tone, seed, steps, cfg, temperature)
        src = None
        if self.source:
            g = torch.Generator(device=self.dev).manual_seed(seed)
            with torch.no_grad():
                src = excitation(f, torch.tensor([INSTRUMENT_IDS[instrument]], device=self.dev),
                                 torch.tensor([float(tuning)], device=self.dev), generator=g)
        return self.vocode(m, src)
