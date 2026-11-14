# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Notes → per-string conditioning features at the mel frame rate.

The model sees, for each of 8 string slots (0 = lowest string) and each frame, what that
string is doing: whether a note is held or ringing on after its written end, how long ago it
was struck (log scale) with a narrow bump at the exact onset (so a 11.6 ms frame still says
where in the frame the pick hits), the sounding pitch over time (bends, slides, vibrato and
harmonics applied), the fret, and the note's technique flags. A string is monophonic: a new
note on it ends the previous one.

Frame k of the vocoder's mel spectrogram is centred on sample k·512 + 256.
"""

import math

import numpy as np

HOP = 512
SR = 44100
SLOTS = 8
NAMES = [
    "held", "ring", "since_onset", "onset_bump", "pitch", "has_pitch", "fret", "open",
    "duration", "palm_mute", "dead", "ghost", "harmonic", "let_ring", "legato", "tapped",
    "vibrato", "slide", "bend", "accent", "staccato", "grace", "chord_size", "dynamic",
]
N_FEAT = len(NAMES)
DYNAMICS = {"ppp": -1.0, "pp": -0.75, "p": -0.5, "mp": -0.2, "mf": 0.0, "f": 0.3,
            "ff": 0.6, "fff": 1.0}


def frame_times(n_frames):
    return (np.arange(n_frames) * HOP + HOP / 2) / SR


def harmonic_number(h):
    """Which partial a harmonic at fret position h (12 → 2nd, 7 → 3rd, 5 → 4th…) sounds."""
    x = 1.0 - 2.0 ** (-float(h) / 12.0)
    best = (1.0, 2)
    for n in range(2, 17):
        for m in range(1, n):
            if math.gcd(m, n) == 1:
                d = abs(x - m / n)
                if d < best[0]:
                    best = (d, n)
    return best[1] if best[0] < 0.01 else 2


def sounding_pitch(n):
    p = float(n["pitch"])
    h = n.get("harmonic")
    if not h:
        return p
    interval = 12.0 * math.log2(harmonic_number(h.get("fret", 12) or 12))
    if h.get("kind") == "Natural":
        return p - n.get("fret", 0) + interval
    return p + interval


def pitch_curve(n, t, next_pitch):
    """Sounding MIDI pitch of note n at times t (seconds since its onset)."""
    dur = max(n["end"] - n["start"], 1e-3)
    p = np.full_like(t, sounding_pitch(n))
    if "bend" in n:
        pts = np.array(n["bend"], float)
        p += np.interp(t / dur * 100.0, pts[:, 0], pts[:, 1] / 50.0)
    sf = n.get("slide_flags", 0) or 0
    if sf & 16:
        p += np.interp(t, [0, 0.06], [-3.0, 0.0])
    if sf & 32:
        p += np.interp(t, [0, 0.06], [3.0, 0.0])
    tail = min(0.3 * dur, 0.15)
    if sf & 4:
        p += np.interp(t, [dur - tail, dur], [0.0, -7.0])
    if sf & 8:
        p += np.interp(t, [dur - tail, dur], [0.0, 7.0])
    if sf & 3 and next_pitch is not None:
        g = min(0.3 * dur, 0.08)
        p += np.interp(t, [dur - g, dur], [0.0, next_pitch - sounding_pitch(n)])
    if n.get("vibrato"):
        p += 0.2 * np.sin(2 * np.pi * 5.5 * np.maximum(t - 0.15, 0)) * (t > 0.15)
    return p


def note_flags(n, legato):
    acc = n.get("accent_flags", 0) or 0
    return {
        "palm_mute": bool(n.get("palm_mute")), "dead": bool(n.get("dead")),
        "ghost": bool(n.get("ghost")), "harmonic": "harmonic" in n,
        "let_ring": bool(n.get("let_ring")), "legato": legato,
        "tapped": bool(n.get("tapped")), "vibrato": bool(n.get("vibrato")),
        "slide": bool(n.get("slide_flags")),
        "bend": max((abs(v) for _, v in n.get("bend", [])), default=0) / 100.0,
        "accent": bool(acc & 0x0C), "staccato": bool(acc & 0x01), "grace": bool(n.get("grace")),
        "chord_size": n.get("chord_size", 1) / 7.0,
        "dynamic": DYNAMICS.get(n.get("dynamic", "mf"), 0.0),
    }


def onset_of(n, performed):
    if performed and n.get("onset_performed") is not None:
        return float(n["onset_performed"])
    return float(n["start"])


def features(notes, n_frames, performed=True, shift=None):
    """(n_frames, SLOTS, N_FEAT) float32. `performed`: use the onsets found in the recording
    (training); else the written ones. `shift`: optional {id(note): seconds} added to the
    onset (humanizing written timing at inference)."""
    t = frame_times(n_frames)
    out = np.zeros((n_frames, SLOTS, N_FEAT), np.float32)
    idx = {k: i for i, k in enumerate(NAMES)}
    by_string = {}
    for n in notes:
        if 0 <= n["string"] < SLOTS:
            by_string.setdefault(n["string"], []).append(n)
    for s, ns in by_string.items():
        ns = sorted(ns, key=lambda n: onset_of(n, performed))
        for j, n in enumerate(ns):
            on = onset_of(n, performed) + (shift.get(id(n), 0.0) if shift else 0.0)
            delta = on - n["start"]
            end = n["end"] + delta
            nxt = ns[j + 1] if j + 1 < len(ns) else None
            stop = (onset_of(nxt, performed) + (shift.get(id(nxt), 0.0) if shift else 0.0)
                    if nxt else t[-1] + 1.0)
            lo = int(np.searchsorted(t, on - 0.03))
            hi = int(np.searchsorted(t, stop))
            if hi <= lo:
                continue
            # Before the onset (up to 30 ms) only the onset bump is written: the previous
            # note on the string still sounds there.
            pre = int(np.searchsorted(t, on))
            if pre > lo:
                bump = np.exp(-0.5 * ((t[lo:pre] - on) / 0.008) ** 2)
                out[lo:pre, s, idx["onset_bump"]] = np.maximum(out[lo:pre, s, idx["onset_bump"]], bump)
            lo = pre
            if hi <= lo:
                continue
            tt = t[lo:hi]
            rel = tt - on
            f = out[lo:hi, s]
            f[:, idx["held"]] = tt < end
            f[:, idx["ring"]] = np.where(tt >= end, np.exp(-(tt - end) / 0.5), 0.0)
            f[:, idx["since_onset"]] = np.log1p(rel / 0.01) / np.log1p(5.0 / 0.01)
            f[:, idx["onset_bump"]] = np.exp(-0.5 * (rel / 0.008) ** 2)
            nxt_pitch = sounding_pitch(nxt) if nxt is not None else None
            f[:, idx["pitch"]] = (pitch_curve(n, rel, nxt_pitch) - 60.0) / 24.0
            f[:, idx["has_pitch"]] = 1.0
            f[:, idx["fret"]] = n.get("fret", 0) / 24.0
            f[:, idx["open"]] = n.get("fret", 0) == 0
            f[:, idx["duration"]] = np.log1p((n["end"] - n["start"]) / 0.05) / 4.0
            prev = ns[j - 1] if j > 0 else None
            legato = bool(n.get("hammer_from_previous")) or bool(
                prev is not None and (prev.get("slide_flags", 0) or 0) & 2)
            for k, v in note_flags(n, legato).items():
                f[:, idx[k]] = float(v)
    return out


INSTRUMENT_IDS = {"electric": 0, "bass": 1, "acoustic": 2}
MAX_PERFORMERS = 4  # player embeddings; the names are listed in the model's config.json


TONE_BANDS = 16
TONE_DIM = TONE_BANDS + 1


def tone(mels):
    """A take's tone profile from its log-mel spectrograms (list of (128, T) arrays): the
    long-term spectrum in 16 bands (relative to the total, in dB/20) and the level (dB/20),
    over frames within 30 dB of the loudest. Like a voice prompt in zero-shot TTS: the tab
    can't say which guitar, strings or pickup were used, a reference recording can."""
    e = np.concatenate([np.exp(np.asarray(m, np.float64)) for m in mels], axis=1)
    frame = 20 * np.log10(e.sum(axis=0) + 1e-9)
    loud = e[:, frame > frame.max() - 30]
    bands = loud.reshape(TONE_BANDS, -1, loud.shape[1]).sum(axis=1).mean(axis=1)
    shape = 20 * np.log10(bands / bands.sum() + 1e-9) / 20
    level = 20 * np.log10(loud.sum(axis=0).mean() + 1e-9) / 20
    return np.concatenate([shape, [level]]).astype(np.float32)
