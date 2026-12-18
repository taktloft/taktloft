# Taktloft — Product & Architecture Plan

Status: **v0.6**, 2026-12-05. The product's lasting decisions, architecture, budgets and rules.
**GitHub issues and milestones are the ground truth for all planning** (work, status, order,
priority, open decisions; §17): this file links to them, and where they disagree the issue is
right (owner, 2026-11-28, #309). History is in `git log -- docs/PLAN.md`, the ADRs
(`docs/adr/`) and closed issues. Facts: the vault, [`knowledge/`](../knowledge/README.md). Open decisions: issues labelled `decision` (§21); an
answer becomes a row in §1.

Section numbers are stable: ADRs, vault notes, code comments and the handbook cite them. To keep
this file under 25 KB (#405) the long sections moved to `docs/plan/` **under the same numbers**;
here each keeps a heading and its conclusions: [`product.md`](plan/product.md) (§2–§6),
[`architecture.md`](plan/architecture.md) (§7, §9 tree, §10, §11, §13–§15, §19),
[`sound.md`](plan/sound.md) (§12), [`process.md`](plan/process.md) (§17, §18, §20).

---

## 0. TL;DR

- **Product:** *from a band's first riff to a finished demo.* A tab-first notation editor, fast at
  **opening files and responding to input**; hosts **real plugins (VST3 + CLAP)**; bands share
  songs with comments and versions and replace a synthesized part with a demo recording.
- **Measured gap:** on the benchmark song GP8 needs **3.5 s to open**, **~1 s per note edit**;
  Taktloft **~90 ms** to import and show it, **3–6 ms** per keystroke (§16).
- **Replace Guitar Pro first** (owner, #97): sound for every GP8 instrument before anything is
  sold; the paid release (M10) waits for the **parity gate** (#246).
- **Business model:** open source + a per-band subscription for hosted collaboration (§4).
- **Stack:** one **Rust engine**, a **TypeScript (Solid) UI**, a **Tauri** desktop app. **Windows
  first, Linux second, macOS later.** Public since 12-12. The document is a CRDT from day
  one; the audio clock drives the transport; notes are stored in musical time.
- **Documentation is part of every feature** (§18.1). **Order:** GitHub milestones `M01`–`M13`
  by name, `M99` Later (§17).

---

## 1. Decisions

The decisions in force. Superseded ones are in git history.

| Date | Topic | Decision | Consequence |
|---|---|---|---|
| 11-08 | Team | Solo with Claude; **Claude writes the code**, the owner reviews (11-09) | Plain, reviewable code (§8) |
| 11-08 | Performance | GP8 is slow to **open** and has **input lag** | Open time and keystroke latency are the headline budgets (§16) |
| 11-08 | Users | **Bands** | Drums, bass, arranger, extended range, per-member tracks first-class (§2) |
| 11-08 | Platforms | **Windows → Linux → macOS** | Linux is the dev machine; Windows test machine; macOS untested (§18) |
| 11-08 | Polymeter | **Supported** through meter regions | Layout aligns tracks by time (§9, §11) |
| 11-08 | Plugins | Prefer **free plugins that may be shipped**; test with the band's too | Built-in sound is redistributable only (§12.6) |
| 11-09 | Business model | **Open source + paid hosting**, per band | §4.1 |
| 11-09 | Licences | App **GPL-3.0-or-later**, server **AGPL-3.0-or-later**, format spec and docs **CC-BY-4.0**; **DCO**, no CLA | GPL code usable with notices; no App Store app (§4.2) |
| 11-09 | Repository | **Private** until the name was cleared; **public 12-12** | #253, #254 |
| 11-09 | Name | **Taktloft**; extension **`.tlft`** (11-20) | §4.5; #252 |
| 11-09 | Documentation | **Extensive handbook, always current**; no feature without its docs | §18.1 |
| 11-09 | Languages | English first; **1.0 ships in English and German** | Message catalog from M01; #255 |
| 11-11 | NAM | **NAM's C++ core** vendored, built with `cc`; `nam-rs` only for the web | C++20 compiler in every desktop build (ADR 0005) |
| 11-15 | Learned guitar sound | **Paused**; the waveguide engine is the guitar sound | Resume only as a hybrid or small vocoder (#294) |
| 11-16 | Guitar sound | The **physical model** is the default guitar and bass sound; MuseScore General SF3 and the Taktloft Rock Kit ship in the installer | Tuning in M07 (#213); §12.6 |
| 11-16 | UI | **Solid** + **Paraglide JS** (§8); **modular panels** (dockview, 11-19; ADR 0006); **Studio** plus **Focus** layout, colours from one accent (11-20; `docs/design/ui-redesign/`) | Guitar Pro-like default layout; virtual drums and synths in M02 |
| 11-20 | Default bass | **Taktloft's simulated bass**; Surge XT not bundled | Users install instruments themselves; Surge XT fetched since 11-29 (§12.6) |
| 11-25 | Release order | **M05 and M07 before M10** (owner, #97): replace Guitar Pro first, with sound for every GP instrument | Parity gate (§17); #172 |
| 11-25 | Not built | **Fretlight**, **mySongBook**, **GP's RSE sound banks** (replaced by §12.7), **activation and licence management** | Not in the roadmap |
| 11-26 | Edit panel | One **Edit** panel (Note · Bar · Track · Song); **search** (Ctrl+K) runs commands | `docs/design/issues/99/merge/` |
| 11-27 | Roadmap | **Roadmap on GitHub** milestones and issues; the plan keeps decisions and architecture | §17 |
| 11-28 | Planning | **Issues are the ground truth**; Markdown links to them. Every bug fix or feature asked for in chat starts as an issue; its pull request closes it | CLAUDE.md; #309 |
| 11-28 | Audio track | **No single GP8-style audio track before M10** (owner, #172): audio tracks come with M11 (#245); M08 is the parity gate alone. A free release after M05 is undecided | §5.4, §12.5 |
| 11-29 | Instruments ([#339](https://github.com/taktloft/taktloft/issues/339)) | **One interface and catalog** for built-in and hosted instruments; a track plays the SoundFont or an instrument; built-ins stay Rust and WASM-capable; the amp is an **insert**; **Surge XT** is the one third-party instrument we fetch | §12.3, §12.6; #382–#385 |
| 12-02 | Layout and sizes | Edit panel **left**, track overview and mixer as bottom tabs; **100 % interface = 0.9, 100 % score = 0.8** of the old unscaled sizes; a personal default and one layout per song in localStorage, never in the song file | #350 |
| 12-03 | CI | Private: CI nightly only (#359). **12-13, public: CI on every pull request** (Linux, Windows, exe and AppImage to try), nightly stays; **a release attaches the installers** | §18; #536, #584, #585 |
| 12-03 | Architecture | **Clean architecture before more features**: M04 inserted (old M04–M12 are M05–M13); dependencies flow one way, enforced by `./build.sh check` | §17; ADR 0009; #371 |
| 12-05 | File size | Markdown over 25 KB and source over 40 KB are split by topic; the plan's long sections live in `docs/plan/` under their numbers | #404, #405 |

---

## 2. Vision & positioning

*"From the first riff to a finished demo, with the band."* A tab-first editor with drums,
bass, keys and others as full citizens, playing through built-in instruments or any VST3/CLAP
plugin. "For bands": members **own tracks**; the **arranger** moves sections across all
tracks; **drums** first-class; **extended range** instruments; **changing meters**; a free **web
viewer**; **demos**. Collaboration alone is no moat; the **combination** is. Competitors and
differentiators: [`plan/product.md`](plan/product.md).

## 3. Challenges to the original idea, and how the plan resolves them

3.1–3.15 are in [`plan/product.md`](plan/product.md). Cited elsewhere: **3.7 reusing others'
code** is allowed under GPL-3.0 with notices (borrow algorithms, test files, edge cases first);
**3.10 "collaboration only for paid users"**: a paywall in open source can be removed, so people
pay for the **hosted service**, and the server enforces access.

## 4. Business model, licence and name

Detail: [`plan/product.md`](plan/product.md).

- **4.1 Business model** (2026-11-09): all code open source; a **per-band subscription** for
  hosted collaboration, because only hosting, storage and sync cost recurring money; a free
  viewer. Prices and tiers: #271.
- **4.2 Licences** (2026-11-09): app, engine, UI, viewer **GPL-3.0-or-later**; server
  **AGPL-3.0-or-later**; spec and docs **CC-BY-4.0**; bundled content under its own
  redistributable licence (never NC/ND, not CC-BY-SA for samples); name and logo are
  trademarks ([`TRADEMARKS.md`](../TRADEMARKS.md)); plugin clarification:
  [`COPYING`](../COPYING). Dependencies GPL-3.0-compatible only (`cargo-deny`, npm check);
  SPDX header in every file (`reuse lint`, [`REUSE.toml`](../REUSE.toml)), `Taktloft
  contributors` as copyright for new files (#558); **DCO, no CLA**. Facts: [`open-source-licences`](../knowledge/open-source-licences.md).
- **4.3 Free and paid:** free: the app, the self-hostable server, read-only share links. Paid
  per band: hosted cloud songs, comments, versions, audio storage.
- **4.4 EU service:** GDPR, EU data location, imprint, merchant of record for VAT (#272);
  direct downloads, auto-update in the app (#252), no app stores.
- **4.5 Name** (2026-11-09): **Taktloft**, capital T only; extension **`.tlft`**
  (`application/x-taktloft`); register the word alone; no "GP", "Guitar", "Pro"; #252.

## 5. Requirements from Guitar Pro 8's annoyances

Detail and the complaints table: [`plan/product.md`](plan/product.md).

- **5.1 Input lag:** a keystroke appears within **8 ms** at any file size; an edit re-lays out
  only the edited bar (§11); a 1,000-keystroke run measures it (#174).
- **5.2 Copy and paste (especially drums):** any bars × tracks rectangle; insert, overwrite,
  merge; paste special; drum remap; 32 bars × 7 tracks in < 50 ms.
- **5.3 Continuous changes:** **automation lanes** copied with the music; the tempo lane converts
  exactly through the tempo map ([ADR 0008](adr/0008-automation-lanes.md)).
- **5.4 Audio:** many sample-accurate audio tracks, sync points bending the tempo map, later
  tempo detection: M11 (#245); recording M13.
- **5.5 Other users' complaints** (~120 reviews,
  [`guitar-pro-user-complaints`](../knowledge/guitar-pro-user-complaints.md)): weak sounds and no
  plugins, fiddly mouse editing, no dark mode, one audio track, shortcuts breaking on non-English
  layouts, no polymeter, no free viewer. Our answers: `plan/product.md` §5.5. Speed is the reason
  for **bands** to switch.

## 6. Benchmark file analysis

The owner's slowest GP8 file (private, `bench/corpus/`): 7 tracks, 363 master bars in six
meters, 39 sections, **25,407** notes shown (406 stored; GP deduplicates). **GP8: ~3.5 s to
open, ~1 s per note change** ([baseline](../knowledge/guitar-pro-8-baseline.md)). Our importer
expands shared references ([ADR 0001](adr/0001-gp-import.md)); `gpstat monster` generates the
4× tracks, 2× bars variant (28 tracks, 726 bars, 203,256 notes).

## 7. Architecture overview

Four layers that don't know each other (the build checks which crate may use which, [ADR
0009](adr/0009-architecture-rules.md); the map of crates and layers is generated:
[`architecture.md`](architecture.md)):
the **UI shell** (TypeScript; WebGL2 score canvas drawing display lists), the **host** (Tauri,
`tools/devserver` for browser tests; the workspace hands the engine's score to the player), the
**engine** (domain ops → CRDT store (Loro) → read model → layout; undo, history, file I/O, sync
in M10) with the **player** (playback compiler, transport, mixer, inserts), and the **real-time
audio thread**. **The UI never owns the document:** it sends commands with element IDs and gets
display lists and state over IPC (desktop) or postMessage (web, M10: engine as WASM).

## 8. Tech stack & code conventions

| Area | Choice | Why |
|---|---|---|
| Engine | **Rust** | Memory safety with concurrency; WASM target; CRDT ecosystem |
| Desktop shell | **Tauri 2** | Rust backend + system webview (WebView2, WebKitGTK); Electron is the fallback |
| UI | **TypeScript** + **Solid**, **Vite**, **Paraglide JS**, **dockview-core** | Productive for panels; shared with the web companion ([UI tooling](../knowledge/ui-tooling.md)) |
| Score canvas | Custom **WebGL2** renderer | Instanced glyph quads from a build-time MSDF atlas (ADR 0004) |
| Audio I/O | **cpal** | WASAPI; ASIO optional (#242); ALSA/PipeWire (ADR 0002) |
| Plugin hosting | **VST3** (`vst3` bindings), **CLAP** (`clack-host`) | AU and LV2 later (#298) |
| CRDT | **Loro**: one value per beat, our own undo (ADR 0003) | Automerge is the fallback |
| Music font | **Bravura** (SMuFL, OFL); **Noto Sans** for text | [fonts note](../knowledge/music-fonts.md) |
| Default sounds | MuseScore General SF3 (`rustysynth`), Taktloft Rock Kit (`crates/sampler`), guitar engine, NAM core, own cabinet convolution | Redistributable (§12.6) |
| Server (M10) | Rust (axum); SQLite or Postgres; disk or S3; WebSocket sync | One binary, hosted and self-hosted |
| Licence policy | `cargo-deny`, npm licence check, `reuse lint` | §4.2 |

**Rust conventions** (plain code, so every change can be reviewed quickly)
- Plain structs, enums and functions. Generics only where they remove real duplication. No
  custom macros. No `async` in the engine (threads and channels); `async` only in the server.
- `unsafe` only in the plugin and audio-device crates, the NAM bridge of `crates/amp`
  (`src/nam_core.rs`) and the desktop app's WebView2 settings call (`app_not_browser` in
  `apps/desktop/src/main.rs`), each block with a comment explaining why it is sound.
- `cargo fmt` and `cargo clippy -- -D warnings` on every change; tests next to the code.
- Errors: `thiserror` in libraries, `anyhow` in binaries.
- Every new source file starts with SPDX lines (§4.2).

---

## 9. Document model

A score has meta, master bars (shared by all tracks: time and key signature, repeats, section,
directions, triplet feel), sections, master automation, tracks (owner, instrument, tuning, staves,
sound, lanes; bars per staff keyed by master bar; four voices; beats; notes), a mixer, audio
tracks (M11) and comments (M10). The tree: [`plan/architecture.md`](plan/architecture.md).

**Rules**
1. Every object has a stable, globally unique ID `(origin, counter)`; edits reference IDs,
   never positions. Bars and voices need none: a bar is (staff, master bar), a voice (bar, slot).
2. Beat positions are **derived**, not stored.
3. Bars are keyed by MasterBarId, so inserting a bar inserts it in every track atomically
   (except inside a meter region).
4. Bars may be **incomplete or overfull**; a merge that overfills one warns, never corrupts.
5. All edits go through **domain ops**. **Undo is our own:** every op yields its inverse by ID
   and touches only the local user's changes (Loro's undo manager is far too slow, ADR 0003).
6. The CRDT store is the source of truth; a **read model** (the plain score), patched from
   change events at about 10 µs per edited voice, serves layout and playback.
7. Fretted instruments store string+fret (pitch derived from tuning and capo); others store
   pitch; drums store a drum-piece ID.
8. **One CRDT value per beat** (ADR 0003): changes to different beats merge; two people
   changing the *same* beat at once don't, the later wins everywhere, and the merge **reports
   every discarded change** on both replicas (decision 14); the app shows it (#266).
9. The native format carries a **format level** per document (ADR 0003 decision 15; level 3
   after M03).

**Polymeter: meter regions.** Master bars stay the shared grid (sections, repeats, tempo,
arranger), so every GP file imports unchanged. A track can have a region (whole master bars,
inside one section) with its own time signatures and local bars that add up to the region's
master bars (a mismatch flags the region, never corrupts). Tempo stays global; layout aligns
tracks by time (§11); GP and MusicXML export writes regions on the shared grid with ties and a
warning. A bar-free (Dorico-style) model was rejected: it breaks GP-style bar editing.

---

## 10. Time model and the clock

Detail: [`plan/architecture.md`](plan/architecture.md). Notes are stored in **musical time**
(exact rationals), played on the unrolled *performance* timeline and converted to *real* seconds
through an analytic tempo map; never samples or ticks in storage. The audio callback is the
clock; edits during playback are swapped in at an exact frame (`crates/player`, ADR 0002).
Audio clips are anchored to a bar occurrence.

## 11. Layout and rendering (where open time and input lag are won)

Detail: [`plan/architecture.md`](plan/architecture.md); ADR 0004. Per-bar layout is a pure
function; columns are shared onset times (meter regions line up by time); system breaking is
incremental. Opening shows the visible part first; an edit re-lays out one column in < 8 ms.
The stylesheet (#145) is one per song, in the document's `style` map.

---

## 12. Audio engine and sound generation

Detail: [`plan/sound.md`](plan/sound.md); guitar engine and amp: [ADR 0005](adr/0005-guitar-sound.md).

### 12.1 Engine
No allocation, locks or I/O on the audio thread; compiled event streams swapped atomically;
tracks processed in parallel (ADR 0002). To come: delay compensation (#236), multi-output
(#241), sends (#284), offline render (#157), freeze (#240); out-of-process plugins (#292).

### 12.2 Playback compiler: score → performance events (not MIDI)
Events carry string, fret, pitch, velocity, technique and continuous curves; third-party
instruments get MIDI pitch bend and expression (articulation maps #237). Built in
`crates/playback`: repeats, every M03 technique, automation, swing and groove templates.

### 12.3 Sound sources
Five tiers: SF3 + MuseScore General (fallback); VSTi/CLAP; the **built-in guitar/bass engine**
with amp, NAM and cabinet IR (**the core sound bet**); own sampler and drum kits; packs and
simulations for every GM family (§12.7). **One interface** (owner, 2026-11-29, #339): built-in
and hosted instruments sit in one catalog; a track plays the SoundFont or an instrument;
built-ins are in-process Rust so the web viewer plays them. The **guitar engine** (waveguide per
string, pickup model; ADR 0005) is the default since 2026-11-16 (tuning #213); the **amp is an
insert** (#382); a learned model was dropped: the simulated DI sound is good enough (owner, 2026-12-18, #294). **Drums:** `crates/sampler` with the
Taktloft Rock Kit ([ADR 0006](adr/0006-virtual-instruments.md)).

### 12.4 Plugins and collaboration
Plugins exist per machine. A collaborator without one sees it missing, bypassed, or hears the
owner's **frozen stem** (#269).

### 12.5 Audio tracks
**M11** (nothing before M10, owner, #172): many tracks, clips on absolute time (§10), tempo
detection (#275, #276), GP8's audio track with sync points (#245). Recording in M13.

### 12.6 Shipped sounds and the plugin test sets
**Rule:** what we ship is redistributable with a GPL-3.0 app (§4.2); check each library's licence
file. In the installer: **MuseScore General SF3** (MIT), the **Taktloft Rock Kit** (from
MuldjordKit 3, CC-BY-4.0, built by `tools/kitbuild`), our **DSP amp** (presets from the file's
RSE amp) with a CC0 4x12 and Guitarix cabinets, NAM's C++ core. Other kits and packs are
downloads; amp captures can't be bundled (TONE3000 terms). **Fetched for the user:** Surge XT
only (#339, #383), into the user's standard plugin folder (#510), pinned by SHA-256, on request only (#583). Content policy and the
plugin test sets (A shippable: passed; B the band's 38 plugins: load): [`plan/sound.md`](plan/sound.md).
Facts: [`sound-content-licences`](../knowledge/sound-content-licences.md),
[`virtual-instruments`](../knowledge/virtual-instruments.md).

### 12.7 Sound for every instrument (M07; owner, 2026-11-25)
Every instrument GP8 plays gets a fitting sound without a third-party plugin: **shipped
virtual instruments where a licence allows, our own simulation otherwise.** CC0, MIT, CC-BY
(credited) or public domain only; samples ship as **sound packs** downloaded on demand (pinned
by SHA-256, built by a tool; #209); MuseScore General stays in the installer. The table of GM
families with first choices, licences and issues (#207–#233): [`plan/sound.md`](plan/sound.md).

---

## 13. File formats

GP7/8 `.gp`, GP6 `.gpx` and GP5 are read (GP3/GP4 #158; `.gp` write opt-in #161). The native
**`.tlft`** is a ZIP: manifest, CRDT snapshot, content-addressed blobs, a format level, an
autosave journal ([ADR 0007](adr/0007-native-file-format.md)). M05 adds MIDI, MusicXML 4 (meter
regions on the shared grid with ties), PDF/print, SVG/PNG, audio export and more importers;
DAWproject is M13. Testing: private corpus, alphaTab's files as fixtures, fuzzing (#170), round
trips, golden images (#169). Full table: [`plan/architecture.md`](plan/architecture.md).

## 14. Collaboration (M10, M12) and 15. DAW features (M13)

On GitHub (#130, #132, #133); the design is in [`plan/architecture.md`](plan/architecture.md):
M10 cloud songs (offline editing that merges, roles, comments on element IDs, versions, the merge
report of §9 rule 8, free web viewer), M12 live editing, one server binary (SQLite and disk, or
Postgres and S3; CRDT updates over WebSocket). M13 is **demos, not productions**.

---

## 16. Performance budgets

Reference hardware: a mid-range 4-core laptop. Measured on the Linux VM and the Windows test
machine (Windows 11, Ryzen 7 3800X, RTX 2070 SUPER); details in ADRs 0001–0005.

| Metric | GP8 (measured) | Budget: benchmark (~25k notes) | Budget: monster (~200k) | Measured (benchmark / monster) |
|---|---|---|---|---|
| Open native file → first page | – | < 300 ms | < 1 s | store open 17–18 / 133–167 ms |
| Import GP file → first page | **~3.5 s** | < 500 ms | < 1.5 s | ≈ 90 / 360 ms |
| Full layout (background) | – | < 500 ms | < 3 s | 8 / 63 ms |
| **Keystroke → on screen** | **~1 s** | **< 8 ms p99** | **< 8 ms p99** | 3.1 / 3.9 ms (Windows), 5 / 6 ms (Linux VM, software GL) |
| Paste 32 bars × 7 tracks | – | < 50 ms | < 50 ms | 4.5 / 16 ms (store only) |
| Scroll / zoom | fine | 120 fps | 120 fps | needs a real GPU to judge |
| Play → first sound (incl. driver latency) | fine | < 75 ms | < 75 ms | 34–51 ms on WASAPI (32 ms of it the driver) |
| Edit during playback → audible | – | < 100 ms | < 100 ms | re-cued in 13 ms |
| Audio, built-in instruments, all tracks | – | 128 @ 48 kHz, < 50 % DSP | < 70 % DSP | 3.5 % average on ASIO |
| Memory (excluding samples) | – | < 150 MB | < 500 MB | 135 / 318 MB with WebView2 |
| Save | – | < 100 ms | < 200 ms | 1–25 / 7–180 ms |
| Cold start → first page (proposed) | – | < 1 s | – | 0.6–0.7 s (Windows) |

Play → first sound was raised from 50 to 75 ms by the owner (2026-11-17): it includes the
driver's latency. The guitar engine costs about 3 % of a block for 16 tracks, a NAM capture 7 %
(C++ core). Performance CI (#174) is to come; until then `play_work_stays_fast` in
`crates/player` is a coarse guard.

---

## 17. Roadmap: on GitHub

The roadmap lives in **GitHub milestones and issues** (owner, 2026-11-27). Milestones are `Mnn`
in build order (M01–M03 done), each with an `epic` tracking issue. Labels: `roadmap`, `priority:
high/medium/low` (high blocks its milestone), `gp-parity`, `area: …`, `decision`, `owner check`,
`epic`. **Issues are the ground truth**; **every change starts as an issue** and its pull request
says `Closes #n`. Label rules, earlier milestone names, the board:
[`plan/process.md`](plan/process.md).

## 18. Platforms, CI, testing and documentation

**Windows** first (manual sessions on the test machine; signing #250), **Linux** the dev machine,
**macOS** later (#291). **CI runs on every pull request** (Linux checks, Windows tests; exe and
AppImage to try), nightly on `main` (#536).

### 18.1 Documentation (decided 2026-11-09)
**A user-facing change is not done until the handbook describes it**, in the same commit or pull
request (CLAUDE.md). Starlight in `handbook/`; reference pages are **generated from the code**
(`tools/docgen`); what's new comes from `handbook/changes/` and the release tags (#408,
#665). **1.0 ships in English and German**, every UI string through Paraglide; before 1.0 **a
feature changes only the English handbook** and one batch updates German (#255, #407). Checks
and contents: [`plan/process.md`](plan/process.md).

## 19. Repository layout

`crates/`, `tools/`, `ui/`, `apps/desktop/` (Tauri), `bench/` (`bench/corpus/` private),
`handbook/`, `knowledge/`, `docs/`. Every crate with its layer and what it uses, and the UI's
folder layers: [`architecture.md`](architecture.md), generated from the build's own rules
(#380). Crate names are generic (the product name lives in one constant).

## 20. Risks

Table with mitigations: [`plan/process.md`](plan/process.md). The scope control is the priority
labels: only `priority: high` blocks the paid release.

---

## 21. Open questions [DECIDE]

Open questions are GitHub issues labelled **`decision`**
(`is:issue is:open label:decision`); this file doesn't list them. Answered questions are
recorded in §1, with a link to their issue.
