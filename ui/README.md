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
npm run check     # type check and import rules, no build
npm run dev       # Vite's dev server (the engine is not there: use tools/devserver instead)
```

Needs Node ≥ 22.12 (Vite 8). The packages and their licences:
[`knowledge/ui-tooling.md`](../knowledge/ui-tooling.md).

## Files

| File | What |
|---|---|
| `src/main.ts`, `src/main/` | `main.ts` puts the window together: start-up (atlas and first page in parallel), the dock, input, the keystroke and IPC benchmarks, the keyboard test, the `window.taktloft` hooks for test harnesses. `main/` has the parts with their own state: `songs`, `playback`, `mixing`, `messages`, `theme`, `titlesearch`, `cursor`, the labels and the elements of `index.html` |
| `index.html` | The window's skeleton in the Desk layout (`docs/design/ui-redesign/`): title bar, transport, rail, dock, status bar |
| `src/theme.ts` | Every colour from the user's accent colour (OKLCH): the CSS tokens, the score renderer's colour roles, the WCAG contrast checks |
| `src/focus.tsx` | The Desk and focus layouts (and the disabled Studio button): the switch, F7, the focus layout's floating track switcher and edit bar |
| `src/shell/rail.tsx` | The icon rail: one button per panel |
| `src/lcd.tsx` | The transport's display: bar, tempo, time signature, key |
| `src/icon.tsx`, `src/lucide.ts` | Icons: Lucide's (ISC, `LICENSES/ISC.txt`; only the icons used, copied from `lucide-static` 0.460.0) and our own |
| `src/inspector/` | The Edit panel (#99): its tabs Note, Bar, Track and Song (`inspector.tsx`) and the Note tab (`note-tab.tsx`) |
| `src/export/` | The window Print and export (#152): `window.tsx`, with the list of formats in `formats.tsx` (a new format is one entry there and one in the engine's `FORMATS`), the audio options, the preview, printing, and what is remembered per song (`choices.ts`) |
| `src/pagestyle/` | The panel Page and style (#146): `pagestyle.tsx` with its subjects and search, `controls.tsx` with a row per kind of setting. The settings themselves are listed in `src/app/stylesheet.ts` |
| `src/widgets/` | What several panels use: the fields of the Edit panel (`edit-sections.tsx`, with its parts in `edit/`), the edit tiles the Note and Bar tabs and the focus layout's edit bar are made of, with what the selection has (pressed, mixed) (`edit-tiles.tsx`, `palette.tsx`), the sound picker, the bend editor, fader and knob, the curve helpers |
| `src/search/` | The search in the title bar (Ctrl+K, #99): one index of bars, sections, lyrics, commands, settings, preferences, panels and tracks |
| `src/trackheaders.tsx` | The track names in a column left of the score, sticky while scrolling, and a line per track boundary (#95) |
| `src/view.ts`, `src/view/` | The score view: system, column offsets and columns from the engine, camera, cursor, hit-testing, the queue of edits, background loading of columns. `view.ts` is what other files import; `view/` has one part per topic (`core` state and listeners, `geometry`, `lookup`, `scroll`, `playhead`, `selection`, `cursor`, `updates`, `loading`, `tabs`, `relayout`, `draw`, `edits`), each a class extending the one before it |
| `src/renderer.ts` | WebGL2: MSDF glyphs and smoothed quads, one buffer pair per column, drawn by staff band; its colours come from `theme.ts` |
| `src/bridge/protocol.ts` | Decoding the engine's binary messages, encoding edit commands (format: `crates/engine/src/protocol.rs`) |
| `src/bridge/api.ts`, `src/bridge/*.gen.ts` | The engine's JSON API and the protocol's version and flags. `api.gen.ts` and `protocol.gen.ts` are generated from the engine's Rust types and constants (`crates/engine/src/typescript.rs`, #376) and checked in: never edit them; change the Rust side and run `cargo run -p docgen -- write`. `./build.sh check` fails when they are out of date |
| `src/input.ts` | Keyboard shortcuts that work on every layout (rules at the top of the file) |
| `src/bridge/transport.ts` and its parts | Tauri IPC in the app, HTTP in a browser. `transport.ts` is what other files import; `contract.ts` has the `Transport` interface, `songs.ts` and `sound.ts` what it carries, `tauri.ts` and `http.ts` the two implementations |
| `src/latency.ts` | Keystroke latency log |
| `src/messagestack.ts`, `src/messagestackview.ts`, `src/messagestack.css` | The message pop-ups (#715): `messagestack.ts` holds the rules (what is stacked, the times, repeats, what stops a timer; unit-tested), `messagestackview.ts` draws one stack per window in the top right corner of the score (a popover in the top layer, moved into an open modal dialog), and `main/messages.ts` tells it where the score is |
| `messages/en.json`, `messages/de.json` | The message catalog: English is the source, German follows. No user-visible text outside it (plan §18.1). Paraglide compiles it into `src/paraglide/` (generated, git-ignored) on every build; `npm run i18n` does it alone |
| `src/i18n.ts` | `m.<message>(…)` for the UI code, and choosing the language from the browser's |

### Folders

`src/` is layered, and an import goes down only (the table and its reasons are in
[`scripts/import-layers.mjs`](scripts/import-layers.mjs)). `scripts/importrules.mjs` checks it in
`npm run build` and `npm run check`, so `./build.sh check` fails on a breach, naming both files:

| Layer | Where | May import |
|---|---|---|
| entry | `main.ts`, `main/`, `focus.tsx` and the pieces of the window `main.ts` wires up (`lcd.tsx`, `songtabs.tsx`, `trackheaders.tsx`, `landing.tsx`, `open.tsx`) | everything below |
| panels | `inspector/`, `pagestyle/`, `export/`, `mixer/`, `automation/`, `overview/`, `drumgrid/`, `search/`, `settings/` | the layers below, never another panel |
| widgets | `widgets/` | shell, core, bridge |
| shell | `shell/`: the dock, pop-outs, rail, layouts; `registry.ts` is the only part panels and widgets know | core, bridge |
| core | `app/` (the app store, the settings' state, the Edit panel's tab), `view/` (the parts of the score view) and the files flat in `src/` (editor, view, renderer, ...) | bridge |
| bridge | `bridge/`: the transport, the protocol and API types, the automation JSON | base |
| base | `i18n.ts` and the generated `paraglide/` | nothing |

Two panels that need the same thing don't import each other: the shared part moves to `widgets/`
(a component) or `app/` (state). No import cycle between folders or between files.

### German glossary for translators

Use the music terms German guitarists use; the full table with sources is in
[`knowledge/german-music-terminology.md`](../knowledge/german-music-terminology.md). Short form:
Dead Note (gedämpfte Note, never "Tote Note"), Ghost Note, Palm Mute, Ausklingen lassen,
Bending, Slide, Tapping, Flageolett (natürlich, künstlich), Pinch Harmonic, Haltebogen (tie),
Punktierung (dot), Triole and N-tole (tuplet), Pause (rest), Takt, Schlag (beat), Taktart,
Tonart, Notensystem (staff), Partitur (score), Volta (alternate ending), Zur Coda, Akkorddiagramm,
Einzähler, Spur, Stimme, Stimmung, Kapodaster. The handbook must name buttons exactly as the
catalog does.

## Scripts (Chromium via Playwright)

Run `tools/devserver` first (the demo song unless a file is given; with
`--test-song` "the demo song" is the small song the browser tests know). They use the Chromium at
`CHROMIUM` (default `/usr/bin/chromium`), drawing with SwiftShader unless `--gpu` is given.

| Command | What |
|---|---|
| `npm run test:keyboard` | Key events of German, French and Russian layouts; checks undo, redo, zoom, fret entry and that AltGr never triggers a shortcut. Runs in CI |
| `npm run test:playback` | Edits made while the song plays keep it playing, and the metronome volume slider reaches the engine and is remembered. Needs a devserver with an audio device |
| `npm run measure -- --keys 1000` | First page, time until all columns are in, and the keystroke benchmark |
| `npm run frames` | Frame times while scrolling |
| `npm run test:edit` | The Edit panel: tabs, F2 and Shift+F1…F4, the Note tab's state and mixed tiles, More/Less, the tab following the cursor, the focus layout's More… popover |
| `npm run test:search` | The search (Ctrl+K): bars, sections and lyrics, commands with keys, settings and preferences, tracks, prefixes, Tab between groups, Esc, the recent list |
| `npm run test:layout` | The Desk and focus layouts (switch, F7, panel keys, View menu, remembered), the focus layout's bars, the rail, the accent colours with a contrast sweep over the whole colour space, the theme button, the display |
| `node scripts/screenshots.mjs DIR` | Screenshots of the demo song for documentation (refuses other songs: corpus songs are private) |
| `node scripts/tabs.mjs` | Several songs in tabs: New, switching, copy between songs, moving and closing tabs, restore after a restart (starts its own devserver) |
| `cargo build -p testplugin && node scripts/mixer.mjs` | The mixer's insert rack, DI/Amp, the track overview; with the CLAP test plugin (`tools/testplugin`) and its own devserver. Needs a SoundFont (`TAKTLOFT_SOUNDFONT`) |
