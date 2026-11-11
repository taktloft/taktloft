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
Windows 10 and 11. CI builds the Windows app on every push to `main` (artifact
`taktloft-desktop-windows`, together with `layoutbench.exe`).

## Running

```sh
taktloft-desktop [FILE.gp] [--bench-keys N] [--bench-ipc] [--keyboard-test] [--report FILE]
```

| Option | What it does |
|---|---|
| `FILE.gp` | A Guitar Pro 7/8 file. Without one, the demo song (`crates/engine/src/demo.rs`) |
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

1. Download `taktloft-desktop-windows` from the latest CI run on `main` and unpack it.
   Copy the benchmark song and the monster from `bench/corpus/` next to it.
2. Start `taktloft-desktop.exe` without arguments. Check: the demo song appears, the
   theme follows Windows' light or dark mode and the toolbar button switches it, zoom stays
   sharp, scrolling with the mouse wheel is smooth. Note anything that looks wrong.
3. `taktloft-desktop.exe --keyboard-test --report keys.txt` with the German keyboard layout,
   then press, one after another: `7`, Ctrl+Z, Ctrl+Y, AltGr+Q (@), AltGr+7 ({), Ctrl++,
   Ctrl+-, Ctrl+Shift+Z, `9`. Close the window. Expected: the fret changes with 7 and 9, Ctrl+Z
   undoes, Ctrl+Y and Ctrl+Shift+Z redo, the zoom keys zoom, the AltGr keys do nothing.
   `keys.txt` also shows how Windows reports AltGr (Ctrl+Alt or not).
4. For each of the two songs:
   `taktloft-desktop.exe --bench-ipc --bench-keys 1000 --report bench.txt SONG.gp`
   (the window closes by itself when done).
5. `layoutbench.exe SONG.gp` for each song (the engine alone, as in ADR 0004's first table).
6. If the screen can do more than 60 Hz, note its refresh rate; and the graphics card.

Send `keys.txt`, `bench.txt` and the `layoutbench` output; the results go into ADR 0004.
