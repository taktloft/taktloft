# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the whole pipeline, or part of it, for all songs or some.

    python3 run.py                    # everything, all songs
    python3 run.py my-song            # one song (the dataset index is rebuilt from disk)
    python3 run.py --from align my-song   # from a stage on
    python3 run.py --no-render

Stages: extract, scores, timebase, align, segment, render, verify (see ../README.md).
"""

import argparse
import os
import subprocess
import sys
from pathlib import Path

STAGES = ["extract", "scores", "timebase", "align", "segment", "render", "verify"]
HERE = Path(__file__).resolve().parent


def main():
    ap = argparse.ArgumentParser(description="Prepare training data (ml/README.md)")
    ap.add_argument("songs", nargs="*", help="song ids (default: all)")
    ap.add_argument("--from", dest="first", choices=STAGES, default=STAGES[0])
    ap.add_argument("--to", dest="last", choices=STAGES, default=STAGES[-1])
    ap.add_argument("--no-render", action="store_true", help="skip the synthetic companions")
    ap.add_argument("--plots", action="store_true", help="spot-check plots in verify")
    args = ap.parse_args()
    stages = STAGES[STAGES.index(args.first): STAGES.index(args.last) + 1]
    env = dict(os.environ)
    # The stages use several processes; one BLAS thread pool per process is plenty.
    for k in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS"):
        env.setdefault(k, "2")
    for stage in stages:
        if stage == "render" and args.no_render:
            continue
        cmd = [sys.executable, str(HERE / f"{stage}.py")]
        if stage == "verify":
            cmd += ["--plots"] if args.plots else []
        else:
            cmd += args.songs
        print(f"== {stage}", flush=True)
        r = subprocess.run(cmd, env=env)
        if r.returncode != 0:
            sys.exit(f"{stage} failed (exit {r.returncode})")


if __name__ == "__main__":
    main()
