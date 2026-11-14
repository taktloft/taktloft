# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 2b: put the tab's notes on the recording's clock.

Two clocks (config "clock" per song):

- "tab" (default): the tab's own tempo map, as gpnotes computed it. Right when the band
  played to a click made from the tab.
- {"studio_one": "<project .zip or .song>"}: the tempo map of the Studio One project the band
  recorded in. Use it when the tab was edited after recording (tempo changes moved, ramps
  that Studio One stores as steps).

Where the recordings start relative to the tab's bar 1 (a count-in, bars the project has before
the tab) is detected from the audio: the pitches of all of the song's takes are matched with
the tab's notes (-60..+120 s; see detect_offset). Config "bar_offset" (in bars of the first bar's length)
overrides it. Songs whose takes don't share a timeline ("shared_timeline": false, e.g. loose
clips) get no song offset; align.py places each clip on its own.

Reads OUT/songs/<song>/score.notes.json; writes score.timed.json (times on the recording's
clock; the tab's own times kept as score_start_s / score_end_s) and timebase.json.
"""

import io
import re
import sys
import zipfile
from collections import defaultdict
from multiprocessing import Pool

import numpy as np

from align import PITCH, note_templates, pitch_curve
from common import OUT, config, guess_tracks, load_json, log, resolve, save_json
from features import HOP, PITCH_NFFT, load, onset_flux, rms_db, stft_mag

FPS = 100


def project_tempo_map(path):
    """[(start quarter, end quarter, seconds per quarter)] of a Studio One project (.song,
    or a zip that contains one)."""
    path = str(path)
    if path.lower().endswith(".zip"):
        with zipfile.ZipFile(path) as z:
            name = next(i.filename for i in z.infolist()
                        if i.filename.endswith(".song") and "/History/" not in i.filename)
            data = z.read(name)
    else:
        name = path
        data = open(path, "rb").read()
    song = zipfile.ZipFile(io.BytesIO(data))
    xml = song.read("Song/song.xml").decode("utf-8", "replace").replace("\n", " ")
    segs = []
    for s in re.findall(r"<TempoMapSegment([^/]*)/>", xml):
        d = dict(re.findall(r'(\w+)="([^"]*)"', s))
        segs.append((float(d.get("start", 0)), float(d["end"]), float(d["tempo"])))
    return segs, name.rsplit("/", 1)[-1]


class ProjectClock:
    """Quarter-note position → seconds, from a project's tempo map (before its start, the
    first tempo continues backwards)."""

    def __init__(self, segs):
        self.segs = segs
        self.starts = np.array([a for a, _, _ in segs])
        secs, t = [], 0.0
        for a, b, spq in segs:
            secs.append(t)
            if b < 1e100:
                t += (b - a) * spq
        self.secs = np.array(secs)

    def seconds(self, q):
        i = max(int(np.searchsorted(self.starts, q, side="right")) - 1, 0)
        return float(self.secs[i] + (q - self.starts[i]) * self.segs[i][2])

    def quarters(self, t):
        """Inverse of seconds() (bisection; the map is increasing)."""
        lo, hi = -1e4, 1e5
        for _ in range(100):
            mid = (lo + hi) / 2
            if self.seconds(mid) < t:
                lo = mid
            else:
                hi = mid
        return (lo + hi) / 2


def take_curve(job):
    """One take's pitch-match curve against the tab (100 ms frames) and its onset strength
    (10 ms frames)."""
    files, tmpl = job
    x = None
    for e in files:
        y = load(OUT / e["path"], channels=True).sum(axis=1)
        n = len(y) if x is None else min(len(x), len(y))
        x = y if x is None else x[:n] + y[:n]
    r = rms_db(x)
    floor, peak = np.percentile(r, 5), np.percentile(r, 99.5)
    active = r > max(min(floor + 12, peak - 30), peak - 45)
    prof = np.sqrt(stft_mag(x, nfft=PITCH_NFFT, hop=10 * HOP, reduce=PITCH))
    n = min(len(prof), len(active) // 10)
    on = active[: n * 10].reshape(n, 10).mean(axis=1) > 0.5
    lags, total, count = pitch_curve(prof[:n], on, tmpl)
    return lags, total, count, onset_flux(stft_mag(x))


def detect_offset(song, score):
    """Seconds from the start of the recordings to the tab's bar 1 (positive: the audio
    starts earlier), and how well the tab fits there (mean cosine, 0..1).

    Every take's semitone profile is matched against the written notes of its instrument's
    candidate tracks at every offset (-60..+120 s, 100 ms steps); the curves of all takes are
    summed, so the song's takes agree on one offset. The best one is refined to 2 ms on onset
    strength at the written onsets."""
    inv = [e for e in load_json(OUT / "staging" / "inventory.json") if e["song"] == song["id"]]
    if not inv:
        return 0.0, 0.0
    by_name = {t["name"]: t for t in score["tracks"]}
    length = int(score["duration_s"] / 0.1) + 2
    jobs, onsets = [], []
    for instrument in song["sources"]:
        names = song["tracks"].get(instrument) or guess_tracks(score["tracks"], instrument)
        tracks = {n: by_name[n] for n in names if n in by_name}
        if not tracks:
            continue
        tmpl = note_templates(tracks, 0.1, length)
        ons = np.unique([n["start_s"] for t in tracks.values() for n in t["notes"]])
        takes = defaultdict(list)
        for e in inv:
            if e["instrument"] == instrument:
                takes[e["take"]].append(e)
        for files in takes.values():
            jobs.append((files, tmpl))
            onsets.append(ons)
    with Pool(min(6, len(jobs))) as pool:
        curves = pool.map(take_curve, jobs)
    window = np.arange(-600, 1201)  # lags in 100 ms frames
    total = np.zeros(len(window))
    count = 0
    for lags, curve, c, _ in curves:
        idx = window - lags[0]
        ok = (idx >= 0) & (idx < len(curve))
        total[ok] += curve[idx[ok]]
        count += c
    best = int(np.argmax(total))
    coarse, fit = window[best] * 0.1, float(total[best] / max(count, 1))
    best = (-1.0, coarse)
    for off in np.arange(coarse - 0.3, coarse + 0.3, 0.002):
        sc = 0.0
        for (_, _, _, flux), ons in zip(curves, onsets):
            idx = np.round((ons + off) * FPS).astype(int)
            sc += float(flux[idx[(idx >= 0) & (idx < len(flux))]].sum())
        if sc > best[0]:
            best = (sc, float(off))
    return best[1], fit


def main():
    only = sys.argv[1:]
    cfg = config()
    for song in cfg["songs"]:
        sid = song["id"]
        if only and sid not in only:
            continue
        score = load_json(OUT / "songs" / sid / "score.notes.json")
        info = {"clock": "tab"}
        clock = None
        if isinstance(song["clock"], dict) and "studio_one" in song["clock"]:
            segs, project = project_tempo_map(resolve(cfg, song["clock"]["studio_one"]))
            clock = ProjectClock(segs)
            info = {"clock": "studio_one", "project": project,
                    "tempo_map": [list(s) for s in segs]}
        elif song["clock"] != "tab":
            raise SystemExit(f"{sid}: unknown clock {song['clock']!r}")

        # Where the tab's bar 1 is in the recordings.
        first_q = score["bars"][0]["length_q"]
        if "bar_offset" in song:
            offset_s = None
            shift_q = song["bar_offset"] * first_q
            info["start"] = f"config: {song['bar_offset']} bars"
        elif not song["shared_timeline"]:
            offset_s, shift_q = 0.0, 0.0
            info["start"] = "per take (clips)"
        else:
            # Detected on the tab's own clock, so convert for a project clock.
            offset_s, fit = detect_offset(song, score)
            shift_q = None
            if clock:
                # On a project clock the tab starts on a beat: snap if that is within 30 ms.
                shift_q = clock.quarters(offset_s)
                if abs(clock.seconds(round(shift_q)) - offset_s) < 0.03:
                    shift_q = float(round(shift_q))
            info["start"] = f"detected: {offset_s:+.2f} s (fit {fit:.2f})"
            info["detected_offset_s"] = offset_s
            info["detected_fit"] = round(fit, 3)

        def timed(q, tab_s):
            if clock:
                return clock.seconds(q + shift_q)
            if offset_s is None:  # tab clock, offset given in bars
                return tab_s + shift_q * 60.0 / score["bars"][0]["qpm"]
            return tab_s + offset_s

        for b in score["bars"]:
            b["score_start_s"], b["score_end_s"] = b["start_s"], b["end_s"]
            b["start_s"] = timed(b["start_q"], b["start_s"])
            b["end_s"] = timed(b["start_q"] + b["length_q"], b["end_s"])
        for t in score["tracks"]:
            for n in t["notes"]:
                n["score_start_s"], n["score_end_s"] = n["start_s"], n["end_s"]
                if n.get("grace"):
                    # Graces keep their length in seconds, moved with their beat.
                    base = timed(n["start_q"], n["score_end_s"] if n["grace"] == "before"
                                 else n["score_start_s"])
                    length = n["score_end_s"] - n["score_start_s"]
                    if n["grace"] == "before":
                        n["start_s"], n["end_s"] = base - length, base
                    else:
                        n["start_s"], n["end_s"] = base, base + length
                else:
                    n["start_s"] = timed(n["start_q"], n["score_start_s"])
                    n["end_s"] = timed(n["end_q"], n["score_end_s"])
        b0 = score["bars"][0]
        drift = max(abs((b["start_s"] - b["score_start_s"]) - (b0["start_s"] - b0["score_start_s"]))
                    for b in score["bars"])
        info.update({"shift_q": shift_q, "bar1_at_s": round(b0["start_s"], 4),
                     "max_drift_vs_tab_s": round(drift, 4)})
        score["timebase"] = info
        save_json(OUT / "songs" / sid / "score.timed.json", score, indent=None)
        save_json(OUT / "songs" / sid / "timebase.json", info)
        log("timebase", sid, info["clock"], info["start"], f"bar 1 at {b0['start_s']:.2f} s",
            f"drift vs tab {drift:.3f} s")


if __name__ == "__main__":
    main()
