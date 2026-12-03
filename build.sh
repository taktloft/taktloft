#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds Taktloft from any folder: name what you want, and everything it needs is built
# first, each step once. build.ps1 is the same for Windows PowerShell; keep the two in step.
# CI calls these scripts too (.github/workflows/ci.yml, release.yml).
#
#   ./build.sh desktop               # UI, then the desktop app
#   ./build.sh installer             # UI and sounds, then the installers for this system
#   ./build.sh check                 # everything that must pass before a merge (CLAUDE.md)
#   ./build.sh --help                # all targets and options

set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
cd "$root"

usage() {
    cat <<'EOF'
Usage: ./build.sh [OPTIONS] TARGET...

Targets (each builds what it needs first):
  ui          npm dependencies, type check and build of ui/ (ui/dist)
  handbook    the user handbook (handbook/dist), with every link checked
  sounds      download the SoundFont and drum kit into apps/desktop/sounds when missing
              (checked against their SHA-256; the kit needs gh), and copy them next
              to the app in target/<profile>/sounds
  desktop     the desktop app, target/<profile>/taktloft-desktop, with its
              sounds next to it                                             needs: ui, sounds
  installer   the installers for this system (Linux: .deb and AppImage),
              with the SoundFont and drum kit inside                        needs: ui, sounds
  tools       the developer tools in tools/ (gpstat, devserver, ...)
  fmt         cargo fmt (with --ci: only check)
  clippy      cargo clippy on the workspace, warnings are errors            needs: ui
  test        cargo test on the workspace (imports bench/corpus too)        needs: ui
  docgen      the handbook's generated pages are current, and app changes
              since --base come with handbook changes or a Docs: trailer
  deny        cargo deny check: licences and security advisories
  uitest      browser tests against tools/devserver: keyboard layouts, the
              page view and downloads (needs Chromium or Chrome)            needs: ui

Groups:
  all         ui handbook desktop
  check       fmt clippy test docgen deny uitest: what must pass before a merge
  ci          what the Linux CI job runs: check and handbook, without deny

Options:
  --debug           debug instead of release build (desktop, installer, tools, sounds)
  --ci              always run npm ci, and only check formatting (default when CI=true)
  --bundles LIST    installer formats, e.g. deb or deb,appimage (default: all for this system)
  --version X.Y.Z   version number of the installers (default: tauri.conf.json)
  --no-kit          leave out the drum kit (sounds, installer)
  --base REF        compare against REF for the Docs: trailer check (default: origin/main)
  -h, --help        this help
EOF
}

# --- Options ---------------------------------------------------------------------------

profile=release
ci=0
[ "${CI:-}" = true ] && ci=1
bundles=""
version=""
no_kit=0
base=origin/main
targets=()

while [ $# -gt 0 ]; do
    case "$1" in
    --debug) profile=debug ;;
    --ci) ci=1 ;;
    --bundles) bundles="${2:?--bundles needs a value}"; shift ;;
    --version) version="${2:?--version needs a value}"; shift ;;
    --no-kit) no_kit=1 ;;
    --base) base="${2:?--base needs a value}"; shift ;;
    -h | --help) usage; exit 0 ;;
    -*) echo "build.sh: unknown option $1 (see --help)" >&2; exit 2 ;;
    *) targets+=("$1") ;;
    esac
    shift
done

if [ ${#targets[@]} -eq 0 ]; then
    usage
    exit 2
fi

cargo_profile=()
[ "$profile" = release ] && cargo_profile=(--release)
out="$root/target/$profile"

# --- Helpers -----------------------------------------------------------------------------

summary=()

say() { printf '\n\033[1;36m== %s\033[0m\n' "$*"; }

# npm ci only when node_modules is missing or older than package-lock.json (npm writes
# node_modules/.package-lock.json on every install), or always with --ci.
npm_deps() { # folder
    local lock="$1/package-lock.json" installed="$1/node_modules/.package-lock.json"
    if [ "$ci" = 1 ] || [ ! -f "$installed" ] || [ "$lock" -nt "$installed" ]; then
        (cd "$1" && npm ci --no-audit --no-fund)
    else
        echo "$1/node_modules is up to date (npm ci skipped)"
    fi
}

find_chromium() {
    if [ -n "${CHROMIUM:-}" ]; then
        echo "$CHROMIUM"
        return
    fi
    local c
    for c in chromium chromium-browser google-chrome google-chrome-stable; do
        if command -v "$c" >/dev/null 2>&1; then
            command -v "$c"
            return
        fi
    done
    echo "build.sh: no Chromium or Chrome found; set CHROMIUM to its path" >&2
    return 1
}

# Starts a fresh devserver (each test changes the song), runs one browser test against it.
# Arguments after the port go to the devserver.
browser_test() { # script port [devserver arguments...]
    local script=$1 port=$2
    shift 2
    local server_args=(--port "$port" --ui ui/dist "$@")
    [ -f apps/desktop/sounds/MuseScore_General.sf3 ] &&
        server_args+=(--soundfont apps/desktop/sounds/MuseScore_General.sf3)
    ./target/debug/devserver "${server_args[@]}" &
    local pid=$!
    local ok=0 i
    for i in $(seq 1 60); do
        if curl -fs "http://127.0.0.1:$port/" >/dev/null 2>&1; then ok=1; break; fi
        sleep 0.5
    done
    local status=0
    if [ "$ok" = 1 ]; then
        (cd ui && CHROMIUM="$chromium" node "scripts/$script" "http://127.0.0.1:$port/") || status=$?
    else
        echo "build.sh: devserver did not start on port $port" >&2
        status=1
    fi
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    return "$status"
}

# --- Targets -----------------------------------------------------------------------------

deps() {
    case "$1" in
    clippy | test | uitest) echo ui ;;
    desktop | installer) echo ui sounds ;;
    all) echo ui handbook desktop ;;
    check) echo fmt clippy test docgen deny uitest ;;
    ci) echo ui handbook fmt clippy test docgen uitest ;;
    esac
}

run_target() {
    case "$1" in
    ui)
        npm_deps ui
        (cd ui && npm run build)
        ;;
    handbook)
        npm_deps handbook
        (cd handbook && npm run build)
        ;;
    sounds)
        local args=()
        [ "$no_kit" = 1 ] && args+=(--no-kit)
        bash apps/desktop/scripts/fetch-sounds.sh "${args[@]}"
        mkdir -p "$out/sounds"
        local f
        for f in apps/desktop/sounds/*.sf3 apps/desktop/sounds/*.zip; do
            [ -f "$f" ] || continue
            cmp -s "$f" "$out/sounds/$(basename "$f")" || cp "$f" "$out/sounds/"
        done
        echo "Sounds next to the app: $out/sounds"
        ;;
    desktop)
        cargo build "${cargo_profile[@]}" -p taktloft-desktop
        echo "App: $out/taktloft-desktop"
        ;;
    installer)
        npm_deps apps/desktop
        local args=(--config tauri.bundle.json)
        [ -n "$version" ] && args+=(--config "{\"version\": \"$version\"}")
        args+=(--bundles "${bundles:-deb,appimage}")
        [ "$profile" = debug ] && args+=(--debug)
        (cd apps/desktop && npx tauri build "${args[@]}")
        echo "Installers in $out/bundle/"
        ;;
    tools)
        local t p=()
        for t in tools/*/; do p+=(-p "$(basename "$t")"); done
        cargo build "${cargo_profile[@]}" "${p[@]}"
        ;;
    fmt)
        if [ "$ci" = 1 ]; then cargo fmt --all --check; else cargo fmt --all; fi
        ;;
    clippy) cargo clippy --workspace --all-targets -- -D warnings ;;
    test) cargo test --workspace ;;
    docgen)
        cargo run -q -p docgen -- check
        cargo run -q -p docgen -- trailers "$base" HEAD
        ;;
    deny) cargo deny check ;;
    uitest)
        chromium="$(find_chromium)"
        cargo build -p devserver
        browser_test keyboard.mjs 8317
        browser_test pageview.mjs 8326
        browser_test downloads.mjs 8327 --demo --fake-downloads
        browser_test audioexport.mjs 8328 --demo
        ;;
    all | check | ci) ;;
    *)
        echo "build.sh: unknown target '$1' (see --help)" >&2
        exit 2
        ;;
    esac
}

# --- Run ---------------------------------------------------------------------------------

declare -A done_
visit() {
    local t=$1 d
    [ -n "${done_[$t]:-}" ] && return
    done_[$t]=1
    for d in $(deps "$t"); do visit "$d"; done
    case "$t" in all | check | ci) return ;; esac
    say "$t"
    local start=$SECONDS
    run_target "$t"
    summary+=("$(printf '%-10s %4ss' "$t" $((SECONDS - start)))")
}

# Unknown targets fail before anything is built.
for t in "${targets[@]}"; do
    case "$t" in
    ui | handbook | sounds | desktop | installer | tools | fmt | clippy | test | docgen | deny | uitest | all | check | ci) ;;
    *) echo "build.sh: unknown target '$t' (see --help)" >&2; exit 2 ;;
    esac
done

for t in "${targets[@]}"; do visit "$t"; done

say "done"
printf '%s\n' "${summary[@]}"
