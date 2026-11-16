<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# taktloft-desktop

The desktop app as it stands after spike S2 (plan §17,
[ADR 0004](../../docs/adr/0004-layout-and-rendering.md)): a Tauri 2 window with the UI from
[`ui/`](../../ui/README.md) and the engine (`crates/engine`) in the same process. It shows
one song in the horizontal view; click a note, type a fret number, undo, zoom, switch between
light and dark. Not a product yet: no open dialog, no saving, no playback.

## Building

The app embeds the built UI, so build that first:

```sh
cd ui && npm ci && npm run build && cd ..
cargo build --release -p taktloft-desktop
```

Linux needs WebKitGTK and GTK 3 development packages (Debian, Ubuntu, Kali:
`libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev`, plus `libasound2-dev` for the
workspace). Windows needs the MSVC build tools and the WebView2 runtime, which comes with
Windows 10 and 11. CI builds the Windows app when the CI workflow is started by hand (Actions →
CI → Run workflow; artifact `windows-test-tools`, together with `layoutbench`, `docbench`,
`gpstat` and `tonecheck`).

## Running

```sh
taktloft-desktop [FILE] [--bench-keys N] [--bench-ipc] [--keyboard-test] [--report FILE]
```

| Option | What it does |
|---|---|
| `FILE` | A Guitar Pro 5–8 file (`.gp5`, `.gpx`, `.gp`). Without one, the demo song (`crates/engine/src/demo.rs`) |
| `--bench-keys N` | After the first page and once every column has arrived, types N fret numbers into the notes in view through the UI's key handler, prints the latencies and quits |
| `--bench-ipc` | Times IPC round trips with answers of different sizes, prints them (and quits unless `--bench-keys` follows) |
| `--keyboard-test` | Puts the cursor on the first note and prints every key you press: what the keyboard layout made of it (`key`, `code`, modifiers), which action it triggered, and the fret afterwards |
| `--report FILE` | Appends every printed line to FILE too. On Windows the release app has no console, so use this |

Every run prints when the song was opened and when the first page was drawn, counted from
the process start. Keys: arrows move the cursor (Ctrl+arrows by bar), digits enter a fret
(two digits within 0.6 s make one number), Delete removes the note, Ctrl+Z undoes, Ctrl+Y or
Ctrl+Shift+Z redoes, Ctrl++ / Ctrl+- / Ctrl+0 zoom; the mouse wheel scrolls (Shift: up and
down, Ctrl: zoom).

What the numbers mean:

| Field | Meaning |
|---|---|
| `response` | key event → the engine's answer has arrived in the UI (includes the IPC round trip) |
| `draw` | the UI's own part: decoding, uploading to the GPU, drawing |
| `drawn` | key event → the frame with the change is drawn: **the number for the 8 ms budget** |
| `frame` | key event → the next animation frame: adds waiting for the screen's refresh |
| `engineMicros` | the engine's time for the edit, in microseconds |

## Windows test session (exit criterion of S2)

Step by step, together with the other spikes' Windows checks:
[`docs/windows-test-session.md`](../../docs/windows-test-session.md), part 2.
