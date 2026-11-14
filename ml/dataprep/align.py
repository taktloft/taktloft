# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 3: align every take with its tab, bar by bar.

For each take (one file, or the files of one performance recorded on several mics) and each
played bar:

- is the take playing there (level above the take's own noise floor)?
- which of the candidate GP tracks does it play (semitone profile and onsets)?
- how far off the grid are its onsets?

timebase.py has put the tab on the recording's clock and start. A take can still sit whole
bars away from the tab where the arrangement differs: shifts of -8..+8 bars are tried, each
refined within ±FINE, and a Viterbi path picks one per bar. Clips that don't share the song's
timeline are first placed by pitch anywhere in the song. Writes
OUT/songs/<song>/alignment.json.
"""

import sys
from collections import defaultdict
from multiprocessing import Pool

import numpy as np
from scipy.signal import correlate, find_peaks

from common import OUT, config, guess_tracks, load_json, log, save_json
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
    """Takes of one song and instrument: {take id: [(channel, inventory entry)]}. A take has
    several channels when it was recorded with several mics (config "channels")."""
    inv = [e for e in load_json(OUT / "staging" / "inventory.json")
           if e["song"] == song and e["instrument"] == instrument]
    groups = defaultdict(list)
    for e in inv:
        groups[e["take"]].append((e.get("channel", "di"), e))
    return {k: sorted(v, key=lambda m: m[0]) for k, v in sorted(groups.items())}


def analyse(files):
    x = None
    for _, e in files:
        y = load(OUT / e["path"], channels=True).sum(axis=1)
        n = len(y) if x is None else min(len(x), len(y))
        x = y if x is None else x[:n] + y[:n]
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


def evaluate(ctx, bars, tracks, prior, offset, transpose=None):
    """Bar-by-bar verification of a take at one offset. A transposition other than the
    tab's must win the vote and verify clearly more bars than the tab as written."""
    if transpose is None:
        r = evaluate(ctx, bars, tracks, prior, offset, transpose="vote")
        if r["transpose"] != 0:
            plain = evaluate(ctx, bars, tracks, prior, offset, transpose=0)
            if r["accepted"] < 1.5 * plain["accepted"] + 2:
                plain["transpose_vote"] = r["transpose"]
                return plain
        return r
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
    voted = max(votes, key=votes.get) if votes else 0
    vote_share = votes[voted] / max(sum(votes.values()), 1)
    if transpose == "vote":
        # No clear majority: trust the tab's tuning.
        transpose = voted if vote_share >= 0.5 else 0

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


def align_take(feat, bars, tracks, prior, shared=True):
    rms, flux = feat["rms"], feat["flux"]
    floor = float(np.percentile(rms, 5))
    peak = float(np.percentile(rms, 99.5))
    # Above the noise floor, but never more than 30 dB under the peak: a clip may have no
    # silence at all, and then its "floor" is playing.
    gate = max(min(floor + 12, peak - 30), peak - 45)
    active = rms > gate
    ctx = {"rms": rms, "chroma": feat["chroma"], "active": active, "onsets": audio_onsets(flux)}

    # Coarse: the take's activity against where the candidate tracks have notes,
    # precision-weighted (a take plays only some of the notes). For takes on the song's
    # timeline this is only reported (-5..+30 s); for clips that start anywhere it is
    # where the bar-by-bar search starts (anywhere in the song).
    end = int(max(n["end_s"] for t in tracks.values() for n in t["notes"]) * FPS) + 200
    mask = np.zeros(end, np.float32)
    for t in tracks.values():
        for n in t["notes"]:
            a0 = int(n["start_s"] * FPS)
            mask[max(a0, 0):max(int(min(n["end_s"], n["start_s"] + 2) * FPS), a0 + 10)] = 1.0
    act = active.astype(np.float32)
    tp = correlate(act, mask, mode="full", method="fft")  # index i: lag i - (len(mask) - 1)
    lags = np.arange(len(tp)) - (len(mask) - 1)
    lo, hi = (-500, 3000) if shared else (-len(act), len(mask))
    sel = (lags >= lo) & (lags <= hi)
    p_ = tp[sel] / (act.sum() + 1e-9)
    r_ = tp[sel] / (mask.sum() + 1e-9)
    f = 1.25 * p_ * r_ / (0.25 * p_ + r_ + 1e-9)
    i = int(np.argmax(f))
    best = (float(f[i]), float(lags[sel][i]) / FPS)
    coarse, coarse_fit = float(best[1]), float(best[0])
    if not shared:
        # A clip's on/off pattern says little (it may play throughout); its pitches say
        # where in the song it is.
        coarse, coarse_fit = place_by_pitch(feat["chroma"], active, tracks)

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
        off = fine_offset(flux, all_onsets, (0.0 if shared else coarse) + k * bar_len)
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


def note_templates(tracks, hop, length=None):
    """The written notes as semitone templates per frame of `hop` seconds (harmonics 1..8,
    notes counted for at most 1.5 s), each frame normalized."""
    end = max(n["end_s"] for t in tracks.values() for n in t["notes"])
    n_t = int(length if length else end / hop + 2)
    tmpl = np.zeros((n_t, HI - LO))
    for t in tracks.values():
        for n in t["notes"]:
            a, b = int(n["start_s"] / hop), int(min(n["end_s"], n["start_s"] + 1.5) / hop) + 1
            a, b = max(a, 0), min(max(b, a + 1), n_t)
            for k, g in HARM:
                i = n["pitch"] + k - LO
                if 0 <= i < HI - LO and a < b:
                    tmpl[a:b, i] += g
    return tmpl / (np.linalg.norm(tmpl, axis=1, keepdims=True) + 1e-9)


def pitch_curve(prof, on, tmpl):
    """Summed frame cosine between audio profiles (frames × semitones; frames where `on` is
    false count as silent) and note templates, for every lag. Returns (lags in frames: audio
    frame j ~ template frame j - lag, summed cosine, number of audio frames counted)."""
    prof = prof / (np.linalg.norm(prof, axis=1, keepdims=True) + 1e-9) * on[:, None]
    total = np.zeros(len(prof) + len(tmpl) - 1)
    for i in range(prof.shape[1]):
        total += correlate(prof[:, i], tmpl[:, i], mode="full", method="fft")
    return np.arange(len(total)) - (len(tmpl) - 1), total, int(on.sum())


def place_by_pitch(chroma, active, tracks, step=10):
    """Where a clip fits the tab best, over every offset in the song (100 ms frames).
    Returns (offset s: audio time = score time + offset, mean cosine)."""
    hop = step / FPS
    n_c = len(chroma) // step
    prof = chroma[: n_c * step].reshape(n_c, step, -1).mean(axis=1)
    on = active[: n_c * step].reshape(n_c, step).mean(axis=1) > 0.5
    lags, total, count = pitch_curve(prof, on, note_templates(tracks, hop))
    score = total / max(count, 1)
    k = int(np.argmax(score))
    return float(lags[k] * hop), float(score[k])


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
    song, instrument, take, files, bars, tracks, hints, shared = job
    log("align", song, instrument, take)
    # Tie-breaker between identical parts of two players: a word in the GP track name.
    prior = hints.get(files[0][1].get("performer", ""))
    feat = analyse(files)
    r = align_take(feat, bars, tracks, prior, shared)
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
        for instrument in song["sources"]:
            names = song["tracks"].get(instrument) or guess_tracks(score["tracks"], instrument)
            missing = [n for n in names if n not in by_name]
            if missing or not names:
                raise SystemExit(f"{song['id']} {instrument}: GP tracks {missing or names} "
                                 f"not found; the tab has {sorted(by_name)}")
            tracks = {n: by_name[n] for n in names}
            groups = take_groups(song["id"], instrument)
            hints = {k: v for k, v in cfg.get("track_name_hints", {}).items()
                     if not k.startswith("_")}
            jobs = [(song["id"], instrument, take, files, score["bars"], tracks, hints,
                     song["shared_timeline"])
                    for take, files in groups.items()]
            with Pool(min(6, len(jobs))) as pool:
                takes = dict(pool.map(run_take, jobs))
            result["instruments"][instrument] = takes
            result.setdefault("tracks", {})[instrument] = names
        save_json(OUT / "songs" / song["id"] / "alignment.json", result, indent=None)


if __name__ == "__main__":
    main()
