# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""The judges: discriminators and the adversarial losses for the vocoder.

Multi-period discriminator (HiFi-GAN: the waveform folded at periods 2, 3, 5, 7, 11) and a
multi-resolution spectrogram discriminator (UnivNet / BigVGAN v1: 2-D convs over magnitude
STFTs). We add a 4096-point resolution to the usual three so that the bass's low notes are
resolved. Least-squares GAN loss and L1 feature matching, as in HiFi-GAN and BigVGAN;
multi-scale log-mel L1 as in DAC / BigVGAN-v2 (windows 32…2048, plus 4096 here).
"""

import torch
import torch.nn as nn
import torch.nn.functional as F
from torch.nn.utils.parametrizations import weight_norm


class PeriodD(nn.Module):
    def __init__(self, period):
        super().__init__()
        self.period = period
        chans = [1, 32, 128, 512, 1024]
        self.convs = nn.ModuleList()
        for i in range(4):
            self.convs.append(weight_norm(nn.Conv2d(chans[i], chans[i + 1], (5, 1), (3, 1), (2, 0))))
        self.convs.append(weight_norm(nn.Conv2d(1024, 1024, (5, 1), 1, (2, 0))))
        self.post = weight_norm(nn.Conv2d(1024, 1, (3, 1), 1, (1, 0)))

    def forward(self, x):
        b, c, t = x.shape
        if t % self.period:
            x = F.pad(x, (0, self.period - t % self.period), mode="reflect")
            t = x.shape[-1]
        x = x.view(b, c, t // self.period, self.period)
        fmap = []
        for conv in self.convs:
            x = F.leaky_relu(conv(x), 0.1)
            fmap.append(x)
        x = self.post(x)
        fmap.append(x)
        return x.flatten(1), fmap


class ResolutionD(nn.Module):
    def __init__(self, n_fft, hop, win):
        super().__init__()
        self.n_fft, self.hop, self.win = n_fft, hop, win
        self.register_buffer("window", torch.hann_window(win), persistent=False)
        self.convs = nn.ModuleList([
            weight_norm(nn.Conv2d(1, 32, (3, 9), padding=(1, 4))),
            weight_norm(nn.Conv2d(32, 32, (3, 9), stride=(1, 2), padding=(1, 4))),
            weight_norm(nn.Conv2d(32, 32, (3, 9), stride=(1, 2), padding=(1, 4))),
            weight_norm(nn.Conv2d(32, 32, (3, 9), stride=(1, 2), padding=(1, 4))),
            weight_norm(nn.Conv2d(32, 32, (3, 3), padding=(1, 1))),
        ])
        self.post = weight_norm(nn.Conv2d(32, 1, (3, 3), padding=(1, 1)))

    def forward(self, x):
        x = x[:, 0]
        p = (self.n_fft - self.hop) // 2
        x = F.pad(x[:, None], (p, p), mode="reflect")[:, 0]
        s = torch.stft(x.float(), self.n_fft, self.hop, self.win, self.window, center=False,
                       return_complex=True)
        # log-compressed magnitude (DI levels are low; the plain magnitude would be ~1e-3)
        x = torch.log1p(s.abs() * 100.0)[:, None].transpose(2, 3)  # B, 1, T, F
        fmap = []
        for conv in self.convs:
            x = F.leaky_relu(conv(x), 0.1)
            fmap.append(x)
        x = self.post(x)
        fmap.append(x)
        return x.flatten(1), fmap


class Discriminators(nn.Module):
    def __init__(self, periods=(2, 3, 5, 7, 11),
                 resolutions=((512, 128, 512), (1024, 256, 1024), (2048, 512, 2048),
                              (4096, 1024, 4096))):
        super().__init__()
        self.ds = nn.ModuleList([PeriodD(p) for p in periods] +
                                [ResolutionD(*r) for r in resolutions])

    def forward(self, y):
        outs, fmaps = [], []
        for d in self.ds:
            o, f = d(y)
            outs.append(o)
            fmaps.append(f)
        return outs, fmaps


def d_loss(real_outs, fake_outs):
    return sum(torch.mean((1 - r) ** 2) + torch.mean(g ** 2) for r, g in zip(real_outs, fake_outs))


def g_loss(fake_outs):
    return sum(torch.mean((1 - g) ** 2) for g in fake_outs)


def fm_loss(real_fmaps, fake_fmaps):
    return sum(torch.mean(torch.abs(r.detach() - g))
               for dr, dg in zip(real_fmaps, fake_fmaps) for r, g in zip(dr, dg))


class MultiScaleMel(nn.Module):
    """L1 between log10 mel magnitudes at several window lengths (hop = window / 4)."""

    def __init__(self, sr=44100, windows=(32, 64, 128, 256, 512, 1024, 2048, 4096),
                 mels=(5, 10, 20, 40, 80, 160, 320, 480)):
        super().__init__()
        import librosa

        self.windows = windows
        for w, m in zip(windows, mels):
            fb = librosa.filters.mel(sr=sr, n_fft=w, n_mels=m, fmin=0, fmax=sr / 2)
            self.register_buffer(f"fb{w}", torch.from_numpy(fb).float(), persistent=False)
            self.register_buffer(f"win{w}", torch.hann_window(w), persistent=False)

    def spec(self, x, w):
        s = torch.stft(x.float(), w, w // 4, w, getattr(self, f"win{w}"), center=True,
                       return_complex=True).abs()
        return torch.log10(torch.clamp(getattr(self, f"fb{w}") @ s, min=1e-5))

    def forward(self, x, y):
        x, y = x.flatten(0, -2), y.flatten(0, -2)
        return sum(F.l1_loss(self.spec(x, w), self.spec(y, w)) for w in self.windows)
