# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 4: cut verified bars into segments and write the dataset.

For every take, consecutive bars that align.py accepted for the same GP track form a run.
Runs are cut at bar lines into segments of about TARGET seconds (never longer than MAX; a
section start ends a segment early if it is at least MIN long). Each segment is written as

    dataset/<instrument>/<split>/<song>__<take>__<NNN>.flac   audio, original level
    dataset/<instrument>/<split>/<song>__<take>__<NNN>.json   notes and metadata

The audio covers the segment plus MARGIN seconds before and after (context: notes ringing in,
pick noise, decay). Note times are relative to the start of the file. "core" says which part
is the segment proper; everything in the file is real recorded audio of the same take.
Splits are by song (config "splits"), so no riff is in both train and validation.
"""

import json
import shutil
import sys
from collections import defaultdict
from multiprocessing import Pool

import numpy as np
import soundfile as sf
from scipy.signal import find_peaks

from align import take_groups
from common import OUT, SR, config, load_json, log, save_json
from features import load, onset_flux, rms_db, stft_mag

TARGET = 8.0
MAX = 12.0
MIN = 4.0
MARGIN = 1.0
ONSET_SEARCH = 0.04  # s around the written onset to look for the performed one
MIN_COVERAGE = 0.6  # share of the written notes' first 0.5 s in which the take is audible

NOTE_FIELDS = ["string", "fret", "pitch", "dynamic", "chord_size", "voice", "grace", "tied_bars",
               "hammer_from_previous", "hammer_to_next", "palm_mute", "let_ring", "dead", "ghost",
               "vibrato", "tapped", "accent_flags", "slide_flags", "harmonic", "bend"]


def split_of(cfg, song, instrument):
    for name, by_instrument in cfg["splits"].items():
        if name.startswith("_"):
            continue
        if song in by_instrument.get(instrument, []):
            return name
    return "train"


def runs(bars):
    """Runs of consecutive accepted bars with the same track and the same offset (bar shift):
    [(track, [bar records])]."""
    out = []
    for b in bars:
        t = b.get("track")
        if (t and out and out[-1][0] == t and out[-1][1][-1]["played"] == b["played"] - 1
                and out[-1][1][-1]["offset_s"] == b["offset_s"]):
            out[-1][1].append(b)
        elif t:
            out.append((t, [b]))
    return out


def cut(run_bars, score_bars):
    """Bar groups of about TARGET seconds."""
    groups, cur = [], []
    for b in run_bars:
        sb = score_bars[b["played"]]
        length = sb["end_s"] - sb["start_s"]
        cur_len = sum(score_bars[x["played"]]["end_s"] - score_bars[x["played"]]["start_s"]
                      for x in cur)
        if cur and (cur_len + length > MAX
                    or cur_len >= TARGET
                    or (sb.get("section_start") and cur_len >= MIN)):
            groups.append(cur)
            cur = []
        cur.append(b)
    if cur:
        # A short tail joins the previous group if that stays under MAX.
        tail = sum(score_bars[x["played"]]["end_s"] - score_bars[x["played"]]["start_s"]
                   for x in cur)
        if groups and tail < MIN:
            prev = sum(score_bars[x["played"]]["end_s"] - score_bars[x["played"]]["start_s"]
                       for x in groups[-1])
            if prev + tail <= MAX:
                groups[-1] += cur
                cur = []
        if cur:
            groups.append(cur)
    return groups


def performed_onsets(flux, times):
    """For each written onset (audio seconds), the strongest onset-strength peak within
    ±ONSET_SEARCH, or None."""
    peaks, props = find_peaks(flux, height=0.5)
    pt = peaks / 100.0
    out = []
    for t in times:
        sel = np.nonzero(np.abs(pt - t) <= ONSET_SEARCH)[0]
        if len(sel) == 0:
            out.append(None)
        else:
            k = sel[np.argmax(props["peak_heights"][sel])]
            out.append(round(float(pt[k]), 4))
    return out


def coverage(active, notes, bar, offset):
    """Share of 10 ms frames, over the first 0.5 s of each note starting in the bar, in which
    the take is above its noise gate."""
    on = total = 0
    for n in notes:
        if bar["start_s"] <= n["start_s"] < bar["end_s"]:
            a = int((n["start_s"] + offset) * 100)
            e = int((min(n["end_s"], n["start_s"] + 0.5) + offset) * 100)
            seg = active[max(a, 0):max(e, a + 1)]
            on += int(seg.sum())
            total += max(e - a, 1)
    return on / total if total else 0.0


def note_record(n, t0, transpose, onset):
    r = {"start": round(n["start_s"] - t0, 5), "end": round(n["end_s"] - t0, 5)}
    for k in NOTE_FIELDS:
        if k in n:
            r[k] = n[k]
    r["pitch"] = n["pitch"] + transpose
    if onset is not None:
        r["onset_performed"] = round(onset - t0, 4)
    return r


def process_take(job):
    cfg, sid, instrument, take, files, rec, score, out_root = job
    split = split_of(cfg, sid, instrument)
    tracks = {t["name"]: t for t in score["tracks"]}
    transpose = rec.get("transpose", 0)
    channels = []
    mics = []
    for mic, e in files:
        x = load(OUT / e["path"], channels=True)
        for c in range(x.shape[1]):
            channels.append(x[:, c])
            mics.append(mic if x.shape[1] == 1 else f"{mic}.{c + 1}")
    n = min(len(c) for c in channels)
    audio = np.stack([c[:n] for c in channels], axis=1)  # samples × channels
    mono = audio.mean(axis=1)
    flux = onset_flux(stft_mag(mono))
    # A bar counts only if the take is audible where its notes are written: align.py can
    # accept a bar from a chord's tail or a lone matching onset.
    active = rms_db(mono) > rec["gate_db"]
    for b in rec["bars"]:
        if b.get("track"):
            cov = coverage(active, tracks[b["track"]]["notes"], score["bars"][b["played"]],
                           b["offset_s"])
            b["coverage"] = round(cov, 3)
            if cov < MIN_COVERAGE:
                b["rejected"] = f"coverage {cov:.2f}"
                b["track"] = None
    # Where the bar shift changes, two tab bars can claim the same audio (a repeated riff fits
    # both). Every stretch of audio is used once, by the bar that matches it best.
    def quality(b):
        c = next((c for c in b.get("candidates", []) if c["track"] == b["track"]), {})
        return c.get("pitch", 0) + 0.5 * c.get("onset_f1", 0)

    claimed = []
    for b in sorted((b for b in rec["bars"] if b.get("track")), key=quality, reverse=True):
        sb = score["bars"][b["played"]]
        a0, a1 = sb["start_s"] + b["offset_s"], sb["end_s"] + b["offset_s"]
        if a0 < 0 or a1 > n / SR:
            b["rejected"] = "bar not completely inside the recording"
            b["track"] = None
        elif any(min(a1, c1) - max(a0, c0) > 0.005 for c0, c1 in claimed):
            b["rejected"] = "audio used by a better-matching bar"
            b["track"] = None
        else:
            claimed.append((a0, a1))
    bar_status = {b["played"]: b for b in rec["bars"]}
    count = 0
    k = 0
    for track, rbars in runs(rec["bars"]):
        notes_all = tracks[track]["notes"]
        tr = tracks[track]
        offset = rbars[0]["offset_s"]
        for group in cut(rbars, score["bars"]):
            first, last = group[0]["played"], group[-1]["played"]
            s0 = score["bars"][first]["start_s"] + offset
            s1 = score["bars"][last]["end_s"] + offset
            w0 = max(s0 - MARGIN, 0.0)
            w1 = min(s1 + MARGIN, n / SR)
            a, b = int(round(w0 * SR)), int(round(w1 * SR))
            clip = audio[a:b]
            t0 = a / SR
            sel = [x for x in notes_all
                   if x["start_s"] + offset < w1 and x["end_s"] + offset > w0]
            written = [x["start_s"] + offset for x in sel]
            perf = performed_onsets(flux, written)
            notes = [note_record(dict(x, start_s=x["start_s"] + offset,
                                      end_s=x["end_s"] + offset), t0, transpose, p)
                     for x, p in zip(sel, perf)]
            core_notes = [x for x in sel if s0 - 1e-6 <= x["start_s"] + offset < s1]
            if not core_notes:
                continue
            # Context margins are only clean if the neighbouring bars are this track too.
            before = bar_status.get(first - 1, {})
            after = bar_status.get(last + 1, {})
            seg_id = f"{sid}__{take}__{k:03d}"
            k += 1
            d = out_root / instrument / split
            d.mkdir(parents=True, exist_ok=True)
            sf.write(d / f"{seg_id}.flac", clip, SR, subtype="PCM_24")
            peak = float(np.abs(clip).max())
            rms = float(np.sqrt(np.mean(clip.astype(np.float64) ** 2)))
            bars_meta = []
            for g in group:
                sb = score["bars"][g["played"]]
                bars_meta.append({"played": g["played"], "bar": sb["bar"],
                                  "start": round(sb["start_s"] + offset - t0, 5),
                                  "end": round(sb["end_s"] + offset - t0, 5),
                                  "time_signature": sb["time_signature"], "qpm": sb["qpm"],
                                  "section": sb.get("section", ""),
                                  "onset_dev_ms_median": g.get("onset_dev_ms_median"),
                                  "pitch_fit": (g.get("candidates") or [{}])[0].get("pitch"),
                                  "coverage": g.get("coverage"),
                                  "onset_f1": (g.get("candidates") or [{}])[0].get("onset_f1")})
            meta = {
                "id": seg_id, "instrument": instrument, "split": split, "song": sid,
                "take": take, "performer": files[0][1].get("performer") or None,
                "gp_track": track, "audio": f"{seg_id}.flac", "sample_rate": SR,
                "channels": mics, "duration": round(len(clip) / SR, 5),
                "core": [round(s0 - t0, 5), round(s1 - t0, 5)],
                "source_offset_s": round(t0, 5),
                "context_before_clean": (before.get("track") == track
                                         and before.get("offset_s") == offset),
                "context_after_clean": (after.get("track") == track
                                        and after.get("offset_s") == offset),
                "bar_shift": rbars[0].get("bar_shift", 0), "take_offset_s": offset,
                "tuning": [p + transpose for p in tr["tuning"]],
                "capo": tr["capo"], "strings": len(tr["tuning"]),
                "transpose_vs_tab": transpose,
                "peak_dbfs": round(20 * np.log10(peak + 1e-12), 2),
                "rms_dbfs": round(20 * np.log10(rms + 1e-12), 2),
                "bars": bars_meta, "notes": notes,
            }
            save_json(d / f"{seg_id}.json", meta, indent=None)
            count += 1
    log("segments", sid, instrument, take, count)
    return count


def main():
    only = sys.argv[1:]
    cfg = config()
    out_root = OUT / "dataset"
    if not only and out_root.exists():
        shutil.rmtree(out_root)  # our own output only: rebuilt from scratch
    jobs = []
    for song in cfg["songs"]:
        sid = song["id"]
        if only and sid not in only:
            continue
        score = load_json(OUT / "songs" / sid / "score.timed.json")
        al = load_json(OUT / "songs" / sid / "alignment.json")
        for instrument, takes in al["instruments"].items():
            groups = take_groups(sid, instrument)
            for take, rec in takes.items():
                if rec.get("transpose", 0) != 0:
                    # Only fits the tab transposed (another capo or tuning): the fingering is
                    # unknown, so the take is left out.
                    log("skip", sid, instrument, take, "transposed", rec["transpose"])
                    continue
                jobs.append((cfg, sid, instrument, take, groups[take], rec, score, out_root))
    for sid in only:
        for old in out_root.glob(f"*/*/{sid}__*"):
            old.unlink()  # our own output for the songs being redone
    with Pool(6) as pool:
        pool.map(process_take, jobs)
    write_index(out_root, cfg)


def write_index(out_root, cfg):
    """<instrument>/<split>.jsonl from the segment files on disk (so partial runs keep the
    other songs)."""
    by = defaultdict(list)
    for p in sorted(out_root.glob("*/*/*.json")):
        if p.name.endswith(".render.json"):
            continue
        m = load_json(p)
        c0, c1 = m["core"]
        by[(m["instrument"], m["split"])].append(
            {k: m[k] for k in ["id", "instrument", "split", "song", "take", "performer",
                               "gp_track", "duration", "core", "strings", "peak_dbfs",
                               "rms_dbfs", "context_before_clean", "context_after_clean"]}
            | {"path": f"{m['instrument']}/{m['split']}/{m['audio']}",
               "notes": sum(1 for n in m["notes"] if c0 <= n["start"] < c1),
               "bars": [m["bars"][0]["played"], m["bars"][-1]["played"]]})
    for old in out_root.glob("*/*.jsonl"):
        old.unlink()
    for (instrument, split), entries in sorted(by.items()):
        with open(out_root / instrument / f"{split}.jsonl", "w", encoding="utf-8") as f:
            for e in entries:
                f.write(json.dumps(e, ensure_ascii=False) + "\n")
        log(instrument, split, cfg["instruments"][instrument]["description"], len(entries),
            "segments")


if __name__ == "__main__":
    main()
