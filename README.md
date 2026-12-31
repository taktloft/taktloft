<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Taktloft

**Taktloft goes with a band from the first note of a new song to a finished demo recording.**
It is a tab-first notation editor that opens big songs at once, answers every keystroke without
lag, plays through real plugins and is meant to keep a whole band's songs in one place.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme-dark.png">
  <img alt="Taktloft showing its demo song: bass, vocals and guitars as notation and tab, the Edit panel on the left and the track overview below" src="docs/images/readme-light.png">
</picture>

*The demo song that comes with Taktloft, in the default layout (light and dark follow your
GitHub theme). The screenshots are made by [`ui/scripts/screenshots.mjs`](ui/scripts/screenshots.mjs).*

> **Status: early development, not released yet.** There is no public download; Windows and
> Linux installers exist for testing. The roadmap, what is done and what is open are GitHub
> [milestones](https://github.com/taktloft/taktloft/milestones) and issues, the one place that
> is always current. The [handbook](https://docs.taktloft.com) describes exactly what
> today's development version can do.

## Why Taktloft

A song starts as a riff on a guitar and ends, if all goes well, as a demo the whole band can
hear. On the way it usually passes through several tools: a tab editor for the notes, a DAW for
the sound, chat and file shares to pass versions around. Taktloft's goal is to be the one place
for that whole way, written for bands:

- **From the first note.** Typing a riff as tab has to feel instant, so the engine is built for
  speed: one Rust engine and a WebGL score canvas. On a large real-world song (about 25,000
  notes) Taktloft shows the first page in about 0.1 s and a keystroke reaches the screen in a few
  milliseconds (measured on the author's machines; numbers and method in [plan §16](docs/PLAN.md)).
- **Made for bands.** Drums and bass are first-class tracks, sections can be rearranged across
  all tracks, and every track can have its own meter (polymeter). Tracks that belong to band
  members and extended-range instruments are planned.
- **Real sound.** Songs play with built-in instruments (a SoundFont, a sampled drum kit, a
  physically modelled guitar and bass, a neural-amp-model amp chain) or any **VST3 and CLAP**
  plugin you have, and a song can be exported as audio. Replacing a synthesized part with a
  recording is planned.
- **Shared.** Planned: a hosted service where a band keeps its songs with comments and
  versions, plus a free viewer for band mates who only want to read and listen. The code is open
  source; people pay for the hosting, not for features.
- **Opens your files.** Guitar Pro 3 to 8 (`.gp3`, `.gp4`, `.gp5`,
  `.gpx`, `.gp`), TuxGuitar (`.tg`), MIDI, MuseScore (`.mscz`) and MusicXML files are imported; Taktloft never
  changes the original ([coming from Guitar Pro](https://docs.taktloft.com/next/coming-from-guitar-pro/);
  what is still to come: [Guitar Pro parity](https://docs.taktloft.com/next/coming-from-guitar-pro/parity/)).
  Songs are saved in Taktloft's own format, `.tlft`.

Windows comes first, then Linux; macOS later. The first release waits until Taktloft can take
over a band's existing songs and sounds (the "parity gate", see the milestones).

*Taktloft is an independent project. Guitar Pro is a trademark of Arobas Music; Taktloft is not
affiliated with or endorsed by them, and the name is used only to say what Taktloft opens.*

## Where to start

- **Use it:** the user handbook at **[docs.taktloft.com](https://docs.taktloft.com)** (its
  source is in [`handbook/`](handbook/README.md); every CI run builds it as the `handbook`
  artifact).
- **Understand it:** the [plan](docs/PLAN.md) holds the lasting decisions, architecture and
  budgets; [`docs/adr/`](docs/adr/README.md) the architecture decision records;
  [`knowledge/`](knowledge/README.md) the research behind them.
- **Build it:** below.
- **Take part:** planning happens in GitHub issues and milestones, not in Markdown files.
  [`CONTRIBUTING.md`](CONTRIBUTING.md) says how to start (issue first, checks, DCO sign-off);
  [`CLAUDE.md`](CLAUDE.md) holds the rules the maintainer's AI sessions follow.
  Vulnerabilities: [`SECURITY.md`](SECURITY.md).
- **How it is made:** by the owner with Claude (Anthropic's AI) writing the code and the owner reviewing it
  (plan §1). Plain, reviewable code is a rule for that reason (plan §8).
- Windows test session (all spikes, step by step): [`docs/windows-test-session.md`](docs/windows-test-session.md)

## Building

Needs Rust (rustup fetches the version in `rust-toolchain.toml`) and Node ≥ 22.12 with npm. On Linux also the ALSA,
D-Bus, WebKitGTK and GTK 3 development packages (Debian, Ubuntu, Kali: `libasound2-dev
libdbus-1-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev`; Fedora:
`alsa-lib-devel dbus-devel webkit2gtk4.1-devel` and friends). On Windows, Git for Windows (its Git Bash fetches the
sounds).

`build.sh` (Linux) and `build.ps1` (Windows, same targets and options) build what you name and
everything it needs first, each step once, from any folder. CI calls them too.

```sh
./build.sh desktop        # UI, sounds (downloaded once), then the app in target/release/
./build.sh installer      # UI, sounds, then installers with the sounds inside (.deb, AppImage; NSIS on Windows)
./build.sh handbook       # the user handbook, links checked
./build.sh check          # fmt, clippy, test, docgen, deny, reuse and the browser tests: before every merge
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
system packages, cargo-deny and reuse, fetches the SoundFont and builds everything:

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
| `crates/io-gp` | Guitar Pro 3–8 import (`.gp3`, `.gp4`, `.gp5`, `.gpx`, `.gp`) and export (`.gp`) |
| `crates/io-tuxguitar` | TuxGuitar import (`.tg`) |
| `crates/io-midi` | MIDI import and export (`.mid`) |
| `crates/io-mscz` | MuseScore 3 and 4 import (`.mscz`) |
| `crates/io-musicxml` | MusicXML import and export (`.musicxml`, `.mxl`), also for the clipboard |
| `crates/fingering` | Strings and frets for pitches |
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

GPL-3.0-or-later (plan §4.2); full text in [`LICENSE`](LICENSE) (and, with the other licences
used, in [`LICENSES/`](LICENSES/GPL-3.0-or-later.txt)). The handbook and the format specification are CC-BY-4.0. The fonts in `crates/layout/fonts/`
(Bravura, Noto Sans, Noto Serif) are under the SIL Open Font License 1.1
([`LICENSES/OFL-1.1.txt`](LICENSES/OFL-1.1.txt)), with their own licence files. Bundled sounds
and third-party code keep their own licences: [`apps/desktop/licenses/NOTICES.md`](apps/desktop/licenses/NOTICES.md).

The **plugin clarification** (plugins and sounds of any licence may be loaded; as in Ardour's
`COPYING`) is in [`COPYING`](COPYING). The name "Taktloft" and the logo are trademarks, not
licensed by the GPL: [`TRADEMARKS.md`](TRADEMARKS.md). `reuse lint` checks that every file has
its licence ([`REUSE.toml`](REUSE.toml)).
