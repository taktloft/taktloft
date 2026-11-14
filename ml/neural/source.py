# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""The excitation for the source-filter vocoder: the tab's pitches as audio.

From the per-string frame features (features.py: pitch with bends, slides and vibrato
applied, note held or ringing), each string's fundamental is integrated into a phase at the
audio rate and turned into two signals, summed over the strings and gated by how strongly
the note is still present: a sine at the fundamental, and a harmonic-rich wave (partials up
to 8 kHz with amplitude 1/k, stretched like a stiff string's). The vocoder adds these at every
upsampling stage (SiFi-GAN, HiFTNet), so its partials sit exactly where the tab's notes are
instead of being guessed from a coarse mel spectrogram.

`tuning` shifts all pitches by a few cents: the recordings are not exactly at A440 (the bass
of the album is 5–14 cents sharp; measure.py tuning).
"""

import math

import numpy as np
import torch
import torch.nn.functional as F

from features import HOP, NAMES, SR

INHARMONICITY = (5e-5, 2e-4, 5e-5)  # electric, bass, acoustic
PITCH, HAS, HELD, RING = (NAMES.index(k) for k in ("pitch", "has_pitch", "held", "ring"))


def excitation(feats, inst, tuning_cents=None, partials=48, fmax=8000.0, generator=None):
    """feats (B, T, S, F) frame features → (B, 2, T·HOP) source signals."""
    b, t, s, _ = feats.shape
    dev = feats.device
    p = feats[..., PITCH].float() * 24.0 + 60.0
    if tuning_cents is not None:
        p = p + tuning_cents.float()[:, None, None] / 100.0
    act = torch.maximum(feats[..., HELD].float(), feats[..., RING].float().clamp(min=0).sqrt())
    act = act * feats[..., HAS].float()
    f0 = 440.0 * torch.pow(2.0, (p - 69.0) / 12.0) * (act > 0)
    # frame centres are at k·HOP + HOP/2: interpolate to the audio rate
    def up(x):  # (B, T, S) → (B, S, T·HOP)
        x = x.permute(0, 2, 1)
        x = F.pad(x, (1, 1), mode="replicate")
        y = F.interpolate(x, scale_factor=HOP, mode="linear", align_corners=False)
        return y[..., HOP // 2: HOP // 2 + t * HOP]
    f0a, acta = up(f0), up(act)
    phase0 = torch.rand(b, s, 1, device=dev, generator=generator) * 2 * math.pi
    phase = 2 * math.pi * torch.cumsum(f0a / SR, dim=-1) + phase0
    fund = (torch.sin(phase) * acta).sum(dim=1, keepdim=True)
    bcoef = torch.tensor(INHARMONICITY, device=dev)[inst][:, None, None]
    rich = torch.zeros(b, s, t * HOP, device=dev)
    for k in range(1, partials + 1):
        stretch = math.sqrt(1.0) if k == 1 else torch.sqrt(1 + bcoef * k * k) / torch.sqrt(1 + bcoef)
        fk = f0a * k * stretch
        ok = (fk < fmax).float()
        rich = rich + ok * torch.sin(k * phase * (stretch if k > 1 else 1.0)) / k
    rich = (rich * acta).sum(dim=1, keepdim=True) * 0.5
    return torch.cat([fund, rich], dim=1)
