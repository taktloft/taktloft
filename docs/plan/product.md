<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Taktloft plan: product, business model and requirements (§2–§6)

Part of [`docs/PLAN.md`](../PLAN.md), which holds the decisions in force (§1) and the
architecture. This file keeps the section numbers of the plan, which other files cite. Work, status
and priorities are in GitHub issues (§17).

## 2. Vision & positioning

**What:** a notation and tablature editor for guitar first, with drums, bass, keys and other
instruments as full citizens. Playback through built-in instruments or any VST3/CLAP
instrument, shaped by any VST3/CLAP effect. Bands share songs, discuss them, keep versions,
and add demo recordings.

**Positioning:** *"From the first riff to a finished demo, with the band: write it, hear it, discuss it, demo it."* Taktloft accompanies a band from the first note of a song, while it is written, to a finished demo recording. The vision and the handbook describe Taktloft in its own terms and don't compare it with Guitar Pro (owner, 2026-12-10, #494); the handbook's "Coming from Guitar Pro" section stays, and the measured comparisons below and in §16 are facts, not the pitch.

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


## 4. Business model, licence and name

### 4.1 Business model: open source + paid hosting (decided 2026-11-09)

All code open source; income from a **per-band subscription** for the hosted collaboration
service. Alternatives considered (closed app with one-time price, source-available) are in
git history and [`knowledge/open-source-hosted-business.md`](../../knowledge/open-source-hosted-business.md).

**Principle:** don't rent out the editor. Charge recurring money only for things that cost
recurring money (hosting, storage, sync) and keep a free viewer (§5.5).

**Pricing sketch** (sources: [`aws-hosting-costs`](../../knowledge/aws-hosting-costs.md),
[`competitor-subscription-prices`](../../knowledge/competitor-subscription-prices.md)); final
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

Facts: [`knowledge/open-source-licences.md`](../../knowledge/open-source-licences.md).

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
[`knowledge/name-candidates.md`](../../knowledge/name-candidates.md); no "GP", "Guitar" or "Pro"
([`trademark-gp-abbreviation`](../../knowledge/trademark-gp-abbreviation.md)).

- **Spelling:** Taktloft, one word, capital T only; code constant, bundle ID and settings folder
  `taktloft`. Crate names are generic; the name lives in one constant.
- **File extension:** `.tlft` (owner, 2026-11-20); media type `application/x-taktloft`.
- **Trademark:** register the word "Taktloft" alone. "Studio" is not part of the name.
- **Lock-in steps** (bandmates, TMview search, domains, filing): #252.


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
for volume, pan, master and tempo ([ADR 0008](../adr/0008-automation-lanes.md)); plugin
parameters: #243.

### 5.4 Audio
Many audio tracks, sample-accurate, with sync points that bend the tempo map, later automatic
tempo detection. Misalignment comes from unhandled latency, tempo-conversion rounding or
recordings not played to a click; sample-accurate transport, exact tempo math and sync points
cover all three. Audio tracks come after M10, in M11: many tracks, Guitar Pro 8's audio track
included (#245); there is no single-track step before M10 (owner, #172). Recording in M13.

### 5.5 What other Guitar Pro users complain about

From about 120 reviews (2026-11-08); evidence in
[`knowledge/guitar-pro-user-complaints.md`](../../knowledge/guitar-pro-user-complaints.md).

| # | Complaint | Our answer | State |
|---|---|---|---|
| 1 | Weak built-in sounds; no third-party plugins | VST3/CLAP hosting, guitar engine, NAM, sound for every instrument | Plugins ✔; M07 |
| 2 | Mouse editing fiddly | Mouse as a full input method | ✔ M02 |
| 3 | Disliked redesign, no dark mode, poor 4K scaling | Dark mode, HiDPI, adjustable UI and score size | ✔ M01 |
| 4 | One audio track; manual sync hard | Many tracks, sync points, tempo detection | M11 |
| 5 | Layout control unintuitive | Breaks, bars per line, page defaults, chord diagram size | M05 (#147, #150) |
| 6 | Crashes, no session restore | Continuous autosave, session restore | ✔ M02; isolation #292 |
| 7 | Shortcuts break on non-English layouts | Bound to the **character** a key types; AltGr never a shortcut ([ADR 0004](../adr/0004-layout-and-rendering.md)) | ✔ S2 |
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


## 6. Benchmark file analysis

The owner's slowest GP8 file, in `bench/corpus/` (private, git-ignored).

| Property | Value |
|---|---|
| Format | GP8 (`.gp` ZIP, GPIF revision 13001); 227 KB, score XML 1.3 MB |
| Tracks | 7: three 7-string electric guitars (drop A), acoustic, 5-string bass, drums, synth sub-bass |
| Bars | 363 master bars; 4/4, 3/4, 7/4, 7/8, 5/4, 2/4; 39 sections, no repeats, 6 tempo marks |
| Notes | **25,407** as displayed (904 unique beats, 406 unique notes as stored) |
| **GP8** | **~3.5 s to open, ~1 s per note change** ([baseline](../../knowledge/guitar-pro-8-baseline.md)) |

GP deduplicates identical beats and notes; our importer expands every reference into its own
object with its own ID ([ADR 0001](../adr/0001-gp-import.md)). The **monster** benchmark (tracks ×4,
bars ×2: 28 tracks, 726 bars, 203,256 notes) is generated by `gpstat monster`. GP8 most likely
re-processes the whole score on every edit, which incremental layout removes. Optional further
GP8 baselines: #299.
