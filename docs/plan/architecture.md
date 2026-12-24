<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Taktloft plan: architecture, time, layout and repository (§7, §10, §11, §19)

Part of [`docs/PLAN.md`](../PLAN.md); same section numbers (§7, §9 tree, §10, §11, §13–§15, §19). §8 (tech stack)
and the §9 rules stay in the main file.

## 7. Architecture overview

The product's four parts, as one picture of what talks to what: the **UI shell** (TypeScript; WebGL2
score canvas drawing display lists) sends edit commands and gets display lists and state; the
**host** (Tauri app, or `tools/devserver` for browser tests) carries them, and its **workspace**
(composition root) holds the open song, save and open, the autosave journal and the song ⇄ player
glue; the **engine** (domain ops → CRDT store (Loro) → read model → layout; undo, history, file I/O,
sync in M10) and the **player** (playback compiler, transport, mixer, inserts) are the two cores;
the **real-time audio thread** (sample clock → instruments → inserts → master → device) takes the
player's sequences, swapped in lock-free. The crates, their layers and what each uses:
[`docs/architecture.md`](../architecture.md), generated from the build's own layer rules (#380).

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
3. **System breaking** (#168): total fit, the breaks with the least badness over the whole song,
   not line by line; incremental: an edit goes on from the edited bar until the breaks line up
   again; manual breaks and "N bars per system" are fixed points (`BreakRule`, #147).
4. **Vertical layout per system** (#167): each staff's marks are in **rows** (chord names, volta,
   dynamics, lyrics, …), stacked outwards from the staff by their skylines, then the staves by
   theirs. New text above or below a staff is a new row (`crates/layout/src/rows.rs` says how).
5. **Page breaking** (#143).
6. **Display lists per system**, every item tagged with its element ID for hit-testing.

**Opening:** visible part first, the rest in the background. **Editing:** op → CRDT → read
model → re-layout one column → re-break → changed display lists → draw, < 8 ms.
**Rendering:** WebGL2; SMuFL glyphs in an MSDF atlas; instanced quads sorted by staff, only the
visible ones drawn; colour roles, so themes switch without layout; binary messages, no JSON.

**Built** ([ADR 0004](../adr/0004-layout-and-rendering.md)): horizontal view (one system cut into
one column per master bar), a continuous page view (steps 3 and 4, justified systems) and pages on
paper (#143, #144).
A column is laid out again in 0.06–0.23 ms, so no bar cache is needed yet.

**Stylesheet** (#145): one per song, in the document's `style` map, one entry per setting (last
writer wins per setting; unknown keys are kept and skipped, so new settings need no format
level). Notation switches are `model::Switch` variants that the layout asks; a stylesheet change
lays the song out again. The user's default is a UI preference (localStorage) that new songs
start with; songs that are opened keep their own.

## 19. Repository layout

`crates/` (the libraries), `tools/`, `ui/` (TypeScript UI + WebGL2 score renderer; `scripts/` for
Playwright), `apps/desktop/` (Tauri shell; `apps/web/` and `server/` in M10), `bench/`
(`bench/corpus/` is private and git-ignored), `handbook/` (user handbook, Starlight), `knowledge/`
(research vault: sourced, dated facts) and `docs/` (`PLAN.md`, `adr/`, `design/`). Every crate with
its layer, one line and what it uses, and the UI's folder layers:
[`docs/architecture.md`](../architecture.md), generated.

`crates/document` is separate from `crates/model` so importers, layout and playback don't depend
on the CRDT library; `crates/timing` isn't called `time` to avoid clashing with the crates.io
crate. Crate names are generic: the product name lives in one constant.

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

**Hidden tracks** (#471). Hiding a track is a view option, not a document change: the layout
leaves its staves out, so it does no work for tracks nobody sees, but the document, the edit
commands and the clipboard see every staff, and the update names every track's staves by ID
(protocol version 5). A selection is always a list of staff IDs (rule 1: IDs, never positions).
One marked *whole tracks* (copy all tracks, a drag in the track overview, what pasting whole
tracks leaves selected) takes hidden tracks too, and its clip pastes track for track in the
song's order, hidden tracks included; any other clip pastes onto the staves the UI shows.
Rejected: laying out hidden tracks and hiding them in the UI (layout work for every hidden
track on every relayout), and naming the tracks of a selection by index (stale once tracks
are added, removed or reordered).

## 13. File formats

| Format | Read | Write | Milestone / issue |
|---|---|---|---|
| GP7/8 `.gp` (ZIP + GPIF) | ✔ | experimental | the song is fitted to the format first, and what changes is said (#161); meter regions as in MusicXML |
| GP6 `.gpx` | ✔ | – | drums: #163 |
| GP5 | ✔ | – | |
| GP3, GP4 | ✔ | – | #158 |
| Native `.tlft` | ✔ | ✔ | ZIP: manifest + CRDT snapshot + content-addressed blobs; format level; autosave journal ([ADR 0007](../adr/0007-native-file-format.md)) |
| MusicXML 4 | ✔ | ✔ | meter regions on the shared grid with ties |
| MIDI (SMF) | ✔ | ✔ | round-trip tested; repeats written out |
| PDF / print | – | ✔ | the pages of the page views as vector drawing (`crates/pdf`, #151, #152); parts (#149) |
| SVG / PNG | – | M05 #153 | |
| Audio (WAV/FLAC/MP3/OGG) | M11 #245, #275 | ✔ #157 | AIFF #397 |
| ASCII tab | clipboard ✔, files #156 | clipboard ✔, files #156 | |
| MuseScore 3 and 4 `.mscz` | ✔ | – | said again as MusicXML and read as that (`crates/io-mscz`, #160) |
| PowerTab, TablEdit | M05 #159 | – | |
| TuxGuitar `.tg` | ✔ | – | #165 |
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
