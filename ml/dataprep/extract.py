# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
"""Stage 1: extract the edited stems listed in config/sources.json.

Writes OUT/staging/<song>/<instrument>/<take>.wav (bit-exact copies of the WAVs in the zips)
and OUT/staging/inventory.json. Never modifies anything under Recording/ or Tabs/.
"""

import hashlib
import re
import shutil
import zipfile

from common import DATA, OUT, config, log, save_json, slug


def performer_of(cfg, instrument, zip_name):
    for key, pid in cfg["performers"].get(instrument, {}).items():
        if key == "*" or key in zip_name:
            return pid
    return "unknown"


def take_name(cfg, instrument, zip_name, member):
    """A short take id from the file names: performer, part and number (e.g.
    '<performer>-rhythm-3'); for the acoustic guitar, side, number and mic (e.g. 'l1-body')."""
    base = member.rsplit("/", 1)[-1].rsplit(".", 1)[0]
    base = base.split(" - ")[-1]
    if instrument == "acoustic":
        m = re.search(r"C414 (Body|Fret)\s*([LR])?\s*(\d)?", base)
        if not m:
            raise ValueError(f"unexpected acoustic file {member}")
        mic, side, num = m.group(1).lower(), m.group(2) or "", m.group(3) or ""
        return f"{(side + num).lower() or 'take'}-{mic}"
    performer = performer_of(cfg, instrument, zip_name)
    words = slug(base)
    # Words in the file names that say nothing about the part (names, song titles, "DI").
    for junk in cfg.get("take_name_strip", []):
        words = words.replace(junk, "")
    words = words.replace("-di", "")
    return f"{performer}-{words}".strip("-")


def main():
    cfg = config()
    root = DATA / cfg["edited_root"]
    inventory = []
    for song in cfg["songs"]:
        for instrument, zips in song["zips"].items():
            for zname in zips:
                with zipfile.ZipFile(root / zname) as z:
                    for info in z.infolist():
                        if info.is_dir() or not info.filename.lower().endswith(".wav"):
                            continue
                        take = take_name(cfg, instrument, zname, info.filename)
                        dest = OUT / "staging" / song["id"] / instrument / f"{take}.wav"
                        dest.parent.mkdir(parents=True, exist_ok=True)
                        if not dest.exists() or dest.stat().st_size != info.file_size:
                            log("extract", song["id"], instrument, take)
                            with z.open(info) as src, open(dest, "wb") as dst:
                                shutil.copyfileobj(src, dst, 1 << 20)
                        h = hashlib.sha1()
                        with open(dest, "rb") as f:
                            for chunk in iter(lambda: f.read(1 << 22), b""):
                                h.update(chunk)
                        inventory.append({
                            "song": song["id"], "instrument": instrument, "take": take,
                            "performer": performer_of(cfg, instrument, zname),
                            "path": str(dest.relative_to(OUT)),
                            "source_zip": zname, "source_member": info.filename,
                            "bytes": info.file_size, "sha1": h.hexdigest(),
                        })
    takes = {}
    for e in inventory:
        k = (e["song"], e["instrument"], e["take"])
        if k in takes:
            raise SystemExit(f"duplicate take id {k}")
        takes[k] = e
    save_json(OUT / "staging" / "inventory.json", inventory)
    log(f"{len(inventory)} files")


if __name__ == "__main__":
    main()
