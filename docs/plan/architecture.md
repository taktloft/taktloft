<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Taktloft plan: architecture, time, layout and repository (§7, §10, §11, §19)

Part of [`docs/PLAN.md`](../PLAN.md); same section numbers (§7, §9 tree, §10, §11, §13–§15, §19). §8 (tech stack)
and the §9 rules stay in the main file.

## 7. Architecture overview

```
┌────────────────────── UI shell (TypeScript, web tech) ───────────────────────┐
│ panels · menus · Edit panel · mixer   score canvas (WebGL2): draws display   │
│ arranger · automation lanes · drums   lists; scroll, zoom, hit-testing local │
└──────────────────────────────────────────────────────────────────────────────┘
  ▲ display lists  │ edit commands          ▲ position,  │ play, mixer,
  │ UI state       ▼ (element IDs)          │ meters     ▼ sounds
┌──────────────── HOST: Tauri app · devserver (browser tests) ─────────────────┐
│ WORKSPACE (composition root): the open song, save and open, autosave         │
│ journal, song ⇄ player glue (hands the engine's score to the player)         │
└──────────────────────────────────────────────────────────────────────────────┘
  ▲ ▼                                     ▲ ▼
┌────── ENGINE: native and WASM ──────┐  ┌─────────────── PLAYER ──────────────┐
│ domain ops ─▶ CRDT store (Loro)     │  │ score ─▶ playback compiler: tempo   │
│ + undo/redo   │ history · versions  │  │ map, unrolling, techniques ─▶ notes │
│ sync (M10)    ▼                     │  │ in seconds ─▶ a sequence per track  │
│ file I/O      read model (score)    │  │ transport · mixer · inserts         │
│          ─▶ layout ─▶ display lists │  │ saved song state                    │
└─────────────────────────────────────┘  └─────────────────────────────────────┘
                                                          ▼ lock-free, swapped
┌──────────── AUDIO (real-time thread; desktop full, web reduced) ─────────────┐
│ sample clock ─▶ instruments: guitar engine · SF3 · sampler · VSTi/CLAP       │
│ + clips ─▶ inserts: amp · NAM · cab IR · VST3/CLAP ─▶ master ─▶ device       │
└──────────────────────────────────────────────────────────────────────────────┘
```

The cores don't know each other; `workspace` hands the engine's score to the player. Which
crate may use which is checked by the build ([ADR 0009](../adr/0009-architecture-rules.md)).

- **Desktop:** all Rust parts in the native process (Tauri); UI in the webview.
- **Web (M10):** same UI; engine as WASM in a Web Worker; audio via AudioWorklet, built-in
  instruments only.
- **The UI never owns the document.** It sends commands that reference element IDs and receives
  display lists and state, over IPC (desktop) or postMessage (web).

## 10. Time model and the clock

### 10.1 Three time domains

| Domain | Unit | Used for | Persisted? |
|---|---|---|---|
| **Musical** | exact rational: master bar (or local bar) + offset in whole notes | notation, edits, comments | yes |
| **Performance** | musical time on the *unrolled* timeline (repeats, jumps expanded) | playback, loops, anchoring audio | derived |
| **Real** | seconds (f64); sample frames at the device rate | transport, audio clips | clips in seconds; samples never |

### 10.2 Tempo map
Piecewise constant or ramped tempo on the performance timeline; musical ↔ seconds conversion
is analytic and exact (closed form per segment). Sync points are tempo-map edits.

### 10.3 Transport
The audio callback is the clock: each callback advances a sample counter, and events in the
window are emitted at sample-accurate offsets. The playhead reads an atomic position corrected
for output latency. Each play compiles the score and cues one sequence per track plus a click
track; an edit while playing is recompiled in the background and swapped in at an exact frame,
with note chasing so nothing is doubled or lost (`crates/player`, ADR 0002).

**Why not samples or ticks in storage:** a tempo change would move every later note; positions
would depend on the sample rate; tuplets don't land on whole samples. Rationals keep tuplets
and bar sums exact; ticks appear only at MIDI/GP export.

### 10.4 Audio on the timeline
- A clip's **timebase** is *absolute* (default; same seconds when tempo changes) or *musical*
  (follows tempo; needs time-stretching, #296).
- Clips are anchored to a **bar occurrence** (MasterBarId + repeat pass + offset), so inserting
  bars earlier moves them correctly and arranger moves take audio along. Changing the repeat
  structure under a clip **flags** it.
- Clips keep their native sample rate and are resampled on playback.

## 11. Layout and rendering (where open time and input lag are won)

Notation software is slow when it re-lays out more than an edit touched, lays out the whole
score before showing anything, or draws more than is visible. The design avoids all three.

**Pipeline**
1. **Bar intrinsic layout** per track and bar: glyphs, accidentals, beams, stems, spacing
   springs; a pure function of content and context.
2. **Time-aligned spacing:** columns are onset times shared by all visible tracks, so meter
   regions line up by time.
3. **System breaking:** incremental, re-break from the edited system until the breaks line up
   again; manual breaks and "N bars per system" are fixed points (#147); better than greedy:
   #168.
4. **Vertical layout per system:** skylines (#167).
5. **Page breaking** (#143).
6. **Display lists per system**, every item tagged with its element ID for hit-testing.

**Opening:** visible part first, the rest in the background. **Editing:** op → CRDT → read
model → re-layout one column → re-break → changed display lists → draw, < 8 ms.
**Rendering:** WebGL2; SMuFL glyphs in an MSDF atlas; instanced quads sorted by staff, only the
visible ones drawn; colour roles, so themes switch without layout; binary messages, no JSON.

**Built** ([ADR 0004](../adr/0004-layout-and-rendering.md)): horizontal view (one system cut into
one column per master bar) and a continuous page view (greedy breaking, justified systems).
A column is laid out again in 0.06–0.23 ms, so no bar cache is needed yet.

**Stylesheet** (#145): one per song, in the document's `style` map, one entry per setting (last
writer wins per setting; unknown keys are kept and skipped, so new settings need no format
level). Notation switches are `model::Switch` variants that the layout asks; a stylesheet change
lays the song out again. The user's default is a UI preference (localStorage) that new songs
start with; songs that are opened keep their own.

## 19. Repository layout

```
taktloft/
├─ crates/
│  ├─ workspace/   the open song, save/open, autosave journal, song ⇄ player glue
│  ├─ engine/      document + layout behind the UI's commands
│  ├─ player/      transport, sequences, mixer state, inserts, saved song state
│  ├─ document/    CRDT store (Loro), ops, undo, sync, read model
│  ├─ io-gp/  io-native/   (io-midi, io-musicxml, io-mscz in M05)
│  ├─ layout/      engraving, display lists, glyph atlas
│  ├─ playback/    playback compiler: repeat unrolling, tempo map
│  ├─ guitar/      guitar and bass engine
│  ├─ amp/         built-in amp, NAM core, cabinet convolution
│  ├─ synth/       SoundFont player
│  ├─ sampler/     SFZ-subset sampler (drums, sound packs)
│  ├─ plugins/     VST3 / CLAP hosting
│  ├─ audio/       engine, graph, devices
│  ├─ io-audio/    audio file writing (export)
│  ├─ downloads/   free instrument downloads
│  ├─ model/       domain types, IDs, meter regions
│  └─ timing/      exact rationals, time signatures
├─ tools/          gpstat, audiocheck, docbench, layoutbench, docgen, kitbuild, tonecheck,
│                  testplugin, devserver
├─ ui/             TypeScript UI + WebGL2 score renderer; scripts/ for Playwright
├─ apps/desktop/   Tauri shell          (apps/web/ and server/ in M10)
├─ bench/          benchmarks; bench/corpus/ is private and git-ignored
├─ handbook/       user handbook (Starlight)
├─ knowledge/      research vault: sourced, dated facts
└─ docs/           PLAN.md, adr/, design/
```

`crates/document` is separate from `crates/model` so importers, layout and playback don't depend
on the CRDT library; `crates/timing` isn't called `time` to avoid clashing with the crates.io
crate. Crate names are generic: the product name lives in one constant. Layers: ADR 0009.

## 9. Document model: the tree

```
Score
├─ Meta            title, artist, album, words/music, copyright, notes
├─ MasterBars      ordered list, shared by all tracks: time sig, key sig, repeats, endings,
│                  section, directions (Segno, Coda, D.S., Fine…), triplet feel
├─ Sections        arranger blocks: name, colour, master-bar range, groove
├─ Automation      master lanes: tempo (+ ramps), master volume
├─ Tracks          ordered list: owner, instrument, tuning, capo, staves, sound,
│  │               automation lanes (volume, pan, …)
│  ├─ MeterRegions polymeter: own time signatures for a range of master bars
│  └─ Bars         map MasterBarId → Bar (per staff); inside a meter region: its local bars
│     └─ Voices    1..4
│        └─ Beats  ordered list: duration, dots, tuplet, rest, beat effects, chord, lyrics
│           │      ── one CRDT value per beat, notes included (rule 8) ──
│           └─ Notes  string+fret | pitch | drum piece; tie; velocity; note effects
├─ Mixer           channels, inserts, sounds                    (own CRDT container)
├─ Audio tracks    clips → content-addressed blob refs          (M11)
└─ Comments        threads anchored to element IDs              (M10)
```

## 13. File formats

| Format | Read | Write | Milestone / issue |
|---|---|---|---|
| GP7/8 `.gp` (ZIP + GPIF) | ✔ | opt-in | write: M05 #161 |
| GP6 `.gpx` | ✔ (drums: #163) | – | |
| GP5 | ✔ | – | |
| GP3, GP4 | M05 #158 | – | |
| Native `.tlft` | ✔ | ✔ | ZIP: manifest + CRDT snapshot + content-addressed blobs; format level; autosave journal ([ADR 0007](../adr/0007-native-file-format.md)) |
| MusicXML 4 | M05 #155 | M05 #155 | meter regions on the shared grid with ties |
| MIDI (SMF) | M05 #154 | M05 #154 | round-trip tested |
| PDF / print | – | M05 #151, #152 | |
| SVG / PNG | – | M05 #153 | |
| Audio (WAV/FLAC/MP3/OGG) | M11 #245, #275 | ✔ M05 #157 | AIFF #397 |
| ASCII tab | clipboard ✔, files #156 | clipboard ✔, files #156 | |
| MuseScore `.mscz` | M05 #160 | – | |
| PowerTab, TablEdit | M05 #159 | – | |
| TuxGuitar `.tg` | M05 #165 | – | |
| DAWproject | – | M13 #286 | |

**Testing:** a private corpus (git-ignored) imported by `cargo test`; alphaTab's feature files
as committed fixtures; fuzzing for every binary importer (#170); round trips; golden-image
rendering tests (#169).


## 14. Collaboration (M10, M12)

Moved to GitHub: M10 (#130) and M12 (#132). What stays here is the design.

### 14.1 M10: Cloud songs (first paid release)
Starts after the parity gate. Accounts; cloud songs with offline editing that merges on
reconnect; sharing with roles and read-only links; track ownership; comments anchored to
element IDs; named versions, read-only view, restore as a new change (history is never
rewritten), visual diff; the merge report (§9 rule 8); notifications; the free web viewer for
phones.

### 14.2 M12: Live
Presence and "follow me" playback; live co-editing (mostly UI, the CRDT supports it); warnings
for musical conflicts the CRDT can't judge; later variants (#295).

### 14.3 Server
- **One binary, two setups.** Self-hosted: Docker, SQLite, local disk, built-in accounts.
  Hosted: Postgres, S3-compatible storage, billing module.
- Sync: CRDT updates over WebSocket; the server relays and persists snapshots and updates.
- Audio blobs: content-addressed, fetched lazily, never inside the CRDT.
- Auth: email + password or magic link; OpenID Connect optional.


## 15. DAW features (M13: recording & mixing)

Moved to GitHub (#133). Scope: **demos, not productions.** An instrument track owns its
notation and zero or more audio lanes; per section the source is *synth* or *recording*.
Out of scope at first: time-stretching, piano-roll editing, mastering, video, transcription
from audio or PDF.
