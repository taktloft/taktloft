# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 3: align every take with its tab, bar by bar.

For each take (one DI file, or for the acoustic one body+fret mic pair) and each played bar:

- is the take playing there (level above the take's own noise floor)?
- which of the candidate GP tracks does it play (pitch-class profile and onsets)?
- how far off the grid are its onsets?

The edited stems are exported from the start of the Studio One project, and timebase.py has
put the tab on that project's clock, so each take's offset is searched within ±FINE only; a
coarse search over -5..+30 s is reported as a check. Writes OUT/songs/<song>/alignment.json.
"""

import sys
from collections import defaultdict
from multiprocessing import Pool

import numpy as np
from scipy.signal import find_peaks

from common import OUT, config, load_json, log, save_json
from features import HOP, PITCH_NFFT, load, onset_flux, pitch_matrix, rms_db, stft_mag

FPS = 100  # feature frames per second (HOP = 10 ms)
LO, HI = 24, 96
PITCH = pitch_matrix(lo=LO, hi=HI)
# Template of one note: harmonics 1..8 at their nearest semitone, weight 1/sqrt(h).
HARM = [(int(round(12 * np.log2(h))), 1.0 / np.sqrt(h)) for h in range(1, 9)]
ONSET_TOL = 0.05  # s: an audio onset this close to a score onset matches it
MIN_PITCH = 0.6
MIN_ONSET_F1 = 0.5
FINE = 0.15  # s: search range of the per-take offset around the project clock
MAX_BAR_SHIFT = 8
SWITCH_PENALTY = 4.0  # verified bars a change of bar shift must gain


def take_groups(song, instrument):
    """Takes of one song and instrument: {take id: [files]}. Acoustic takes pair the body and
    fret mics of one performance."""
    inv = [e for e in load_json(OUT / "staging" / "inventory.json")
           if e["song"] == song and e["instrument"] == instrument]
    groups = defaultdict(list)
    for e in inv:
        if instrument == "acoustic":
            take, mic = e["take"].rsplit("-", 1)
            groups[take].append((mic, e))
        else:
            groups[e["take"]].append(("di", e))
    return {k: sorted(v, key=lambda m: m[0]) for k, v in sorted(groups.items())}


def analyse(files):
    x = None
    for _, e in files:
        y = load(OUT / e["path"])
        x = y if x is None else x + y
    mag = stft_mag(x)
    flux = onset_flux(mag)
    # Semitone profile from a long FFT (summed magnitudes per semitone, square-rooted).
    # Hop 40 ms (profiles are summed over whole bars), repeated to the 10 ms frame grid.
    chroma = np.repeat(np.sqrt(stft_mag(x, nfft=PITCH_NFFT, hop=4 * HOP, reduce=PITCH)), 4, axis=0)
    rms = rms_db(x)
    n = min(len(flux), len(rms))
    return {"flux": flux[:n], "chroma": chroma[:n], "rms": rms[:n], "seconds": len(x) / 44100}


def audio_onsets(flux):
    peaks, _ = find_peaks(flux, height=1.0, distance=4)
    return peaks / FPS


def score_template(notes, a, b):
    """Semitone profile of the notes sounding in [a, b) s, with their harmonics; long notes
    count for at most 1.5 s, as they decay."""
    v = np.zeros(HI - LO)
    for n in notes:
        s, e = n["start_s"], min(n["end_s"], n["start_s"] + 1.5)
        w = min(e, b) - max(s, a)
        if w <= 0:
            continue
        for k, g in HARM:
            i = n["pitch"] + k - LO
            if 0 <= i < HI - LO:
                v[i] += g * w
    return v


def shift(v, k):
    """The profile moved up by k semitones (zeros shifted in)."""
    out = np.zeros_like(v)
    if k >= 0:
        out[k:] = v[: len(v) - k]
    else:
        out[:k] = v[-k:]
    return out


def cosine(u, v):
    return float(u @ v / (np.linalg.norm(u) * np.linalg.norm(v) + 1e-9))


def match_onsets(score_t, audio_t, tol=ONSET_TOL):
    """Greedy one-to-one matching; returns (matches as (score, audio) pairs, precision base)."""
    pairs = []
    j = 0
    used = set()
    for s in score_t:
        while j < len(audio_t) and audio_t[j] < s - tol:
            j += 1
        best = None
        k = j
        while k < len(audio_t) and audio_t[k] <= s + tol:
            if k not in used and (best is None or abs(audio_t[k] - s) < abs(audio_t[best] - s)):
                best = k
            k += 1
        if best is not None:
            used.add(best)
            pairs.append((s, audio_t[best]))
    return pairs


def unique_onsets(notes, a, b):
    t = sorted(n["start_s"] for n in notes if a <= n["start_s"] < b and not n.get("tied_bars"))
    out = []
    for x in t:
        if not out or x - out[-1] > 0.03:
            out.append(x)
    return np.array(out)


def accept(c):
    """Is this candidate a verified bar? Onsets must match; the pitch profile must fit, and
    fit better than the same notes a semitone or two off (bass profiles fit less well in
    absolute terms, so a clear contrast also counts)."""
    return c["onset_f1"] >= MIN_ONSET_F1 and (
        (c["pitch"] >= MIN_PITCH and c["contrast"] >= 0.0)
        or (c["pitch"] >= 0.4 and c["contrast"] >= 0.05))


def fine_offset(flux, onsets, base):
    """The offset within base ± FINE where the written onsets hit the most onset strength."""
    best = (-1.0, base)
    for off in np.arange(base - FINE, base + FINE, 0.002):
        idx = np.round((onsets + off) * FPS).astype(int)
        idx = idx[(idx >= 0) & (idx < len(flux))]
        sc = float(flux[idx].sum())
        if sc > best[0]:
            best = (sc, float(off))
    return best[1]


def evaluate(ctx, bars, tracks, prior, offset):
    """Bar-by-bar verification of a take at one offset."""
    rms, chroma, active, on = ctx["rms"], ctx["chroma"], ctx["active"], ctx["onsets"]

    def profile(a, e):
        fa, fe = max(int((a + offset) * FPS), 0), min(int((e + offset) * FPS), len(rms))
        if fe - fa < 10:
            return None, 0.0
        act = float(active[fa:fe].mean())
        prof = chroma[fa:fe][active[fa:fe]].sum(axis=0) if act > 0 else np.zeros(HI - LO)
        return prof, act

    # Transposition: the band may have tuned differently from the tab (whole song). Each
    # well-filled bar votes for the shift (-7..+7) that fits it best.
    votes = defaultdict(int)
    for b in bars:
        prof, act = profile(b["start_s"], b["end_s"])
        if prof is None or act < 0.3:
            continue
        for t in tracks.values():
            tmpl = score_template(t["notes"], b["start_s"], b["end_s"])
            if tmpl.sum() > 0:
                votes[max(range(-7, 8), key=lambda k: cosine(prof, shift(tmpl, k)))] += 1
    transpose = max(votes, key=votes.get) if votes else 0
    vote_share = votes[transpose] / max(sum(votes.values()), 1)
    if vote_share < 0.5:
        # No clear majority: trust the tab's tuning.
        transpose = 0

    out_bars = []
    accepted = 0
    for b in bars:
        a, e = b["start_s"], b["end_s"]
        prof, act = profile(a, e)
        if prof is None:
            out_bars.append({"played": b["played"], "active": 0.0})
            continue
        rec = {"played": b["played"], "active": round(act, 3)}
        aon = on[(on >= a + offset - 0.1) & (on < e + offset + 0.1)] - offset
        cands = []
        for name, t in tracks.items():
            sons = unique_onsets(t["notes"], a, e)
            tmpl = shift(score_template(t["notes"], a, e), transpose)
            if tmpl.sum() == 0:
                continue
            c = cosine(prof, tmpl) if act > 0 else 0.0
            off_fit = max(cosine(prof, shift(tmpl, k)) for k in (-2, -1, 1, 2)) if act > 0 else 0.0
            pairs = match_onsets(sons, aon[(aon >= a - ONSET_TOL) & (aon < e)])
            p = len(pairs) / max(len(aon[(aon >= a) & (aon < e)]), 1)
            r = len(pairs) / max(len(sons), 1)
            f1 = 2 * p * r / (p + r) if p + r > 0 else (1.0 if len(sons) == 0 else 0.0)
            dev = [1000 * (y - x) for x, y in pairs]
            score = c + 0.5 * f1 + (0.05 if prior and name.lower().find(prior) >= 0 else 0)
            cands.append({"track": name, "pitch": round(c, 3), "contrast": round(c - off_fit, 3),
                          "onset_f1": round(f1, 3),
                          "score": score, "dev_ms": dev, "n_onsets": len(sons)})
        cands.sort(key=lambda c: -c["score"])
        rec["candidates"] = [{k: v for k, v in c.items() if k not in ("score", "dev_ms")}
                             for c in cands[:3]]
        if act > 0.05 and cands:
            top = next((c for c in cands if accept(c)), None)
            if top:
                accepted += 1
                rec["track"] = top["track"]
                if top["dev_ms"]:
                    rec["onset_dev_ms_median"] = round(float(np.median(top["dev_ms"])), 1)
                    rec["onset_dev_ms_p90"] = round(float(np.percentile(np.abs(top["dev_ms"]), 90)), 1)
            else:
                rec["unexplained"] = True
        out_bars.append(rec)
    return {"accepted": accepted, "transpose": transpose,
            "transpose_vote_share": round(vote_share, 3), "bars": out_bars}


def align_take(feat, bars, tracks, prior):
    rms, flux = feat["rms"], feat["flux"]
    floor = float(np.percentile(rms, 5))
    peak = float(np.percentile(rms, 99.5))
    gate = max(floor + 12, peak - 45)
    active = rms > gate
    ctx = {"rms": rms, "chroma": feat["chroma"], "active": active, "onsets": audio_onsets(flux)}

    # Coarse check: the take's activity against where the candidate tracks have notes
    # (-5..+30 s, precision-weighted, as a take plays only some of the notes). Reported only.
    mask = np.zeros(len(rms) + 4000, bool)
    for t in tracks.values():
        for n in t["notes"]:
            a0 = int(n["start_s"] * FPS)
            mask[max(a0, 0):max(int(min(n["end_s"], n["start_s"] + 2) * FPS), a0 + 10)] = True
    act = active.astype(np.float32)
    msk = mask.astype(np.float32)
    best = (-1.0, 0.0)
    for lag in range(-500, 3000, 2):  # 20 ms steps
        if lag >= 0:
            aa, mm = act[lag:], msk[: len(act) - lag]
        else:
            aa, mm = act[: len(act) + lag], msk[-lag: len(act)]
        k = min(len(aa), len(mm))
        tp = float(aa[:k] @ mm[:k])
        p_, r_ = tp / (aa[:k].sum() + 1e-9), tp / (mm[:k].sum() + 1e-9)
        f = 1.25 * p_ * r_ / (0.25 * p_ + r_ + 1e-9)
        if f > best[0]:
            best = (f, lag / FPS)
    coarse, coarse_fit = float(best[1]), float(best[0])

    # The timed score is on the project's clock, but a take can sit whole bars away from it
    # where the recorded arrangement differs from the tab (bars added or left out). Every
    # shift of -8..+8 bars is tried (each refined on onsets within ±FINE); then a path over
    # the bars picks one shift per bar, maximizing verified bars with a penalty per change of
    # shift, so the shift only changes where the arrangement does.
    all_onsets = np.unique(np.concatenate([unique_onsets(t["notes"], 0, 1e9)
                                           for t in tracks.values()]))
    bar_len = float(np.median([b["end_s"] - b["start_s"] for b in bars]))
    shifts = list(range(-MAX_BAR_SHIFT, MAX_BAR_SHIFT + 1))
    trials = {}
    for k in shifts:
        off = fine_offset(flux, all_onsets, k * bar_len)
        trials[k] = (off, evaluate(ctx, bars, tracks, prior, off))
    path = best_path(trials, shifts, len(bars))
    out_bars = []
    for i, k in enumerate(path):
        off, r = trials[k]
        rec = dict(r["bars"][i], bar_shift=k, offset_s=round(off, 4))
        out_bars.append(rec)
    used = sorted(set(path[i] for i, b in enumerate(out_bars) if b.get("track")))
    main_k = max(used, key=lambda k: sum(1 for i, b in enumerate(out_bars)
                                         if b.get("track") and path[i] == k)) if used else 0
    off, r = trials[main_k]
    return {"offset_s": round(off, 4), "bar_shift": main_k, "bar_shifts_used": used,
            "accepted_by_shift": {k: trials[k][1]["accepted"] for k in shifts},
            "accepted": sum(1 for b in out_bars if b.get("track")),
            "coarse_offset_s": round(coarse, 2), "coarse_fit": round(coarse_fit, 3),
            "transpose": r["transpose"], "transpose_vote_share": r["transpose_vote_share"],
            "noise_floor_db": round(floor, 1), "peak_db": round(peak, 1),
            "gate_db": round(gate, 1), "bars": out_bars}


def best_path(trials, shifts, n):
    """Viterbi over bars: state = bar shift; gain 1 per verified bar; SWITCH_PENALTY per
    change of shift; a tiny preference for small shifts breaks ties."""
    score = {k: -0.001 * abs(k) for k in shifts}
    back = []
    for i in range(n):
        new, ptr = {}, {}
        best_prev = max(score, key=score.get)
        for k in shifts:
            stay = score[k]
            move = score[best_prev] - SWITCH_PENALTY
            prev, base = (k, stay) if stay >= move else (best_prev, move)
            gain = 1.0 if trials[k][1]["bars"][i].get("track") else 0.0
            new[k] = base + gain - 0.001 * abs(k)
            ptr[k] = prev
        back.append(ptr)
        score = new
    k = max(score, key=score.get)
    path = [k]
    for ptr in reversed(back[1:]):
        k = ptr[k]
        path.append(k)
    return path[::-1]


def run_take(job):
    song, instrument, take, files, bars, tracks, hints = job
    log("align", song, instrument, take)
    # Tie-breaker between identical parts of two players: a word in the GP track name.
    prior = hints.get(files[0][1].get("performer", ""))
    feat = analyse(files)
    r = align_take(feat, bars, tracks, prior)
    r["files"] = {mic: e["path"] for mic, e in files}
    r["seconds"] = round(feat["seconds"], 3)
    return take, r


def main():
    only = sys.argv[1:]
    cfg = config()
    for song in cfg["songs"]:
        if only and song["id"] not in only:
            continue
        score = load_json(OUT / "songs" / song["id"] / "score.timed.json")
        by_name = {t["name"]: t for t in score["tracks"]}
        result = {"song": song["id"], "instruments": {}}
        for instrument, names in song["tracks"].items():
            if instrument not in song["zips"]:
                continue
            tracks = {n: by_name[n] for n in names}
            groups = take_groups(song["id"], instrument)
            hints = {k: v for k, v in cfg.get("track_name_hints", {}).items()
                     if not k.startswith("_")}
            jobs = [(song["id"], instrument, take, files, score["bars"], tracks, hints)
                    for take, files in groups.items()]
            with Pool(min(6, len(jobs))) as pool:
                takes = dict(pool.map(run_take, jobs))
            result["instruments"][instrument] = takes
        save_json(OUT / "songs" / song["id"] / "alignment.json", result, indent=None)


if __name__ == "__main__":
    main()
