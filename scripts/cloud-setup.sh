#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Sets up a Claude Code cloud session (Ubuntu 24.04, as root) to build, test and play
# Taktloft: the same system libraries as CI (.github/workflows/ci.yml), cargo-deny, reuse, the UI
# and handbook dependencies, the SoundFont and a first build. The cloud environment's own
# setup script only calls this file, so changes here go through review like any code.
#
#   scripts/cloud-setup.sh          # full setup; safe to run again
#   scripts/cloud-setup.sh audio    # start a PulseAudio null sink for playback tests
#   scripts/cloud-setup.sh tools    # only cargo-deny and reuse, if missing (#592)
#
# A session whose environment was set up before a tool was added here lacks it; the
# SessionStart hook (.claude/settings.json) runs `tools` when cargo-deny or reuse is missing,
# so `./build.sh check` works in every cloud session.
#
# The tools are required: if they can't be installed, the script fails and the session
# doesn't start. The project steps are not: a broken build on main mustn't keep a session
# out that could fix it, so their failures are only reported.

set -euo pipefail
cd "$(dirname "$0")/.."

# Playback needs an audio device; a null sink plays into silence (ui/scripts/playback.mjs).
# A setup script mustn't leave daemons running, so a session starts this when it needs it.
if [ "${1:-}" = audio ]; then
    pactl info >/dev/null 2>&1 ||
        pulseaudio -D --exit-idle-time=-1 -n --load=module-null-sink --load=module-native-protocol-unix
    exit 0
fi

export DEBIAN_FRONTEND=noninteractive
cargo_deny=0.21.0
reuse=6.3.0

# The two tools `build.sh check` needs besides the Rust toolchain; installed only if missing
# or at another version than the pinned one.
install_tools() {
    # The prebuilt binary; versions before 0.19 can't fetch the advisory database through the
    # cloud proxy (knowledge/rust-crates.md).
    if ! cargo deny --version 2>/dev/null | grep -q " $cargo_deny\$"; then
        dir=$(mktemp -d)
        name=cargo-deny-$cargo_deny-x86_64-unknown-linux-musl
        curl -fsSL "https://github.com/EmbarkStudios/cargo-deny/releases/download/$cargo_deny/$name.tar.gz" |
            tar xz -C "$dir"
        install -m 755 "$dir/$name/cargo-deny" "$HOME/.cargo/bin/cargo-deny"
    fi

    # `reuse lint` (build.sh reuse, REUSE.toml, plan §4.2): Ubuntu's Python is externally
    # managed, so pipx.
    if ! reuse --version 2>/dev/null | grep -q "reuse, version $reuse\$"; then
        command -v pipx >/dev/null || { apt-get update -q && apt-get install -y -q pipx; }
        PIPX_HOME=/opt/pipx PIPX_BIN_DIR=/usr/local/bin pipx install --force "reuse==$reuse"
    fi
}

if [ "${1:-}" = tools ]; then
    install_tools
    exit 0
fi

# ALSA for cpal (ADR 0002), D-Bus for rtkit (#321), WebKitGTK and GTK 3 for Tauri (ADR 0004),
# PulseAudio and its ALSA plugin for the null sink.
apt-get update -q
apt-get install -y -q libasound2-dev libdbus-1-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev \
    pulseaudio libasound2-plugins pipx

rustup toolchain install --no-self-update # rust-toolchain.toml (this is the repository's root)
install_tools

# ui/scripts/*.mjs look for /usr/bin/chromium unless CHROMIUM is set.
[ -e /usr/bin/chromium ] || ln -s "$(command -v google-chrome)" /usr/bin/chromium

failed=()
step() {
    echo "== $1"
    shift
    "$@" || failed+=("$*")
}
step "UI (the desktop app embeds it)" sh -c "cd ui && npm ci --no-audit --no-fund && npm run build"
step "Handbook dependencies" sh -c "cd handbook && npm ci --no-audit --no-fund"
step "SoundFont (38 MB)" bash apps/desktop/scripts/fetch-sounds.sh
step "Rust build" sh -c "cargo fetch && cargo build --workspace --all-targets"

if [ ${#failed[@]} -gt 0 ]; then
    printf 'cloud-setup: failed, session starts anyway: %s\n' "${failed[@]}" >&2
fi
