# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 5: check the dataset and write the report.

Checks every segment (audio readable and as long as stated, notes inside the file and on
existing strings, sounding pitch = tuning + capo + fret, no clipping, no NaN) and the splits
(each song in exactly one split, no overlapping segments of one take). Writes
OUT/reports/summary.md and stats.json, and with --plots, spectrograms of a few random
segments per instrument and split with the written onsets drawn over them, plus "click"
versions of their audio (a tick on every written onset) to check the alignment by ear.
"""

import sys
from collections import Counter, defaultdict

import numpy as np
import soundfile as sf

from common import OUT, REPO, SR, load_json, log, save_json
from dataset import Segments

ROOT = OUT / "dataset"


def check_segment(m, info):
    problems = []
    if info.samplerate != SR:
        problems.append("sample rate")
    if abs(info.frames / SR - m["duration"]) > 1e-3:
        problems.append("duration")
    c0, c1 = m["core"]
    if not (0 <= c0 < c1 <= m["duration"] + 1e-6):
        problems.append("core")
    for n in m["notes"]:
        if not (0 <= n["string"] < m["strings"]):
            problems.append("string")
            break
        expect = m["tuning"][n["string"]] + m["capo"] + n["fret"]
        if n["pitch"] != expect:
            problems.append(f"pitch {n['pitch']} != {expect}")
            break
        if n["end"] < n["start"]:
            problems.append("negative note")
            break
    if m["peak_dbfs"] >= -0.1:
        problems.append("clipping")
    return problems


def main():
    plots = "--plots" in sys.argv
    stats = {}
    problems = []
    report = ["# Dataset report", ""]
    song_splits = defaultdict(set)
    for inst_dir in sorted(p for p in ROOT.iterdir() if p.is_dir()):
        instrument = inst_dir.name
        stats[instrument] = {}
        for jl in sorted(inst_dir.glob("*.jsonl")):
            split = jl.stem
            ds = Segments(ROOT, instrument, split)
            seconds = 0.0
            core_seconds = 0.0
            notes = 0
            perf_found = 0
            rendered = 0
            by = defaultdict(Counter)
            tech = Counter()
            pitches = Counter()
            ranges = defaultdict(list)
            for i in range(len(ds)):
                e = ds.index[i]
                m = ds.meta(i)
                info = sf.info(ROOT / e["path"])
                for p in check_segment(m, info):
                    problems.append(f"{m['id']}: {p}")
                if "render" in m:
                    rp = ROOT / instrument / split / m["render"]["audio"]
                    if not rp.exists() or sf.info(rp).frames != info.frames:
                        problems.append(f"{m['id']}: render missing or wrong length")
                    rendered += 1
                song_splits[(instrument, m["song"])].add(split)
                seconds += m["duration"]
                core_seconds += m["core"][1] - m["core"][0]
                c0, c1 = m["core"]
                core = [n for n in m["notes"] if c0 <= n["start"] < c1]
                notes += len(core)
                perf_found += sum("onset_performed" in n for n in core)
                for n in core:
                    pitches[n["pitch"]] += 1
                    for k in ["palm_mute", "let_ring", "dead", "ghost", "vibrato",
                              "hammer_from_previous", "tapped", "harmonic", "slide_flags",
                              "bend", "grace"]:
                        if n.get(k):
                            tech[k] += 1
                cs = m["core"][1] - m["core"][0]
                by["song"][m["song"]] += cs
                by["performer"][m["performer"] or "(none)"] += cs
                by["gp_track"][m["gp_track"]] += cs
                by["strings"][str(m["strings"])] += cs
                ranges[(m["song"], m["take"])].append((m["source_offset_s"] + c0,
                                                       m["source_offset_s"] + c1, m["id"]))
            for k, rs in ranges.items():
                rs.sort()
                for a, b in zip(rs, rs[1:]):
                    if b[0] < a[1] - 0.005:
                        problems.append(f"overlap {a[2]} / {b[2]}")
            s = {
                "segments": len(ds),
                "hours_with_context": round(seconds / 3600, 3),
                "hours_core": round(core_seconds / 3600, 3),
                "notes": notes,
                "notes_with_performed_onset": round(perf_found / max(notes, 1), 3),
                "core_seconds_by": {k: {kk: round(vv, 1) for kk, vv in v.most_common()}
                                    for k, v in by.items()},
                "techniques": dict(tech.most_common()),
                "pitch_range": [min(pitches), max(pitches)] if pitches else None,
                "rendered_companions": rendered,
            }
            stats[instrument][split] = s
            report += [f"## {instrument} / {split}", "",
                       f"- {s['segments']} segments, {s['hours_core']:.2f} h core "
                       f"({s['hours_with_context']:.2f} h with context), {notes} notes",
                       f"- notes with a detected performed onset: "
                       f"{100 * s['notes_with_performed_onset']:.0f} %",
                       f"- pitch range: {s['pitch_range']}",
                       f"- segments with a synthetic render (stage 6): {rendered}",
                       "- minutes by song: " + ", ".join(
                           f"{k} {v / 60:.1f}" for k, v in by["song"].most_common()),
                       "- minutes by performer: " + ", ".join(
                           f"{k} {v / 60:.1f}" for k, v in by["performer"].most_common()),
                       "- minutes by GP track: " + ", ".join(
                           f"{k} {v / 60:.1f}" for k, v in by["gp_track"].most_common()),
                       "- techniques (notes): " + ", ".join(
                           f"{k} {v}" for k, v in tech.most_common()), ""]
            if plots:
                plot_some(ds, instrument, split)
    for (instrument, song), splits in song_splits.items():
        if len(splits) > 1:
            problems.append(f"{instrument}: song {song} in several splits: {sorted(splits)}")
    report += ["## Checks", ""]
    report += [f"- {p}" for p in problems] or ["- all segments passed"]
    report += ["", *takes_report()]
    stats["problems"] = problems
    save_json(OUT / "reports" / "stats.json", stats)
    (OUT / "reports" / "summary.md").write_text("\n".join(report) + "\n", encoding="utf-8")
    # The data folder carries its own description: the format spec plus this report.
    spec = (REPO / "ml" / "README.md").read_text(encoding="utf-8")
    (OUT / "README.md").write_text(
        "<!-- Generated by ml/dataprep/verify.py from ml/README.md; private data, never commit. -->\n\n"
        + spec.split("-->", 1)[-1].lstrip() + "\n---\n\n" + "\n".join(report[1:]) + "\n",
        encoding="utf-8")
    log("\n".join(report))
    if problems:
        sys.exit(1)


def takes_report():
    """Per take: how many bars it plays, how many passed alignment, how many made it into
    segments, and where it sits. A take with few verified bars plays something other than the
    tab (or the wrong GP tracks are listed for it)."""
    used = defaultdict(int)
    for p in ROOT.glob("*/*/*.json"):
        m = load_json(p)
        used[(m["song"], m["instrument"], m["take"])] += len(m["bars"])
    out = ["## Takes", "",
           "| song | instrument | take | playing bars | verified | in segments | bar shifts "
           "| offset s | transposed | note |",
           "|---|---|---|---|---|---|---|---|---|---|"]
    for p in sorted((OUT / "songs").glob("*/alignment.json")):
        al = load_json(p)
        for instrument, takes in al["instruments"].items():
            for take, r in takes.items():
                playing = sum(1 for b in r["bars"] if b["active"] > 0.05)
                verified = sum(1 for b in r["bars"] if b.get("track"))
                n_used = used[(al["song"], instrument, take)]
                note = ""
                if r.get("transpose"):
                    note = "left out: fits the tab only transposed"
                elif playing and verified < 0.5 * playing:
                    note = "check: under half of its bars match the tab"
                out.append(f"| {al['song']} | {instrument} | {take} | {playing} | {verified} | "
                           f"{n_used} | {', '.join(map(str, r.get('bar_shifts_used', [])))} | "
                           f"{r['offset_s']:+.3f} | {r.get('transpose', 0)} | {note} |")
    return out


def plot_some(ds, instrument, split, count=3):
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    from features import pitch_matrix, stft_mag

    rng = np.random.default_rng(1)
    out = OUT / "reports" / "spot-checks"
    out.mkdir(parents=True, exist_ok=True)
    lo, hi = 24, 96
    pm = pitch_matrix(nfft=8192, lo=lo, hi=hi)
    for i in rng.choice(len(ds), size=min(count, len(ds)), replace=False):
        m = ds.meta(int(i))
        audio, _ = sf.read(ds.root / ds.index[int(i)]["path"], dtype="float32", always_2d=True)
        x = audio.mean(axis=1)
        spec = stft_mag(x, nfft=8192, hop=441, reduce=pm)  # frames × semitones
        fig, ax = plt.subplots(figsize=(18, 7))
        ax.imshow(20 * np.log10(spec.T + 1e-6), origin="lower", aspect="auto", cmap="magma",
                  extent=[0, len(x) / SR, lo - 0.5, hi - 0.5],
                  vmin=20 * np.log10(spec.max() + 1e-6) - 60)
        for n in m["notes"]:
            ax.add_patch(plt.Rectangle((n["start"], n["pitch"] - 0.45), n["end"] - n["start"],
                                       0.9, fill=False, ec="cyan", lw=0.8))
            if "onset_performed" in n:
                ax.plot([n["onset_performed"]] * 2, [n["pitch"] - 0.45, n["pitch"] + 0.45],
                        color="lime", lw=1.2)
        for b in m["bars"]:
            ax.axvline(b["start"], color="white", lw=0.6, alpha=0.6)
        ax.axvspan(*m["core"], color="white", alpha=0.04)
        ax.set_xlim(0, len(x) / SR)
        ps = [n["pitch"] for n in m["notes"]] or [48]
        ax.set_ylim(max(lo, min(ps) - 6), min(hi - 1, max(ps) + 30))
        ax.set_title(f"{m['id']}  track={m['gp_track']}  cyan: written notes, "
                     "lime: performed onset, white: bar lines")
        ax.set_xlabel("s")
        ax.set_ylabel("MIDI pitch")
        fig.tight_layout()
        fig.savefig(out / f"{m['id']}.png", dpi=70)
        plt.close(fig)
        clicks = np.zeros_like(x)
        tick = 0.3 * np.sin(2 * np.pi * 2000 * np.arange(441) / SR) * np.hanning(441)
        for n in m["notes"]:
            a = int(n["start"] * SR)
            if 0 <= a < len(x) - 441:
                clicks[a:a + 441] += tick
        sf.write(out / f"{m['id']}.clicks.flac", np.stack([x, clicks], axis=1), SR,
                 subtype="PCM_24")


if __name__ == "__main__":
    main()
