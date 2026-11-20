<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ui

The user interface: TypeScript, built with Vite into `dist/`, which the desktop app
(`apps/desktop`) embeds and `tools/devserver` serves to a browser. Since spike S2
([ADR 0004](../docs/adr/0004-layout-and-rendering.md)) it is the score canvas and a toolbar.
The UI never owns the document (plan §7): it sends edit commands by element ID and draws the
display lists the engine sends back. Scrolling, zooming, hit-testing and moving the cursor
need no round trip.

```sh
npm ci
npm run build     # type check (tsc) and build into dist/
npm run check     # type check only
npm run dev       # Vite's dev server (the engine is not there: use tools/devserver instead)
```

Needs Node ≥ 22.12 (Vite 8). The packages and their licences:
[`knowledge/ui-tooling.md`](../knowledge/ui-tooling.md).

## Files

| File | What |
|---|---|
| `src/main.ts` | Start-up (atlas and first page in parallel), toolbar, input, the keystroke and IPC benchmarks, the keyboard test, the `window.taktloft` hooks for test harnesses |
| `src/view.ts` | The score view: system, column offsets and columns from the engine, camera, cursor, hit-testing, the queue of edits, background loading of columns |
| `src/renderer.ts` | WebGL2: MSDF glyphs and smoothed quads, one buffer pair per column, drawn by staff band; the light and dark palettes |
| `src/protocol.ts` | Decoding the engine's binary messages, encoding edit commands (format: `crates/engine/src/protocol.rs`) |
| `src/input.ts` | Keyboard shortcuts that work on every layout (rules at the top of the file) |
| `src/transport.ts` | Tauri IPC in the app, HTTP in a browser |
| `src/latency.ts` | Keystroke latency log |
| `messages/en.json`, `messages/de.json` | The message catalog: English is the source, German follows. No user-visible text outside it (plan §18.1). Paraglide compiles it into `src/paraglide/` (generated, git-ignored) on every build; `npm run i18n` does it alone |
| `src/i18n.ts` | `m.<message>(…)` for the UI code, and choosing the language from the browser's |

## Scripts (Chromium via Playwright)

Run `tools/devserver` first (the demo song unless a file is given). They use the Chromium at
`CHROMIUM` (default `/usr/bin/chromium`), drawing with SwiftShader unless `--gpu` is given.

| Command | What |
|---|---|
| `npm run test:keyboard` | Key events of German, French and Russian layouts; checks undo, redo, zoom, fret entry and that AltGr never triggers a shortcut. Runs in CI |
| `npm run test:playback` | Edits made while the song plays keep it playing, and the metronome volume slider reaches the engine and is remembered. Needs a devserver with an audio device |
| `npm run measure -- --keys 1000` | First page, time until all columns are in, and the keystroke benchmark |
| `npm run frames` | Frame times while scrolling |
| `node scripts/screenshots.mjs DIR` | Screenshots of the demo song for documentation (refuses other songs: corpus songs are private) |
| `node scripts/tabs.mjs` | Several songs in tabs: New, switching, copy between songs, moving and closing tabs, restore after a restart (starts its own devserver) |
| `cargo build -p testplugin && node scripts/mixer.mjs` | The mixer's insert rack, DI/Amp, the track overview; with the CLAP test plugin (`tools/testplugin`) and its own devserver. Needs a SoundFont (`TAKTLOFT_SOUNDFONT`) |
