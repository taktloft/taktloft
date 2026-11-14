# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Notes → log-mel spectrogram by conditional flow matching (the "acoustic model").

As in Matcha-TTS / F5-TTS: a network learns the velocity field that carries Gaussian noise to
the (normalised) mel spectrogram of the real recording, given the notes; sampling integrates
it from noise in a few dozen Euler steps. Unlike a regression model (or a GAN generator alone),
it samples one plausible performance (pick strength, attack, the exact decay) instead of
averaging them. Optimal-transport path (Lipman et al. 2023), σ_min 1e-4; classifier-free
guidance by dropping the notes in 15 % of training examples.

Note encoder: each string slot's features (features.py) go through a shared linear layer
plus a slot embedding, the slots are concatenated and mixed, then ConvNeXt blocks give the
model context along time. The estimator is a stack of dilated ConvNeXt blocks (receptive
field ≈ 3 s) modulated by the flow time, the instrument and the player (adaptive LayerNorm),
with the note encoding added in every block.
"""

import math

import torch
import torch.nn as nn
import torch.nn.functional as F


class ChanLN(nn.Module):
    def __init__(self, dim, affine=True):
        super().__init__()
        self.ln = nn.LayerNorm(dim, elementwise_affine=affine)

    def forward(self, x):  # B, C, T
        return self.ln(x.transpose(1, 2)).transpose(1, 2)


class ConvNeXt(nn.Module):
    def __init__(self, dim, dilation=1, cond_dim=None, mult=3):
        super().__init__()
        self.dw = nn.Conv1d(dim, dim, 7, padding=3 * dilation, dilation=dilation, groups=dim)
        self.norm = ChanLN(dim, affine=cond_dim is None)
        self.pw1 = nn.Conv1d(dim, mult * dim, 1)
        self.pw2 = nn.Conv1d(mult * dim, dim, 1)
        self.gamma = nn.Parameter(torch.full((dim, 1), 1e-2))
        self.ada = nn.Linear(cond_dim, 2 * dim) if cond_dim else None
        if self.ada is not None:
            nn.init.zeros_(self.ada.weight)
            nn.init.zeros_(self.ada.bias)

    def forward(self, x, c=None):
        h = self.norm(self.dw(x))
        if self.ada is not None:
            scale, shift = self.ada(c)[..., None].chunk(2, dim=1)
            h = h * (1 + scale) + shift
        return x + self.gamma * self.pw2(F.gelu(self.pw1(h)))


class NoteEncoder(nn.Module):
    def __init__(self, n_feat, slots=8, d_str=64, dim=256, blocks=4):
        super().__init__()
        self.string_in = nn.Linear(n_feat, d_str)
        self.slot = nn.Parameter(torch.randn(slots, d_str) * 0.1)
        self.string_mid = nn.Linear(d_str, d_str)
        self.mix = nn.Linear(slots * d_str, dim)
        self.blocks = nn.ModuleList([ConvNeXt(dim, d) for d in [1, 2, 4, 1][:blocks]])

    def forward(self, feats):  # B, T, S, F
        h = F.gelu(self.string_in(feats) + self.slot)
        h = F.gelu(self.string_mid(h))
        h = self.mix(h.flatten(2)).transpose(1, 2)  # B, dim, T
        for b in self.blocks:
            h = b(h)
        return h


def timestep_embedding(t, dim):
    half = dim // 2
    freqs = torch.exp(-math.log(10000) * torch.arange(half, device=t.device) / half)
    a = 1000 * t[:, None] * freqs[None]
    return torch.cat([a.sin(), a.cos()], dim=1)


class FlowModel(nn.Module):
    def __init__(self, n_feat, n_mels=128, dim=384, enc_dim=256, n_inst=3, n_perf=4,
                 blocks=12):
        super().__init__()
        self.n_mels = n_mels
        self.encoder = NoteEncoder(n_feat, dim=enc_dim)
        self.inst = nn.Embedding(n_inst, dim)
        self.perf = nn.Embedding(n_perf, dim)
        self.t_mlp = nn.Sequential(nn.Linear(256, dim), nn.GELU(), nn.Linear(dim, dim))
        self.inp = nn.Conv1d(n_mels + enc_dim, dim, 7, padding=3)
        self.cond_in = nn.ModuleList([nn.Conv1d(enc_dim, dim, 1) for _ in range(blocks)])
        dil = [1, 2, 4, 8] * (blocks // 4)
        self.blocks = nn.ModuleList([ConvNeXt(dim, d, cond_dim=dim) for d in dil])
        self.out_norm = ChanLN(dim)
        self.out = nn.Conv1d(dim, n_mels, 1)
        nn.init.zeros_(self.out.weight)
        nn.init.zeros_(self.out.bias)

    def encode(self, feats):
        return self.encoder(feats)

    def velocity(self, x, t, enc, inst, perf):
        c = self.t_mlp(timestep_embedding(t, 256)) + self.inst(inst) + self.perf(perf)
        h = self.inp(torch.cat([x, enc], dim=1))
        for blk, ci in zip(self.blocks, self.cond_in):
            h = blk(h + ci(enc), c)
        return self.out(self.out_norm(h))

    def loss(self, x1, feats, inst, perf, p_uncond=0.15, sigma_min=1e-4):
        b = x1.shape[0]
        drop = (torch.rand(b, device=x1.device) < p_uncond)[:, None, None, None]
        enc = self.encode(feats * (~drop))
        # Flow time: logit-normal (as in SD3/F5-TTS), more weight in the middle.
        t = torch.sigmoid(torch.randn(b, device=x1.device))
        x0 = torch.randn_like(x1)
        tt = t[:, None, None]
        xt = (1 - (1 - sigma_min) * tt) * x0 + tt * x1
        u = x1 - (1 - sigma_min) * x0
        return F.mse_loss(self.velocity(xt, t, enc, inst, perf), u)

    @torch.no_grad()
    def sample(self, feats, inst, perf, steps=32, cfg=2.0, temperature=1.0, generator=None):
        b, n = feats.shape[0], feats.shape[1]
        enc = self.encode(feats)
        enc0 = self.encode(torch.zeros_like(feats)) if cfg != 1.0 else None
        x = torch.randn(b, self.n_mels, n, device=feats.device, generator=generator) * temperature
        # Sway sampling (F5-TTS): more, smaller steps early on.
        ts = torch.linspace(0, 1, steps + 1, device=feats.device)
        ts = ts + (-1.0) * (torch.cos(math.pi / 2 * ts) - 1 + ts)
        for i in range(steps):
            t = ts[i].expand(b)
            v = self.velocity(x, t, enc, inst, perf)
            if enc0 is not None:
                v0 = self.velocity(x, t, enc0, inst, perf)
                v = v0 + cfg * (v - v0)
            x = x + (ts[i + 1] - ts[i]) * v
        return x
