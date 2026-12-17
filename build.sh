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
#
# Each step prints one line (name, result, seconds); its full output goes to
# target/check/<step>.log. When a step fails, the lines that matter from its log are printed,
# then the log's path. --verbose (or CI=true) prints everything as it happens instead.

set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
cd "$root"

usage() {
    cat <<'EOF'
Usage: ./build.sh [OPTIONS] TARGET...

Targets (each builds what it needs first):
  ui          npm dependencies, type check, import rules and build of ui/ (ui/dist)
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
  sizecheck   file size limits (size-limits.toml); files over a limit may only shrink
  deny        cargo deny check: licences and security advisories
  reuse       reuse lint: every file has a copyright and licence (REUSE.toml; plan §4.2).
              Needs the reuse tool: pipx install reuse (or pip install --user reuse)
  uitest      browser tests against tools/devserver: keyboard layouts, the
              page view and downloads (needs Chromium or Chrome)            needs: ui

Groups:
  all         ui handbook desktop
  check       fmt sizecheck clippy test docgen deny reuse uitest: what must pass before a merge
  ci          what the Linux CI job runs: check and handbook, without deny and reuse

Options:
  --debug           debug instead of release build (desktop, installer, tools, sounds)
  --ci              always run npm ci, and only check formatting (default when CI=true)
  --bundles LIST    installer formats, e.g. deb or deb,appimage (default: all for this system)
  --version X.Y.Z   version number of the installers (default: tauri.conf.json)
  --no-kit          leave out the drum kit (sounds, installer)
  --base REF        compare against REF for the Docs: trailer check (default: origin/main)
  -v, --verbose     print each step's full output instead of one line per step (default
                    when CI=true); otherwise it goes to target/check/<step>.log
  -h, --help        this help
EOF
}

# --- Options ---------------------------------------------------------------------------

profile=release
ci=0
verbose=0
[ "${CI:-}" = true ] && ci=1 && verbose=1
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
    -v | --verbose) verbose=1 ;;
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
logdir="$root/target/check"

say() { printf '\n\033[1;36m== %s\033[0m\n' "$*"; }

# A result worth seeing without --verbose (where the app or installers are): printed below
# the step's line.
note() { echo "=> $*"; }

# A log without its Rust backtraces (RUST_BACKTRACE): one line stands for each.
no_backtraces() { # log
    awk '
        /^[Ss]tack backtrace:$/ { print "(backtrace in the log)"; trace = 1; next }
        trace && (/^ *[0-9]+: / || /^ +at / || /^note: Some details are omitted/) { next }
        { trace = 0; print }
    ' "$1"
}

# Compiler, clippy and cargo-deny errors (each up to its blank line) and cargo test's
# failures section (each failed test's output, then the list).
excerpt_cargo() { # log
    no_backtraces "$1" | awk '
        /^failures:$/ && !inlist { inlist = 1 }
        inlist { print; if (/^test result: FAILED/) inlist = 0; next }
        /^error(\[[^]]*\])?: / { para = 1 }
        para { print; if (/^$/) para = 0 }
    '
}

# The lines of a failed step's log that matter, at most 80: compiler, clippy and cargo-deny
# errors, failed tests with their messages, the failing browser test; otherwise the log's end.
excerpt() { # step log
    local step=$1 log=$2 lines
    case "$step" in
    uitest)
        # From the last browser test's header on (the failing one), without its passed checks
        # and the devserver's start-up chatter.
        if grep -q '^-- browser test ' "$log"; then
            lines=$(awk '/^-- browser test / { buf = "" } { buf = buf $0 "\n" } END { printf "%s", buf }' \
                "$log" | grep -Ev '^(ok |ALSA lib |report |serving |opened in )' || true)
        else
            lines=$(excerpt_cargo "$log")
        fi
        ;;
    clippy | test | deny | desktop | tools) lines=$(excerpt_cargo "$log") ;;
    sizecheck) lines=$(cat "$log") ;; # its output is the message: file, size, limit, what to do
    *) lines="" ;;
    esac
    [ -n "$lines" ] || lines=$(no_backtraces "$log" | tail -n 40)
    local n
    n=$(printf '%s\n' "$lines" | wc -l)
    printf '%s\n' "$lines" | head -n 80 || true
    [ "$n" -le 80 ] || echo "... $((n - 80)) more lines"
}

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
    echo "-- browser test $script"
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
    [ "$status" = 0 ] || echo "build.sh: browser test $script failed (exit code $status)" >&2
    return "$status"
}

# --- Targets -----------------------------------------------------------------------------

deps() {
    case "$1" in
    clippy | test | uitest) echo ui ;;
    desktop | installer) echo ui sounds ;;
    all) echo ui handbook desktop ;;
    check) echo fmt sizecheck clippy test docgen deny reuse uitest ;;
    ci) echo ui handbook fmt sizecheck clippy test docgen uitest ;;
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
        note "Sounds next to the app: $out/sounds"
        ;;
    desktop)
        cargo build "${cargo_profile[@]}" -p taktloft-desktop
        note "App: $out/taktloft-desktop"
        ;;
    installer)
        npm_deps apps/desktop
        local args=(--config tauri.bundle.json)
        [ -n "$version" ] && args+=(--config "{\"version\": \"$version\"}")
        args+=(--bundles "${bundles:-deb,appimage}")
        [ "$profile" = debug ] && args+=(--debug)
        (cd apps/desktop && npx tauri build "${args[@]}")
        note "Installers in $out/bundle/"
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
    # --no-fail-fast: one run lists every failing test, not just those of the first binary.
    test) cargo test --workspace --no-fail-fast ;;
    docgen)
        cargo run -q -p docgen -- check
        cargo run -q -p docgen -- trailers "$base" HEAD
        ;;
    sizecheck) cargo run -q -p sizecheck ;;
    deny) cargo deny check ;;
    reuse)
        command -v reuse >/dev/null || {
            echo "reuse is not installed: pipx install reuse (or pip install --user reuse)" >&2
            exit 1
        }
        reuse lint
        ;;
    uitest)
        chromium="$(find_chromium)"
        cargo build -p devserver
        browser_test keyboard.mjs 8317
        browser_test pageview.mjs 8326
        browser_test downloads.mjs 8327 --demo --fake-downloads
        browser_test audioexport.mjs 8328 --demo
        browser_test nowebgl.mjs 8329
        browser_test blankscore.mjs 8330
        browser_test help.mjs 8331 --demo
        browser_test updates.mjs 8332 --demo --fake-updates
        browser_test songtime.mjs 8333 --demo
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
    local start=$SECONDS
    if [ "$verbose" = 1 ]; then
        say "$t"
        run_target "$t"
        summary+=("$(printf '%-10s %4ss' "$t" $((SECONDS - start)))")
        return
    fi
    # The step runs in a subshell with errexit on and its output in the log; the subshell
    # isn't part of a condition, so its first failing command still ends it.
    local log="$logdir/$t.log" status=0
    printf '%-10s ' "$t"
    set +e
    (
        set -e
        run_target "$t"
    ) >"$log" 2>&1 </dev/null
    status=$?
    set -e
    if [ "$status" = 0 ]; then
        printf 'ok   %4ss\n' $((SECONDS - start))
        grep '^=> ' "$log" | sed 's/^=> /           /' || true
        return
    fi
    printf 'FAILED %2ss (exit code %s)\n\n' $((SECONDS - start)) "$status"
    excerpt "$t" "$log"
    printf '\nFull output: %s\n' "${log#"$root"/}"
    exit "$status"
}

# Unknown targets fail before anything is built.
for t in "${targets[@]}"; do
    case "$t" in
    ui | handbook | sounds | desktop | installer | tools | fmt | clippy | test | docgen | sizecheck | deny | reuse | uitest | all | check | ci) ;;
    *) echo "build.sh: unknown target '$t' (see --help)" >&2; exit 2 ;;
    esac
done

[ "$verbose" = 1 ] || mkdir -p "$logdir"
start_all=$SECONDS
for t in "${targets[@]}"; do visit "$t"; done

if [ "$verbose" = 1 ]; then
    say "done"
    printf '%s\n' "${summary[@]}"
else
    printf 'done in %ss; full output in %s/\n' $((SECONDS - start_all)) "${logdir#"$root"/}"
fi
