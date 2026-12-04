# Taktloft — Product & Architecture Plan

Status: **v0.5**, 2026-11-28. This file holds the product's lasting decisions, architecture,
budgets and rules. **GitHub issues and milestones are the ground truth for all planning**
(work, status, order, priority, open decisions; §17): this file doesn't repeat them, it links
to them, and where the two disagree the issue is right (owner, 2026-11-28, #309). The history of the phases (spike reports, milestone status logs,
earlier versions of this plan) is in `git log -- docs/PLAN.md`, the ADRs in `docs/adr/`, and
the closed issues and pull requests.

- **Facts** (research with sources and dates): the knowledge vault, [`knowledge/`](../knowledge/README.md).
- **Decisions and architecture:** this file and the ADRs.
- **Work to do, its status, order and priority:** GitHub issues and milestones (§17).
- **Open decisions:** issues labelled `decision` (§21); once answered, the outcome is a row in
  §1 that links the issue.

Section numbers are stable: ADRs, vault notes and the handbook refer to them. Sections that
moved to GitHub keep their number and say so.

---

## 0. TL;DR

- **Product:** *Guitar Pro for bands.* A tab-first notation editor that is the fastest in its
  class at **opening files and responding to input**. It hosts **real plugins (VST3 + CLAP)**,
  lets a band share songs with comments and versions, and lets each member replace their
  synthesized part with a demo recording.
- **The gap is measured:** on the benchmark song GP8 needs **3.5 s to open** and **~1 s per
  note edit**. Taktloft: about **90 ms** to import and show it, **3–6 ms** per keystroke (§16).
- **Replace Guitar Pro first** (owner, 2026-11-25, #97): the desktop app must be able to replace
  Guitar Pro 8 completely, with sound for every instrument it supports, before anything is sold.
  The paid release (M10) waits for the **parity gate** (#246).
- **Business model:** open source + hosted service. App and engine GPL-3.0-or-later, sync
  server AGPL-3.0-or-later; income from a per-band subscription for hosted collaboration (§4).
- **Stack:** one **Rust engine** with a **TypeScript (Solid) UI** in a **Tauri** desktop app.
  **Windows first, Linux second, macOS later.** The repository stays private for now.
- **From day one:** the document is a CRDT (collaboration-ready); the audio clock drives the
  transport, notes are stored in musical time.
- **Documentation is part of every feature** (§18.1).
- **Order:** the GitHub milestones `M01`–`M13`, sorted by name (build order), and `M99` Later
  (§17).

---

## 1. Decisions

The decisions in force. Superseded ones are in git history.

| Date | Topic | Decision | Consequence |
|---|---|---|---|
| 11-08 | Team | Solo with Claude; **Claude writes the code**, the owner reviews (11-09) | Plain code that can be reviewed quickly (§8) |
| 11-08 | Performance focus | GP8 is slow to **open** and has **input lag** | Open time and keystroke latency are the headline budgets (§16) |
| 11-08 | Users | **Bands** | Drums, bass, arranger, extended-range instruments and per-member tracks are first-class (§2) |
| 11-08 | Platforms | **Windows → Linux → macOS** | Windows test machine for regular sessions; Linux is the dev machine; macOS compiles, untested (§18) |
| 11-08 | Polymeter | **Supported** through meter regions | Layout aligns tracks by time, not by bar (§9, §11) |
| 11-08 | Plugins | Prefer **free plugins that may be shipped**; test with what the band owns too | Built-in sound uses only redistributable content (§12.6) |
| 11-09 | Business model | **Open source + paid hosting**, per band | §4.1 |
| 11-09 | Licences | App **GPL-3.0-or-later**, server **AGPL-3.0-or-later**, format spec and docs **CC-BY-4.0**; **DCO**, no CLA | GPL code (MuseScore, TuxGuitar) usable with notices; no App Store app (§4.2) |
| 11-09 | Repository | **Private** until the legal questions around name and copyright are clarified | #253 |
| 11-09 | Name | **Taktloft**; file extension **`.tlft`** (11-20) | §4.5; lock-in steps #252 |
| 11-09 | Documentation | **Extensive user handbook, always current**; a feature isn't done without its docs | §18.1 |
| 11-09 | Languages | English first, translation-ready; **1.0 ships in English and German** | Message catalog from M01 (§18.1); #255 |
| 11-11 | NAM amp engine | **NAM's C++ core** vendored and built with `cc`; `nam-rs` only for the web | A C++20 compiler in every desktop build (ADR 0005) |
| 11-15 | Learned guitar sound | **Paused**; the waveguide engine is the guitar sound | Resume only as a hybrid or with a small vocoder (#294) |
| 11-16 | UI framework | **Solid** + **Paraglide JS** | §8 |
| 11-16 | Guitar sound | The **physical model** (waveguide) is the default guitar and bass sound | Tuning continues in M07 (#213) |
| 11-16 | Sounds in the installer | MuseScore General SF3 and the Taktloft Rock Kit | §12.6 |
| 11-16 | Merging | Claude may merge its own pull requests when the local checks and CI pass (CLAUDE.md) | — |
| 11-19 | UI | **Modular panels** (dockview), Guitar Pro-like default layout; virtual instruments for drums and synths in M02 | ADR 0006 |
| 11-20 | UI direction | **Studio** layout plus a **Focus** layout; colours from one accent | `docs/design/ui-redesign/` |
| 11-20 | Default bass | **Taktloft's simulated bass**; Surge XT not bundled | Users install instrument plugins themselves (handbook); Surge XT is fetched since 11-29 (§12.6) |
| 11-25 | Release order | **M05 and M07 before M10** (owner, #97): the desktop app must be able to replace Guitar Pro first, with sound for every instrument GP supports, via shippable virtual instruments or simulation | Parity milestones and gate (§17); confirmation in #172 |
| 11-25 | Not built | **Fretlight** support, **mySongBook** (the opposite of our model), **GP's RSE sound banks** (replaced by §12.7), **activation and licence management** (open source) | Not in the roadmap |
| 11-26 | Edit panel | One **Edit** panel with Note · Bar · Track · Song tabs; a **search** (Ctrl+K) that also runs commands | `docs/design/issues/99/merge/` |
| 11-27 | Roadmap | **The roadmap moves to GitHub** milestones and issues; this plan keeps decisions and architecture | §17 |
| 11-28 | Planning | **GitHub issues are the ground truth** for planning and project docs; Markdown links to issues, never repeats them. Every bug fix or feature asked for in chat starts as an issue, and its pull request closes it (`Closes #n`) | CLAUDE.md; §17; #309 |
| 11-28 | Audio track | **No single Guitar Pro 8-style audio track before M10** (owner, #172): audio tracks come only with M11 (many tracks, sync points, tempo detection; #245 moved there). M08 is the parity gate alone. A free release after M05 is still undecided (#172) | §5.4, §12.5 |
| 11-29 | Instruments ([#339](https://github.com/strassan/taktloft/issues/339)) | **One interface and one catalog** for built-in and hosted instruments; a track plays the SoundFont or an instrument. Built-ins stay Rust and WASM-capable, so the web viewer plays the real sounds. The amp is an **insert** with its own settings; Guitar DI is the guitar's instrument. **Surge XT** is the one third-party instrument we fetch for users | §12.3, §12.6; #385, #382, #383, #384 |
| 12-02 | Default layout and sizes | Edit panel **left**, track overview and mixer as tabs at the **bottom**; **100 % of the interface is 0.9 and 100 % of the score is 0.8** of the former unscaled sizes; a **personal default** layout and **one layout per song** are kept per user in localStorage, never in the song file | #350 |
| 12-03 | CI | **Testing is local; CI runs only on `main`, nightly, and only if `main` changed** since the last run that tested it. Pull requests start no CI run; merging needs the local checks (supersedes the CI condition of 11-16) | §18; CLAUDE.md; #359 |
| 12-03 | Architecture | **Clean architecture before more features**: a new milestone **M04 Clean architecture** before Interop & output (M04–M12 became M05–M13). Dependencies between the logical blocks flow one way, enforced by checks in `./build.sh check`, not by a separately maintained model | §17; ADR 0009 (#372); #371 |
| 12-04 | Architecture rules | Crate **layers with allowed dependencies** (host → composition → cores → score services / sound sources → infrastructure / foundation), `engine` limited to score and foundation (WASM), named exceptions; **`workspace` uses `document` and `io-native` only through `engine`** (owner); third-party crates fenced to one user | [ADR 0009](adr/0009-architecture-rules.md); [#372](https://github.com/strassan/taktloft/issues/372); #373, #374, #414 |

---

## 2. Vision & positioning

**What:** a notation and tablature editor for guitar first, with drums, bass, keys and other
instruments as full citizens. Playback through built-in instruments or any VST3/CLAP
instrument, shaped by any VST3/CLAP effect. Bands share songs, discuss them, keep versions,
and add demo recordings.

**Positioning:** *"Guitar Pro for bands: write it, hear it, discuss it, demo it, together."*

**What "for bands" means:**
- **Each member owns tracks** (in the benchmark song every track is named after its player).
  Ownership is shown and drives notifications ("bass changed in Chorus 1").
- **Arranger:** sections are blocks that are duplicated, moved or deleted across all tracks,
  including tempo, time signatures and automation. Bands write songs out linearly and think in
  sections (39 sections, no repeats in the benchmark song).
- **Drums first-class:** notation, a grid view for drummers who don't read notation, drum
  copy/paste, good drum sound.
- **Extended range:** 7- and 8-string guitars, 5- and 6-string basses, drop tunings.
- **Changing meters** handled well (the benchmark song mixes six).
- **Bandmates without the app:** a free web viewer for share links.
- **Demos:** each member can replace their synthesized part with a recording.

**Differentiators vs Guitar Pro 8:** opens instantly and never lags (§16); VST3 and CLAP effects
**and** instruments; good guitar and bass sound with no third-party plugins (§12); shared songs
with comments, versions, notifications and a free viewer, later live co-editing; proper
copy/paste, mouse editing, automation and multi-track audio (§5); native Linux, dark mode and
HiDPI.

**Competitive landscape**

| Product | Strength | Gap we exploit |
|---|---|---|
| Guitar Pro 8 | Tab UX, decent sound, huge file ecosystem, one-time price | Slow on band-sized files, no third-party plugins, one audio track, no sharing, no Linux, no dark mode |
| MuseScore 4 | Free, good engraving, orchestral sound | Tab second-class, weak guitar playback, no co-editing |
| TuxGuitar | Free, imports GP | Dated UX, weak sound |
| Songsterr | Huge tab library, web editor | Web only, no plugins, limited notation |
| Flat.io / Noteflight | Real-time collaborative notation | Education focus, weak guitar sound, no plugins |
| Soundslice | Excellent player synced to recordings | Not for band songwriting |
| Dorico | Best engraving, has tab | Expensive, not tab-first, no co-editing |

Collaboration alone is not a moat (Flat.io has it). The **combination** is the pitch.

**Keep from Guitar Pro:** fast keyboard tab entry, beat-based editing, effect palette, multitrack
and horizontal views, instrument input views, loop and speed trainer, stylesheets, sound
presets, audio-track sync. **From MuseScore:** skyline collision avoidance, spring spacing,
command-based undo, MusicXML depth, accessibility.

---

## 3. Challenges to the original idea, and how the plan resolves them

Short form; the reasoning is in git history (v0.3).

- **3.1 "Phase 1 = rebuild Guitar Pro 8":** too big as one step. Ship a read-only Player
  first, grow it in milestones; since 2026-11-25 the paid release waits until the editor can
  replace Guitar Pro, and the priority labels are the scope control (§17).
- **3.2 "Collaboration is Phase 2":** the *feature* yes, the *architecture* no. Stable IDs,
  domain operations and a CRDT store from day one (§9).
- **3.3 "The sample rate is the master clock":** at run time yes, in storage no. Three time
  domains and a tempo map (§10).
- **3.4 "Web or native?":** native desktop first (plugins, low-latency audio); a web companion
  from the same engine later (§7).
- **3.5 "DI guitar from MIDI, shaped by plugins":** richer events than MIDI (§12.2), a built-in
  amp chain, articulation maps for third-party instruments, a fallback for missing plugins (§12.4).
- **3.6 Formats:** GP import essential, MusicXML the interchange format, GP export opt-in (§13).
- **3.7 Reusing others' code:** allowed under GPL-3.0 with notices (MuseScore, TuxGuitar,
  alphaTab). Borrow algorithms, test files and edge cases first; port modules only when that is
  clearly cheaper.
- **3.8 Performance:** measured against GP8 from the first spike (§16).
- **3.9 Plugins crash:** continuous autosave and session restore; out-of-process hosting later
  (#292).
- **3.10 "Collaboration only for paid users":** in open source a paywall in the app can be
  removed, so people pay for the **hosted service**; the server enforces access (§4).
- **3.11 "Like live editing in Word":** for a band most value is asynchronous: M10 (cloud songs,
  comments, versions) before M12 (live co-editing).
- **3.12 "The slowest file is huge":** it isn't (§6); GP8's slowness is in how it processes the
  score, which incremental layout avoids (§11).
- **3.13 Linux dev machine, Windows-first product:** regular sessions on the Windows test
  machine.
- **3.14 Real-time audio and plugin hosting are the hardest Rust:** done early (spike S3);
  `unsafe` confined to few crates (§8).
- **3.15 "Test only with shippable plugins":** right for what we ship, wrong as the only test;
  also test what bands own (§12.6).

---

## 4. Business model, licence and name

### 4.1 Business model: open source + paid hosting (decided 2026-11-09)

All code open source; income from a **per-band subscription** for the hosted collaboration
service. Alternatives considered (closed app with one-time price, source-available) are in
git history and [`knowledge/open-source-hosted-business.md`](../knowledge/open-source-hosted-business.md).

**Principle:** don't rent out the editor. Charge recurring money only for things that cost
recurring money (hosting, storage, sync) and keep a free viewer (§5.5).

**Pricing sketch** (sources: [`aws-hosting-costs`](../knowledge/aws-hosting-costs.md),
[`competitor-subscription-prices`](../knowledge/competitor-subscription-prices.md)); final
prices and free-tier limits are open (#271):

| 100 bands | Costs per month | Break-even per band |
|---|---|---|
| Scores only (M10), AWS Lightsail Frankfurt | ≈ €35 AWS + ≈ €60 other fixed | ≈ €1.75/month, incl. VAT and fees |
| With audio | + ≈ €110 storage and traffic | ≈ €3.10/month |

- Reaching 100 paying bands is the problem, not infrastructure. Comparable services charge
  $5–8 **per person**; €5–6 **per band** is cheap.
- Proposed tiers: **free** (app, read-only share links, small quota); **Band** ≈ €5/month or
  €50/year; **Band + Audio** ≈ €9/month with a storage cap. Encourage yearly billing.
- Audio traffic is the cost that can run away: cap storage per tier, serve compressed copies.
- Lightsail rather than EC2 + RDS; the server stays Postgres + S3-compatible so moving is cheap.

### 4.2 Licences (decided 2026-11-09)

Facts: [`knowledge/open-source-licences.md`](../knowledge/open-source-licences.md).

| Part | Licence | Why |
|---|---|---|
| Desktop app, engine, UI, shared crates, web viewer | **GPL-3.0-or-later** | Reuse of GPL-3.0 (MuseScore), LGPL (TuxGuitar), MPL-2.0 (alphaTab) code and the ASIO SDK's GPLv3 option; no closed forks |
| Sync server incl. billing and deployment | **AGPL-3.0-or-later** | Modified servers run for others must publish changes; GPLv3 §13 lets it share crates with the app |
| Native format spec, user docs | **CC-BY-4.0** | Other tools may implement the format |
| Bundled content (sounds, kits, IRs, models) | Its own licence | Must allow redistribution and commercial use: CC0, CC-BY, MIT, BSD, GPL, public domain. Never NC or ND; **not CC-BY-SA** for samples (not GPL-compatible, §12.7) |
| Name and logo | Trademark, not licensed | Forks rename |

- Files copied from MuseScore stay GPL-3.0-only; the whole is then GPL-3.0.
- `COPYING` gets a plugin clarification like Ardour's: plugins of any licence may be loaded.
- **Dependencies:** GPL-3.0-compatible only (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode, MPL-2.0,
  LGPL, GPL-2.0-or-later, GPL-3.0; AGPL only in the server). Denied: GPL-2.0-only, proprietary,
  source-available, NC/ND content. `cargo-deny` and an npm licence check in CI.
- **File headers:** SPDX identifier and copyright line in every source file; copied code keeps
  its notice plus "ported from <project>, <file>, <commit>". `reuse lint` in CI is still to set up (#253).
- **Contributions: DCO, no CLA** (accepted consequences: the licence is effectively permanent
  once outside code is merged; no App Store app).
- **The repository stays private for now** (§1); licences take effect for others on publication.

### 4.3 Free and paid
Free: the complete desktop app, the self-hostable server with every feature, read-only share
links and a small cloud quota. Paid, **per band**: hosted cloud songs with shared editing,
comments, versions and notifications; audio storage in a higher tier.

### 4.4 Running a paid service from the EU
GDPR privacy policy and data-processing agreements, EU data location, imprint, EU VAT through
a merchant-of-record payment provider (e.g. Paddle) (#272). Distribution: direct downloads with
auto-update (#251); no app stores.

### 4.5 Name: Taktloft (decided 2026-11-09)

*Takt* (German for bar and beat) + *loft*: the room where the band writes its bars. Works in
English and German, isn't tied to one instrument. Checks, runners-up and registers:
[`knowledge/name-candidates.md`](../knowledge/name-candidates.md); no "GP", "Guitar" or "Pro"
([`trademark-gp-abbreviation`](../knowledge/trademark-gp-abbreviation.md)).

- **Spelling:** Taktloft, one word, capital T only; code constant, bundle ID and settings folder
  `taktloft`. Crate names are generic; the name lives in one constant.
- **File extension:** `.tlft` (owner, 2026-11-20); media type `application/x-taktloft`.
- **Trademark:** register the word "Taktloft" alone. "Studio" is not part of the name.
- **Lock-in steps** (bandmates, TMview search, domains, filing): #252.

---

## 5. Requirements from Guitar Pro 8's annoyances

These are the product requirements that set Taktloft apart. What is built is described in the
handbook; what is missing is in the issues.

### 5.1 Input lag
A keystroke appears within **8 ms** regardless of file size; input never blocks or drops keys.
An edit re-lays out only the edited bar and re-breaks only the affected systems (§11). A
1,000-keystroke run measures it (#174).

### 5.2 Copy and paste (especially drums)
Any rectangle of bars × tracks, optionally limited to voices and drum pieces; paste modes
*insert*, *overwrite*, *merge*; paste special (rhythm, pitches, effects, dynamics); drum remap
and fill; across instruments (keep pitch or frets); paste N times and into several tracks;
section moves via the arranger; clipboard as ASCII tab and MusicXML (#155). 32 bars × 7 tracks
in < 50 ms. Built in M02/M03 except the MusicXML clipboard.

### 5.3 Tempo, volume and other continuous changes
DAW-style **automation lanes**: breakpoints with step, linear, exponential and S-curve shapes,
copy/paste with the music; the tempo lane converts exactly through the tempo map (§10). Built
for volume, pan, master and tempo ([ADR 0008](adr/0008-automation-lanes.md)); plugin
parameters: #243.

### 5.4 Audio
Many audio tracks, sample-accurate, with sync points that bend the tempo map, later automatic
tempo detection. Misalignment comes from unhandled latency, tempo-conversion rounding or
recordings not played to a click; sample-accurate transport, exact tempo math and sync points
cover all three. Audio tracks come after M10, in M11: many tracks, Guitar Pro 8's audio track
included (#245); there is no single-track step before M10 (owner, #172). Recording in M13.

### 5.5 What other Guitar Pro users complain about

From about 120 reviews (2026-11-08); evidence in
[`knowledge/guitar-pro-user-complaints.md`](../knowledge/guitar-pro-user-complaints.md).

| # | Complaint | Our answer | State |
|---|---|---|---|
| 1 | Weak built-in sounds; no third-party plugins | VST3/CLAP hosting, guitar engine, NAM, sound for every instrument | Plugins ✔; M07 |
| 2 | Mouse editing fiddly | Mouse as a full input method | ✔ M02 |
| 3 | Disliked redesign, no dark mode, poor 4K scaling | Dark mode, HiDPI, adjustable UI and score size | ✔ M01 |
| 4 | One audio track; manual sync hard | Many tracks, sync points, tempo detection | M11 |
| 5 | Layout control unintuitive | Breaks, bars per line, page defaults, chord diagram size | M05 (#147, #150) |
| 6 | Crashes, no session restore | Continuous autosave, session restore | ✔ M02; isolation #292 |
| 7 | Shortcuts break on non-English layouts | Bound to the **character** a key types; AltGr never a shortcut ([ADR 0004](adr/0004-layout-and-rendering.md)) | ✔ S2 |
| 8 | No polymeter | Meter regions (§9) | ✔ M03 |
| 9 | No MuseScore import; buggy MIDI export | MSCZ import, MIDI round-trip tests | M05 (#154, #160) |
| 10 | Drum entry awkward | Drum grid, per-hit velocity | ✔ M02 |
| 11 | No free viewer; mobile costs extra | Free web viewer that works on phones | M10 (#268) |
| 12 | Only shuffle, no swing amount | Swing and groove templates per section | ✔ M03 |
| 13 | No Linux | Native Linux build | ✔ M01 |
| 14 | Subscriptions disliked | §4.1 principle | — |
| 15 | Licence limits, old versions stop working | No activation; native format versioned and documented | — |

Speed hardly appears in reviews (reviewers use small files); it is the reason for **bands** to
switch, which favours the "for bands" positioning.

---

## 6. Benchmark file analysis

The owner's slowest GP8 file, in `bench/corpus/` (private, git-ignored).

| Property | Value |
|---|---|
| Format | GP8 (`.gp` ZIP, GPIF revision 13001); 227 KB, score XML 1.3 MB |
| Tracks | 7: three 7-string electric guitars (drop A), acoustic, 5-string bass, drums, synth sub-bass |
| Bars | 363 master bars; 4/4, 3/4, 7/4, 7/8, 5/4, 2/4; 39 sections, no repeats, 6 tempo marks |
| Notes | **25,407** as displayed (904 unique beats, 406 unique notes as stored) |
| **GP8** | **~3.5 s to open, ~1 s per note change** ([baseline](../knowledge/guitar-pro-8-baseline.md)) |

GP deduplicates identical beats and notes; our importer expands every reference into its own
object with its own ID ([ADR 0001](adr/0001-gp-import.md)). The **monster** benchmark (tracks ×4,
bars ×2: 28 tracks, 726 bars, 203,256 notes) is generated by `gpstat monster`. GP8 most likely
re-processes the whole score on every edit, which incremental layout removes. Optional further
GP8 baselines: #299.

---

## 7. Architecture overview

```
┌────────────────────────────── UI shell (TypeScript, web tech) ───────────────────────────────┐
│ panels · menus · Edit panel · mixer · search  score canvas (WebGL2): display lists;          │
│ arranger · automation lanes · drum grid       local scroll, zoom, hit-testing; no round trip │
└──────────────────────────────────────────────────────────────────────────────────────────────┘
   ▲ display lists, UI state    │ edit commands (element IDs)    ▲ position,   │ play, mixer,
   │                            ▼                                │ meters      ▼ sounds
┌─────────────────── HOST: Tauri app (desktop) · devserver (browser tests) ────────────────────┐
│ WORKSPACE, the composition root: the open song, save and open, autosave journal,             │
│ song ⇄ player glue (hands the engine's score to the player)                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────┘
   ▲ │                                            ▲ │
   │ ▼                                            │ ▼
┌─────── ENGINE (Rust): native and WASM ──────┐  ┌─────────────── PLAYER (Rust) ───────────────┐
│ domain ops ─▶ CRDT store (Loro) ─▶ read     │  │ score ─▶ playback compiler (tempo map,      │
│ + undo/redo   history · versions   model    │  │ unrolling, techniques) ─▶ notes in seconds  │
│ sync client (M10)                   │       │  │ ─▶ one sequence per track                   │
│ file I/O: GP5–8, native (+ M05)     ▼       │  │ transport · mixer · inserts                 │
│       layout (incremental) ─▶ display lists │  │ saved song state                            │
└─────────────────────────────────────────────┘  └─────────────────────────────────────────────┘
                                                                      │ lock-free, atomically swapped
                                                                      ▼
┌───────────────── AUDIO (Rust, real-time thread; desktop full, web reduced) ──────────────────┐
│ sample clock ─▶ instruments: guitar engine · SF3 · sampler · VSTi/CLAP                       │
│ + audio clips ─▶ inserts: built-in amp · NAM · cab IR · VST3/CLAP ─▶ channels ─▶ master      │
│ ─▶ device                                                                                    │
└──────────────────────────────────────────────────────────────────────────────────────────────┘
```

The two cores don't know each other: `engine` owns the document and its layout, `player`
compiles the score it is given and plays it; `workspace` hands the score from one to the
other. The UI talks to both through the host. Which crate may use which is a rule the build
checks ([ADR 0009](adr/0009-architecture-rules.md)): hosts → composition → cores → score
services and sound sources → infrastructure and foundation, and `engine`'s whole tree stays
in score services and foundation so it builds for WASM.

- **Desktop:** workspace, engine, player and audio in the native process (Tauri backend); UI
  in the webview.
- **Web (M10):** same UI; engine as WASM in a Web Worker; audio via AudioWorklet, built-in
  instruments only.
- **The UI never owns the document.** It sends commands that reference element IDs and receives
  display lists and state, over IPC (desktop) or postMessage (web).

---

## 8. Tech stack & code conventions

| Area | Choice | Why |
|---|---|---|
| Engine | **Rust** | Memory safety with heavy concurrency; WASM target; CRDT ecosystem |
| Desktop shell | **Tauri 2** | Rust backend + system webview (WebView2 on Windows, WebKitGTK on Linux); Electron is the fallback |
| UI | **TypeScript** + **Solid**, **Vite**, **Paraglide JS**, **dockview-core** | Productive for panels; shared with the web companion; typed message catalog ([UI tooling](../knowledge/ui-tooling.md)) |
| Score canvas | Custom **WebGL2** renderer | Instanced glyph quads from a build-time MSDF atlas; sharp at any zoom (ADR 0004) |
| Audio I/O | **cpal** | WASAPI by default; ASIO optional (#242); ALSA/PipeWire (ADR 0002) |
| Plugin hosting | **VST3** through the `vst3` bindings, **CLAP** through `clack-host` | AU and LV2 later (#298) |
| CRDT | **Loro**: maps and movable lists, one value per beat, our own undo (ADR 0003) | Automerge is the fallback |
| Music font | **Bravura** (SMuFL, OFL); **Noto Sans** for tab numbers and text | [fonts note](../knowledge/music-fonts.md) |
| Default sounds | MuseScore General SF3 on `rustysynth`; Taktloft Rock Kit on our sampler `crates/sampler`; guitar engine `crates/guitar`; NAM core; own cabinet convolution | All redistributable (§12.6) |
| Server (M10) | Rust (axum); SQLite or Postgres; local disk or S3; WebSocket sync | One binary, hosted and self-hosted |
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

**Rules**
1. Every object has a stable, globally unique ID `(origin, counter)`; edits reference IDs,
   never positions. Bars and voices need none: a bar is (staff, master bar), a voice is (bar,
   slot) (ADR 0003).
2. Beat positions are **derived**, not stored.
3. Bars are keyed by MasterBarId, so inserting a bar inserts it in every track atomically
   (except inside a meter region).
4. Bars may be **incomplete or overfull**; a merge that overfills a bar shows a warning, never
   a corrupt document.
5. All edits go through **domain ops**. **Undo is our own:** every op yields its inverse by ID;
   undo touches only the local user's changes (Loro's undo manager is far too slow, ADR 0003).
6. The CRDT store is the source of truth; a **read model** (the plain score) is patched from
   its change events, about 10 µs per edited voice, and used by layout and playback.
7. Fretted instruments store string+fret (pitch derived from tuning and capo); others store
   pitch; drums store a drum-piece ID.
8. **One CRDT value per beat** (ADR 0003): changes to different beats merge; two people
   changing the *same* beat at once don't, the later wins everywhere, and the merge **reports
   every discarded change** on both replicas (decision 14); the app shows it (#266).
9. The native format carries a **format level** per document (ADR 0003 decision 15; level 3
   after M03).

**Polymeter: meter regions.** The master bars stay the shared grid for sections, repeats,
tempo and the arranger, so every GP file imports unchanged. A track can have a region (whole
master bars, inside one section) in which it uses its own time signatures with its own local
bars; the region's local bars must add up to its master bars (the last one may be shorter); if
they stop matching the region is flagged, never corrupted. Tempo stays global (no polytempo).
Layout aligns tracks by time (§11). Export to GP and MusicXML writes regions on the shared grid
with ties, with a warning. A bar-free model (Dorico-style) was rejected: it breaks GP-style
"bar as a container" editing.

---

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

---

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

**Built** ([ADR 0004](adr/0004-layout-and-rendering.md)): horizontal view (one system cut into
one column per master bar) and a continuous page view (greedy breaking, justified systems).
A column is laid out again in 0.06–0.23 ms, so no bar cache is needed yet.

**Stylesheet** (#145): one per song, in the document's `style` map, one entry per setting (last
writer wins per setting; unknown keys are kept and skipped, so new settings need no format
level). Notation switches are `model::Switch` variants that the layout asks; a stylesheet change
lays the song out again. The user's default is a UI preference (localStorage) that new songs
start with; songs that are opened keep their own.

---

## 12. Audio engine and sound generation

### 12.1 Engine
- No allocation, locks or I/O on the audio thread (counting-allocator tests); lock-free queues;
  compiled event streams swapped atomically, so editing during playback never glitches.
- Graph: instruments and audio clips → inserts → channel strip → buses → master. Tracks are
  processed in parallel on a worker pool with real-time priority, summed in track order
  (ADR 0002). Still to come: plugin delay compensation (#236), multi-output instruments
  (#241), sends and buses (#284), offline render for export (#157) and freeze (#240).
- Plugin host behind an interface: in-process now, out-of-process later (#292).

### 12.2 Playback compiler: score → performance events (not MIDI)
Events carry note ID, string, fret, pitch, velocity, technique and continuous per-note curves
(bend, vibrato, slide, whammy, fades). For third-party instruments they become MIDI pitch bend
and expression today, articulation maps later (#237). Swing and groove templates are applied
here.

**Built** (`crates/playback`): repeats, endings and jumps unroll with alphaTab's rules (all 55
of its playback-order cases pass, [playback-order](../knowledge/playback-order.md)); every
technique of M03 plays (trills and tremolo picking expanded by `playback::repeat`; harmonics at
their partial; bends, whammy, slides, vibrato and fades as one `NoteCurve` per note); automation
lanes ([ADR 0008](adr/0008-automation-lanes.md)); swing and eight groove templates per section
(`model::Groove`). The song is compiled whole on each edit (about 4 ms for 15 tracks);
per-bar compilation only when needed (#297).

### 12.3 Sound sources

| Tier | Source | Gives |
|---|---|---|
| 0 | SF3 sampler + MuseScore General | Every General MIDI instrument, web included; the fallback |
| 1 | VSTi/CLAP instruments (+ articulation maps) | Pro sound for users who own libraries |
| 2 | **Built-in guitar/bass engine** + built-in amp, NAM, cabinet IR | Good guitar tone with no third-party plugins: **the core sound bet** |
| 3 | Own sampler + free drum kits | Sampled drums and percussion |
| 4 | Sound packs and simulated instruments for every GM family (§12.7, M07) | Pianos, strings, brass, winds, keys, synths without a plugin |

**One interface** (owner, 2026-11-29, #339): built-in instruments (guitar engine, sampler) and
hosted plugins are entries of one catalog behind one `Instrument` interface, and a track plays
the SoundFont or an instrument, nothing else (#385). Built-ins stay in process as Rust crates,
so they compile to WASM and the web viewer plays the real sounds (#268); they keep structured
parameters in the document and expose them like plugin parameters (#243). The SoundFont is
always the fallback; a song may sound different where an instrument is missing, as long as
that is clearly shown (#269). Users can load their own kit samples (#384).

**Guitar engine** ([ADR 0005](adr/0005-guitar-sound.md)): a digital waveguide per string with a
pickup model, driven by guitar events rather than MIDI, in tune to 0.02 cents, about 0.1 % of a
128-frame block per sounding string. Five blind tests against GP8 closed the gap to −1 to −13
points; the owner declared it the default sound (2026-11-16). Pickup from the file's RSE sound.
Remaining tuning: #213. Fallback: a sampled DI through our sampler and the same amp chain.
**Guitar DI** is the instrument of guitar and bass tracks; the **amp is an insert** ("Taktloft
Amp") in the track's rack like any plugin, on by default with the preset from the file, with
Gain, Volume and a 3-band EQ stored as structured values (#382).
The learned DI model is paused (#294).

**Drums:** our own SFZ-subset player (`crates/sampler`: velocity layers, round robins, hi-hat
chokes) with the Taktloft Rock Kit ([ADR 0006](adr/0006-virtual-instruments.md)); any CLAP or
VST3 instrument can be a track's sound.

### 12.4 Plugins and collaboration
Plugins exist per machine. When a collaborator lacks one: show it as missing, bypass it, or play
the owner's **frozen stem** (#269).

### 12.5 Audio tracks
**M11** (after M10): many tracks, clips on absolute time (§10.4), tempo detection (#275, #276),
and Guitar Pro 8's audio track with its sync points (#245). No single-track step comes before
M10 (owner, #172).
Recording builds on this in M13.

### 12.6 Shipped sounds and the plugin test sets

**Rule:** what we ship is redistributable with a GPL-3.0 app (§4.2). Check each library's own
licence file before shipping. Sources:
[`sound-content-licences`](../knowledge/sound-content-licences.md),
[`plugin-formats-and-free-plugins`](../knowledge/plugin-formats-and-free-plugins.md).

**In the installer:**
- **MuseScore General SF3** (MIT, ~38 MB): General MIDI and the fallback for every program.
- **Taktloft Rock Kit**, built by `tools/kitbuild` from MuldjordKit 3 (CC-BY-4.0), byte-identical
  from the pinned original; credit in `licenses/NOTICES.md` and the handbook's credits page;
  source fetched from the release asset `kit-rock-1`.
- **Built-in amp:** our own DSP amp (tube stage and tone stack after Guitarix and Yeh/Smith) in
  clean, crunch, high-gain and bass presets, chosen from the file's RSE amp; cabinets: a CC0 4x12
  and Guitarix's (GPL-2.0-or-later). NAM's C++ core for captures (ADR 0005). The amp is an
  insert ("Taktloft Amp") with Gain, Volume, Bass, Middle and Treble; the guitar engine plays
  the DI (owner's decision in #339, built in #382; ADR 0005, ADR 0007).

**Content policy:**
- More drum kits as downloads (DRSKit, CrocellKit, Naked Drums: CC-BY-4.0; Karoryfer: CC0).
  Not AVL or Salamander drums (CC-BY-SA-3.0).
- **Amp captures:** best are the band's own amps captured with NAM (#244). TONE3000 tones can't
  be bundled (site terms); `NAM_models` only with its capturers' consent.
- **Recommended free plugins** (handbook how-to): Neural Amp Modeler, AIDA-X, Surge XT,
  Dragonfly Reverb, Airwindows Consolidated.
- **Fetched for the user** (owner, 2026-11-29, #339, #383): **Surge XT only**, for synths. It is
  downloaded from the Surge team's own release (pinned by SHA-256) into **Taktloft's own plugin
  folder**, never into the system's VST3/CLAP folders; on Windows by the installer unless the
  user opts out, on Linux on the first start; when missing, it is offered on first use. Other
  instruments are researched within their sound issues. Facts:
  [`virtual-instruments`](../knowledge/virtual-instruments.md).

**Plugin test sets:** **A**, shippable (NAM, Surge XT as VST3 and CLAP, Airwindows, Dragonfly):
passed on Linux and Windows. **B**, what the band owns: all 38 plugins on the Windows test
machine load and open their editors (2026-11-13); the drummer's list is still to get (#244).

### 12.7 Sound for every instrument (M07; owner, 2026-11-25)

**Goal:** every instrument Guitar Pro 8 plays gets a fitting sound without a third-party
plugin: **shipped virtual instruments where a licence allows, our own simulation where it
doesn't or where a simulation is smaller and more playable.** GP itself plays everything but
guitars, basses and drums on General MIDI
([guitar-pro-feature-gap](../knowledge/guitar-pro-feature-gap.md)), so "better than GM" is GP's
level for the orchestral and keyboard families.

**Rules:** CC0, MIT, CC-BY (credited) or public domain only; never CC-BY-SA, NC, "personal use"
or "commercial". Samples ship as **sound packs** downloaded on demand (pinned by SHA-256,
credited, built by a tool from the pinned original, never edited by hand; #209); **MuseScore
General stays in the installer** so a song always plays. The sampler grows the features the
libraries need (#210). Where packs are hosted: #208. Which sets are good enough is decided by
listening (#207).

| GM family (programs) | First choice | Licence | Kind | Issue |
|---|---|---|---|---|
| Piano (1–3), harpsichord | Salamander Grand (CC-BY-3.0, 394 MB) or Splendid Grand (PD, 77 MB); VCSL upright and harpsichord | CC-BY-3.0, PD, CC0 | pack | #215 |
| E-piano, clavinet (5–8) | Greg Sullivan E-Pianos, or own FM model | CC-BY-3.0 / own | pack or simulation | #216 |
| Chromatic percussion (9–16) | VCSL mallets and bells; MSLP Vibes | CC0, CC-BY-3.0 | pack | #217 |
| Organ (17–24), accordion | own drawbar organ + rotary; VCSL pipe organ, harmonicas | own, CC0 | simulation + pack | #218 |
| Guitars (25–32), banjo, sitar | waveguide variants; Kay 5-String Banjo | own | simulation | #214 |
| Bass (33–40) | our bass engine and variants; upright from Meatbass, Sneakybass | own, CC0 | simulation (+ pack) | #226 |
| Strings, harp (41–48), ensembles | VS Chamber Orchestra CE, Bigcat Cello, D. Smolken Double Bass, VCSL harp | CC0 | pack | #219 |
| Choir, voice (53–56) | no free library found: formant synthesis, GM fallback | own | simulation | #220 |
| Brass (57–64) | VS Chamber Orchestra CE brass, War Tuba | CC0 | pack | #221 |
| Reeds (65–72) | Bear Sax, Weresax, MTG Solo Sax; VSCO CE woodwinds | CC0, CC-BY-4.0 | pack | #222 |
| Pipes (73–80) | VSCO CE or Ixox flute; VCSL recorders, ocarina | CC0, CC-BY-4.0 | pack | #223 |
| Synth (81–104) | own subtractive synth with presets | own | simulation | #224 |
| Ethnic (105–112) | waveguide (shamisen, koto, sitar); VCSL kalimba; Party Pipes | own, CC0, MIT | simulation + pack | #225 |
| Percussive (113–120), percussion | VCSL (timpani, congas, bongos, cowbell, shakers, …); more kits | CC0, CC-BY | pack | #233 |
| Sound effects (121–128) | MuseScore General | MIT | fallback | — |

All unverified until listened to and their licence files checked: how they sound in our
player, VS Chamber Orchestra CE's instrument list, sizes after reduction.

---

## 13. File formats

| Format | Read | Write | Milestone / issue |
|---|---|---|---|
| GP7/8 `.gp` (ZIP + GPIF) | ✔ | opt-in | write: M05 #161 |
| GP6 `.gpx` | ✔ (drums: #163) | – | |
| GP5 | ✔ | – | |
| GP3, GP4 | M05 #158 | – | |
| Native `.tlft` | ✔ | ✔ | ZIP: manifest + CRDT snapshot + content-addressed blobs; format level; autosave journal ([ADR 0007](adr/0007-native-file-format.md)) |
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

---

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

---

## 15. DAW features (M13: recording & mixing)

Moved to GitHub (#133). Scope: **demos, not productions.** An instrument track owns its
notation and zero or more audio lanes; per section the source is *synth* or *recording*.
Out of scope at first: time-stretching, piano-roll editing, mastering, video, transcription
from audio or PDF.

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

Play → first sound was raised from 50 to 75 ms by the owner (2026-11-17), because it includes
the driver's output latency. The guitar engine costs about 3 % of a block for 16 tracks; a NAM
capture 7 % with the C++ core. **CI gates** (performance CI is #174): benchmarks with regression
alerts, the 1,000-keystroke test, golden images, convergence property tests, importer fuzzing,
audio null tests, licence check. Until then `play_work_stays_fast` in `crates/player` is a coarse
guard.

---

## 17. Roadmap: on GitHub

The roadmap is kept in **GitHub milestones and issues**, not in this file (owner, 2026-11-27).

**Milestones.** One naming scheme for everything: `Mnn` with two digits, numbered in the
order they are built, so **sorting by name gives the build order** (on GitHub, in the project
board and here). M01–M03 are done; there are no "phases" any more. Each milestone has a
tracking issue, labelled `epic`, whose sub-issues are its work items and show its progress.

The milestones, their goals, tracking issues and progress are on GitHub
([milestones](https://github.com/strassan/taktloft/milestones?sort=title&direction=asc)); this
file doesn't list them.

A new milestone between two others takes the next free number and the others move up, so the
order stays visible; rename the GitHub milestone and its tracking issue together.

**Earlier names** (2026-11-27), for ADRs, vault notes and closed issues that use them:

| Earlier | Now |
|---|---|
| Phase 0, spikes S0–S4 | the spikes before M01 |
| M1, M2, M3 | M01, M02, M03 |
| M4 Interop & output | M05 |
| M4.5 Parity: notation and tools | M06 Notation & tools |
| M5 Sound v2 | M07 Sound for every instrument |
| M6 / M6a Audio track (GP level) | M08 Parity gate (the audio track moved to M11, #172) |
| Release readiness | M09 |
| Phase 2a Cloud songs | M10 |
| M6b Audio tracks v2 | M11 |
| Phase 2b Live | M12 |
| Phase 3 Recording & mixing | M13 |
| Later | M99 |

On 2026-12-03 **M04 Clean architecture** was inserted (#371) and M04–M12 moved up to M05–M13;
the column above shows the names since then.

**Labels**
- `roadmap`: every planning item (filter: `is:issue is:open label:roadmap`).
- `priority: high` / `priority: medium` / `priority: low`: **high** blocks its milestone (in the
  parity milestones: needed for the parity gate; Guitar Pro users would leave without it);
  **medium** belongs in the milestone but may slip past M10; **low** is nice to have.
  Change a priority by relabelling the issue. (In #97 these were P1, P2, P3.)
- `gp-parity`: an item from the Guitar Pro 8 gap list of #97; its ID (N1, S8, F4 …) starts the
  title. Facts: [`guitar-pro-feature-gap`](../knowledge/guitar-pro-feature-gap.md).
- `area: …`: notation, editing, layout & print, import/export, playback, sound, audio tracks,
  collaboration, server, release, infra, docs.
- `decision`: needs an answer from the owner (§21). `owner check`: only the owner can do it
  (listening, Windows, the band's files). `epic`: a milestone's tracking issue.
- Issue types: **Feature** (new capability), **Task** (work that isn't a feature: checks,
  decisions, infrastructure), **Bug**.

**Project board:** [Taktloft roadmap](https://github.com/users/strassan/projects/1) holds every
`roadmap` issue, with the views *Roadmap* (all open items), *Milestones* (the tracking issues
with their progress), *Priority: high / medium / low* (for going through the items one by one
and relabelling them), *Decisions & owner checks* and a *Board* by status. Grouping a view (for
example by milestone) is set in the web UI; the API can't set it.

**Working with it** (owner, 2026-11-28, #309):
- **Issues are the ground truth.** Work, its status, order and priority, and open decisions
  exist only in issues and milestones. Markdown files (this plan, ADRs, vault, READMEs) link to
  them and don't copy them; where they disagree, the issue is right and the file is corrected.
- **Every change starts as an issue**, also one asked for in chat: create it (or find the
  existing one) before the work starts, implement it on a branch, and open a pull request with
  `Closes #n`, so merging closes the issue.
- New planned work becomes an issue with `roadmap`, a priority, an area and a milestone (and a
  sub-issue of the milestone's tracking issue); add it to the project board. An issue's body
  says what Guitar Pro or the plan expects, what exists now and when it is done; findings and
  changes of scope go into the issue. A lasting decision it rests on is recorded in §1 with a
  link to the issue. When an issue is closed, its pull request has updated the handbook (§18.1).

**History** (details in git history and the ADRs): the spikes S0 (GP import), S3 (audio and
plugins), S1 (document store), S2 (layout and rendering), S4 (guitar sound) ran 2026-11-09 to
11-16 (ADRs 0001–0005). **M01 Player** done 2026-11-19 (owner); **M02 Editor core** built
2026-11-20 (modular panels, editing, drum grid, native format, session restore, tabs; ADRs 0006,
0007); **M03 Notation depth** built 2026-11-21 (all GP techniques with playback, chords, lyrics,
grooves, polymeter editing, copy/paste v2, automation; ADR 0008). Their owner checks: #124.

---

## 18. Platforms, CI, testing and documentation

- **Windows (first):** manual test sessions on the Windows test machine (WASAPI/ASIO, plugins,
  WebView2, keyboard layouts). Code signing before the first public release (#250).
- **Linux (second):** the development machine. Needs `libasound2-dev` (cpal links ALSA), `libdbus-1-dev` (rtkit, #321),
  WebKitGTK 4.1 and GTK 3 development packages, and Node for the UI. WebKitGTK meets the
  keystroke budget even drawing in software; its webview takes about 0.8 s to start.
- **macOS (later):** no Mac available; the code stays portable (#291).
- **CI with a private repository:** GitHub's free plan gives $12 of runner time a month
  ([`github-actions`](../knowledge/github-actions.md)), so testing is local
  (`./build.sh check`) and CI is a safety net (#359): the Linux build, tests, clippy and licence
  check run on `main` only, nightly, and only when `main` has changed since the last run that
  tested it. Pull requests and pushes start nothing; Windows and macOS only by hand. A
  self-hosted runner on the Windows test machine is #173 (safe only while the repository is
  private).
- **Tests:** Rust unit and property tests; the corpus import test; Playwright suites through
  `tools/devserver` (keyboard layouts, editing, panels, page view, sounds, sessions, UI size);
  `docbench`, `layoutbench`, `ui/scripts/measure.mjs` for budgets.

### 18.1 Documentation (decided 2026-11-09)

Taktloft is for people who have never seen it: band members, many of them Guitar Pro users,
some not technical. The handbook is part of the product. Tooling facts:
[`documentation-tooling`](../knowledge/documentation-tooling.md).

**Rule: a user-facing change is not done until the handbook describes it**, in the same commit
or pull request (`CLAUDE.md`).

**Contents:** getting started; coming from Guitar Pro ("Guitar Pro" only descriptively); how-to
guides, one task per page; reference (commands, shortcuts, settings, techniques, formats),
**generated from the code** where possible; self-hosting; developer docs; what's new.

**Tooling:** **Starlight** (Astro, MIT) in `handbook/`, content CC-BY-4.0.

**Languages:** English first; translation-ready from the start; **1.0 ships in English and
German**, app and handbook. No hard-coded UI text: every string goes through Paraglide
(`ui/messages/<locale>.json`); Rust reports what happened and the UI words it; numbers and
dates follow the locale; layouts leave room for German. German may lag behind before 1.0 (#255).

**Hosting:** while private, CI keeps the handbook as a build artifact; once public, GitHub
Pages under a custom domain (#256). Pricing and sign-up pages live on the service's own site.

**CI checks:**
1. The handbook builds; internal links and anchors checked by every build, locally and in the
   nightly CI run (`starlight-links-validator`), external links weekly with lychee. ✔
2. Generated reference is current (`tools/docgen`: file formats, keyboard shortcuts). ✔
3. Coverage: every user-facing command links to a handbook page (#257).
4. Docs trailer: a change to user-facing code without `handbook/` changes needs
   `Docs: none needed (<reason>)` (`docgen trailers`). ✔
5. Example songs in `handbook/examples/` open in tests (#257).
6. Translations: `docgen check` lists gaps; strict for release builds from 1.0. ✔ (reporting)
7. Automatic screenshots from the demo song (`ui/scripts/screenshots.mjs`) and a prose linter
   (#257).

What CI can't check is whether the text is good and still true: every pull request that changes
behaviour is read against its handbook page.

---

## 19. Repository layout

```
taktloft/
├─ crates/           layer in brackets (ADR 0009)
│  ├─ workspace/   [composition] the open song, save/open, autosave journal, song ⇄ player glue
│  ├─ engine/      [core] document + layout behind the UI's commands
│  ├─ player/      [core] transport, sequences, mixer state, inserts, saved song state
│  ├─ document/    [score] CRDT store (Loro), ops, undo, sync, read model
│  ├─ io-gp/  io-native/   [score] (io-midi, io-musicxml, io-mscz in M05)
│  ├─ layout/      [score] engraving, display lists, glyph atlas
│  ├─ playback/    [score] the playback compiler: repeat unrolling, tempo map, score → notes
│  ├─ guitar/      [sound] guitar and bass engine
│  ├─ amp/         [sound] built-in amp, NAM core, cabinet convolution
│  ├─ synth/       [sound] SoundFont player
│  ├─ sampler/     [sound] SFZ-subset sampler (drums, sound packs)
│  ├─ plugins/     [sound] VST3 / CLAP hosting
│  ├─ audio/       [infrastructure] engine, graph, devices
│  ├─ io-audio/    [infrastructure] audio file writing (export)
│  ├─ downloads/   [infrastructure] free instruments fetched for the user
│  ├─ model/       [foundation] domain types, IDs, meter regions
│  └─ timing/      [foundation] exact rationals, time signatures
├─ tools/          gpstat, audiocheck, docbench, layoutbench, docgen, kitbuild, tonecheck,
│                  testplugin [tool]; devserver [host]
├─ ui/             TypeScript UI + WebGL2 score renderer; scripts/ for Playwright
├─ apps/desktop/   Tauri shell [host]   (apps/web/ and server/ in M10)
├─ bench/          benchmarks; bench/corpus/ is private and git-ignored
├─ handbook/       user handbook (Starlight)
├─ knowledge/      research vault: sourced, dated facts
└─ docs/           PLAN.md, adr/, design/
```

`crates/document` is separate from `crates/model` so importers, layout and playback don't depend
on the CRDT library; `crates/timing` isn't called `time` to avoid clashing with the crates.io
crate. Crate names are generic: the product name lives in one constant. Which layer may use
which, and the exceptions, are in [ADR 0009](adr/0009-architecture-rules.md); the build checks
them.

---

## 20. Risks

| Risk | Mitigation |
|---|---|
| Scope: GP8 parity is many person-years for one developer | Priority labels are the scope control: only `priority: high` blocks the paid release; every milestone ships a usable app |
| Parity first delays the first income | The gate is four checks, not "everything"; a free release after M05 is possible (#172) |
| Sample libraries: licence, size, sound | Only CC0/MIT/CC-BY/PD; GM fallback stays; packs pinned and credited; listening before committing (#207) |
| Code written faster than it can be reviewed | Tests, benchmarks, clippy; ADRs; plain code (§8) |
| Guitar sound not convincing | Model accepted after five blind tests; tuning in M07 (#213); fallback sampled DI, VSTi path, own NAM captures |
| VST3/CLAP hosting edge cases | 38 plugins load on Windows; out-of-process hosting later (#292); fallback C++ shim |
| Licence mistake | `cargo-deny`, npm licence check, `reuse lint`, origin notes (§4.2) |
| Someone hosts a rival service | AGPL server, trademark, being the maintained original |
| macOS deferred | Platform code isolated; occasional macOS CI build |
| Webview performance and memory (WebKitGTK) | Measured within budget even in software; Electron is the fallback |
| Dependence on Loro | Only its core is used, behind `crates/document`; undo is ours; convergence test on every change; Automerge fallback |
| Engraving below MuseScore/Dorico | Tab-first; SMuFL; skylines (#167); golden tests (#169) |
| GP format changes | Corpus tests; alphaTab reference; MusicXML path |
| Plugin crashes lose work | Continuous autosave; session restore; isolation later |
| Running a paid service alone | Managed Postgres and storage; boring tech; merchant of record |
| Name conflict found late | Trademark search before domains and release (#252); runners-up kept in the vault |
| Speed matters less to casual tab users | Lead with "for bands": speed is the reason to switch, sharing the reason to stay |

---

## 21. Open questions [DECIDE]

Open questions are GitHub issues labelled **`decision`**
(`is:issue is:open label:decision`); this file doesn't list them. Answered questions are
recorded in §1, with a link to their issue.
