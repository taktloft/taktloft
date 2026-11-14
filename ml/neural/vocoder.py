# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Mel spectrogram ↔ waveform: a vocoder compatible with NVIDIA's BigVGAN-v2 checkpoints.

Our own implementation of the BigVGAN generator (arXiv 2206.04658; the published code is MIT
licensed, https://github.com/NVIDIA/BigVGAN): transposed-conv upsampling, AMP residual blocks
with SnakeBeta activations that run at twice the rate behind Kaiser-windowed sinc filters
(anti-aliasing), no tanh at the end. It loads the published generator weights
(`bigvgan_generator.pt` + `config.json`, e.g. nvidia/bigvgan_v2_44khz_128band_512x) with
`torch.load(weights_only=True)`, so nothing but tensors is read from the file.

`mel()` computes the spectrogram exactly as the checkpoints expect it: magnitude STFT
(Hann, reflect padding of (n_fft − hop) / 2, no centring), Slaney mel filters, natural log of
the mel magnitude clamped at 1e-5.
"""

import json
import math
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F
from torch.nn.utils import parametrizations


def kaiser_sinc(cutoff, half_width, kernel_size):
    half = kernel_size // 2
    delta_f = 4 * half_width
    a = 2.285 * (half - 1) * math.pi * delta_f + 7.95
    if a > 50.0:
        beta = 0.1102 * (a - 8.7)
    elif a >= 21.0:
        beta = 0.5842 * (a - 21) ** 0.4 + 0.07886 * (a - 21.0)
    else:
        beta = 0.0
    window = torch.kaiser_window(kernel_size, beta=beta, periodic=False)
    if kernel_size % 2 == 0:
        t = torch.arange(-half, half) + 0.5
    else:
        t = torch.arange(kernel_size) - half
    f = 2 * cutoff * window * torch.sinc(2 * cutoff * t)
    return (f / f.sum()).view(1, 1, kernel_size)


class SnakeBeta(nn.Module):
    """x + 1/β · sin²(αx), α and β per channel, stored as logarithms."""

    def __init__(self, channels):
        super().__init__()
        self.alpha = nn.Parameter(torch.zeros(channels))
        self.beta = nn.Parameter(torch.zeros(channels))

    def forward(self, x):
        a = self.alpha.exp()[None, :, None]
        b = self.beta.exp()[None, :, None]
        return x + (1.0 / (b + 1e-9)) * torch.sin(x * a).pow(2)


class AntiAliased(nn.Module):
    """Upsample ×2, activation, downsample ×2 (12-tap Kaiser sinc filters)."""

    def __init__(self, act, k=12):
        super().__init__()
        self.act = act
        self.k = k
        self.register_buffer("up_filter", kaiser_sinc(0.25, 0.3, k), persistent=False)
        self.register_buffer("down_filter", kaiser_sinc(0.25, 0.3, k), persistent=False)

    def forward(self, x):
        c = x.shape[1]
        k, r = self.k, 2
        pad = k // r - 1
        pad_left = pad * r + (k - r) // 2
        pad_right = pad * r + (k - r + 1) // 2
        x = F.pad(x, (pad, pad), mode="replicate")
        x = r * F.conv_transpose1d(x, self.up_filter.expand(c, -1, -1), stride=r, groups=c)
        x = x[..., pad_left:-pad_right]
        x = self.act(x)
        x = F.pad(x, (k // 2 - 1, k // 2), mode="replicate")
        return F.conv1d(x, self.down_filter.expand(c, -1, -1), stride=r, groups=c)


class AMPBlock(nn.Module):
    def __init__(self, ch, k, dilations):
        super().__init__()
        self.convs1 = nn.ModuleList(
            [nn.Conv1d(ch, ch, k, dilation=d, padding=(k * d - d) // 2) for d in dilations])
        self.convs2 = nn.ModuleList(
            [nn.Conv1d(ch, ch, k, padding=(k - 1) // 2) for _ in dilations])
        self.activations = nn.ModuleList(
            [AntiAliased(SnakeBeta(ch)) for _ in range(2 * len(dilations))])

    def forward(self, x):
        for c1, c2, a1, a2 in zip(self.convs1, self.convs2, self.activations[::2],
                                  self.activations[1::2]):
            x = x + c2(a2(c1(a1(x))))
        return x


class BigVGAN(nn.Module):
    def __init__(self, h):
        super().__init__()
        self.h = h
        ch0 = h["upsample_initial_channel"]
        self.conv_pre = nn.Conv1d(h["num_mels"], ch0, 7, padding=3)
        self.ups = nn.ModuleList()
        self.resblocks = nn.ModuleList()
        ks, ds = h["resblock_kernel_sizes"], h["resblock_dilation_sizes"]
        self.num_kernels = len(ks)
        for i, (u, k) in enumerate(zip(h["upsample_rates"], h["upsample_kernel_sizes"])):
            cin, cout = ch0 // 2 ** i, ch0 // 2 ** (i + 1)
            self.ups.append(nn.ModuleList(
                [nn.ConvTranspose1d(cin, cout, k, u, padding=(k - u) // 2)]))
            for kk, dd in zip(ks, ds):
                self.resblocks.append(AMPBlock(cout, kk, dd))
        self.activation_post = AntiAliased(SnakeBeta(cout))
        self.conv_post = nn.Conv1d(cout, 1, 7, padding=3,
                                   bias=h.get("use_bias_at_final", True))
        self.hop = int(np.prod(h["upsample_rates"]))

    def forward(self, mel):
        x = self.conv_pre(mel)
        for i, up in enumerate(self.ups):
            x = up[0](x)
            xs = 0
            for j in range(self.num_kernels):
                xs = xs + self.resblocks[i * self.num_kernels + j](x)
            x = xs / self.num_kernels
        x = self.conv_post(self.activation_post(x))
        if self.h.get("use_tanh_at_final", True):
            return torch.tanh(x)
        return x.clamp(-1.0, 1.0)

    def add_weight_norm(self):
        """For training (the checkpoints were trained with weight norm)."""
        for m in self.modules():
            if isinstance(m, (nn.Conv1d, nn.ConvTranspose1d)):
                parametrizations.weight_norm(m)
        return self

    def plain_state_dict(self):
        """State dict without weight-norm parametrizations (weights folded)."""
        out = {}
        for k, v in self.state_dict().items():
            if k.endswith("parametrizations.weight.original0"):
                continue
            if k.endswith("parametrizations.weight.original1"):
                base = k[: -len("parametrizations.weight.original1")]
                g = self.state_dict()[base + "parametrizations.weight.original0"]
                out[base + "weight"] = fold(g, v)
            else:
                out[k] = v
        return out


def fold(g, v):
    dims = list(range(1, v.dim()))
    return g * v / v.norm(dim=dims, keepdim=True)


def load(model_dir, device="cpu"):
    """A BigVGAN from a directory with config.json and bigvgan_generator.pt (the published
    layout, weight norm folded into the weights) or generator.pt (our fine-tuned state)."""
    model_dir = Path(model_dir)
    h = json.loads((model_dir / "config.json").read_text())
    m = BigVGAN(h)
    for name in ("generator.pt", "bigvgan_generator.pt"):
        if (model_dir / name).exists():
            sd = torch.load(model_dir / name, map_location="cpu", weights_only=True)
            break
    else:
        raise FileNotFoundError(f"no generator weights in {model_dir}")
    sd = sd.get("generator", sd)
    plain = {}
    for k, v in sd.items():
        if k.endswith(".filter"):  # the fixed anti-aliasing filters, rebuilt on load
            continue
        if k.endswith("weight_g"):
            continue
        if k.endswith("weight_v"):
            plain[k[:-2]] = fold(sd[k[:-1] + "g"], v)
        else:
            plain[k] = v
    missing, unexpected = m.load_state_dict(plain, strict=False)
    if missing or unexpected:
        raise RuntimeError(f"weights don't fit: missing {missing[:5]}, unexpected {unexpected[:5]}")
    return m.to(device).eval()


class Mel(nn.Module):
    """The checkpoint's log-mel spectrogram: (B, T) audio → (B, num_mels, T // hop)."""

    def __init__(self, h):
        super().__init__()
        import librosa

        self.n_fft, self.hop, self.win = h["n_fft"], h["hop_size"], h["win_size"]
        fb = librosa.filters.mel(sr=h["sampling_rate"], n_fft=self.n_fft, n_mels=h["num_mels"],
                                 fmin=h["fmin"], fmax=h["fmax"])
        self.register_buffer("basis", torch.from_numpy(fb).float(), persistent=False)
        self.register_buffer("window", torch.hann_window(self.win), persistent=False)

    def forward(self, y):
        p = (self.n_fft - self.hop) // 2
        y = F.pad(y[:, None], (p, p), mode="reflect")[:, 0]
        s = torch.stft(y, self.n_fft, hop_length=self.hop, win_length=self.win,
                       window=self.window, center=False, normalized=False, onesided=True,
                       return_complex=True)
        mag = torch.sqrt(s.real.pow(2) + s.imag.pow(2) + 1e-9)
        return torch.log(torch.clamp(self.basis @ mag, min=1e-5))


class SourceBranch(nn.Module):
    """Excitation → features at one upsampling stage's rate: a strided conv down to that rate,
    a residual block (SiFi-GAN found feeding the source unprocessed worse), and a projection
    that starts at zero, so the pretrained vocoder is unchanged until training teaches it to
    listen to the source."""

    def __init__(self, src_ch, ch, down, width=64):
        super().__init__()
        w = min(width, ch)
        if down > 1:
            self.down = nn.Conv1d(src_ch, w, 2 * down, stride=down, padding=down // 2)
        else:
            self.down = nn.Conv1d(src_ch, w, 7, padding=3)
        self.res1 = nn.Conv1d(w, w, 7, padding=3)
        self.res2 = nn.Conv1d(w, w, 7, padding=3)
        self.proj = nn.Conv1d(w, ch, 1)
        nn.init.zeros_(self.proj.weight)
        nn.init.zeros_(self.proj.bias)

    def forward(self, s):
        h = self.down(s)
        h = h + self.res2(F.leaky_relu(self.res1(F.leaky_relu(h, 0.1)), 0.1))
        return self.proj(h)


class SourceBigVGAN(BigVGAN):
    """BigVGAN with a source-filter excitation (source.py) added after every upsampling
    stage: the partials then sit at the tab's pitches instead of being guessed from the mel."""

    def __init__(self, h, src_ch=2):
        super().__init__(h)
        ch0 = h["upsample_initial_channel"]
        rates = h["upsample_rates"]
        self.source = nn.ModuleList()
        for i in range(len(rates)):
            down = int(np.prod(rates[i + 1:])) if i + 1 < len(rates) else 1
            self.source.append(SourceBranch(src_ch, ch0 // 2 ** (i + 1), down))

    def forward(self, mel, src=None):
        x = self.conv_pre(mel)
        for i, up in enumerate(self.ups):
            x = up[0](x)
            if src is not None:
                s = self.source[i](src)
                x = x + s[..., : x.shape[-1]]
            xs = 0
            for j in range(self.num_kernels):
                xs = xs + self.resblocks[i * self.num_kernels + j](x)
            x = xs / self.num_kernels
        x = self.conv_post(self.activation_post(x))
        if self.h.get("use_tanh_at_final", True):
            return torch.tanh(x)
        return x.clamp(-1.0, 1.0)


def load_source(model_dir, device="cpu"):
    """A SourceBigVGAN: from our fine-tuned state (generator.pt with source branches) or from
    a published BigVGAN checkpoint (source branches new, contributing nothing yet)."""
    model_dir = Path(model_dir)
    h = json.loads((model_dir / "config.json").read_text())
    m = SourceBigVGAN(h)
    if (model_dir / "generator.pt").exists():
        sd = torch.load(model_dir / "generator.pt", map_location="cpu", weights_only=True)
        m.load_state_dict(sd)
    else:
        base = load(model_dir, "cpu")
        missing, unexpected = m.load_state_dict(base.state_dict(), strict=False)
        assert not unexpected and all(k.startswith("source.") for k in missing), (missing, unexpected)
    return m.to(device).eval()


def smooth_low(mel, bins=40, sigma=1.5):
    """Blur the mel along frequency below band `bins` (≈1.2 kHz at 128 bands): the vocoder
    input of the source-filter model in training and generation alike. Below that, the
    partials of low notes are barely resolved by the mel and a generated mel smears them; the
    vocoder then has to take them from the source, and real and generated mels look alike."""
    if not bins:
        return mel
    r = int(3 * sigma)
    k = torch.exp(-0.5 * (torch.arange(-r, r + 1, device=mel.device) / sigma) ** 2)
    k = (k / k.sum()).view(1, 1, -1, 1)
    low = F.conv2d(F.pad(mel[:, None, : bins + r], (0, 0, r, 0), mode="replicate"), k)[:, 0]
    return torch.cat([low[:, :bins], mel[:, bins:]], dim=1)
