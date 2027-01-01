#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts the sounds the installers ship into apps/desktop/sounds/, which git ignores: they are
# large and never committed.
#
#   1. The SoundFont (MuseScore General 0.2, SF3, MIT; ~38 MB; plan §12.6), downloaded from
#      MuseScore's mirror.
#   2. The drum kit (Taktloft Rock Kit, built from MuldjordKit3, CC BY 4.0; ADR 0006), built by
#      tools/kitbuild and published as a release asset of this repository.
#
# Each file is used if it is already there and matches its pinned SHA-256; otherwise it is
# fetched and checked.
#
#   scripts/fetch-sounds.sh [--no-kit] [LOCAL_FONT_COPY]
#
# With LOCAL_FONT_COPY, that file is copied instead of downloading the SoundFont (same hash).
# The kit comes from, in this order: the file in sounds/, the file named in
# TAKTLOFT_KIT_SOURCE (e.g. the output of kitbuild, same hash), the release asset
# $kit_tag of $kit_repo (a plain download from this public repository: no `gh`, no token).
# --no-kit skips the kit with a warning (the app then has no drum sounds of its own).
# Works in Git Bash on Windows too (curl and sha256sum come with it).

set -euo pipefail

url=https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/MuseScore_General.sf3
sha256=5b85b6c2c61d10b2b91cddd41efcce7b25cd31c8271d511c73afafbef20b6fa3

kit_repo=taktloft/taktloft
kit_tag=kit-rock-1
kit_file=Taktloft_Rock_Kit.zip
kit_sha256=668b5cfc0de1f2d0bbf2f2be6853e1412ccebfbb8513f24136f05c07e71134ef

# Git for Windows' curl checks certificates against its own CA bundle, which can be out of
# date (or lack a CA that antivirus or a company proxy adds); Windows' store has them.
case "$(uname -s)" in
MINGW* | MSYS* | CYGWIN*) export CURL_SSL_BACKEND="${CURL_SSL_BACKEND:-schannel}" ;;
esac

with_kit=1
if [ "${1:-}" = "--no-kit" ]; then
    with_kit=0
    shift
fi

dir="$(cd "$(dirname "$0")/.." && pwd)/sounds"
target="$dir/MuseScore_General.sf3"
kit_target="$dir/$kit_file"

matches() { # file hash
    [ -f "$1" ] && [ "$(sha256sum "$1" | cut -d' ' -f1)" = "$2" ]
}

mkdir -p "$dir"

if matches "$target" "$sha256"; then
    echo "SoundFont present: $target"
else
    partial="$target.part"
    if [ $# -ge 1 ]; then
        cp "$1" "$partial"
    else
        echo "Downloading $url"
        curl --fail --location --silent --show-error --retry 3 --output "$partial" "$url"
    fi
    if ! matches "$partial" "$sha256"; then
        echo "error: SHA-256 of the SoundFont is not $sha256" >&2
        rm -f "$partial"
        exit 1
    fi
    mv "$partial" "$target"
    echo "SoundFont ready: $target"
fi

if [ "$with_kit" = 0 ]; then
    echo "warning: --no-kit: the drum kit is not fetched; the app will have no kit" >&2
    exit 0
fi

if matches "$kit_target" "$kit_sha256"; then
    echo "Drum kit present: $kit_target"
    exit 0
fi

partial="$kit_target.part"
rm -f "$partial"
if [ -n "${TAKTLOFT_KIT_SOURCE:-}" ]; then
    cp "$TAKTLOFT_KIT_SOURCE" "$partial"
else
    echo "Downloading $kit_file from release $kit_tag of $kit_repo"
    # Not `gh release download`: it needs GitHub's GraphQL API, which cloud sessions refuse.
    curl --fail --location --silent --show-error --retry 3 --output "$partial" \
        "https://github.com/$kit_repo/releases/download/$kit_tag/$kit_file"
fi
if ! matches "$partial" "$kit_sha256"; then
    echo "error: SHA-256 of the drum kit is not $kit_sha256" >&2
    rm -f "$partial"
    exit 1
fi
mv "$partial" "$kit_target"
echo "Drum kit ready: $kit_target"
