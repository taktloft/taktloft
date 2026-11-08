# GP Studio — Product & Architecture Plan

Status: **draft for discussion**, 2026-11-08. Nothing is implemented yet.
Items marked **[DECIDE]** need a decision from the project owner (collected in §16).
"GP Studio" is a working title (see §2.7).

---

## 0. TL;DR

- Build a **tab-first notation editor** that is the fastest in its class on big files,
  sounds better than Guitar Pro out of the box, and hosts **real plugins (VST3 + CLAP)**.
- **One Rust engine** for the document model, layout, playback, file I/O and sync.
  **Desktop app first** (native audio, plugins, recording). A **web companion** comes later,
  built from the same engine compiled to WebAssembly (view, play, comment, light editing).
- The document is built on a **CRDT from day one**, even though networked collaboration is
  Phase 2. Undo/redo, autosave and version history use it from the start, so Phase 2 adds a
  network connection instead of forcing a rewrite.
- **The audio device drives the transport at runtime.** But notes are stored in **musical
  time** (exact fractions), recordings in **absolute time**, and a **tempo map** links them.
  Notes are never stored as sample positions (§6).
- Phase 1 as originally stated ("clone GP8") is too big for one step. Split it:
  **Player → Editor → Notation depth → Interop → Sound v2**, then Collaboration, then DAW.

---

## 1. Vision & positioning

**What:** a notation and tablature editor for guitar first, with drums, bass, keys and other
instruments as full citizens. Playback through built-in instruments or any VST3/CLAP
instrument, shaped by any VST3/CLAP effect. Later: real-time collaboration, then demo
recording on top of the notation.

**Who for [DECIDE]:** working hypothesis: guitarists and **bands writing songs together,
often remotely**; secondarily teachers/students and transcribers.
Positioning: *"Guitar Pro for bands: write it, hear it, discuss it, demo it, together."*

**Differentiators vs Guitar Pro 8**

1. Performance on large files, with measurable budgets (§12).
2. Open plugin ecosystem: VST3 and CLAP effects **and** instruments.
3. Better default guitar/bass sound with zero third-party plugins (§8).
4. Real-time collaboration, anchored comments, named versions.
5. Demo recordings that replace the synthesized sound per track or per section.

**Competitive landscape** (know where the gap is):

| Product | Strength | Gap we exploit |
|---|---|---|
| Guitar Pro 8 | Tab UX, decent sound, huge file ecosystem | Performance, closed FX system, no co-editing, no demo recording |
| MuseScore 4 | Free, good engraving, great orchestral sound | Tab is second-class, guitar playback weak, no co-editing |
| TuxGuitar | Free, imports GP | Dated UX, weak sound |
| Songsterr | Huge tab library, web editor with revisions | Web only, no plugins, limited notation |
| Flat.io / Noteflight | Real-time collaborative notation in the browser | Education focus, weak guitar sound, no plugins |
| Soundslice | Excellent web player, notation synced to real recordings | Not built for band songwriting, no plugins |
| Dorico | Best-in-class engraving, has tab | Expensive, not tab-first, no co-editing |

Collaboration alone is not a moat (Flat.io already has it). The **combination** is the pitch:
GP-grade tab editing + speed + real plugins + co-editing + demos.

**Keep from Guitar Pro:** fast keyboard-driven tab entry, beat-based editing model, effect
palette, multitrack and horizontal views, fretboard/keyboard/drum input views, loop and speed
trainer, stylesheets, per-track sound presets.
**Keep from MuseScore:** engraving approach (skyline collision avoidance, spring-based
spacing), command-based undo, MusicXML depth, palettes, accessibility work.
*Ideas only, not code* (see §2.7).

---

## 2. Challenges to the original idea, and how the plan resolves them

### 2.1 "Phase 1 = rebuild Guitar Pro 8"
GP8 is the result of roughly two decades of work by a dedicated company. Its feature list
(dozens of techniques, drum notation, stylesheets, printing, sound engine, four voices,
repeats/D.S./Coda, chord library, lyrics…) is many person-years. As a single milestone it
never ships.
**Resolution:** ship a **read-only Player** first (import GP files, render fast, play great
with plugins). That is already useful, validates the two hardest promises (performance and
sound), and gives a real-file test corpus before the editor exists. Then grow the editor in
milestones (§13).

### 2.2 "Collaboration is Phase 2"
Phasing the *feature* is right. Phasing the *architecture* is not. A model that edits objects
in place and addresses them by index ("track 3, bar 17, beat 2") can't be made collaborative
later without what is effectively a rewrite. Desktop notation apps have generally stayed
single-user for this reason.
**Resolution:** from day one every object has a stable ID, every change is a domain operation,
and the document is stored in a CRDT (§5). Phase 2 then adds a server and a network
connection; the editor itself does not change.

### 2.3 "The sample rate should be the master clock, not tempo/notation"
Half right, and the right half matters.
- **Runtime, yes:** the audio device's sample counter must drive the transport: playhead,
  metronome, event scheduling, recording. Never a UI timer.
- **Storage, no:** notes must not be stored as sample positions. A tempo change would move
  every later note, sample rates differ (44.1 vs 48 kHz), and tuplets don't land on whole
  samples. Every DAW (Studio One included) stores notes in musical time, audio in absolute
  time, and converts through a tempo map.

**Resolution:** three time domains + tempo map + sample-clock transport (§6).
Plus a subtlety the original idea missed: **repeats**. Notation has repeats, alternate endings
and D.S./Coda; a recording lives on the *unrolled* timeline. The model must handle recordings
whose underlying bar structure changes later (§6.4).

### 2.4 "Web app or native app?"
Neither alone. Browser **rendering** is fast enough (Figma, Soundslice and Flat.io prove a
browser can draw complex documents smoothly). The blockers are all in **audio**:
- Browsers **cannot load VST/CLAP plugins**. That kills the open-plugin differentiator.
- Low-latency recording and monitoring through an amp sim needs native drivers (ASIO,
  CoreAudio); browser audio adds latency and offers little device control.
- Multi-gigabyte sample libraries and multi-core audio graphs are awkward in a browser.

Collaboration doesn't need a web app either: Word desktop co-edits too. Collaboration is a
property of the **sync server**, not the client.
**Resolution:** one engine, two shells. **Native desktop first** (full feature set);
**web companion** later from the same engine compiled to WebAssembly (view, play with
built-in sounds, comment, light editing). This is the Word desktop + Word Online model.

### 2.5 "Generate a DI guitar from MIDI, then shape it with VST plugins"
The direction is right (open ecosystem instead of a closed FX system), with four corrections:
1. **MIDI is too lossy for guitar.** It loses string, fret, pick direction, slide targets,
   bend curves, harmonic type, palm-mute amount. The internal event format must be richer;
   MIDI is only an export or a down-conversion for third-party instruments (§8.2).
2. **The DI is where realism is won or lost.** An amp sim amplifies the flaws of a synthetic
   DI (missing pick attack variation, string noise, sympathetic resonance). The DI engine is
   the single biggest sound risk and gets its own spike (§13, S4).
3. **Most users own no amp-sim plugins.** Ship good defaults: built-in Neural Amp Modeler
   playback (open source) plus cabinet impulse responses.
4. **The fastest path to great sound is third-party instruments.** Supporting VSTi/CLAP
   instruments with **articulation maps** (keyswitches per technique) lets users with
   Superior Drummer, Shreddage or orchestral libraries sound great immediately.

And one collaboration-specific problem: **plugins exist per machine.** If you use a paid amp
sim and your bandmate doesn't own it, they can't hear your tone. Fallback: show the plugin as
missing, bypass it, or play the owner's frozen (bounced) audio, shared with the document (§8.4).

### 2.6 "Support GP, MuseScore and TuxGuitar formats"
- **Importing GP3/4/5, GPX, GP7/8 is essential**: it's how users bring their existing tabs.
- **MusicXML is the real interchange format** (MuseScore, Dorico, Sibelius, Finale all speak
  it). Better value than writing native MuseScore files.
- **Exporting to GP8's format** is possible but risky: the format is undocumented, changes with
  GP releases, and a subtly broken export damages trust. Low priority, opt-in.
- **MuseScore .mscz import** is useful but changes between major versions; read-only.
- **TuxGuitar** has few users and exports GP5 anyway: low priority.
- **Add DAWproject** (open format from Bitwig and PreSonus) in Phase 3 to hand a demo to
  Studio One or Bitwig for real production.

### 2.7 "Take the good parts from Guitar Pro and MuseScore"
- MuseScore is **GPLv3**. Reading its code to learn is fine. Copying code into this project
  makes this project GPLv3. Decide the licence first (§16).
- alphaTab (MPL-2.0) is the best public reference for GP file formats.
- **Name:** "GP" is strongly associated with Guitar Pro (an Arobas Music trademark). Fine as
  a codename; rename before any public release.

### 2.8 "Performance is really, really important"
Then it has to be a number, not an adjective. §12 defines budgets that CI enforces from the
first spike. Input needed: *which* GP8 operations feel slow, and the actual slow files (§16).

### 2.9 Robustness: third-party plugins crash
In a collaborative document app, a crashing plugin must not take down the app or lose work.
The CRDT log gives continuous autosave for free; the plugin host is designed so plugins can
later run out-of-process (crash isolation, as in Bitwig).

---

## 3. Architecture overview

```
┌──────────────────────────── UI shell (TypeScript, web tech) ─────────────────────────────┐
│  panels · menus · inspector · mixer · palettes │ score canvas (WebGL2 / WebGPU):          │
│                                                │ draws display lists; local scroll, zoom, │
│                                                │ hit-testing — no round trip              │
└──────────────────────▲─────────────────────────────────────────────┬─────────────────────┘
                       │ view updates (display lists, UI state)      │ commands (element IDs)
┌──────────────────────┴─────────────────────────────────────────────▼─────────────────────┐
│  ENGINE (Rust) — same code native and WASM                                                │
│   domain ops ─▶ CRDT store (Loro) ─▶ read model (compact, cache-friendly)                 │
│                  │ history · versions · undo          │                                    │
│                  └─ sync client (Phase 2)             ├─▶ layout (incremental, parallel)   │
│   file I/O: GP3–8, MusicXML, MIDI, MSCZ, native       │      └─▶ display lists per system  │
│                                                       └─▶ playback compiler                │
│                                                              (score → performance events)  │
└───────────────────────────────────────────────────────────────┬─────────────────────────┘
                                                                │ lock-free, atomically swapped
┌───────────────────────────────────────────────────────────────▼─────────────────────────┐
│  AUDIO ENGINE (Rust, real-time thread; desktop full, web reduced)                         │
│   transport (sample clock) ─▶ instruments: guitar/bass engine · SF2/SFZ · VSTi/CLAP       │
│   ─▶ insert FX: built-ins · NAM · cab IR · VST3/CLAP ─▶ channels ─▶ buses ─▶ master ─▶ out │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Desktop:** engine + audio run in the native process (Tauri backend); UI in the webview.
- **Web:** same UI; engine compiled to WASM in a Web Worker; audio via AudioWorklet with
  built-in instruments only.
- **The UI never owns the document.** It sends commands that reference element IDs and receives
  display lists and state. The same protocol runs over IPC (desktop) and postMessage (web).
  Scrolling, zooming and hit-testing are local to the UI.

---

## 4. Platform & tech stack (recommendation, to be confirmed by Phase 0 spikes)

| Area | Choice | Why |
|---|---|---|
| Engine language | **Rust** | Memory safety in a heavily concurrent app (audio thread, layout workers, sync, plugin callbacks); first-class WASM target; strongest CRDT ecosystem |
| Desktop shell | **Tauri 2** | Native Rust backend + system webview; small footprint |
| UI | **TypeScript** + a light framework (Solid or Svelte) | Most productive for complex panels and dialogs; shared with the web companion |
| Score canvas | Custom **WebGL2** renderer (WebGPU where available) | Instanced glyph quads from an MSDF atlas; fast at any zoom |
| Audio I/O | **cpal** | WASAPI, ASIO, CoreAudio, ALSA/JACK/PipeWire |
| Plugin hosting | **VST3** (SDK is MIT since v3.8, Oct 2025) and **CLAP** (MIT, via `clack`) | No licensing obstacle; AU (macOS) and LV2 (Linux) later |
| CRDT | **Loro** (MIT); Automerge as fallback | Movable lists/trees, version checkout ("time travel"), local-only undo |
| Music font | **Bravura** (SMuFL, SIL OFL) | Standard notation font |
| Default sounds | MuseScore General SF3 (MIT), SFZ (sfizz, BSD-2, or native), Neural Amp Modeler core (MIT), convolution for cab IRs | All permissively licensed |
| Server (Phase 2) | Rust (axum), Postgres, S3-compatible blob storage, WebSocket sync | Same language as the engine |

**Alternatives considered**

- **C++ with JUCE + Tracktion Engine.** The most proven route for plugin hosting and DAW
  features (Tracktion provides tempo maps, recording, an edit model). Costs: JUCE 8 is AGPLv3
  or paid; Tracktion Engine is GPLv3 or paid; weaker CRDT options; web build via Emscripten.
  Choose this if Phase 3 speed matters more than everything else and the licences are acceptable.
- **All-native Rust GUI** (Slint, iced, GPUI). No webview, but pro-app widgets (docking,
  text input, accessibility) are less mature, and the web companion would need a second UI.
- **Electron instead of Tauri.** Same Chromium on every OS (Tauri on Linux uses WebKitGTK,
  which is slower and quirkier) at the cost of memory. Fallback if the spike shows WebKitGTK
  problems.

**Risks to validate in Phase 0:** VST3 hosting from Rust (fewer examples than JUCE; a thin C++
shim around the official SDK is the fallback), opening plugin editor windows from a Tauri app,
WebKitGTK canvas performance on Linux.

---

## 5. Document model

Mirrors Guitar Pro's hierarchy, which maximises import fidelity (alphaTab uses the same shape):

```
Score
├─ Meta            title, artist, album, words/music, copyright, notes
├─ MasterBars      ordered list, shared by all tracks:
│                  time sig, key sig, repeat start/end + count, alternate endings,
│                  section/marker, directions (Segno, Coda, D.S., Fine…), tempo events,
│                  triplet feel
├─ Tracks          ordered list: instrument, tuning, capo, staff config
│  │               (tab / standard / slash / drum), playback source
│  └─ Bars         map MasterBarId → Bar (per staff)
│     └─ Voices    1..4
│        └─ Beats  ordered list: duration, dots, tuplet, rest, beat effects
│           │      (strum, whammy curve, tremolo picking, chord ref, text, lyrics)
│           └─ Notes  set: string+fret | pitch | drum piece; tie; note effects
│                     (bend curve, slide, hammer/pull, harmonic, vibrato, palm mute,
│                      let ring, ghost, dead, accent, grace, …)
├─ Mixer           channels, plugin chains, automation        (own CRDT container)
├─ Comments        threads anchored to element IDs            (Phase 2)
└─ Audio lanes     clips, takes → content-addressed blob refs (Phase 3)
```

**Rules**

1. Every object has a stable, globally unique ID. Edits reference IDs, never indices.
2. Beat positions are **derived** (sum of preceding durations), not stored. Inserting a beat
   shifts the rest naturally, as in GP.
3. Bars are keyed by MasterBarId, so inserting a bar inserts it in every track atomically, even
   with concurrent edits.
4. Bars may be **incomplete or overfull**. GP already tolerates this and marks such bars red.
   This tolerance is what makes CRDT merges safe: a concurrent edit that overfills a bar shows
   a warning; it never produces a corrupt document.
5. All edits go through a small set of **domain ops** (insert beat, set fret, set duration,
   apply effect, …) that translate to CRDT operations. Undo/redo uses the CRDT's undo manager,
   which undoes only the local user's own changes, which is also correct for collaboration.
6. **Two representations.** The CRDT store is the source of truth. A compact, cache-friendly
   **read model** (arena-allocated, IDs mapped to dense indices) is updated from CRDT change
   events and used by layout and playback. Layout never walks the CRDT directly.
7. Fretted instruments store string+fret and derive pitch from tuning and capo; other
   instruments store pitch; drums store a drum-piece ID mapped to articulations.

---

## 6. Time model and the clock

### 6.1 Three time domains

| Domain | Unit | Used for | Persisted? |
|---|---|---|---|
| **Musical** | exact rational: bar + fraction of a whole note | notation, edits, comments | yes |
| **Performance** | musical time on the *unrolled* timeline (repeats, endings, D.S./Coda expanded) | playback, loops, anchoring recordings | derived |
| **Real** | seconds (f64); sample frames at the device rate | transport, audio clips, rendering | clips in seconds; sample positions never |

### 6.2 Tempo map
Piecewise constant or linearly ramped tempo on the performance timeline (GP supports gradual
tempo changes). Musical ↔ seconds conversion is analytic (integral of 1/tempo per segment,
binary search across segments): exact and fast.

### 6.3 Transport
The audio callback is the clock. Each callback advances a sample counter; the engine maps the
window `[t, t+n)` to a performance-time range through the tempo map and emits the events in
that window at sample-accurate offsets. The UI playhead reads an atomic position, corrected for
output latency.

**Why notes are not stored as samples**
1. A tempo change would move every later note: one edit becomes thousands, and in a shared
   document it collides with everyone else's edits.
2. Positions would depend on the device sample rate (44.1 vs 48 kHz).
3. Tuplets at most tempos don't land on whole samples, so rounding errors accumulate.
4. Users edit bars, beats and durations, not seconds.

**Why rationals instead of ticks:** tuplets (5:4, 7:8, nested) stay exact and bar sums stay
exact. Ticks (e.g. 960 per quarter) appear only at MIDI/GP export.

### 6.4 Consequences for Phase 3 (designed now)
- Each audio clip has a **timebase**: *absolute* (default for recordings; stays at the same
  seconds when tempo changes) or *musical* (follows tempo; requires time-stretching, later).
- Clips are anchored to a **bar occurrence** (MasterBarId + repeat pass + offset), so inserting
  bars earlier in the song moves them correctly. Changing the repeat structure underneath a
  recording **flags** the clip instead of silently misaligning it.
- Sample rate is a device setting. Clips keep their native rate and are resampled on playback.

---

## 7. Layout and rendering (where performance is won)

Large-score slowness in notation software typically comes from re-laying out more than an edit
touched and drawing more than is visible. The design avoids both.

**Pipeline**
1. **Bar intrinsic layout** (per track and bar): glyph choice, accidentals, beams, stems,
   spacing springs and minimum widths. A pure function of bar content + context (clef, key,
   time signature, tuning, stylesheet). Cached by content hash; computed in parallel.
2. **Column spacing:** a master-bar column across all visible tracks; width = max of the
   tracks' minimum widths, distributed by springs.
3. **System breaking:** greedy first, optimal later. Incremental: re-break from the edited
   system and stop as soon as the breaks line up with the previous result.
4. **Vertical layout per system:** stack staves; skyline-based collision avoidance for
   effects, bend arrows, text, dynamics.
5. **Page breaking.**
6. **Display lists per system:** positioned glyphs, lines and curves, each tagged with its
   element ID for hit-testing.

**Views:** horizontal continuous (no system breaking; simplest, ships first), page view,
vertical continuous.

**Rendering:** GPU; SMuFL glyphs in an MSDF atlas (sharp at any zoom); instanced quads; only
visible systems drawn; display lists cached per system; spatial index per system for
hit-testing in the UI without a round trip.

**Edit path:** op → CRDT (µs) → read-model update → re-layout 1 bar + re-break 1–2 systems
→ send changed display lists → draw. Budget: < 8 ms.

---

## 8. Audio engine and sound generation

### 8.1 Engine
- Real-time rules: no allocation, locks or I/O on the audio thread; lock-free queues; compiled
  event streams are swapped atomically when the score changes, so **editing during playback
  never glitches or restarts playback**.
- Graph: instrument → insert chain → channel strip → buses → master. Independent tracks
  processed in parallel across cores. Plugin delay compensation.
- Offline render (export WAV/FLAC/MP3), track freeze.
- Plugin host behind an interface: in-process implementation first, out-of-process later.

### 8.2 Playback compiler: score → performance events (not MIDI)
Internal events carry note ID, string, fret, pitch, velocity, technique, and continuous
per-note curves (bend, vibrato, slide, whammy). For third-party instruments they are
down-converted to MIDI 1.0 / MPE / MIDI 2.0 plus keyswitches via **articulation maps** (the
idea behind Cubase expression maps and Studio One sound variations). Compiled per bar and
cached, so an edit recompiles one bar.

### 8.3 Sound sources

| Tier | Source | Gives | Effort |
|---|---|---|---|
| 0 | SF2/SF3 sampler + MuseScore General SF3 | Every General MIDI instrument immediately, web included | Low |
| 1 | VSTi/CLAP instruments + articulation maps | Pro sound for users who own libraries | Medium |
| 2 | **Built-in guitar/bass DI engine** + built-in NAM amp + cab IR | Good guitar tone with zero third-party plugins | High: **the core sound bet** |
| 3 | SFZ sampler | Many free sampled guitars and drum kits | Medium |

**Guitar DI engine: physical modelling first** (extended Karplus-Strong / digital waveguide,
sampled pick excitation, pickup model), because:
- a tab already contains the physical parameters a model needs (string, fret, technique);
- continuous gestures (bends, slides, vibrato, legato) are natural for a model and awkward for
  samples;
- it is small enough for the web build (no gigabytes of samples).

Main risk: realism. Phase 0 includes a blind A/B listening test against GP8 and a small
sampled-DI prototype before committing. Neural synthesis is a later research option.

**Drums:** samples (physical models don't win here). Permissively licensed kits via SFZ; drum
maps for GM and common drum VSTis.

### 8.4 Plugins and collaboration
Plugins are per machine. When a collaborator lacks a plugin: show it as missing, bypass it,
or play the owner's **frozen stem** (bounced audio shared with the document as a blob).

---

## 9. File formats

| Format | Read | Write | Priority | Notes |
|---|---|---|---|---|
| GP7/8 `.gp` (ZIP + GPIF XML) | ✔ | later | P1 | Most current files; alphaTab is the reference |
| GP6 `.gpx` (compressed container + GPIF) | ✔ | – | P1 | |
| GP3/4/5 (binary) | ✔ | – | P1 | Huge legacy corpus |
| MusicXML 4 | ✔ | ✔ | P1 | Interchange with MuseScore/Dorico/Sibelius/Finale |
| MIDI (SMF) | ✔ | ✔ | P1 | |
| Native | ✔ | ✔ | P1 | ZIP: manifest + CRDT snapshot/updates + blobs |
| MuseScore `.mscz` | ✔ | – | P2 | Changes between 3.x and 4.x |
| PDF / print / SVG / PNG | – | ✔ | P2 | |
| Audio export (WAV/FLAC/MP3) | – | ✔ | P2 | |
| ASCII tab | maybe | ✔ | P3 | |
| TuxGuitar `.tg`, PowerTab `.ptb` | ✔ | – | P3 | |
| GP7/8 export | – | ✔ | P3 | Undocumented, moving target; opt-in |
| DAWproject | – | ✔ | Phase 3 | Hand-off to Studio One / Bitwig |

**Testing:** a private corpus of real files (copyrighted tabs can't go in the repo), fuzzing
for every binary importer, import → export → import round trips, golden-image rendering tests.

---

## 10. Collaboration, comments, versions (Phase 2)

- **Sync:** CRDT updates over WebSocket to a sync server that relays and persists (snapshots +
  incremental updates). Offline edits merge on reconnect.
- **Presence:** who is here, their selection, their playhead. Ephemeral, not in history.
- **Granularity:** note-level simultaneous editing works thanks to the CRDT, but expected real
  usage is "each person owns their instrument". Soft indicators per track or bar range
  ("Alex is editing Bass, bars 17–24") reduce conflicts socially rather than technically.
- **Musical conflicts** the CRDT can't judge (overfull bars, two notes on the same string at
  the same beat) are shown as warnings for a human to resolve.
- **Comments:** threads anchored to element IDs (note, beat range, bar range, track); survive
  edits; resolve/reopen; @mentions; optional link to a playback time.
- **Versions:** named versions are recorded points in history. View any version read-only;
  **restore** writes the old state as a new change (history is never rewritten); **visual diff**
  between versions (changed bars highlighted, author per change). Later: branches/"variants"
  for trying alternative parts.
- **Permissions:** owner, editor, commenter, viewer; share links.
- **Audio blobs** (Phase 3): content-addressed in object storage, fetched lazily, never inside
  the CRDT.
- **Hosting [DECIDE]:** hosted service (accounts, running costs → subscription), self-hostable,
  or both. Design keeps both possible.
- **Web companion:** open a shared link, view, play (built-in sounds), comment, light editing.

---

## 11. DAW features (Phase 3)

Scope: **demos, not productions.** Concept: an instrument track owns its notation **and** zero
or more audio lanes (takes). Per section, the playback source is chosen: *synth* or *recording*.
This replaces one instrument with a demo without turning the song into a DAW project.

- Record mono/stereo onto a track's lane: count-in, click, punch in/out, loop recording into takes.
- Input monitoring through the track's plugin chain at low latency (amp sim for guitar).
- Round-trip latency measurement and compensation.
- Import audio; simple edits (split, trim, fade, move); basic comping.
- Mixer: volume, pan, mute/solo, sends, buses, automation of volume/pan/plugin parameters.
- Export mixdown and stems; **DAWproject export** for real production in Studio One/Bitwig.
- Collaboration: recordings sync as blobs; everyone hears the demo.

Out of scope initially: time-stretching/warping, piano-roll editing beyond notation, mastering, video.

---

## 12. Performance budgets & quality gates

Reference hardware: a mid-range 4-core laptop. Reference files: a synthetic "monster"
(≥ 25 tracks, ≥ 400 bars, ≈ 200k notes) plus the slowest real GP files available.

| Metric | Budget |
|---|---|
| Open GP file → first page visible | < 1 s |
| Full layout complete (background) | < 2 s |
| Single-note edit → on screen | < 8 ms p99, independent of file size |
| Scroll / zoom | 120 fps, no frame > 16 ms |
| Play → first sound | < 50 ms |
| Edit during playback → audible | < 100 ms, no dropout |
| Audio buffer | 128 samples @ 48 kHz, 25 tracks of built-in instruments, < 50 % DSP load |
| Memory (excluding sample libraries) | < 500 MB |
| Save | < 200 ms (incremental) |

**CI gates:** benchmarks on every change with regression alerts; golden-image rendering tests;
property tests that random concurrent edits on N replicas converge; importer fuzzing; audio
null tests for the engine.

---

## 13. Roadmap

Each milestone ends with something usable and measured against §12.

### Phase 0: Spikes (decide the stack with numbers, not opinions)
- **S1 Render:** minimal GP7/8 importer → horizontal layout → WebGL renderer in Tauri.
  Measure on the monster file on Windows, macOS and Linux.
- **S2 Audio:** cpal output + SF3 synth; host one VST3 and one CLAP effect, open their editor
  windows; stable at 128 samples.
- **S3 Model:** monster file into Loro: import time, memory, snapshot size, two-replica sync,
  undo.
- **S4 Sound:** guitar physical-model prototype → NAM → blind A/B against GP8 and a sampled DI.
- **Output:** architecture decision records in `docs/adr/`.

### Phase 1: Notation app
- **M1 Player:** import GP3–8; tab + standard notation; horizontal + page view; multitrack;
  playback with cursor, loop, speed, count-in, metronome; mixer with VST3/CLAP inserts; SF3 +
  guitar engine v1. Read-only, and already a product ("the fast GP player with real plugins").
- **M2 Editor core:** keyboard tab entry (GP-style), durations, rests, dots, tuplets, voices,
  ties, copy/paste, undo/redo, bar insert/delete, time/key signatures, tuning/capo, native
  format with continuous autosave.
- **M3 Notation depth:** all GP techniques with playback; repeats/endings/D.S./Coda; chord
  diagrams; lyrics; sections; tempo automation; drums; keys (grand staff); bass.
- **M4 Interop & output:** MusicXML in/out, MIDI in/out, MSCZ import, PDF/print, parts,
  stylesheets, audio export.
- **M5 Sound v2:** guitar engine v2, SFZ, VSTi articulation maps, NAM + IR built in, freeze.

### Phase 2: Collaboration
Sync server and accounts, cloud documents, presence, comments, versions and diff, permissions,
web companion.

### Phase 3: DAW
Audio lanes, recording, takes, source switching per section, mixing and automation, stems,
DAWproject export.

**Present from day one regardless of phase:** stable IDs + domain ops + CRDT store, the time
model, the engine/UI command protocol, performance CI.

---

## 14. Proposed repository layout (after Phase 0 confirms the stack)

```
gp-studio/
├─ crates/
│  ├─ model/          domain types, IDs, ops, CRDT binding, read model
│  ├─ time/           rationals, tempo map, repeat unrolling
│  ├─ layout/         engraving, display lists
│  ├─ playback/       score → performance events
│  ├─ audio/          engine, graph, transport, devices
│  ├─ plugins/        VST3 / CLAP hosting
│  ├─ synth/          guitar engine, SF2/SFZ, NAM, IR
│  ├─ io-gp/  io-musicxml/  io-midi/  io-mscz/  io-native/
│  ├─ sync/           (Phase 2)
│  └─ engine/         command protocol; native + WASM builds
├─ ui/                shared TypeScript UI + score renderer
├─ apps/desktop/      Tauri shell
├─ apps/web/          web companion (Phase 2)
├─ server/            (Phase 2)
├─ bench/             benchmarks; private corpus git-ignored
└─ docs/              PLAN.md, adr/
```

---

## 15. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Scope: a GP8-level feature list is many person-years | Never ships | Player-first milestones; strict priorities |
| Guitar sound not convincing | Core promise fails | Spike S4; VSTi path; SFZ |
| VST3 hosting from Rust immature | Plugin promise fails | Spike S2; CLAP first; C++ shim |
| WebKitGTK performance (Linux) | Poor Linux UX | Electron fallback; Linux is the smaller market |
| CRDT overhead on huge files | Performance promise | Separate read model; spike S3 |
| Engraving below MuseScore/Dorico | Looks amateur | Tab-first focus; SMuFL; skylines; golden tests |
| GP format changes | Imports break | Corpus tests; alphaTab reference; MusicXML path |
| Plugin crashes | Data loss | Continuous CRDT autosave; out-of-process hosting later |
| Trademark ("GP") | Forced rename | Rename before public release |
| Server running costs | Business viability | Decide hosting model early |

---

## 16. Open decisions [DECIDE]

1. **Licence and business model:** open source (which licence?) or commercial closed source?
   Decides which dependencies are allowed (JUCE, Tracktion, Qt, Slint) and whether
   MuseScore/TuxGuitar code can be reused.
2. **Team and skills:** solo with AI assistance, or a team? Experience with Rust, C++,
   TypeScript, DSP?
3. **Platforms and order:** Windows and macOS first? Linux as a first-class target?
4. **GP8 pain list:** which operations are slow (opening, edit lag, scrolling, multitrack view,
   playback start, switching tracks)? Collect 3–5 of the slowest real files for the benchmark
   corpus, plus the top "nits" to fix.
5. **Primary user:** solo tabber, band writing remotely, teacher/student, transcriber?
6. **Collaboration hosting:** hosted service, self-hostable, or both?
7. **Name.**
