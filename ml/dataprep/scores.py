# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 2: export each song's tab with tools/gpnotes to OUT/songs/<song>/score.notes.json."""

import shutil
import subprocess

from common import DATA, OUT, REPO, config, log


def main():
    exe = REPO / "target" / "release" / "gpnotes"
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "gpnotes"], cwd=REPO, check=True)
    cfg = config()
    for song in cfg["songs"]:
        gp = DATA / cfg["tabs_root"] / song["gp"]
        dest = OUT / "songs" / song["id"]
        dest.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(gp, dest / "score.gp")
        with open(dest / "score.notes.json", "w", encoding="utf-8") as f:
            subprocess.run([str(exe), str(gp)], stdout=f, check=True)
        log("score", song["id"])


if __name__ == "__main__":
    main()
