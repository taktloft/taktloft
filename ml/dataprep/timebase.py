# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 2b: put the tab's notes on the recording's clock.

The band recorded to the click of a Studio One project. Its tempo map usually equals the tab's,
but not always (a tab edited after the recording, ramps that Studio One stores as steps). So
note and bar times are recomputed from score positions (quarter notes) with the project's
tempo map: audio time = project_seconds(quarter + shift), where `shift` puts bar 1 of the tab
where the recording starts it (config "bar_offset", in bars; s04 starts 7 bars into its
project). The GP times are kept as `score_start_s` / `score_end_s`.

Reads OUT/songs/<song>/score.notes.json and the project's .song file; writes
OUT/songs/<song>/score.timed.json and timebase.json.
"""

import io
import re
import zipfile

import numpy as np

from common import DATA, OUT, config, load_json, log, save_json


def project_tempo_map(zip_path):
    """[(start quarter, end quarter, seconds per quarter)] of the project in the zip."""
    with zipfile.ZipFile(zip_path) as z:
        name = next(i.filename for i in z.infolist()
                    if i.filename.endswith(".song") and "/History/" not in i.filename)
        song = zipfile.ZipFile(io.BytesIO(z.read(name)))
        xml = song.read("Song/song.xml").decode("utf-8", "replace").replace("\n", " ")
    segs = []
    for s in re.findall(r"<TempoMapSegment([^/]*)/>", xml):
        d = dict(re.findall(r'(\w+)="([^"]*)"', s))
        segs.append((float(d.get("start", 0)), float(d["end"]), float(d["tempo"])))
    return segs, name


class Clock:
    def __init__(self, segs):
        self.segs = segs
        starts, secs = [], []
        t = 0.0
        for a, b, spq in segs:
            starts.append(a)
            secs.append(t)
            if b < 1e100:
                t += (b - a) * spq
        self.starts = np.array(starts)
        self.secs = np.array(secs)

    def seconds(self, q):
        i = max(int(np.searchsorted(self.starts, q, side="right")) - 1, 0)
        return float(self.secs[i] + (q - self.starts[i]) * self.segs[i][2])


def main():
    cfg = config()
    for song in cfg["songs"]:
        sid = song["id"]
        score = load_json(OUT / "songs" / sid / "score.notes.json")
        segs, project = project_tempo_map(DATA / cfg["projects_root"] / song["project"])
        clock = Clock(segs)
        bar_offset = song.get("bar_offset", 0)
        # The shift in quarters: bar_offset bars of the first bar's length.
        shift = bar_offset * score["bars"][0]["length_q"] if bar_offset else 0.0
        for b in score["bars"]:
            b["score_start_s"], b["score_end_s"] = b["start_s"], b["end_s"]
            b["start_s"] = clock.seconds(b["start_q"] + shift)
            b["end_s"] = clock.seconds(b["start_q"] + b["length_q"] + shift)
        for t in score["tracks"]:
            for n in t["notes"]:
                n["score_start_s"], n["score_end_s"] = n["start_s"], n["end_s"]
                if n.get("grace"):
                    # Graces keep their length in seconds, moved with their beat.
                    base = clock.seconds(n["start_q"] + shift)
                    length = n["score_end_s"] - n["score_start_s"]
                    if n["grace"] == "before":
                        n["start_s"], n["end_s"] = base - length, base
                    else:
                        n["start_s"], n["end_s"] = base, base + length
                else:
                    n["start_s"] = clock.seconds(n["start_q"] + shift)
                    n["end_s"] = clock.seconds(n["end_q"] + shift)
        drift = max(abs(b["start_s"] - b["score_start_s"] - (score["bars"][0]["start_s"]
                                                             - score["bars"][0]["score_start_s"]))
                    for b in score["bars"])
        score["timebase"] = {"project": project, "bar_offset": bar_offset, "shift_q": shift,
                             "max_drift_vs_tab_s": round(drift, 4)}
        save_json(OUT / "songs" / sid / "score.timed.json", score, indent=None)
        save_json(OUT / "songs" / sid / "timebase.json",
                  {"project": project, "tempo_map": [list(s) for s in segs],
                   "bar_offset": bar_offset, "shift_q": shift,
                   "max_drift_vs_tab_s": round(drift, 4)})
        log("timebase", sid, f"drift vs tab {drift:.3f} s")


if __name__ == "__main__":
    main()
