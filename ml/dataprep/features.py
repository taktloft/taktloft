# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Audio and score features used for alignment and checks (numpy/scipy only)."""

import numpy as np
import soundfile as sf
from scipy.signal import get_window

from common import SR, frames

HOP = 441  # 10 ms at 44.1 kHz
NFFT = 4096


def load(path, channels=None):
    x, sr = sf.read(path, dtype="float32", always_2d=True)
    assert sr == SR, (path, sr)
    return x[:, 0] if channels is None else x


def stft_mag(x, nfft=NFFT, hop=HOP, reduce=None):
    """Magnitude STFT, frames × bins; with `reduce` (bins × k), frames × k, computed in
    chunks so long songs at large FFT sizes fit in memory."""
    pad = np.pad(x, (nfft // 2, nfft // 2))
    fr = frames(pad, nfft, hop)
    win = get_window("hann", nfft).astype(np.float32)
    width = nfft // 2 + 1 if reduce is None else reduce.shape[1]
    out = np.empty((fr.shape[0], width), np.float32)
    step = max(1, (1 << 23) // nfft)
    for i in range(0, fr.shape[0], step):
        m = np.abs(np.fft.rfft(fr[i:i + step] * win, axis=1)).astype(np.float32)
        out[i:i + step] = m if reduce is None else m @ reduce
    return out


def rms_db(x, hop=HOP, size=2048):
    pad = np.pad(x, (size // 2, size // 2))
    fr = frames(pad, size, hop)
    e = np.empty(fr.shape[0], np.float32)
    for i in range(0, fr.shape[0], 8192):
        e[i:i + 8192] = np.sqrt(np.mean(fr[i:i + 8192].astype(np.float64) ** 2, axis=1))
    return 20 * np.log10(e + 1e-9)


def onset_flux(mag):
    """Half-wave rectified log-spectral flux, normalised."""
    lm = np.log1p(100 * mag[:, : NFFT // 4])  # up to ~5.5 kHz
    d = np.maximum(lm[1:] - lm[:-1], 0).sum(axis=1)
    d = np.concatenate([[0], d])
    d -= np.convolve(d, np.ones(50) / 50, mode="same")  # remove slow trend
    d = np.maximum(d, 0)
    return d / (d.std() + 1e-9)


def chroma_matrix(nfft=NFFT, fmin=50.0, fmax=2500.0):
    f = np.fft.rfftfreq(nfft, 1 / SR)
    m = np.zeros((nfft // 2 + 1, 12), np.float32)
    ok = (f >= fmin) & (f <= fmax)
    midi = 69 + 12 * np.log2(f[ok] / 440.0)
    pc = np.round(midi).astype(int) % 12
    w = np.exp(-0.5 * ((midi - np.round(midi)) / 0.3) ** 2)
    m[np.nonzero(ok)[0], pc] = w
    return m


PITCH_NFFT = 16384  # 2.7 Hz bins: resolves semitones down to ~45 Hz


def pitch_matrix(nfft=PITCH_NFFT, lo=24, hi=96):
    """Power spectrum bins to semitone bins lo..hi-1 (MIDI): each bin goes to its nearest
    semitone, weighted down towards the semitone's edges."""
    f = np.fft.rfftfreq(nfft, 1 / SR)
    m = np.zeros((nfft // 2 + 1, hi - lo), np.float32)
    with np.errstate(divide="ignore"):
        midi = 69 + 12 * np.log2(np.maximum(f, 1e-3) / 440.0)
    k = np.round(midi).astype(int) - lo
    ok = (f >= 25) & (k >= 0) & (k < hi - lo)
    m[np.nonzero(ok)[0], k[ok]] = 1.0 - 0.8 * np.abs(midi[ok] - np.round(midi[ok]))
    return m
