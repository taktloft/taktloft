# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 2: export each song's tab with tools/gpnotes to OUT/songs/<song>/score.notes.json."""

import shutil
import subprocess
import sys

from common import OUT, REPO, config, load_json, log, resolve


def main():
    exe = REPO / "target" / "release" / "gpnotes"
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "gpnotes"], cwd=REPO, check=True)
    only = sys.argv[1:]
    cfg = config()
    for song in cfg["songs"]:
        if only and song["id"] not in only:
            continue
        gp = resolve(cfg, song["gp"])
        dest = OUT / "songs" / song["id"]
        dest.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(gp, dest / "score.gp")
        with open(dest / "score.notes.json", "w", encoding="utf-8") as f:
            subprocess.run([str(exe), str(gp)], stdout=f, check=True)
        fretted = [t["name"] for t in load_json(dest / "score.notes.json")["tracks"]
                   if t["kind"] == "fretted" and t["notes"]]
        log("score", song["id"], "fretted tracks with notes:", ", ".join(fretted))


if __name__ == "__main__":
    main()
