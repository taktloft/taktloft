# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Add a song to config/sources.json from a GP file and its recordings.

    python3 new_song.py --id my-song --gp "Tabs/My Song/My Song.gp" \\
        --source electric=Recording/my-song/guitar1.zip@player1 \\
        --source electric="Recording/my-song/Player 2 takes/"@player2 \\
        --source bass=Recording/my-song/bass.wav \\
        [--studio-one Recording/my-song/project.zip] [--clips] [--val] [--dry-run]

A source is a zip, a folder, an audio file or a glob; "@name" sets the performer. Paths are
stored relative to the data root when they are inside it. The script lists the tab's tracks,
picks the GP tracks each instrument may be playing (bass tracks for bass, acoustic for
acoustic, the other guitar tracks for electric; change "tracks" in the config if that is
wrong), shows how the files group into takes, and writes the entry. Then run
`python3 run.py <id>`. Ids are lower-case title slugs, e.g. "my-song".
"""

import argparse
import json
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

from common import DATA, OUT, REPO, guess_tracks, normalize, save_json, slug
from extract import source_files, take_and_channel

CONFIG = OUT / "config" / "sources.json"


def relative(path, root):
    p = Path(path).expanduser()
    if not p.is_absolute():
        return str(p)
    try:
        return str(p.resolve().relative_to(Path(root).resolve()))
    except ValueError:
        return str(p)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--id", required=True, help="song id: a lower-case slug of the title, e.g. my-song (no '__')")
    ap.add_argument("--gp", required=True, help="the Guitar Pro file the parts were played from")
    ap.add_argument("--source", action="append", default=[], metavar="INSTRUMENT=PATH[@PERFORMER]",
                    help="recordings of one instrument (repeatable)")
    ap.add_argument("--studio-one", metavar="PATH",
                    help="the Studio One project (zip or .song) whose click the band played to; "
                         "default: the tab's own tempo")
    ap.add_argument("--clips", action="store_true",
                    help="the files don't share one timeline (loose clips): place each on its own")
    ap.add_argument("--val", action="store_true", help="hold this song out for validation")
    ap.add_argument("--replace", action="store_true", help="replace an entry with the same id")
    ap.add_argument("--dry-run", action="store_true", help="only show what would be written")
    args = ap.parse_args()

    if CONFIG.exists():
        raw = json.loads(CONFIG.read_text(encoding="utf-8"))
    else:
        raw = {"version": 2, "data_root": str(DATA), "songs": [],
               "splits": {"val": {}}, "take_name_strip": [], "track_name_hints": {}}
    root = raw.get("data_root", DATA)
    if any(s["id"] == args.id for s in raw["songs"]) and not args.replace:
        sys.exit(f"{args.id} is already in the config (use --replace)")

    sources = defaultdict(list)
    for spec in args.source:
        if "=" not in spec:
            sys.exit(f"--source {spec!r}: expected INSTRUMENT=PATH[@PERFORMER]")
        instrument, rest = spec.split("=", 1)
        path, _, performer = rest.rpartition("@") if "@" in rest else (rest, "", "")
        entry = {"path": relative(path, root)}
        if performer:
            entry["performer"] = performer
        sources[instrument].append(entry)
    if not sources:
        sys.exit("give at least one --source")

    gp = relative(args.gp, root)
    gp_abs = Path(gp) if Path(gp).is_absolute() else Path(root) / gp
    if not gp_abs.exists():
        sys.exit(f"not found: {gp_abs}")
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "gpnotes"], cwd=REPO, check=True)
    notes = json.loads(subprocess.run([str(REPO / "target" / "release" / "gpnotes"), str(gp_abs)],
                                      capture_output=True, text=True, check=True).stdout)
    print(f"{notes['title'] or gp_abs.name}: {len(notes['bars'])} bars, "
          f"{notes['duration_s']:.0f} s")
    for t in notes["tracks"]:
        if t["kind"] == "fretted" and t["notes"]:
            print(f"  track {t['index']:2d}  {t['name']!r:28s} {t['gp_type']:18s} "
                  f"{len(t['tuning'])} strings, {len(t['notes'])} notes")

    song = {"id": args.id, "gp": gp, "sources": dict(sources),
            "tracks": {i: guess_tracks(notes["tracks"], i) for i in sources}}
    if args.studio_one:
        song["clock"] = {"studio_one": relative(args.studio_one, root)}
    if args.clips:
        song["shared_timeline"] = False
    for i, names in song["tracks"].items():
        print(f"{i}: may play {names or 'NOTHING: set tracks by hand'}")

    raw["songs"] = [s for s in raw["songs"] if s["id"] != args.id] + [song]
    if args.val:
        for i in sources:
            raw.setdefault("splits", {}).setdefault("val", {}).setdefault(i, []).append(args.id)

    # Preview the takes (this also checks the paths and instruments).
    cfg = normalize(raw)
    for instrument, srcs in next(x for x in cfg["songs"] if x["id"] == args.id)["sources"].items():
        takes = defaultdict(list)
        for src in srcs:
            performer = slug(src.get("performer", ""))
            for label, _, _ in source_files(cfg, src):
                take, channel = take_and_channel(cfg, instrument, label, performer)
                takes[take].append(channel)
        print(f"{instrument}: {sum(len(v) for v in takes.values())} files → {len(takes)} takes")
        for take, chans in sorted(takes.items()):
            print(f"    {take}  ({', '.join(chans)})")

    if args.dry_run:
        print("dry run: config not written")
        return
    save_json(CONFIG, raw)
    print(f"written: {CONFIG}\nnext: python3 run.py {args.id}")


if __name__ == "__main__":
    main()
