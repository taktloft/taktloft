<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Taktloft

A tab-first notation editor for bands: fast to open, no input lag, real plugins, songs shared
with the band. Not released yet. Planning, status and open questions are GitHub issues and
milestones (the ground truth; plan §17); the Markdown files don't repeat them.

- Plan, decisions and architecture: [`docs/PLAN.md`](docs/PLAN.md); roadmap and open questions:
  GitHub milestones and issues (plan §17, §21)
- Architecture decision records: [`docs/adr/`](docs/adr/README.md)
- Windows test session (all spikes, step by step): [`docs/windows-test-session.md`](docs/windows-test-session.md)
- Research notes: [`knowledge/`](knowledge/README.md)
- User handbook: [`handbook/`](handbook/src/content/docs/index.mdx), built by the nightly CI run as
  the `handbook` artifact; preview with `cd handbook && npm ci && npm run dev`

## Building

Needs a current stable Rust toolchain and Node ≥ 22.12 with npm. On Linux also the ALSA,
D-Bus, WebKitGTK and GTK 3 development packages (Debian, Ubuntu, Kali: `libasound2-dev
libdbus-1-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev`; Fedora:
`alsa-lib-devel dbus-devel webkit2gtk4.1-devel` and friends). On Windows, Git for Windows (its Git Bash fetches the
sounds).

`build.sh` (Linux) and `build.ps1` (Windows, same targets and options) build what you name and
everything it needs first, each step once, from any folder. The nightly CI run calls them too.

```sh
./build.sh desktop        # UI, sounds (downloaded once), then the app in target/release/
./build.sh installer      # UI, sounds, then installers with the sounds inside (.deb, AppImage; NSIS on Windows)
./build.sh handbook       # the user handbook, links checked
./build.sh check          # fmt, clippy, test, docgen, deny and the browser tests: before every merge
./build.sh --help         # all targets (ui, sounds, tools, test, ...) and options (--debug, --verbose, ...)
./target/release/taktloft-desktop            # the demo song; or a .gp, .gpx or .gp5 file
```

Each step prints one line; its full output goes to `target/check/<step>.log`, and a failing
step prints the errors that matter and the log's path. `--verbose` (the default in CI) prints
everything as it happens.

The steps by hand, if you need one alone: the desktop app embeds the built UI, so
`cd ui && npm ci && npm run build` comes before any `cargo build` of the workspace.

### Claude Code cloud sessions

The cloud environment's setup script only runs `scripts/cloud-setup.sh`, which installs the
system packages and cargo-deny, fetches the SoundFont and builds everything:

```sh
#!/bin/bash
set -euo pipefail
if [ -f taktloft/scripts/cloud-setup.sh ]; then bash taktloft/scripts/cloud-setup.sh; fi
```

Playback tests need an audio device: `scripts/cloud-setup.sh audio` starts a null sink, then
start the devserver with `--soundfont apps/desktop/sounds/MuseScore_General.sf3`.

## Layout

| Path | What |
|---|---|
| `crates/timing` | Exact musical time: rationals, time signatures |
| `crates/model` | Domain types of a score (plan §9): IDs, tracks to notes, meter regions (polymeter) |
| `crates/document` | The score as a collaborative document: CRDT store (Loro), editing operations, undo, sync, read model |
| `crates/io-gp` | Guitar Pro 5–8 import (`.gp5`, `.gpx`, `.gp`) |
| `crates/audio` | Audio engine: device output (cpal), processing graph, transport, load statistics |
| `crates/synth` | Built-in sound sources: SoundFont (SF2/SF3) player |
| `crates/plugins` | CLAP and VST3 hosting and plugin editor windows |
| `crates/guitar` | Built-in guitar and bass DI engine: physical string model, score-to-string events, a technique étude |
| `crates/amp` | Built-in amp chain: NAM amp models (NAM's C++ core, vendored in `crates/amp/vendor`, or `nam-rs`) and cabinet convolution |
| `crates/layout` | Horizontal score layout with time-aligned spacing, display lists, the glyph atlas (fonts in `crates/layout/fonts/`) |
| `crates/engine` | The engine behind the UI: document + layout, the binary command protocol, the demo song |
| `apps/desktop` | The desktop app (Tauri 2) ([README](apps/desktop/README.md)) |
| `ui` | The user interface: TypeScript, WebGL2 score canvas ([README](ui/README.md)) |
| `tools/gpstat` | Statistics, import timing and the monster benchmark generator ([README](tools/gpstat/README.md)) |
| `tools/audiocheck` | Audio devices, SoundFont playback, plugin loading and DSP load ([README](tools/audiocheck/README.md)) |
| `tools/tonecheck` | Guitar sound: renders, amp models, CPU, tuning and the blind listening test ([README](tools/tonecheck/README.md)) |
| `tools/docbench` | Times the document store on real songs: import, save, open, edit, undo, paste, sync ([README](tools/docbench/README.md)) |
| `tools/layoutbench` | Times layout and the engine's share of a keystroke ([README](tools/layoutbench/README.md)) |
| `tools/devserver` | Serves the UI and the engine over HTTP for browser tests ([README](tools/devserver/README.md)) |
| `tools/docgen` | Writes the handbook's generated reference pages and runs its checks (plan §18.1) |
| `build.sh`, `build.ps1` | Build scripts: UI, sounds, app, installers, handbook, checks (`--help`) |
| `scripts/cloud-setup.sh` | Sets up a Claude Code cloud session: packages, tools, SoundFont, first build |
| `handbook` | The user handbook: Starlight site, English and German, content CC-BY-4.0 |
| `bench/corpus` | Private test songs: git-ignored, never commit them |

## Licence

GPL-3.0-or-later (plan §4.2); full text in [`LICENSES/`](LICENSES/GPL-3.0-or-later.txt).
The fonts in `crates/layout/fonts/` (Bravura, Noto Sans) are under the SIL Open Font
License 1.1 ([`LICENSES/OFL-1.1.txt`](LICENSES/OFL-1.1.txt)), with their own licence files.
The repository is private for now.
