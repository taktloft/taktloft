#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts the SoundFont the installers ship (MuseScore General 0.2, SF3, MIT; plan §12.6) into
# apps/desktop/sounds/, which git ignores: it is ~38 MB and never committed. Downloads it from
# MuseScore's mirror unless it is already there, and checks it against the pinned SHA-256.
#
#   scripts/fetch-sounds.sh [LOCAL_COPY]
#
# With LOCAL_COPY, that file is copied instead of downloading (it must have the same hash).
# Works in Git Bash on Windows too (curl and sha256sum come with it).

set -euo pipefail

url=https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/MuseScore_General.sf3
sha256=5b85b6c2c61d10b2b91cddd41efcce7b25cd31c8271d511c73afafbef20b6fa3

dir="$(cd "$(dirname "$0")/.." && pwd)/sounds"
target="$dir/MuseScore_General.sf3"

matches() {
    [ -f "$1" ] && [ "$(sha256sum "$1" | cut -d' ' -f1)" = "$sha256" ]
}

if matches "$target"; then
    echo "SoundFont present: $target"
    exit 0
fi

mkdir -p "$dir"
partial="$target.part"
if [ $# -ge 1 ]; then
    cp "$1" "$partial"
else
    echo "Downloading $url"
    curl --fail --location --silent --show-error --retry 3 --output "$partial" "$url"
fi
if ! matches "$partial"; then
    echo "error: SHA-256 of the SoundFont is not $sha256" >&2
    rm -f "$partial"
    exit 1
fi
mv "$partial" "$target"
echo "SoundFont ready: $target"
