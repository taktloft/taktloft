#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds the handbook of one release and packs it for the Pages deployment (#594, #256).
#
#   scripts/package-handbook.sh <tag> <prerelease|stable> [output folder]
#
# <tag> is the release's tag (v1.2.3 or v1.3.0-rc1). The installation page links to the
# installers at this tag, so it needs its leading v (#958). The result,
# <output folder>/handbook-v<version>.zip (default: target/handbook), holds:
#
#   manifest.json   {"version", "folder", "prerelease", "root"}: what the deploy workflow reads
#   v<version>/     the handbook built to be served under /v<version>/ (every version keeps this)
#   root/           only for a stable release: the same handbook built for the site root, which
#                   the deploy workflow serves as "latest stable" while this is the newest one
#
# A page can't be moved between folders after the build (every link and asset path carries the
# base, handbook/astro.config.mjs), so each place a handbook is served gets its own build.
# The What's new page is written by the build itself (scripts/whats-new.mjs, #665) from the
# entries and the release tags: a stable version is its first section, and nothing is
# committed when a release is published. It needs the tags (a checkout with fetch-depth: 0),
# and HANDBOOK_VERSION, set below, tells it which version this is.

set -euo pipefail
cd "$(dirname "$0")/.."

tag="${1:?usage: package-handbook.sh <tag> <prerelease|stable> [output folder]}"
kind="${2:?usage: package-handbook.sh <tag> <prerelease|stable> [output folder]}"
out="${3:-target/handbook}"

version="${tag#v}"
if ! [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
    echo "package-handbook: '$tag' is not a release tag (v1.2.3 or v1.3.0-rc1)" >&2
    exit 1
fi
case "$kind" in
    prerelease | stable) ;;
    *)
        echo "package-handbook: the second argument is 'prerelease' or 'stable', not '$kind'" >&2
        exit 1
        ;;
esac

# A tag with a suffix (v1.2.3-beta.1) is never the latest stable version, even when the release
# isn't marked as a pre-release: it is packed as one, so a slip can't take over the site root.
if [ "$kind" = stable ] && [[ "$version" == *-* ]]; then
    echo "package-handbook: '$tag' has a pre-release suffix: packing it as a pre-release" >&2
    kind=prerelease
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/pack" "$out"

build() { # base, folder
    rm -rf handbook/dist
    HANDBOOK_VERSION="$version" HANDBOOK_BASE="$1" ./build.sh --ci handbook
    mv handbook/dist "$work/pack/$2"
}

build "/v$version" "v$version"
root=false
if [ "$kind" = stable ]; then
    build "" root
    root=true
fi

cat >"$work/pack/manifest.json" <<JSON
{
  "version": "$version",
  "folder": "v$version",
  "prerelease": $([ "$kind" = prerelease ] && echo true || echo false),
  "root": $root
}
JSON

zip_path="$(cd "$out" && pwd)/handbook-v$version.zip"
rm -f "$zip_path"
(cd "$work/pack" && zip -qr "$zip_path" .)
echo "package-handbook: $zip_path ($(du -h "$zip_path" | cut -f1))"
