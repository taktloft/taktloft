# Taktloft — Product & Architecture Plan

Status: **v0.3 draft**, 2026-11-08. **2026-11-25 (issue #97): the order changes. M4 (Interop &
output) and M5 (Sound v2) now come before Phase 2a, because the desktop app has to be able to
replace Guitar Pro first; the gap to Guitar Pro 8 is listed in §17.1, the sounds for every
instrument in §12.7.** Phase 0 has started: spike S0 (Guitar Pro import) is done
(2026-11-09, §17). Spike S3 (audio + plugins) is built, and test set A passed on Linux with
real plugins; the Windows session and set B remain (2026-11-10, §17). Spike S1 (document
store) is done: the CRDT fits the budgets with one value per beat, and undo is our own
(2026-11-10, §9, §17). Spike S2 (layout and rendering) is built and meets the keystroke and
first-page budgets on Linux; the Windows session remains (2026-11-11, §11, §16, §17). Spike S4
(guitar sound) is built: a physical string model and a NAM amp chain (2026-11-11, §12.3,
§12.6, §17). 2026-11-13: the Windows test session is done. S1, S2 and S3 meet their exit
criteria on Windows too; S4's blind listening test came out a no-go by its rule, confounded
by two bugs that silenced many notes; after fixing them, a retest the same evening narrowed
the gap from −42 to −19 points (still a no-go); the owner keeps iterating on the model
(ADR 0005, §17). 2026-11-14: the third blind test, after a research-backed iteration, came
out "iterate" by the rule: amped −8.6, DI −1.0 against GP8 (ADR 0005, §17).
**2026-11-16: Phase 0 is done.** After a fourth and fifth test the owner declared S4 done:
the physical model is the default guitar sound, and the rest of its tuning moves to M5
(Sound v2). M1 starts (§17).
**2026-11-21: M3 (Notation depth) is built** and waits for the owner's check (§17, "M3 status").
**2026-11-20: M2 (Editor) is built** and waits for the owner's check (§17, "M2 status").
**2026-11-19: M1 (Player) is done** (owner); open points from it are listed in §17. M2 (Editor)
starts, with two additions by the owner: a modular panel layout and virtual instruments for
drums and synths (§17, "Starting M2").
v0.2 recorded the owner's first decisions (§1) and the benchmark file analysis (§6).
v0.3 adds the owner's second round of answers, the measured GP8 baseline (§6), research into
common Guitar Pro complaints (§5.5), a name shortlist (§4.5), the plugin/sound candidates (§12.6)
and the polymeter design (§9).
Items marked **[DECIDE]** are still open (collected in §21).
Research findings, with sources and dates, live in the knowledge vault
([`knowledge/`](../knowledge/README.md)); this plan keeps the decisions and links to the notes.
2026-11-09: the product is named **Taktloft** (§4.5). "GP Studio" was the working title; the
repository was renamed from `gp-studio` to `taktloft` the same day.
2026-11-09: business model decided (open source + paid hosting, pricing sketch, §4.1) and
licences decided (GPL-3.0 app, AGPL-3.0 server, DCO; §4.2).

---

## 0. TL;DR

- **Product:** *Guitar Pro for bands.* A tab-first notation editor that is the fastest in its
  class at **opening files and responding to input**. It hosts **real plugins (VST3 + CLAP)**,
  lets a band share songs with comments and versions, and lets each member replace their
  synthesized part with a demo recording.
- **The gap is measured:** on the benchmark song GP8 needs **3.5 s to open** and **~1 s per
  note edit**. Targets: **< 0.5 s** to import and show the same file, **< 8 ms** per keystroke.
- **Business model: open source + hosted service** (decided 2026-11-09). App and engine
  GPL-3.0-or-later, sync server AGPL-3.0-or-later; income from a per-band subscription for the
  hosted collaboration service (§4).
- **Documentation is part of every feature:** a public user handbook (Starlight site) that
  must be current with every release; CI enforces it (§18.1).
- **Stack:** one **Rust engine** with a **TypeScript UI** in a **Tauri** desktop app.
  **Windows first, Linux second, macOS later** (no Mac available). The repository stays private.
- **From day one:** the document is stored in a CRDT (collaboration-ready). The audio clock
  drives the transport, while notes are stored in musical time.
- **Replace Guitar Pro first** (owner, 2026-11-25): the desktop app must be able to replace
  Guitar Pro 8 completely, with sound for every instrument it supports (shipped virtual
  instruments where licences allow, otherwise simulation), before anything is sold. The list of
  what is still missing is §17.1; the sounds are §12.7.
- **Order:** Phase 0 spikes → M1 Player → M2 Editor → M3 Notation depth →
  **M4 Interop & output → M4.5 Parity (notation and tools) → M5 Sound v2 (every instrument) →
  M6a Audio track (Guitar Pro level) → parity gate → 2a Cloud songs (first paid release)** →
  M6b Audio tracks v2 → 2b Live co-editing → Phase 3 Recording & mixing.

---

## 1. Decisions

| Date | Topic | Decision | What it means for the plan |
|---|---|---|---|
| 11-08 | Team | Solo with Claude | Rust engine; UI in TypeScript (§8) |
| 11-08 | Performance focus | GP8 is slow to **open** and has **input lag**; scrolling and playback start are fine | Open time and keystroke latency are the headline budgets (§16) |
| 11-08 | Users | Bands | Drums, bass, an arranger (section editing across all tracks), extended-range instruments and per-member tracks are first-class (§2) |
| 11-08 | Hosting | Hosted service + self-hosting possible | Server ships as one binary: SQLite + local disk, or Postgres + object storage (§14) |
| 11-08 (v0.3) | Business model & licence | **Undecided** (replaces "open source" from v0.2) | Keep every option open: permissive dependencies only, no ported GPL code, all copyright with the owner (§4) |
| 11-08 (v0.3) | Platforms | **Windows → Linux → macOS**; macOS deprioritized | Windows test machine available for regular sessions; Linux is the dev machine; macOS kept compilable, not tested (§18) |
| 11-08 (v0.3) | Repository | **Private** for now | CI runs on private-repo minutes; Windows test machine can act as a CI runner (§18) |
| 11-08 (v0.3) | Plugins | Prefer **free plugins that may be shipped** with the app | Built-in sound core uses only redistributable code and content; the drummer's plugin list becomes a second test set (§12.6) |
| 11-08 (v0.3) | Name | Decide **now**, not before release | Shortlist and checks in §4.5 |
| 11-09 | Business model | **Open source + paid hosting** (option A) | Income only from the hosted service, per band; pricing sketch §4.1 |
| 11-09 | Licences | App/engine **GPL-3.0-or-later**, server **AGPL-3.0-or-later**, format spec CC-BY-4.0; contributions under a **DCO**, no CLA | GPL code (MuseScore, TuxGuitar) and the ASIO GPLv3 option become usable; dependency rule widened to "GPL-3.0-compatible" (§4.2) |
| 11-09 | Development | **Claude writes the code**; the owner reviews and asks for explanations when needed | Speed first: Phase 0 spikes ordered by risk (§17); code stays plain so it can be reviewed (§8) |
| 11-09 | Documentation | **Extensive user handbook, always up to date**; a feature isn't done without its docs | Starlight site in `handbook/`, CI gate (generated reference, coverage check, docs trailer, link check), published on GitHub Pages once the repository is public (§18.1) |
| 11-09 | Languages | **English first; translation-ready from the start; 1.0 ships in English and German** (app and handbook) | No hard-coded UI text: every string in a message catalog from M1; Starlight i18n; CI checks catalog completeness, strictly for release builds (§18.1) |
| 11-09 | Repository | **Stays private** despite the open-source licences, until the legal questions around name and copyright are clarified | Licences apply from publication; no outside contributions until then; criteria for going public in §21 |
| 11-09 | Name | **Taktloft** | Product name, domains, file extension and bundle ID follow from it; EU/German register search still to do (§4.5) |
| 11-11 | NAM amp engine | **NAM's own C++ core**, vendored and built with the `cc` crate; `nam-rs` (Rust) only for the web | 3–5× cheaper with the same output (ADR 0005); a C++20 compiler becomes part of every desktop build |
| 11-08 (v0.3) | Polymeter | **Support it**, although the band doesn't need it now | A track can run in its own meter for a range of bars ("meter regions"); layout aligns tracks by time, not by bar (§9, §11) |
| 11-14 | Guitar sound | **Explore a learned DI model** (notes → DI for electric guitar and bass, notes → mic signal for acoustic) next to the waveguide engine, trained on the band's own album recordings; data preparation first, no training yet | All of it on the long-lived branch `neural-sound` (pipeline in `ml/`, private data outside the repository), merged into main only if it proves useful; research in [neural-guitar-synthesis](../knowledge/neural-guitar-synthesis.md); §12.3 |
| 11-25 | Release order | **M4 (Interop & output) and M5 (Sound v2) come before Phase 2a** (owner, issue #97): the desktop app must be fully capable of replacing Guitar Pro before the move to a paid release, with proper sound and support for all instruments Guitar Pro supports, via virtual instruments where they can be shipped, otherwise simulation | New order in §0 and §17; the gap to Guitar Pro 8 in §17.1 (with a parity gate before 2a; the milestones M4.5 and M6a are proposals, §21 question 9); sounds for every instrument in §12.7; first paid release moves behind them (§14.1, §20) |
| 11-15 | Guitar sound | **Learned DI model paused; the waveguide engine is the product's guitar sound.** The first round's design (flow matching + 122 M BigVGAN vocoder, trained on album takes) is not continued | If the learned sound is picked up again, then only as (a) a **hybrid** that turns the waveguide engine's DI into a real-sounding DI, or (b) with a **small frame-rate iSTFT vocoder** (Vocos/HiFTNet type) that runs on a laptop CPU; no new recording campaign before such a model wins a blind test. Results and measurements on branch `neural-sound` (PR #13); §12.3 |

---

## 2. Vision & positioning

**What:** a notation and tablature editor for guitar first, with drums, bass, keys and other
instruments as full citizens. Playback through built-in instruments or any VST3/CLAP
instrument, shaped by any VST3/CLAP effect. Bands share songs, discuss them, keep versions,
and add demo recordings.

**Positioning:** *"Guitar Pro for bands: write it, hear it, discuss it, demo it, together."*

**What "for bands" means concretely** (several of these are visible in the benchmark file, §6):
- **Each member owns tracks.** In the benchmark file every track is named after the band member
  who plays it. Ownership is shown in the UI and drives notifications
  ("bass changed in Chorus 1").
- **Arranger:** sections (Verse, Chorus, Bridge…) are blocks that can be duplicated, moved or
  deleted across all tracks at once, including tempo, time signatures and automation, like
  Studio One's arranger track. The benchmark file has 39 sections and no repeats: the band
  writes songs out linearly and thinks in sections.
- **Drums are first-class from M1/M2:** drum notation, drum editing (including a grid view for
  drummers who don't read notation), drum copy/paste, good drum sound.
- **Extended range from day one:** 7- and 8-string guitars, 5- and 6-string basses, drop
  tunings (the file uses 7-strings in drop A and a 5-string bass).
- **Changing meters handled well:** the file mixes 4/4, 3/4, 7/4, 7/8, 5/4 and 2/4.
- **Bandmates without the app:** a free viewer (web share link) so everyone can read and play
  the song.
- **Demos:** each member can replace their synthesized part with a recording.

**Differentiators vs Guitar Pro 8**
1. Opens instantly and never lags while typing (§16).
2. Open plugin ecosystem: VST3 and CLAP effects **and** instruments.
3. Better default guitar/bass sound with zero third-party plugins (§12).
4. Shared songs: comments, versions, notifications, free viewer; later live co-editing.
5. Proper copy/paste, mouse editing, automation editing and multi-track audio (§5).
6. Native Linux build (GP has none, §5.5), dark mode and HiDPI from the first version.

**Competitive landscape**

| Product | Strength | Gap we exploit |
|---|---|---|
| Guitar Pro 8 | Tab UX, decent sound, huge file ecosystem, one-time price | 3.5 s open and ~1 s per edit on our file, no third-party plugins, one audio track, no sharing, no Linux, no dark mode (§5.5) |
| MuseScore 4 | Free, good engraving, great orchestral sound | Tab is second-class, guitar playback weak, no co-editing |
| TuxGuitar | Free, imports GP | Dated UX, weak sound |
| Songsterr | Huge tab library, web editor with revisions | Web only, no plugins, limited notation |
| Flat.io / Noteflight | Real-time collaborative notation in the browser | Education focus, weak guitar sound, no plugins |
| Soundslice | Excellent web player, notation synced to real recordings | Not built for band songwriting, no plugins |
| Dorico | Best-in-class engraving, has tab | Expensive, not tab-first, no co-editing |

Collaboration alone is not a moat (Flat.io has it). The **combination** is the pitch.

**Keep from Guitar Pro:** fast keyboard-driven tab entry, beat-based editing model, effect
palette, multitrack and horizontal views, fretboard/keyboard/drum input views, loop and speed
trainer, stylesheets, per-track sound presets, audio-track sync (reviewers like it).
**Keep from MuseScore (ideas first; code allowed with notices, §3.7):** engraving approach (skyline collision
avoidance, spring-based spacing), command-based undo, MusicXML depth, palettes, accessibility.

---

## 3. Challenges to the original idea, and how the plan resolves them

### 3.1 "Phase 1 = rebuild Guitar Pro 8"
GP8 is the result of roughly two decades of work by a dedicated company. As a single
milestone it never ships, least of all for a solo developer.
**Resolution:** ship a **read-only Player** first (import GP files, render fast, play great
with plugins). It is already useful, validates the two hardest promises (speed and sound), and
grows into the editor in milestones (§17). Since 2026-11-25 the paid release waits until the
editor can replace Guitar Pro (§17.1), so the milestones before it are not cut short.

### 3.2 "Collaboration is Phase 2"
Phasing the *feature* is right; phasing the *architecture* is not. A model that edits objects
in place and addresses them by position ("track 3, bar 17") can't become collaborative later
without what is effectively a rewrite.
**Resolution:** stable IDs, domain operations and a CRDT store from day one (§9). Phase 2 adds
a server and a network connection; the editor doesn't change.

### 3.3 "The sample rate should be the master clock"
- **Runtime, yes:** the audio device's sample counter drives the playhead, metronome, event
  scheduling and recording. Never a UI timer.
- **Storage, no:** notes stored as sample positions would all move on a tempo change, depend on
  the sample rate, and drift with tuplets. Every DAW stores notes in musical time, audio in
  absolute time, and converts through a tempo map.

**Resolution:** three time domains + tempo map + sample-clock transport (§10), including how
recordings survive later changes to the bar structure (§10.4).

### 3.4 "Web app or native app?"
Browser rendering is fast enough; the blockers are audio: no VST/CLAP plugins in a browser,
weak low-latency recording, awkward multi-gigabyte sample libraries. Collaboration is a
property of the sync server, not of the client.
**Resolution:** native desktop first; web companion later from the same engine (§7).

### 3.5 "Generate a DI guitar from MIDI, then shape it with VST plugins"
Right direction, four corrections: MIDI is too lossy for guitar (richer internal events,
§12.2); the DI decides realism (dedicated spike); most users own no amp sims (built-in Neural
Amp Modeler + cabinet IRs); third-party instruments with articulation maps are the fastest path
to great sound. Plus: collaborators may not own the same plugins (fallback in §12.4).

### 3.6 "Support GP, MuseScore and TuxGuitar formats"
GP import is essential; MusicXML is the real interchange format; GP8 export is risky (opt-in,
late); MuseScore import read-only; TuxGuitar low priority; DAWproject export in Phase 3 (§13).

### 3.7 "Take the good parts from Guitar Pro and MuseScore"
Ideas and behaviour can be taken from anywhere. Since the app is GPL-3.0 (§4.2), code can be
taken too: MuseScore (GPL-3.0-only), TuxGuitar (LGPL) and alphaTab (MPL-2.0) are all compatible.
**Resolution:** reuse is allowed, with the original copyright notice and a note of origin on
every copied or ported file (§4.2). Still, porting C++ to Rust rarely pays off where speed is the
point (§11): borrow algorithms, test files and edge cases first, whole modules only when that is
clearly cheaper.

### 3.8 "Performance is really, really important"
Now measured: GP8 takes 3.5 s to open the benchmark song and ~1 s to show each note edit
(§6). Budgets in §16, measured from the first spike.

### 3.9 Third-party plugins crash
The CRDT log gives continuous autosave; the plugin host is designed so plugins can later run
out-of-process (crash isolation).

### 3.10 "Collaboration only for paid users"
If the app becomes open source, a paywall check inside its code can be deleted by anyone who
builds it. What people pay for must then be the **hosted service** (accounts, sync, storage,
backups, no admin work), as with Bitwarden, Plausible and Nextcloud. If the app stays closed,
the check can live in the app. Either way the server enforces access, so the architecture is the
same (§4).

### 3.11 "Like Word/OneDrive live editing"
The benchmark file shows the real working pattern: each member owns their tracks. For a band,
most of the value is **asynchronous**: share the song, comment, get notified that the bass
changed in Chorus 1, compare or restore versions. Simultaneous editing of the same bars is
rare.
**Resolution:** Phase 2 is split. **2a** (cloud songs, sharing, comments, versions,
notifications) ships first and is already worth paying for. **2b** adds presence and live
co-editing, which is cheap once the CRDT exists.

### 3.12 "My slowest file must be a huge file"
It isn't: 7 tracks, 363 bars, ~25k notes, 1.3 MB of XML (§6). A well-built engine parses that
in milliseconds. GP8's slowness on this file comes from how it processes the score, not from
how much there is. The incremental design (§11) addresses exactly this.

### 3.13 Developing on Linux for a Windows-first product
The development machine runs the second-priority platform. A Windows test machine is available
for regular sessions (audio drivers, plugins, WebView2) and can also run CI jobs (§18).

### 3.14 Real-time audio and plugin hosting are the hardest Rust in the project
Threads, lock-free code and `unsafe` foreign-function calls into plugins, where a bug crashes
the app or glitches the audio. **Resolution:** tackled early (spike S3, §17) because it carries
the plugin promise; `unsafe` confined to two crates (§8); plugins later out-of-process (§3.9).

### 3.15 "Test only with free plugins we can ship"
Right for what we **ship**, wrong as the only **test**. The plugins that break hosts are the
commercial ones bands actually own: copy protection, heavy editor windows, drum instruments with
many separate outputs (kick, snare, toms to their own mixer channels). Users will judge us by
whether *their* drum plugin works. **Resolution:** two test sets, shippable and "what the band
owns" (§12.6).

---

## 4. Business model, licence and name

### 4.1 Business model: open source + paid hosting (decided 2026-11-09)

Option A below. Options B–D were considered in v0.3 and are kept for the record.

| Option | Revenue | For | Against |
|---|---|---|---|
| **A. Open source + paid hosting** | Subscription for cloud songs (per band) | Trust, outside contributors, Linux community, word of mouth | Anyone may self-host; revenue only from the service |
| **B. Closed app, one-time price + optional cloud subscription** | Licence sales + subscription | Proven in this market; reviewers praise GP's one-time price | Head-on with GP8; needs licensing/activation; no outside code |
| **C. Closed app, free + paid cloud** | Subscription | Widest adoption | All revenue from the cloud; still closed |
| **D. Source-available** (e.g. Functional Source License: becomes open source after two years) | Either of the above | Code visible; competitors can't resell it | Not "open source"; fewer contributors |

**Principle from the research (§5.5), whatever the option:** don't rent out the editor.
Reviewers praise GP's one-time purchase and complain about the mySongBook subscription and
paying again for mobile. Charge recurring money only for things that cost recurring money
(hosting, storage, sync), and keep a free viewer so bandmates without the app can read and play
the song.

**Decision (2026-11-09): option A**: all code open source, income from a per-band
subscription for the hosted collaboration service.

**Pricing sketch for option A** (sources and assumptions:
[`knowledge/aws-hosting-costs.md`](../knowledge/aws-hosting-costs.md),
[`knowledge/competitor-subscription-prices.md`](../knowledge/competitor-subscription-prices.md),
[`knowledge/open-source-hosted-business.md`](../knowledge/open-source-hosted-business.md)):

| 100 bands | Costs per month | Break-even price per band |
|---|---|---|
| Scores only (Phase 2a), AWS Lightsail Frankfurt | ≈ €35 AWS + ≈ €60 other fixed costs | ≈ €1.75/month or ≈ €15/year, incl. VAT and Paddle fees |
| With audio (M6/Phase 3) | + ≈ €110 storage and download traffic | ≈ €3.10/month or ≈ €31/year |

- Infrastructure is not the problem; reaching 100 paying bands is. At **€5/month** a band nets
  ≈ €3.50 after VAT and fees, so 100 bands leave ≈ €260/month before income tax; ≈ 310 bands
  for €1,000/month. The owner's time (support, operations, GDPR requests) is not in these numbers.
- Comparable services charge $5–8 **per person** per month (Soundslice, Noteflight,
  mySongBook), so €5–6 **per band** is cheap.
- Proposed tiers: free (app, read-only share links, small cloud quota); **Band** ≈ €5/month or
  €50/year (scores, comments, versions); **Band + Audio** ≈ €9/month with a storage cap.
  Encourage yearly billing: Paddle's fixed $0.50 per payment is ~9% of a €5 payment.
- Audio download traffic is the one cost that can run away ($0.09/GB beyond free allowances):
  cap storage per tier and serve compressed playback copies.
- Hosting on Lightsail (fixed bundles, traffic included) rather than EC2 + RDS; the server stays
  Postgres + S3-compatible (§14.3), so moving provider later stays cheap.

### 4.2 Licences (decided 2026-11-09)

Facts and sources: [`knowledge/open-source-licences.md`](../knowledge/open-source-licences.md).

| Part | Licence | Why |
|---|---|---|
| Desktop app, engine, UI, shared crates (document model, CRDT, importers), web viewer | **GPL-3.0-or-later** | Lets us reuse GPL-3.0 code (MuseScore), LGPL (TuxGuitar), MPL-2.0 (alphaTab) and the ASIO SDK's GPLv3 option; nobody can ship a closed fork |
| Sync server, including billing and deployment code | **AGPL-3.0-or-later** | Anyone running a modified server for others must publish the changes. GPLv3 §13 explicitly allows the server to share crates with the GPL app |
| Native file-format specification, user docs | **CC-BY-4.0** | Other tools may implement the format: bands are never locked in |
| Bundled content (sounds, kits, IRs, models) | Its own licence | Must allow redistribution and commercial use: CC0, CC-BY, CC-BY-SA, MIT, BSD, GPL. Never NC (non-commercial) or ND (no derivatives) |
| Name and logo "Taktloft" | Trademark, not licensed | Forks must use another name; a short trademark policy explains this. Registration: §21 |

- **"Or later"** applies to our own files. Files copied from MuseScore stay GPL-3.0-only; the
  program as a whole is then distributed under GPL-3.0.
- **Plugins:** COPYING gets a plugin clarification like Ardour's: plugins of any licence may be
  loaded through VST3/CLAP; the host's GPL does not extend to them.
- **Billing code is public** like the rest of the server. Nothing in it is secret (keys live in
  configuration). The self-hosted server has every feature; the paid service sells hosting,
  backups and no admin work, not withheld features.
- **Dependencies:** anything GPL-3.0-compatible: MIT, Apache-2.0, BSD, ISC, Zlib, Unicode,
  MPL-2.0, LGPL, GPL-2.0-or-later, GPL-3.0; AGPL-3.0 only in the server. **Denied:** GPL-2.0-only
  (incompatible with GPLv3), proprietary, source-available (BSL, SSPL, FSL), NC/ND content.
  Enforced in CI with `cargo-deny` and an npm licence check.
- **File headers:** every source file carries an SPDX licence identifier and copyright line
  (`reuse lint` in CI). Copied or ported code keeps its original notice plus "ported from
  <project>, <file>, <commit>".
- **Contributions: DCO, no CLA.** Each commit carries `Signed-off-by`, checked by the GitHub DCO
  app. Why no CLA: the income is hosting, not selling licence exceptions, so a CLA's main use
  (Element 2023: selling AGPL exceptions) doesn't apply, and it puts contributors off and invites
  "rug-pull" suspicion. Consequences, accepted: once outside code is merged, relicensing needs
  every contributor's consent, so the licence is effectively permanent; and a native iPhone/iPad
  app in Apple's App Store is effectively ruled out (GPL vs App Store terms, VLC 2011). The mobile
  plan is the web viewer (§14.1) anyway. Confirmed by the owner on 2026-11-09, after weighing
  the App Store consequence.
- **The repository stays private for now** (owner, 2026-11-09), although the licences are
  decided: it goes public only once the legal questions around name and copyright are
  clarified (§21, question 5). Until then all code is written by the owner (with Claude), there
  are no outside contributions, and the licences take effect for others only on publication.

### 4.3 Free and paid
Free: the complete desktop app, the self-hostable server with every feature, read-only share
links and a small cloud quota. Paid, **per band**: hosted cloud songs with shared editing,
comments, versions and notifications; audio storage in a higher tier (prices: §4.1).

### 4.4 Running a paid service from the EU
Privacy policy and data-processing agreements (GDPR), EU data location, imprint/legal notice,
and EU VAT on digital services. A merchant-of-record payment provider (e.g. Paddle) handles VAT
and invoicing. Distribution: direct downloads with auto-update; app stores are not needed. If
licences are sold (options B/D): self-service device management (GP has a 5-computer limit and
no page to manage activations, §5.5).

### 4.5 Name: Taktloft (decided 2026-11-09)

A rename gets expensive once the name is in public places: domain, file extension, settings
folder, installer and bundle ID, trademark, search results, users' memory. In the code it's
cheap: crate names are generic (§19) and the product name lives in one constant.

**Criteria:** no "GP", "Guitar" or "Pro" (Arobas's mark is GUITAR PRO, and "GP" alone is also
out because guitarists read it as Guitar Pro, see
[`knowledge/trademark-gp-abbreviation.md`](../knowledge/trademark-gp-abbreviation.md);
"Guitar" and "Pro" on their own aren't protected, but we keep our distance; the codename must
go before any release); says band or music; easy to say and spell in English
**and** German; domains available; no music product with the same name found; not guitar-only
(drummers, bassists and keyboardists use it too).

**Decision: Taktloft.** *Takt* (German for bar and beat) + *loft*: the room where the band
writes its bars. It works in English and German, isn't tied to one instrument, and the "loft"
says "a place where music gets made" without promising a full DAW. Checked on 2026-11-09: .com,
.app, .io and .de free (whois for .com and .de); no product, company or band of that name
found; no TAKTLOFT trademark in US register mirrors. Not yet checked: the EU, German and UK
registers (TMview blocks automated search). Details:
[`knowledge/name-candidates.md`](../knowledge/name-candidates.md).

- **Spelling:** Taktloft, one word, capital T only. Code constant, bundle ID and settings folder
  use `taktloft`.
- **Trademark:** register the word "Taktloft" alone, without "Studio" or other add-ons. "Takt"
  on its own is a common music word (several metronome apps, a US TAKT mark held by Upper Deck
  for games), so the protection comes from the whole word.
- **"Studio":** not part of the name; it would promise a DAW that only arrives in Phase 3, and
  MuseScore's editor is, as far as we know (not checked), now called "MuseScore Studio". It may name a later edition or the recording
  workspace.
- **File extension: `.tlft`** (owner, 2026-11-20; replaces the working default `.taktloft`).
  Media type `application/x-taktloft`, unchanged.
- **Sibling name:** Taktpad is also clean and could name a part of the product (e.g. the input
  view).

**Runners-up** (kept in case the register search finds a conflict; checks in the note above):

| Name | Idea | Our view |
|---|---|---|
| **Tightband** | A "tight" band plays precisely together; also our no-lag promise | Works in both languages ("die Band ist tight"); drummer vocabulary |
| **Riffloft** | The loft where the band rehearses | "Riff" leans rock/guitar; crowded prefix |
| **Riffraum** | Riff + Raum (room); a nod to "riff-raff" | Fun in German; English speakers may misspell it after hearing it |
| **Riffhive** | Many members working on one song | "Hive" is common in tech names |
| **Riffwerk** | Riff + Werk (works, factory) | No .com |
| **Stavecraft** | Crafting notation | Notation-focused, not band-focused; "craft" is overused |
| **Taktpad** | Takt (bar/beat) + pad: something you touch and play; fast, hands-on input | Added 2026-11-09 by the owner; domains free, no product found, no TAKTPAD mark in US register mirrors |
| **Taktella** | Made-up word from Takt; sounds musical (tarantella, a cappella) | Added 2026-11-09 by the owner. **Likely out:** too close to TAKTELL, Wittner's well-known metronome brand (same field) |
| **Notenloft** | Noten (notes, sheet music) + loft: the room where the band's music lives | Added 2026-11-09 by the owner; domains free; a Zurich rehearsal studio used the name (company in liquidation since 2022) |
| **Klangtakt** | Klang (sound) + Takt (beat) | Added 2026-11-09 by the owner; domains free, no product found; "Klang" is busy: KLANG mark (Loewe, audio, class 9), klang.io (AI music software), sample libraries |

**To lock the name in (in this order):**
1. Say it to the bandmates once; can they spell it without seeing it?
2. Free trademark search on **TMview** (by hand) in classes 9, 41 and 42, for the EU, Germany,
   the UK and the US: identical and similar names, especially "Takt…" marks for software or
   music. A conflict in class 9 means falling back to a runner-up.
3. Register the domains (.com, .app, .de) and a GitHub organization.
4. Before the first public release: file the trademark, EU-wide (EUIPO) or Germany only (DPMA,
   cheaper). Fees are in the note above.

---

## 5. Fixing GP8's annoyances (requirements)

### 5.1 Input lag
- A keystroke appears on screen within **8 ms** (one frame at 120 Hz), regardless of file size.
  GP8 needs ~1 s on the benchmark file (§6).
- Input never blocks: fast typing never drops or reorders keys.
- **How:** an edit re-lays out only the edited bar and re-breaks only the affected systems; all
  other work is deferred (§11).
- **Test:** an automated "type 1,000 notes into the benchmark file" run measures per-keystroke
  latency in CI.

### 5.2 Copy and paste (especially drums)
- **Selection:** any rectangle of bar/beat range × any set of tracks, optionally limited to
  voices and, for drums, to specific drum pieces (e.g. only kick and snare).
- **Paste modes:** *insert* (shift what follows), *overwrite*, *merge* (layer onto existing
  content; essential for drums: add a hi-hat pattern to an existing kick/snare groove).
- **Paste special:** rhythm only, pitches/frets only, effects/articulations only, dynamics only.
- **Drums:** paste merges per piece; remap pieces on paste (hi-hat → ride); "fill N bars with
  this pattern".
- **Across instruments:** guitar → bass (octave and string remap); different tunings: keep
  pitch and re-finger, or keep the fret shape.
- **Repeat and fan out:** paste N times; paste into several tracks at once.
- **Section level:** duplicate/move a whole section across all tracks via the arranger,
  including tempo, time signatures and automation.
- **Clipboard interop:** MusicXML fragment and ASCII tab as text for pasting into chats.
- **Performance:** pasting 32 bars × 7 tracks appears in < 50 ms.

### 5.3 Tempo, volume and other continuous changes
DAW-style **automation lanes**: breakpoints drawn with the mouse, curve shapes (step, linear,
exponential, S-curve), snap to grid, numeric entry, copy/paste together with the music. The
tempo lane uses the same editor (accelerando/ritardando as ramps, converted exactly by the
tempo map, §10). Per-track volume, pan and plugin parameters use it too.

Built 2026-11-21 ([ADR 0008](adr/0008-automation-lanes.md)): volume, pan and master lanes, the
tempo on the same panel (step and linear), copy and paste and the arranger carry the points;
the mixer's faders and pan knobs follow the lanes (2026-11-21). Plugin parameters are not built
yet (M4/M5).

### 5.4 Audio
- **Multiple audio tracks**, sample-accurate alignment, per-track volume/pan/plugins.
- **Alignment tools:** offset; **sync points** that bend the tempo map to a recording that wasn't
  played to a click; later, automatic tempo detection that proposes sync points.
- Misalignment usually comes from unhandled latency, rounding in tempo conversion, or a recording
  that doesn't follow the click. The design covers all three: sample-accurate transport and
  latency compensation (§10, §12), exact tempo-map math (§10), sync points.
- **Import and playback** move into Phase 1 (M6, GP8 parity); **recording** stays in Phase 3.

### 5.5 What other Guitar Pro users complain about

From about 120 reviews read on 2026-11-08. Evidence, quotes, counts and sources are in
[`knowledge/guitar-pro-user-complaints.md`](../knowledge/guitar-pro-user-complaints.md); this
table keeps only our answers. Ordered by how often the complaint came up.

| # | Complaint | Our answer | When |
|---|---|---|---|
| 1 | Built-in sounds weak or limited; no third-party plugins (most frequent) | VST3/CLAP hosting, NAM, guitar engine (§12) | S3, M1, M5 |
| 2 | Mouse editing and selection are fiddly | Mouse as a full input method next to the keyboard: click to add, drag notes across strings, frets and pitches, rubber-band and shift-click selection, "select bars 17–32"; faders with fine drag and typed values | M2 |
| 3 | UI: GP7/8 redesign disliked, no dark mode, poor 4K scaling | Dark mode and HiDPI from the first UI; adjustable UI and score text size | S2, M1 |
| 4 | Only one audio track; manual sync is hard | §5.4: many audio tracks, sync points, later automatic tempo detection | M6 |
| 5 | Layout control is unintuitive (line breaks, bar markings, page defaults, chord diagram size) | Explicit system and page breaks, "N bars per line", saved default page setup, movable/resizable chord diagrams | M4 |
| 6 | Crashes; no session restore | Continuous CRDT autosave; **session restore** (all files and views come back after a crash or restart); plugin crash isolation later | M2 |
| 7 | Keyboard shortcuts break on non-English keyboard layouts | Shortcuts bound to the **character** a key types, so Ctrl+Z is the key labelled Z on every layout (physical keys only as a fallback for layouts without Latin letters); AltGr never triggers a shortcut. Changed in S2 from "bound to physical keys": that would put undo on the key labelled Y on German keyboards. Tested with German QWERTZ, French AZERTY and Russian layouts ([ADR 0004](adr/0004-layout-and-rendering.md), [keyboard note](../knowledge/keyboard-layouts.md)) | S2 |
| 8 | No different meters per track at the same time (polymeter) | Meter regions: a track can run in its own meter for a range of bars (§9) | model S1, editing M3 |
| 9 | File interop: no MuseScore import; MIDI export and external-synth playback buggy for years | MSCZ import, MIDI in/out with round-trip tests | M4 |
| 10 | Drum entry is awkward for non-guitarists | **Drum grid** (step-sequencer view) as an input next to notation; per-hit velocity | M2/M3 |
| 11 | No free viewer; mobile costs extra; no iPhone | Free share links and web viewer that works on phones (§14.1) | 2a |
| 12 | Only shuffle, no adjustable swing | Swing amount and groove templates per section | M3 |
| 13 | No Linux version | Native Linux build (it's the dev machine) | M1 |
| 14 | Subscriptions disliked; one-time price praised | Business principle §4.1 | — |
| 15 | Licences: 5-computer limit, no self-service; old versions stop working | Self-service device list if licences are sold (§4.4); never break old files: native format versioned and documented | — |

Input lag and slow opening hardly appear in reviews, because reviewers mostly work on small
files; the problem shows up with full band arrangements like the benchmark song. So speed is
the reason for bands to switch, but it won't be what casual tab users notice first. That
favours the "for bands" positioning over a general "faster Guitar Pro" pitch.

---

## 6. Benchmark file analysis

Supplied as the slowest GP8 file; stored in `bench/corpus/` (git-ignored, since it's an
unreleased band song).

| Property | Value |
|---|---|
| Format | GP8 (`.gp` ZIP, GPIF revision 13001) |
| Size | 227 KB compressed; score XML 1.3 MB |
| Tracks | 7: three 7-string electric guitars (drop A), 6-string acoustic, 5-string bass, drums, synth sub-bass |
| Master bars | 363; 4/4 ×305, 3/4 ×46, 7/4 ×7, 7/8 ×3, 5/4 ×1, 2/4 ×1 |
| Structure | 39 sections, no repeats, 6 tempo marks (the initial tempo + 5 changes) |
| As displayed | 2,541 bars, 16,677 beats, **25,407 notes** |
| As stored | 904 unique beats, 406 unique notes |
| Notes per track | rhythm guitars ~7.0k each, drums 6.3k (4.9k beats), bass 3.3k, lead 1.2k, acoustic 458, synth 152 |
| **GP8 open time** | **~3.5 s** (measurement details: [`knowledge/guitar-pro-8-baseline.md`](../knowledge/guitar-pro-8-baseline.md)) |
| **GP8 input lag** | **~1 s per note change**, also with sound during editing switched off |

**Findings** (format details: [`knowledge/gp-file-format.md`](../knowledge/gp-file-format.md))
1. **Moderate size.** GP8's slowness here is not data volume (§3.12).
2. **GP deduplicates content:** identical beats and notes are stored once, also across
   tracks; bars and voices are not shared. Our importer expands every reference into a separate
   object with its own ID; otherwise editing one bar would change every identical copy
   (done in S0, [ADR 0001](adr/0001-gp-import.md)).
3. **GP8's own view/layout data** (`ScoreViews/*.gpsv`) isn't needed to import the music;
   ignored at first.
4. **Monster benchmark:** generated from this file by multiplying tracks ×4 and bars ×2 (28
   tracks, 726 bars, 203,256 notes) with `gpstat monster` (S0). Like the song, it stays in
   `bench/corpus/`.
5. **What the baseline says.** GP8 most likely re-processes the whole score on every edit,
   which is exactly the cost incremental layout (§11) removes. Targets against GP8: import and
   first page **~7× faster** (3.5 s → < 0.5 s), keystroke **> 100× faster** (~1 s → < 8 ms).
6. **Optional 5-minute check [DECIDE: optional]:** confirms finding 5 by timing an edit in a
   cut-down copy of the file. Steps in the baseline note.

---

## 7. Architecture overview

```
┌──────────────────────────── UI shell (TypeScript, web tech) ─────────────────────────────┐
│  panels · menus · inspector · mixer · palettes │ score canvas (WebGL2 / WebGPU):          │
│  arranger · automation lanes · drum grid       │ draws display lists; local scroll, zoom, │
│                                                │ hit-testing — no round trip              │
└──────────────────────▲─────────────────────────────────────────────┬─────────────────────┘
                       │ view updates (display lists, UI state)      │ commands (element IDs)
┌──────────────────────┴─────────────────────────────────────────────▼─────────────────────┐
│  ENGINE (Rust) — same code native and WASM                                                │
│   domain ops ─▶ CRDT store (Loro) ─▶ read model (the plain score, patched per bar)        │
│   + undo/redo    │ history · versions                 │                                    │
│                  └─ sync client (Phase 2)             ├─▶ layout (incremental, parallel)   │
│   file I/O: GP3–8, MusicXML, MIDI, MSCZ, native       │      └─▶ display lists per system  │
│                                                       └─▶ playback compiler                │
│                                                              (score → performance events)  │
└───────────────────────────────────────────────────────────────┬─────────────────────────┘
                                                                │ lock-free, atomically swapped
┌───────────────────────────────────────────────────────────────▼─────────────────────────┐
│  AUDIO ENGINE (Rust, real-time thread; desktop full, web reduced)                         │
│   transport (sample clock) ─▶ instruments: guitar/bass engine · SF2/SFZ · VSTi/CLAP       │
│   + audio clips ─▶ insert FX: built-ins · NAM · cab IR · VST3/CLAP ─▶ channels ─▶ buses   │
│   ─▶ master ─▶ device                                                                     │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Desktop:** engine + audio in the native process (Tauri backend); UI in the webview.
- **Web:** same UI; engine compiled to WASM in a Web Worker; audio via AudioWorklet with
  built-in instruments only.
- **The UI never owns the document.** It sends commands that reference element IDs and receives
  display lists and state, over IPC (desktop) or postMessage (web). Scrolling, zooming and
  hit-testing are local to the UI.

---

## 8. Tech stack & code conventions

| Area | Choice | Why |
|---|---|---|
| Engine language | **Rust** | Memory safety in a heavily concurrent app; first-class WASM target; strongest CRDT ecosystem |
| Desktop shell | **Tauri 2** | Native Rust backend + system webview. On Windows the webview is WebView2 (Chromium), so the webview risk only affects Linux |
| UI | **TypeScript** + **Solid** (decided 2026-11-16), built with **Vite**; messages with **Paraglide JS** | Most productive for complex panels; shared with the web companion. Solid's `.tsx` is type-checked by our native TypeScript 7; Svelte's checker needs TypeScript 5/6 alongside, and its bundle was 2.6× larger in the same test. Solid is added with the first panel; Solid 2.0 (release candidate) when stable. Paraglide compiles the catalog into typed functions ([UI tooling](../knowledge/ui-tooling.md)) |
| Score canvas | Custom **WebGL2** renderer (WebGPU later) | Instanced glyph quads from an MSDF atlas, made at build time; sharp at any zoom and on HiDPI screens. Built in S2 (ADR 0004) |
| Audio I/O | **cpal** | WASAPI by default (shared mode only: ~10 ms); **ASIO** optional, needed for 128-frame buffers on Windows; CoreAudio; ALSA/JACK/PipeWire (ADR 0002) |
| Plugin hosting | **VST3** (MIT since v3.8) through the `vst3` bindings with our own host code, no C++ shim; **CLAP** (MIT) through `clack-host` | AU (macOS) and LV2 (Linux) later (ADR 0002) |
| CRDT | **Loro** (MIT), maps and movable lists only; one value per beat; our own undo (ADR 0003) | Fast enough at that grain (§16); version checkout for history. Its undo manager is too slow and not used. Automerge was the fallback and wasn't needed |
| Music font | **Bravura** (SMuFL, SIL OFL); **Noto Sans** (OFL) for tab numbers and text | Standard notation font; bundled unchanged ([fonts note](../knowledge/music-fonts.md)) |
| Default sounds | MuseScore General SF3 (MIT) on `rustysynth` with our own SF3 decoding, the Taktloft Rock Kit (from MuldjordKit3, CC-BY-4.0) on our own SFZ-subset player `crates/sampler` (ADR 0006), NAM core (MIT), own convolution for cab IRs | All redistributable under GPL-3.0 (§12.6) |
| Server (Phase 2) | Rust (axum); SQLite or Postgres; local disk or S3-compatible storage; WebSocket sync | One binary for hosted and self-hosted |
| Licence policy | `cargo-deny` + npm licence check + `reuse lint` in CI | Only GPL-3.0-compatible dependencies; SPDX headers (§4.2) |

**Alternatives considered:** C++ with JUCE + Tracktion Engine (fastest route to DAW features,
but JUCE needs a commercial licence for closed source and it's not Rust); an all-native Rust GUI
(less mature widgets, second UI for the web); Electron instead of Tauri (fallback if WebKitGTK
on Linux disappoints).

**Rust conventions** (plain code, so every change can be reviewed quickly)
- Plain structs, enums and functions. Generics only where they remove real duplication. No
  custom macros. No `async` in the engine (threads and channels instead); `async` only in the
  server.
- `unsafe` only inside the plugin and audio-device crates and the NAM bridge of `crates/amp`
  (`src/nam_core.rs`, ADR 0005), and the desktop app's WebView2 settings call on Windows
  (`app_not_browser` in `apps/desktop/src/main.rs`, Tauri has no option for it), each block
  with a comment explaining why it is sound.
- `cargo fmt` and `cargo clippy -- -D warnings` on every change; tests next to the code.
- Errors: `thiserror` in libraries, `anyhow` in binaries.

---

## 9. Document model

```
Score
├─ Meta            title, artist, album, words/music, copyright, notes
├─ MasterBars      ordered list, shared by all tracks:
│                  time sig, key sig, repeat start/end + count, alternate endings,
│                  section, directions (Segno, Coda, D.S., Fine…), triplet feel / swing
├─ Sections        arranger blocks: name, colour, master-bar range
├─ Automation      master lanes: tempo (+ ramps), master volume
├─ Tracks          ordered list: owner (member), instrument, tuning (any string count),
│  │               capo, staff config (tab / standard / slash / drum), playback source,
│  │               automation lanes (volume, pan, plugin params)
│  ├─ MeterRegions polymeter: own time signatures for a range of master bars (see below)
│  └─ Bars         map MasterBarId → Bar (per staff); inside a meter region: its local bars
│     └─ Voices    1..4
│        └─ Beats  ordered list: duration, dots, tuplet, rest, beat effects
│           │      (strum, whammy curve, tremolo picking, chord ref, text, lyrics)
│           │      ── one CRDT value per beat, notes included (rule 8) ──
│           └─ Notes  set: string+fret | pitch | drum piece; tie; velocity; note effects
│                     (bend curve, slide, hammer/pull, harmonic, vibrato, palm mute,
│                      let ring, ghost, dead, accent, grace, …)
├─ Mixer           channels, plugin chains                    (own CRDT container)
├─ Audio tracks    clips → content-addressed blob refs        (M6)
└─ Comments        threads anchored to element IDs            (Phase 2a)
```

**Rules**
1. Every object has a stable, globally unique ID. Edits reference IDs, never positions.
   An ID is `(origin, counter)`: who created the object (0 for an importer, otherwise a
   random number per editing session) and that origin's running count. Bars and voices need
   none: a bar is (staff, master bar), a voice is (bar, slot) (S1, ADR 0003).
2. Beat positions are **derived** (sum of preceding durations), not stored.
3. Bars are keyed by MasterBarId, so inserting a bar inserts it in every track atomically. The
   one exception is a meter region (below), whose local bars belong to the region.
4. Bars may be **incomplete or overfull** (GP tolerates this and marks them red). That keeps
   CRDT merges safe: a merge that overfills a bar shows a warning, never a corrupt document.
5. All edits go through a small set of **domain ops** that translate to CRDT operations.
   **Undo/redo is our own:** every op yields the op that takes it back, by ID, and undo
   applies that. It undoes only the local user's own changes and leaves later changes by
   others alone. The CRDT's undo manager was measured and is far too slow on large scores
   (S1, ADR 0003).
6. **Two representations:** the CRDT store is the source of truth; a **read model** is
   updated from CRDT change events and used by layout and playback. The read model is the
   plain score structure (tracks → staves → bars → voices → beats → notes); an edit re-reads
   one voice of one bar, in about 10 µs. The arena with dense indices proposed in v0.2 isn't
   needed for that; layout (S2) decides whether it wants one (ADR 0003).
7. Fretted instruments store string+fret and derive pitch from tuning and capo; others store
   pitch; drums store a drum-piece ID.
8. **CRDT granularity: one value per beat** (decided in S1, ADR 0003). One CRDT entry per
   note property made the monster take 2.1 s to build and 3.6 s to open; a note as one value
   still 0.75 s and 1.1 s; a beat with its notes as one value 160 ms and 100 ms. So changes
   to different beats of a bar merge, and two people changing the *same* beat (the same
   chord) at the same moment don't: the later change replaces the earlier one, everywhere.
   Rare for a band, where members mostly work on their own tracks, and live co-editing (2b)
   shows where others are. Never silent: a merge reports every change it threw away (same
   beat changed on both sides, or changed on one and deleted on the other), on both replicas
   (ADR 0003, decision 14); the app shows it (§14.1).

**Polymeter: meter regions** (decided 2026-11-08: supported, although the band doesn't need it
yet; Guitar Pro can't do it).
- The **master bars stay the shared grid**: sections, repeats, markers, tempo and the arranger
  all work on master bars, exactly as in GP. Every GP file imports into this grid unchanged.
- A track can have **meter regions**: a range of master bars (starting and ending on a master
  bar line, inside one section) in which that track uses its own time signatures. Example: drums
  stay in 4/4 while a guitar plays 23/16 cycles; 16 bars of 23/16 fill exactly 23 bars of 4/4.
- Inside a region, the track stores its own **local bars** (with IDs, in a list owned by the
  region). Editing works as usual within local bars ("bar full → next bar").
- **The totals must match:** a region's local bars add up to the duration of its master bars.
  When a riff doesn't fit, the last local bar is shorter (e.g. 13/16), which is how such parts
  are written by hand. If the totals stop matching (say a collaborator inserts a master bar
  inside the range), the region is flagged like an overfull bar (rule 4), never corrupted.
- **Tempo stays global.** Different tempos per track at the same time (polytempo) is out of
  scope.
- **Cost now:** the layout aligns tracks by time rather than by bar (§11), and musical positions
  are offsets from a master bar or local bar (§10). Both are cheap to design in now and
  expensive to retrofit.
- **Cost later:** ~~the editing UI for regions (M3)~~ built (M3-5, 2026-11-21: inspector's
  "Meter of this track", re-barring with ties, fix for totals that stopped matching; bars can't
  be inserted into or half-deleted from a region), and export: GP and most MusicXML importers
  expect shared bar lines, so regions are exported on the shared grid with ties (lossy, with a
  warning).

**Rejected alternative:** a bar-free model (Dorico-style: one continuous stream per voice, bar
lines only drawn) handles polymeter more generally, but breaks the GP-style "bar as a container"
editing that tab users expect and makes GP import harder. Regions cover the real use case (riffs
cycling over a common grid) at a fraction of the cost.

---

## 10. Time model and the clock

### 10.1 Three time domains

| Domain | Unit | Used for | Persisted? |
|---|---|---|---|
| **Musical** | exact rational: master bar (or a meter region's local bar) + offset in whole notes | notation, edits, comments | yes |
| **Performance** | musical time on the *unrolled* timeline (repeats, endings, D.S./Coda expanded) | playback, loops, anchoring audio | derived |
| **Real** | seconds (f64); sample frames at the device rate | transport, audio clips, rendering | clips in seconds; sample positions never |

### 10.2 Tempo map
Piecewise constant or ramped tempo (linear and the curve shapes of §5.3) on the performance
timeline. Musical ↔ seconds conversion is analytic (integral of 1/tempo per segment, binary
search across segments): exact and fast. Sync points (§5.4) are simply tempo-map edits.

### 10.3 Transport
The audio callback is the clock. Each callback advances a sample counter; the engine maps the
window `[t, t+n)` to a performance-time range through the tempo map and emits the events in that
window at sample-accurate offsets. The UI playhead reads an atomic position, corrected for
output latency.

**Built (2026-11-16, `crates/player`):** each play compiles the score (§12.2) and cues one
sequence per track, plus a click track for metronome and count-in, on the running graph
between two blocks; the old sequences go back to the main thread to be freed. The audio thread
publishes its frame position after every callback; the player subtracts the output latency
cpal reports and maps the time back through count-in, speed and loop to a bar and an offset,
and the engine turns that into x between the beats around it. The UI asks once per frame.
Guitars and basses play on the guitar engine on the same timeline (`crates/player/src/guitar.rs`).
Note chasing and re-cueing after an edit while playing came with M1 step 15 (below).

**Why notes are not stored as samples:** a tempo change would move every later note (thousands
of edits, colliding with collaborators' edits); positions would depend on the device sample
rate; tuplets don't land on whole samples; users edit bars and beats, not seconds.
**Why rationals instead of ticks:** tuplets and bar sums stay exact. Ticks (e.g. 960 per
quarter) appear only at MIDI/GP export.

### 10.4 Audio on the timeline
- Each clip has a **timebase**: *absolute* (default; stays at the same seconds when tempo
  changes) or *musical* (follows tempo; needs time-stretching, later).
- Clips are anchored to a **bar occurrence** (MasterBarId + repeat pass + offset), so inserting
  bars earlier moves them correctly, and arranger moves can take the audio along. Changing the
  repeat structure underneath a clip **flags** it instead of silently misaligning it.
- Sample rate is a device setting. Clips keep their native rate and are resampled on playback.

---

## 11. Layout and rendering (where open time and input lag are won)

Slowness in notation software typically comes from re-laying out more than an edit touched,
laying out the whole score before showing anything, and drawing more than is visible. The design
avoids all three.

**Pipeline**
1. **Bar intrinsic layout** (per track and bar): glyphs, accidentals, beams, stems, spacing
   springs, minimum widths. A pure function of bar content + context; cached by content hash;
   computed in parallel.
2. **Time-aligned spacing:** columns are onset times shared by all visible tracks, not bar
   columns, so a track with its own bar lines (meter region, §9) still lines up by time. Without
   regions this behaves exactly like bar columns.
3. **System breaking:** incremental; re-break from the edited system and stop when the breaks
   line up with the previous result. Manual breaks and "N bars per line" are fixed points.
   Breaks fall on master bar lines; a local bar that crosses one is split and tied.
4. **Vertical layout per system:** stack staves; skyline-based collision avoidance.
5. **Page breaking.**
6. **Display lists per system**, each item tagged with its element ID for hit-testing.

**Opening:** lay out the visible part first and the rest in the background, so time to first
page doesn't depend on song length.
**Editing:** op → CRDT → read model → re-layout 1 bar + re-break 1–2 systems → send changed
display lists → draw. Budget < 8 ms.
**Views:** horizontal continuous (ships first), page view, vertical continuous.
**Rendering:** GPU; SMuFL glyphs in an MSDF atlas; instanced quads; only visible systems drawn;
spatial index per system for hit-testing without a round trip; light and dark themes.

**Built in S2 (2026-11-11, [ADR 0004](adr/0004-layout-and-rendering.md)):** the horizontal
view as one system cut into **columns, one per master bar**; an edit lays out its column
again and the columns after it only move, so steps 3–5 (breaking) wait for page view.
Time-aligned spacing (step 2) works with meter regions: a staff's own bar lines fall between
the other staves' beats by time. Display lists are two kinds of GPU instances (glyphs and
quads) with colour roles, so themes switch without layout, sorted by staff so only the staves
in view are drawn, with IDs for hit-testing. They travel as binary messages, no JSON. A whole
column is laid out again in 0.06 ms (benchmark song) to 0.23 ms (monster), so the bar cache
of step 1 isn't needed yet, and layout runs on the thread that holds the document. Not yet:
page view, skylines, ties and slurs, articulations, grace notes, repeats.

---

## 12. Audio engine and sound generation

### 12.1 Engine
- No allocation, locks or I/O on the audio thread; lock-free queues; compiled event streams
  swapped atomically when the score changes, so editing during playback never glitches.
- Graph: instruments and audio clips → insert chain → channel strip → buses → master.
  Independent tracks processed in parallel (worker pool, summed in track order; ADR 0002);
  plugin delay compensation; multi-output instruments
  (drum plugins with separate kick/snare/tom outputs) routed to their own channels.
- Offline render (export WAV/FLAC/MP3); track freeze.
- Plugin host behind an interface: in-process first, out-of-process later.

### 12.2 Playback compiler: score → performance events (not MIDI)
Events carry note ID, string, fret, pitch, velocity, technique, and continuous per-note curves
(bend, vibrato, slide, whammy). For third-party instruments they are converted to MIDI 1.0 /
MPE / MIDI 2.0 plus keyswitches via **articulation maps**. Compiled per bar and cached, so an
edit recompiles one bar. Swing and groove templates are applied here.

**Built (2026-11-16, `crates/playback`):** repeats, alternate endings and jumps unroll into
the performance timeline with alphaTab's rules (all 55 of its playback-order test cases pass;
[playback-order](../knowledge/playback-order.md)); the tempo map ramps linearly in beats and
converts both ways in closed form; every track becomes notes in seconds with ties, triplet
feel, grace notes, dynamics, accents, staccato, palm mutes, dead and ghost notes and let ring;
metronome clicks and a one-bar count-in. `audiocheck --song` plays through it. Guitar and bass notes carry string and fret, so the player gives them to the guitar engine (§10.3).

**Techniques (2026-11-20, M3-1):** trills (sixteenths, thirty-seconds on short notes) and tremolo
picking (1/8, 1/16, 1/32 by slashes) are expanded into notes by one helper (`playback::repeat`)
that the guitar engine uses too; harmonics sound their partial (`playback::harmonic`: natural =
open string + the node's partial, artificial and tapped = fretted + the stored interval, usually
+12, pinch = fretted + 19); bends, whammy bar, slides, vibrato and fades are one `NoteCurve` per
note (pitch in semitones, volume factor, analytic vibrato; legato slides merge the destination
into the sliding note). The player samples a curve into `PitchBend` and `Expression` events every
5 ms; the SoundFont instrument sets RPN 0 to ±12 semitones, and a bent note plays on a free
effect channel of its track (same program), falling back to the track channel. Plugin
instruments get trills, tremolo picking and harmonics but no bend or expression events yet
(they need a bend range per plugin; CLAP note expressions and VST3 parameters differ). The
inspector sets bends and the whammy bar by preset (`engine::techniques`: bend, bend and release,
pre-bend, pre-bend and release, release at ¼–3 tones; dive, dip, hold, release at ½–2½ tones) and
names a stored curve by the shape of its values, or "custom". Not yet: compiling per bar,
articulation maps.

**Automation (2026-11-21, M3-7 part A, [ADR 0008](adr/0008-automation-lanes.md)):** volume and pan lanes
(track and master) with step, linear, exponential and S-curve shapes live in the document and are
imported from Guitar Pro's channel-strip automations and GP5 mix table changes; the compiler unrolls
them with the repeats into straight-line curves, the audio thread applies them once per block through
the gain ramps. The tempo stays in the tempo map. Not yet: the lane panel and editing (part B).

**Swing and grooves (2026-11-21, M3-4):** a section can carry a groove (`model::Groove`, stored
with the section, ADR 0003 decision 15): swing as a drum machine defines it (the second note of a
pair of eighths or sixteenths at 50 % straight, 66.7 % triplet, 75 % dotted; an exact fraction)
and an optional template of eight built-ins (laid back, pushed, funk sixteenths, hip-hop, shuffle,
bossa nova, reggae one drop, rock backbeat; own values) with an amount. `playback::groove::BarFeel`
replaces the bar's triplet feel where the compiler placed notes: swing first, then the
template's interpolated timing offsets and velocity factors, for the SoundFont notes and the
guitar engine alike; the clicks stay straight. Guitar Pro has no swing amount, so imports keep
their triplet feel.

### 12.3 Sound sources

| Tier | Source | Gives | Effort |
|---|---|---|---|
| 0 | SF2/SF3 sampler + MuseScore General SF3 | Every General MIDI instrument immediately, web included | Low |
| 1 | VSTi/CLAP instruments + articulation maps | Pro sound for users who own libraries (drum VSTis matter most for bands) | Medium |
| 2 | **Built-in guitar/bass DI engine** + built-in NAM amp + cab IR | Good guitar tone with zero third-party plugins | High: **the core sound bet** |
| 3 | Own SFZ sampler + free drum kits (§12.6) | Many free sampled guitars and drum kits | Medium |
| 4 | Shipped sound packs and simulated instruments for every General MIDI family (§12.7, M5) | Pianos, strings, brass, winds, keys, synths and the rest, without a third-party plugin | High: M5 |

**Guitar DI engine: physical modelling first** (extended Karplus-Strong / digital waveguide,
sampled pick excitation, pickup model). A tab already contains the physical parameters the model
needs; bends, slides, vibrato and legato are natural for a model; it's small enough for the web.
Must handle 7/8-string and 5/6-string bass ranges. Main risk: realism; spike S4 tests it.
S4 built it (2026-11-11, [ADR 0005](adr/0005-guitar-sound.md)): a waveguide per string with
pickup model, driven by guitar events rather than MIDI, in tune to 0.02 cents, about 0.1 % of a
128-frame block per sounding string; the excitation is synthesized, not yet sampled. Whether
it sounds real enough is decided by a blind listening test against GP8 (go/no-go rule in the
ADR).
**Learned DI model (exploration, 2026-11-14, branch `neural-sound`).** A small generative
model that turns a tab into a DI signal, trained on the band's own edited album stems with
their Guitar Pro tabs (electric DI, bass DI, steel-string acoustic on two mics). Published
systems were trained on 3–6 h of real pairs
([neural-guitar-synthesis](../knowledge/neural-guitar-synthesis.md)); the band's material is in
the same range (about 3 h electric, 0.9 h bass, 0.6 h acoustic after verification). The work
lives on the long-lived branch `neural-sound` (`ml/README.md` there): data preparation is
done, training comes next. The target is always the real recording. Whether the model
replaces or complements the waveguide engine is open until a training spike shows how it sounds
and what it costs at run time; main merges the branch only then.
**Decision 2026-11-15: paused.** The first round's blind test (one listener): electric on par
with the waveguide engine (DI 49 vs 34, amped 53 vs 55), bass and acoustic failed (0–9); the
real take was recognised every time. On a CPU without a GPU the note model runs faster than
real time, but the 122 M BigVGAN vocoder is 4–11× slower than real time
([neural-audio-generation](../knowledge/neural-audio-generation.md)). The owner sets the
learned sound aside and continues with the waveguide engine on main. **If it is resumed, it
takes one of two routes, not the trained flow + BigVGAN pipeline:** (a) a hybrid model that
turns the waveguide engine's DI into a real-sounding DI (as GuitarFlow does with a sample
player; aligned input comes free), or (b) a small frame-rate iSTFT vocoder (Vocos/HiFTNet
type, 150–400× cheaper on CPU in our timing) so the result runs on a laptop. New training
recordings only after such a model beats the waveguide engine clearly (10+ points amped) in
a blind test, and then as purpose-made DI sessions (tab first, to a click), not album takes.
Details: `ml/neural/README.md` on `neural-sound` (PR #13).

**Drums:** samples via the SFZ player; drum maps for GM and common drum VSTis. Moved into M2
(2026-11-19, §17 "Starting M2"): our own player with a kit built from MuldjordKit 3. Tier 3
status (2026-11-19): the player (`crates/sampler`) and the kit build (`tools/kitbuild`) are
built, the kit ships in the installers and loads at start; drums play it (ADR 0006, steps 1 to 3
done 2026-11-20), and any CLAP/VST3 instrument can be a track's sound (steps 4 and 5).

### 12.4 Plugins and collaboration
Plugins exist per machine. When a collaborator lacks one: show it as missing, bypass it, or play
the owner's **frozen stem** (bounced audio shared with the song).

### 12.5 Audio tracks (M6)
**M6a (before the first paid release, 2026-11-25): Guitar Pro's level**: one audio file per
song (MP3, M4A, WAV, FLAC, AIFF, OGG), manual sync points between entry and exit brackets,
sync points to and from tempo automation, the file embedded in the song, "extract audio".
**M6b (after 2a):** the rest of this section. Import WAV/FLAC/MP3/OGG; any number of audio tracks; clips on absolute time (§10.4);
sample-accurate playback; offset and sync points; per-track mixer and plugins. Recording builds
on this in Phase 3.

### 12.6 Shipped sounds and the plugin test sets

**Rule:** what we ship must be redistributable with a GPL-3.0 app (§4.2): code under a
GPL-3.0-compatible licence, content that allows redistribution and commercial use (no NC/ND).
GPL plugins may be bundled; large ones are still downloaded on demand to keep the installer
small.

Licences, sizes and open checks for everything below are in
[`knowledge/sound-content-licences.md`](../knowledge/sound-content-licences.md) and
[`knowledge/plugin-formats-and-free-plugins.md`](../knowledge/plugin-formats-and-free-plugins.md).
Check each licence file before shipping.

**Built in (no plugin needed)**
- General MIDI: MuseScore General SF3, **in the installer** (owner, 2026-11-16; ~38 MB).
- Drums: the **Taktloft Rock Kit**, built by `tools/kitbuild` from MuldjordKit3 (CC-BY-4.0,
  credit and list of changes in the installer, `licenses/NOTICES.md` and the handbook's
  credits page), **in the installer** (2026-11-19; 15.6 MB zip, 69 MB decoded in memory), played
  by our sampler (ADR 0006). Built from the pinned original zip, byte-identical on every
  build; fetched by `fetch-sounds.sh` from the pre-release `kit-rock-1` of this repository
  (published 2026-11-26 on the owner's request, built from main at 3a3d961 on Linux; same
  SHA-256 as pinned).
- Amp: a NAM model player. S4 compared three implementations (ADR 0005): they produce the
  same output, but NAM's own C++ core, with the fast tanh the NAM plugin uses, costs 7 % of a
  128-frame block for a standard capture (3.7 % with AVX2) against ~20 % for the Rust port
  `nam-rs`, i.e. about 12–20 amped tracks per core instead of 4. **Decided (owner,
  2026-11-11):** the C++ core in the desktop app, vendored in `crates/amp/vendor` (with Eigen,
  MPL-2.0) and built with the `cc` crate; `nam-rs` in the web version. See
  [`knowledge/nam-inference.md`](../knowledge/nam-inference.md).
- Cabinet: our own impulse-response convolution.
- Drums: our own SFZ player with a free kit (below), in M2. The usual open SFZ engine,
  `sfizz`, was archived on 2026-06-21, which is one more reason to own this piece
  ([virtual-instruments](../knowledge/virtual-instruments.md)).

**Content**
- **Drum kits:** the installer's kit is built from MuldjordKit 3 (CC-BY-4.0, a rock/metal
  kit, with its credit; 2026-11-19). Other kits with a fitting licence (DrumGizmo's DRSKit
  and CrocellKit, Naked Drums: CC-BY-4.0; Karoryfer's kits: CC0) can follow as downloads.
  Virtuosity Drums turned out to be a jazz kit; the AVL and Salamander kits are CC-BY-SA-3.0,
  which is not GPL-compatible ([sound-content-licences](../knowledge/sound-content-licences.md)).
- **Amp models:** first choice is **the band's own amps, captured with NAM**: the cleanest
  licence, a unique default sound and a good story; needs a re-amping session. TONE3000 tones
  carry per-tone licences (CC0, CC-BY among them), but the site's terms forbid bundling
  downloaded tones; a capture would have to come from its creator. `NAM_models` (GPL-3.0,
  258 A1 captures) is shippable only once its capturers confirm the licence
  ([sound-content-licences](../knowledge/sound-content-licences.md), 2026-11-16).
- **Cabinet IRs:** our own, captured together with the amps. Shippable now: a CC0 4x12
  (Freesound, "Brutal BG412S") and Guitarix's cabinet data (GPL-2.0-or-later).
- **M1's built-in amp (decided 2026-11-16, technical default):** our own DSP amp, a tube
  stage and a tone stack after Guitarix (GPL-2.0-or-later) and Yeh/Smith's tone-stack model,
  in three presets (clean, crunch, high gain), with the CC0 4x12 and Guitarix's smaller
  cabinets. NAM captures replace or join it once a shippable one exists. The preset follows the
  file's RSE amp (`A01`/`A02` clean, `A05` crunch, `A06` high gain, `A10` bass;
  [gp-file-format](../knowledge/gp-file-format.md)), then its MIDI program.

**Recommended free plugins** (one-click download; candidates for test set A): Neural Amp
Modeler, TONE3000 plugin, AIDA-X, Surge XT, Dragonfly Reverb, Airwindows Consolidated. Any of
them may be bundled if its licence file confirms it (the TONE3000 plugin is MIT; its tones are
not, see above).

**Test sets for spike S3**
- **Set A, shippable/free:** NAM (VST3 effect, heavy processing), Surge XT loaded **both** as
  VST3 and CLAP (same plugin, two formats: a clean comparison; instrument with a complex editor
  window), Airwindows Consolidated (CLAP effect), Dragonfly (reverb tail, latency reporting).
  NAM has Windows and macOS builds only; Surge XT, Airwindows and Dragonfly have Linux builds
  too ([`knowledge/plugin-formats-and-free-plugins.md`](../knowledge/plugin-formats-and-free-plugins.md)).
  Our SFZ player with a CC0 kit was in this set; it moved to M5 (2026-11-10): it tests
  sample loading, not plugin hosting.
- **Set B, what the band owns:** the drummer's list (drum instruments, amp sims). These are the
  plugins with copy protection, big editor windows and multi-output routing that break hosts
  most often. [DECIDE: list from the drummer]

### 12.7 Sound for every instrument (M5; owner, 2026-11-25)

**Goal.** Every instrument Guitar Pro 8 plays gets a sound that fits it, without a third-party
plugin: **shipped virtual instruments where a licence allows, our own simulation where it
doesn't or where a simulation is smaller and more playable**. Guitar Pro itself offers
guitars, basses and drums on its sampled engine (RSE) and everything else on General MIDI
([guitar-pro-feature-gap](../knowledge/guitar-pro-feature-gap.md)), so "better than General
MIDI" is already GP's level for the orchestral and keyboard families; for guitars, bass and
drums the bar is our own engine and kit (§12.3).

**Rules.** What ships must be redistributable under GPL-3.0 (§12.6): CC0, MIT, CC-BY (with
credit) or public domain; never CC-BY-SA, NC, "free for personal use" or "commercial".
Samples go into **sound packs** that are downloaded on demand (one release asset each, pinned
by SHA-256, credits in the installer's `NOTICES.md` and the handbook's credits page, as for the
Rock Kit); **MuseScore General stays in the installer** as the fallback for every program, so
a song always plays. Our sampler (`crates/sampler`) is extended for the libraries (sustain
loops, release samples, keyswitches; gap S14). Libraries are reduced and compressed by a build
tool (like `tools/kitbuild`), never edited by hand.

| General MIDI family (programs) | First choice | Licence | Kind |
|---|---|---|---|
| Piano (1–3), harpsichord | Salamander Grand (CC-BY-3.0, 394 MB) or Splendid Grand (public domain, 77 MB), decided by listening; VCSL upright and harpsichord | CC-BY-3.0, public domain, CC0 | sample pack |
| E-piano, clavinet (5–8) | Greg Sullivan E-Pianos (CC-BY-3.0, 21.5 MB), or our own FM electric piano | CC-BY-3.0 or own | pack or simulation |
| Chromatic percussion (9–16) | VCSL glockenspiel, vibraphone, marimba, xylophone, tubular bells; MSLP Vibes | CC0, CC-BY-3.0 | sample pack |
| Organ (17–24), accordion | our own drawbar organ with rotary speaker; VCSL pipe organ and harmonicas | own, CC0 | simulation + pack |
| Guitars (25–32), banjo, sitar | our waveguide engine (nylon, steel, 12-string, jazz, electric sitar as variants of body and excitation); banjo from Kay 5-String Banjo | own, GPL-3.0-or-later | simulation |
| Bass (33–40) | our bass engine (owner, 2026-11-20); variants fingered, picked, slap, fretless; upright from Meatbass and Sneakybass | own, CC0 | simulation (+ pack) |
| Strings and harp (41–48) | VS Chamber Orchestra CE, Bigcat Cello, D. Smolken Double Bass, VCSL harp | CC0 | sample pack |
| Ensembles, choir, voices (49–56) | string ensembles from the same libraries; choir and voice: no free licence found, so formant synthesis with the General MIDI sound as fallback | CC0 / own | pack + simulation |
| Brass (57–64) | VS Chamber Orchestra CE brass, War Tuba | CC0 | sample pack |
| Reeds (65–72) | Bear Sax, Weresax (CC0), MTG Solo Sax (CC-BY-4.0); clarinet, oboe and bassoon from VS Chamber Orchestra CE | CC0, CC-BY-4.0 | sample pack |
| Pipes (73–80) | flute from VS Chamber Orchestra CE or Ixox Flute (CC-BY-4.0); VCSL recorders and ocarina | CC0, CC-BY-4.0 | sample pack |
| Synth leads, pads, effects (81–104) | our own subtractive synth with presets | own | simulation |
| Ethnic (105–112) | plucked: waveguide engine (shamisen, koto, sitar); kalimba from VCSL; bagpipes from Party Pipes (MIT) | own, CC0, MIT | simulation + pack |
| Percussive (113–120), drums, percussion | VCSL (timpani, congas, bongos, cowbell, shakers and about 50 more, CC0); more drum kits (§12.6) | CC0, CC-BY | sample pack |
| Sound effects (121–128) | MuseScore General | MIT | fallback |

**Open points, all unverified:** how these sets sound in our player (nobody has listened); the
instrument list inside VS Chamber Orchestra CE (the vendor page names none); their sizes after
reduction; whether each library's own licence file matches its catalogue entry (checked only
as listed on sfzinstruments.github.io); Zynthian's remark that Salamander is public domain
(not confirmed). First step of M5: the pack tool, and a listening session with the owner for
piano, strings and brass, which decides how much simulation is needed. The owner's decision on
bass stays: Taktloft's own simulated bass is the default (§21, question 8).

---

## 13. File formats

| Format | Read | Write | Priority | Notes |
|---|---|---|---|---|
| GP7/8 `.gp` (ZIP + GPIF XML) | ✔ | later | P1 | Most current files; expand deduplicated objects (§6) |
| GP6 `.gpx` (compressed container + GPIF) | ✔ | – | P1 | |
| GP3/4/5 (binary) | ✔ | – | P1 | Huge legacy corpus. GP5 is read; GP3 and GP4 move from "later" into M4 (GP8 opens them, §17.1 F8) |
| MusicXML 4 | ✔ | ✔ | P1 (M4) | Interchange with MuseScore/Dorico/Sibelius/Finale; meter regions exported on the shared grid with ties |
| MIDI (SMF) | ✔ | ✔ | P1 (M4) | GP's MIDI export is a known complaint (§5.5); round-trip tested |
| Native `.tlft` | ✔ | ✔ | P1 | ZIP: manifest + CRDT snapshot + content-addressed blobs; a container version and a minimum format level per document; autosave journal beside it ([ADR 0007](adr/0007-native-file-format.md), M2) |
| MuseScore `.mscz` | ✔ | – | P2 | Requested by GP users (§5.5); changes between 3.x and 4.x |
| PDF / print / SVG / PNG | – | ✔ | **P1 (M4)** for print and PDF, P2 for SVG and PNG | Moved before 2a (2026-11-25, §17.1): GP8 prints and exports all four |
| Audio (WAV/FLAC/MP3/OGG) | ✔ | ✔ | P1 export (M4), import M6a | Export mixdown, selection and per-track files (GP8 does); import for M6 |
| ASCII tab | ✔ | ✔ | P2 (M4) | GP8 imports and exports it; also used by the clipboard (§5.2) |
| PowerTab `.ptb`, TablEdit | ✔ | – | P2 (M4) | GP8 imports both (§17.1 F9) |
| TuxGuitar `.tg` | ✔ | – | P3 | |
| GP7/8 export | – | ✔ | P2 (M4), opt-in | Undocumented, moving target; lets band members who keep Guitar Pro open our songs (§17.1 F11) |
| DAWproject | – | ✔ | Phase 3 | Hand-off to Studio One / Bitwig |

**Testing:** a private corpus of real files (git-ignored), fuzzing for every binary importer,
import → export → import round trips, golden-image rendering tests.

---

## 14. Collaboration (Phase 2)

### 14.1 Phase 2a: Cloud songs (first paid release)
*Placement changed 2026-11-25 (owner, issue #97): 2a starts after the Guitar Pro parity gate
(§17.1), that is after M4, M4.5, M5 and M6a. The paid release is not the first thing that
ships, the desktop app that can replace Guitar Pro is.*
- Accounts; songs stored in the cloud; offline editing merges on reconnect.
- Share with bandmates: owner, editor, commenter, viewer; read-only share links.
- **Track ownership:** each track can have an owner; changes by others are highlighted.
- **Comments:** threads anchored to element IDs (note, beat range, bar range, section, track);
  survive edits; resolve/reopen; @mentions; optional link to a playback time.
- **Versions:** named versions; view any version read-only; **restore** writes the old state as
  a new change (history is never rewritten); **visual diff** (changed bars highlighted, author per
  change).
- **Merge report:** after an offline merge, list the changes the merge replaced ("your change
  in bar 12 was replaced by Alex's"), with a jump to each bar, shown in the visual diff. The
  document already reports them (§9 rule 8, ADR 0003 decision 14); 2a adds the names and the
  UI.
- **Notifications:** in-app and email digests ("bass changed in Chorus 1", "new comment").
- **Web companion / free viewer:** open a shared link to view, play (built-in sounds) and comment,
  on a computer or a phone at rehearsal.

### 14.2 Phase 2b: Live
- Presence: who is here, their selection, their playhead; "follow me" playback.
- Live co-editing (the CRDT already supports it; mainly UI work).
- Musical conflicts the CRDT can't judge (overfull bars, two notes on one string at the same
  beat) are shown as warnings.
- Later: branches/"variants" for trying alternative parts.

### 14.3 Server
- **One binary, two setups.** Self-hosted: Docker image, SQLite, local disk, built-in accounts.
  Hosted: Postgres, S3-compatible object storage, billing module.
- Sync: CRDT updates over WebSocket; the server relays and persists snapshots + incremental
  updates.
- Audio blobs: content-addressed, fetched lazily, never inside the CRDT.
- Auth: email + password / magic link built in; OpenID Connect optional.

---

## 15. DAW features (Phase 3: recording & mixing)

Scope: **demos, not productions.** An instrument track owns its notation **and** zero or more
audio lanes. Per section, the playback source is chosen: *synth* or *recording*.

- Record onto a track's lane: count-in, click, punch in/out, loop recording into takes.
- Input monitoring through the track's plugin chain at low latency (amp sim for guitar).
- Round-trip latency measurement and compensation.
- Simple edits (split, trim, fade, move); basic comping.
- Mixer: sends, buses, automation (the lanes from §5.3).
- Export mixdown and stems; **DAWproject export** for real production in Studio One/Bitwig.
- Recordings sync to bandmates as blobs.

Out of scope initially: time-stretching, piano-roll editing, mastering, video, transcription
from audio or PDF (requested by some GP users, §5.5).

---

## 16. Performance budgets

Initial targets, revised after Phase 0. Reference hardware: a mid-range 4-core laptop.

| Metric | GP8 on benchmark file (measured) | Benchmark file (~25k notes) | Monster (~200k notes) |
|---|---|---|---|
| Open native file → first page visible | – | < 300 ms | < 1 s |
| Import GP file → first page visible | **~3.5 s** | < 500 ms | < 1.5 s |
| Full layout complete (background) | – | < 500 ms | < 3 s |
| **Keystroke → on screen** | **~1 s** | **< 8 ms p99** | **< 8 ms p99** |
| Paste 32 bars × 7 tracks → on screen | – | < 50 ms | < 50 ms |
| Scroll / zoom | fine | 120 fps | 120 fps |
| Play → first sound (incl. the driver's output latency) | fine | < 75 ms | < 75 ms |
| Edit during playback → audible | – | < 100 ms, no dropout | < 100 ms, no dropout |
| Audio (built-in instruments, all tracks) | – | 128 samples @ 48 kHz, < 50 % DSP | 128 samples @ 48 kHz, < 70 % DSP |
| Memory (excluding samples) | – | < 150 MB | < 500 MB |
| Save | – | < 100 ms | < 200 ms |

**Measured so far:** import into plain structs (no CRDT, no layout) takes **14.5 ms** for the
benchmark file and **61 ms** for the monster (S0, 2026-11-09, Linux VM;
[ADR 0001](adr/0001-gp-import.md)). The document store (S1, 2026-11-10, same VM, on a day it
ran a third slower; [ADR 0003](adr/0003-document-store.md)): import including the store
**46 ms** / **315 ms**; opening a saved document **17 ms** / **167 ms**; a note change
**9 µs** median and 0.1 ms at worst on both files; undo 5 µs; pasting 32 bars into all tracks
**4.5 ms** / **16 ms**; memory 19 MB / 128 MB; saving 1–25 ms / 7–180 ms. Layout and drawing
are not in these numbers: they get what is left of each budget, which is most of it. Audio (S3, 2026-11-10, same VM,
[ADR 0002](adr/0002-audio-and-plugins.md)): all 7 tracks of the benchmark song on the
built-in SoundFont render at **3.3 % median, 30 % worst** of each 128-frame block, with no
allocation on the audio thread. **Loading MuseScore General takes 1.9 s** (SF3 decoding), far
over the "play → first sound" budget: M1 must decode lazily or cache.
Layout and drawing (S2, 2026-11-11, same VM without 3D acceleration, so drawing is in
software; [ADR 0004](adr/0004-layout-and-rendering.md)): in the desktop app on WebKitGTK a
keystroke reaches the drawn frame in **5 ms** (benchmark song) and **6 ms** (monster) at the
99th percentile, budget 8 ms; the engine's share (document, layout, encoding) is 0.07 / 0.27
ms median alone, most of the rest is the webview's IPC (≈ 2 ms) and drawing. Import to first
page ≈ **90 ms** / **360 ms** (budgets 500 ms / 1.5 s); the whole song is laid out in 8 / 63 ms.
Memory is over budget: about 300 MB / 520 MB in total, of which ~260 MB is the webview's
baseline on this VM. Cold start (process start to first page) is about 1 s, mostly the
webview starting; no budget covers it yet. Scrolling at 120 fps needs a real GPU to judge.
On the Windows test machine (2026-11-13; ADRs 0002–0005) the same builds stay within every
budget measured: keystroke to frame drawn **3.1 / 3.9 ms** p99, import to first page ≈ 90 /
360 ms, memory **135 / 318 MB** with WebView2, cold start 0.6–0.7 s; ASIO plays the benchmark
song on the SoundFont at 128 frames with 3.5 % average load. Proposed new budget: cold start
(process start → first page, benchmark song) < 1 s.
**Play → first sound raised from 50 to 75 ms** (owner, 2026-11-17): it counts the audio
driver's output latency, and WASAPI in shared mode, the default on Windows, reports 32 ms of
it; plays of 43–53 ms on a 15-track song feel snappy. Measured in M1 (§17, "M1 status").

**CI gates:** benchmarks on every change with regression alerts (on the Windows test machine
for stable numbers, §18; not set up yet. Until then, `cargo test` has a coarse guard for
"play → first sound": `play_work_stays_fast` in `crates/player` times compiling, sequencing
and building 16 guitar instruments, with limits about 8× today's, 2026-11-17); the 1,000-keystroke test (§5.1); golden-image rendering tests;
property tests that random concurrent edits on several replicas converge; importer fuzzing;
audio null tests; licence check (§4.2).

---

## 17. Roadmap

Each step ends with something usable and measured against §16.

### Phase 0: Spikes, ordered by risk

S0 comes first because every other spike needs real scores to test with. After that, the spike
that could sink a core promise goes first.

| Spike | What | Why at this position | Exit |
|---|---|---|---|
| **S0 GP importer** ✔ | Read GP7/8 into Rust structs; `gpstat` command-line tool prints §6's numbers; monster generator | Test data for S1 and S2; small | Benchmark file imported in < 50 ms, counts match §6 |
| **S3 Audio + plugins** ✔ | cpal output, SF3 synth, host VST3 and CLAP effects and instruments, open their editors | Biggest technical risk (§20: VST3 hosting from Rust immature); independent of S1/S2 | Stable at 128 samples on Windows (ASIO); test set A plays; set B loads (§12.6) |
| **S1 Model + CRDT** ✔ | Load the score into Loro + read model; edit ops; undo; two replicas sync | Decides whether the open-time promise survives the CRDT | Open/import within §16 budgets; granularity decided (§9 rule 8); meter regions in the model, with tests (§9) |
| **S2 Render** ✔ | Horizontal layout with time-aligned spacing + WebGL renderer in a Tauri app; one edit (change a fret); dark/light theme | Needs S1; decides keystroke latency | First page and keystroke latency within budget on the Windows test machine and Linux; shortcuts work on QWERTZ |
| **S4 Guitar sound** ✔ | Physical-model prototype → NAM (`nam-rs` vs C++ core) → blind A/B against GP8 and a sampled DI | Needs S3's audio output | Go/no-go on the physical model |

Output: architecture decision records in `docs/adr/`.

**S0 done (2026-11-09):** `crates/io-gp` imports the benchmark file in 14.5 ms (budget 50 ms)
and reproduces every number of §6; `gpstat` prints them; the monster file exists. Details,
measurements and open points: [ADR 0001](adr/0001-gp-import.md). Next: S3.

**S3 built, set A passed on Linux (2026-11-10):** the audio engine (`crates/audio`), the
SoundFont player (`crates/synth`) and CLAP and VST3 hosting with editor windows
(`crates/plugins`) exist, with `audiocheck` to drive them. On Linux, Surge XT (CLAP and
VST3), Dragonfly Reverb and Airwindows Consolidated load, play and show their editors; a
Surge XT → Dragonfly chain costs about 2 % of a 128-frame block, and nothing allocates on the
audio thread. Still open: the Windows session (128 frames needs ASIO; NAM is Windows-only)
and set B. Steps in the [audiocheck README](../tools/audiocheck/README.md); details in
[ADR 0002](adr/0002-audio-and-plugins.md). S1 can start in parallel: it doesn't depend on S3.

**S1 done (2026-11-10):** `crates/document` keeps a score in Loro and as a read model, with
editing operations, undo and redo, snapshots and sync between replicas; `docbench` measures
it. The CRDT fits the budgets when a beat with its notes is one value (§9 rule 8; numbers in
§16). Loro's own undo manager does not: on the monster one undo took 39–153 ms and undoing a
paste 1.6 s, so undo is now ours (§9 rule 5). Meter regions are in the model and the store,
with tests. A random test with three replicas checks that concurrent edits converge. Details
and open points: [ADR 0003](adr/0003-document-store.md). Next: S2, which now has a read model
and a change list to lay out.

**S2 built, Linux passed (2026-11-11):** `crates/layout` lays out the horizontal view with
time-aligned spacing (tab with rhythm, standard notation, drums, meter regions); the engine
(`crates/engine`) turns edit commands into display lists; the Tauri app (`apps/desktop`)
draws them with WebGL2 from an MSDF atlas of Bravura and Noto Sans, in a light and a dark
theme; `tools/devserver` runs the same UI in Chromium for tests. Click a note, type a fret,
undo, zoom. On Linux the keystroke (5–6 ms p99 to the drawn frame) and the first page (90 /
360 ms) are within budget, and shortcuts work on German QWERTZ with real keys (and on
simulated AZERTY and Russian layouts; CI runs that test). Still open: the Windows session
(WebView2, a real GPU, a real QWERTZ keyboard). Details in
[ADR 0004](adr/0004-layout-and-rendering.md). Next: S4 (guitar sound). The Windows checks of
all spikes happen in one session after S4 ([`windows-test-session.md`](windows-test-session.md)).

**S4 built, listening test open (2026-11-11):** `crates/guitar` is the guitar and bass DI
engine (a waveguide string model with pick, pickup and techniques, plus a score compiler that
performs ties, legato, slides, bends, vibrato, mutes, harmonics and strums); `crates/amp` runs
NAM models through `nam-rs` and convolves a cabinet; `tools/tonecheck` renders, measures and
prepares the blind listening test, which runs in a browser page. On Linux the model plays in
tune to 0.02 cents at 0.14 % of a 128-frame block for a typical part, and nothing allocates on
the audio thread. The amp model is the expensive part: ~21 % of a block for a standard NAM
capture with `nam-rs`, 7 % with NAM's C++ core (3.7 % with AVX2), which computes the same
output; the C++ core is now built into `crates/amp` and is the default engine (owner's OK,
2026-11-11). Still open: the go/no-go itself (the owner's blind test against GP8, part 4 of
the Windows session; the rule is in [ADR 0005](adr/0005-guitar-sound.md)).

**Windows test session done (2026-11-13):** every spike's Windows checks in one sitting on the
test machine (Windows 11, Ryzen 7 3800X, RTX 2070 SUPER, Studio 24c with ASIO), steps in
[`windows-test-session.md`](windows-test-session.md), results in ADRs 0001–0005.
- **S1, S0:** same numbers as on the VM, within budget (import + store 51 / 317 ms, open 18 /
  133 ms, a note change 12 µs; [ADR 0003](adr/0003-document-store.md)).
- **S2 done:** keystroke to frame drawn **3.1 / 3.9 ms** p99 (budget 8 ms), import to first
  page ≈ 90 / 360 ms, cold start 0.6–0.7 s, memory **135 / 318 MB** with WebView2 (within
  150 / 500 MB; over only on the Linux VM), German QWERTZ with real keys, AltGr never a
  shortcut ([ADR 0004](adr/0004-layout-and-rendering.md)).
- **S3 done:** ASIO at 128 frames plays the benchmark song (3.5 % average, no overruns) and a
  Surge XT → NAM → Dragonfly chain with editors without clicks; all 38 plugins on the machine
  (set A and the owner's, taken as set B) load and open their editors. One thread holds only
  3 such chains because instances' periodic spikes line up: parallel track processing (§12.1)
  comes first in M1's audio work ([ADR 0002](adr/0002-audio-and-plugins.md)).
- **S4: no-go by the rule, confounded.** In the blind test (one listener, five excerpts)
  Taktloft averaged 12 points amped and 4 as DI, against 54–55 and 37 for GP8. A score
  compiler bug cut about half of all repeated notes on a string to a click, and palm mutes are
  nearly silent; both explain three of the five excerpts but not the whole gap (the clean part
  rates 9 against 61). Plan in [ADR 0005](adr/0005-guitar-sound.md): fix both with tests, add
  a per-note comparison tool, fix the test tools, retest the same excerpts; then tune by ear
  (gap −5 to −15) or build the sampled DI (below −15). Retest the same evening with both bugs
  fixed: amped 31 against GP8's 51 (**−19**), DI 42 against 62 (**−20**); still below −15,
  but the DI of plain picked notes is within 9–15 points of GP8's sampled guitar. The owner
  decided to keep iterating on the model (palm mutes with more sustain, harmonics, the
  research-backed improvements in ADR 0005) and to judge it by another blind test. S4 stays ◐.
  Third blind test (2026-11-14), after that iteration: amped 43.8 against GP8's 52.4
  (**−8.6**), DI 51.2 against 52.2 (**−1.0**): **iterate** by the rule; the DI part of "go"
  is met. Taktloft was rated the most real in two DI excerpts. Next, as the rule says: up to a
  week of tuning by ear (the clean part, bass and riff amped; harmonics with less pick noise
  and more sustain), then one more test, which must reach "go". Fourth test (2026-11-15,
  humanizing; GP8's own amp left out, so not judged by the rule): humanizing made no audible
  difference (DI 53.2 both, amped 61.6 vs 63.4); against GP8's DI through our amp −6.2
  (was −14.2). The clean part is the largest gap (−21 amped, "too dark"): GP8 plays it on a
  Strat's bridge and middle single coils, we on a neck humbucker, and our pickup resonances
  fitted a long cable. Added the Strat pickups and DI-like resonances, so the clean part
  matches GP8's DI above 3 kHz within ±1.5 dB. A short fifth test on the clean part decides
  (ADR 0005, "Brightness"). Follow-up for M1: take the pickup from the file's RSE sound
  (`SoundbankPatch`, pickup setting) instead of a fixed default.

**S4 done (2026-11-16, owner's decision):** the fifth test closed the clean part's gap to −7
as DI and −13 amped, and the owner declared S4 done without one more test under the rule. The
physical model is the default guitar and bass sound. Its remaining tuning (the "snarl" of the
clean sound, the amped gap, sampled pick excitation) moves to M5 (Sound v2); the sampled DI
stays the fallback (§20). Taking the pickup from the file's RSE sound stays in M1. Details in
[ADR 0005](adr/0005-guitar-sound.md).

### Starting M1

Owner's decisions on 2026-11-16: M1 imports Guitar Pro 5 and newer (`.gp5`, `.gpx`, `.gp`);
GP3 and GP4 come later. Claude may merge its own pull requests once the checks under "Code" in
`CLAUDE.md` pass locally and in CI. First steps, in this order where they depend on each other:

1. ✔ Handbook skeleton and its CI checks (§18.1), before the first user-facing feature.
2. Test files for the older formats: alphaTab's feature files (MPL-2.0) as committed fixtures
   ([gp-file-format](../knowledge/gp-file-format.md)); then the `.gpx` and `.gp5` importers.
   ✔ Fixtures and `.gpx` (2026-11-16): all 35 GP6 files import, and their music matches the
   GP7 versions of the same features; drum parts in `.gpx` wait for a test file with drums
   ([ADR 0001](adr/0001-gp-import.md)). ✔ `.gp5` (2026-11-16): all 46 GP5 test files import,
   with the same notes as the GP7 versions; drums included.
3. ✔ Parallel track processing in the audio engine (2026-11-16, ADR 0002): 144 SoundFont
   tracks went from 106 % of a 128-frame block on one thread to 20 % with 7 workers, output
   unchanged. ✔ Workers ask for real-time priority (MMCSS / `SCHED_FIFO`) and fall back to
   normal priority. Next: measure plugin chains on Windows.
4. ✔ UI framework and message catalog library (2026-11-16): **Solid** and **Paraglide JS**
   (§8 table, §18.1, [UI tooling](../knowledge/ui-tooling.md)). The catalog moved to
   `ui/messages/{en,de}.json`.
5. ✔ The guitar's pickup from the file's RSE sound (ADR 0005; 2026-11-16): the importers keep
   each track's Guitar Pro sound (sound bank, preset, effect chain, pickup setting; GP5–8)
   and map the pickup setting to the guitar engine's pickups (ADR 0001,
   [gp-file-format](../knowledge/gp-file-format.md); the numbering is our inference).
6. Playback in the app, in steps: ✔ the playback compiler (2026-11-16, §12.2); ✔ the transport
   and its UI (2026-11-16, §10.3): play and pause (button, Space), a playhead that follows the
   music, speed, metronome, count-in, on MuseScore General found next to the app. ✔ Loop a
   selected range of bars (2026-11-16): Shift+click or Shift+arrows select bars, **Loop** or
   L repeats them. ✔ The SoundFont ships in the installer (2026-11-16): Windows setup (NSIS)
   and Linux `.deb`/AppImage from the Release workflow, with the licence file; unsigned, not
   published yet (`apps/desktop/README.md`, [licences](../knowledge/sound-content-licences.md)).
   Next: measure play → first sound on Windows.
7. ✔ Guitar and bass tracks play on the physical guitar model (guitar engine v1) instead of the
   SoundFont (2026-11-16), through the playback compiler's repeats, tempo map, loop and speed,
   with the pickup from step 5; clean DI only until step 8. Per-track way back to the
   SoundFont: `Settings::soundfont_tracks`. 16 guitar tracks cost 3 % median of a 128-frame
   block (7 workers); one 190 % block in a busy container, to recheck on Windows.
8. ✔ **A basic built-in amp and cabinet, moved from M5 into M1** (owner, 2026-11-16), so
   distorted parts don't play clean: our own DSP amp with shippable cabinet IRs, chosen by
   the file's RSE amp (§12.6). Built (`crates/amp`, `BuiltinAmp`, ADR 0005 "Built-in amp")
   and wired into the player (2026-11-16): it runs on the guitar's mono DI inside the
   instrument (the track's insert slots stay free), the cabinet's latency is cancelled by
   starting the track's guitar events early, levels are trimmed per preset to the clean DI's
   loudness, `Settings::no_amp_tracks` turns it off per track. Eight crunch tracks cost 34 %
   median of a 128-frame block on one thread.
9. ✔ Open songs and choose tracks (2026-11-16): Ctrl+O and an Open button (native dialog in the
   desktop app, file input in the browser), drag and drop, the last eight songs; the first
   Solid component, a track list that shows only chosen tracks' staves (playback still plays
   all); the score redraws when the pixel density changes (ADR 0004).
10. Notation for M1 (2026-11-16): ✔ repeats with "×N", endings, Segno/Coda/D.C./D.S./Fine
    texts, ties (also across bar lines), slurs, hammer-ons and pull-offs, slides, tuplet
    brackets, grace notes, bends, vibrato, palm mute, let ring, harmonics, dead and ghost
    notes, accents ([ADR 0004](adr/0004-layout-and-rendering.md)); ✔ (2026-11-17) tremolo
    picking (slashes on the stems, also on the tab's), trills, slap/pop/tap, fades, whammy bar
    dips (the importer reads them from GPIF and GP5: `model::BeatMarks`), and a basic skyline:
    each staff gets room for the ledger lines of its song's notes, the bar numbers move above
    them, labels in one lane move apart, section names are cut short before the next, and
    directions get a second row when a bar needs it. Next: fermatas, wide vibrato, wah-wah,
    fingering of notes (not imported yet), and skylines per system (staff distances are still the same
    in every system), voices and curves against each other.
11. ✔ Page view (2026-11-16, [ADR 0004](adr/0004-layout-and-rendering.md), research in
    [system-breaking](../knowledge/system-breaking.md)): the columns of the horizontal view cut
    into systems that fill the window (greedy breaking on natural widths), each justified by
    stretching its columns' elastic spacing (at most 2×, the last system 1.3×); clefs and key
    at each system start, time signature only where it changes; continuous vertical scroll,
    toggle **Page view** / V, remembered. Edits re-break from their system on. Not yet: paper
    pages with margins and page breaks (printing, M4), skylines, manual breaks and "N bars per
    line" (fixed points of §11 step 3), better than greedy breaking.
12. ✔ Mixer (2026-11-16): per-track volume (dB, −∞ to +6), pan (constant power, centre unity),
    mute and solo (solo wins over mute; the metronome ignores solo) and a master volume, as atomics in
    `audio::Mixer` that the audio thread reads each block and smooths (a jump takes ≈ 10 ms), so
    changes need no lock or command and never click; `player::MixState` belongs to the open song
    and survives re-compiles and graph rebuilds; tracks start with the file's volume and pan
    (GP7/8 ChannelStrip, GP5 channel table; the fader taper to dB is a guess, vault note
    gp-file-format); strips in the track list, Tauri commands and `/api/mixer`; `audiocheck
    transport --offline` takes `--mute/--solo/--volume/--pan/--master`. Inserts (plugins, the
    amp) sit before the fader, so they plug into `Track::inserts` unchanged. Saving the mix with
    the song: step 15. Next: volume/pan automation from the file.
13. ✔ UI and score size settings (2026-11-17, complaint 3): a ⚙ popover (Solid, `settings.tsx`)
    with the interface size (90–200 %, CSS `zoom` on toolbar, track panel, messages and status
    bar; the canvas keeps its own pixel grid, so hit-testing is untouched) and the score size a
    song opens with (50–300 %; Ctrl+0 returns to it). Kept in localStorage. The canvas already
    follows the DPR. Untested: WebKitGTK/WKWebView `zoom` on the Tauri builds.
14. ✔ Plugin inserts (2026-11-17, [ADR 0002](adr/0002-audio-and-plugins.md) "Plugin inserts"):
    VST3 and CLAP effects on every track and on the master (up to 8 each). A background scan
    (`player::Catalog`, cached in the app's config folder, run when the list is first opened;
    extra folders in `TAKTLOFT_PLUGIN_PATH`), a *plugin host thread* that owns the
    `plugins::Plugin`s, runs the plugin main loop and opens editor windows (so the Tauri app
    and the devserver both host them), and `player::Inserts`, the song's per-track lists that
    survive re-compiles and graph rebuilds like the mix. Changes while playing are **live**:
    `Command::Inserts` carries a boxed `InsertChange` (add / remove / move) that the audio
    thread applies between blocks into chains that reserved room for 8 at build time, and
    returns in the trash ring, so nothing allocates or frees there (test with the counting
    allocator); bypass is a shared atomic. FX button and list in the track strip, Tauri
    commands, `/api/plugins` and `/api/inserts/*`. Saving them and their state with the song:
    step 15. Not yet: delay compensation, crash isolation (in-process), per-plugin
    parameters in the UI, Windows check.

15. ✔ Playback polish (2026-11-17, [ADR 0002](adr/0002-audio-and-plugins.md) "Playback
    polish"): **note chasing**, so that a play, a loop pass or the end of the count-in that
    starts inside a held note sounds it from there (SoundFont tracks: the note starts at the
    play position with its remaining length; guitar tracks: the track is compiled a few bars
    earlier and every string still ringing is struck again at the start, quieter by the time
    it has rung, `player::guitar::resume`). **Re-cue after an edit while playing**
    (`Player::recue`): the song is compiled again on a background thread (the edit's answer
    doesn't wait; only the latest of a burst of edits is compiled) and swapped into the
    running graph at an exact frame (`Cue::at`, applied between two blocks; the render loop
    splits its block there), the notes that sound at that moment are released and struck
    again from the new sequence, so nothing is doubled; no allocation on the audio thread
    (counting-allocator test). A play that starts inside a loop plays the rest of the
    section once and then repeats the whole section. **The mix and the plugin inserts are
    saved per song file** (`player::saved`): one text file per song in the app's config
    folder (`songs/`), keyed by the file's path and holding the content hash of the file
    (another content: ignored); mixer, and per insert the plugin's catalog key, bypass and
    state (CLAP state extension, VST3 component state, asked on the plugin host thread);
    restored on open; plugins that are gone are named in a message and kept in the file. A
    **metronome volume** slider in the toolbar (a user preference in the UI's local storage,
    sent to the mixer's metronome channel). Not yet: restoring the view mode per song,
    volume automation, saving the plugins' state when only their window changed and nothing
    else happened (it is saved on pause, on any list change, on opening another song and on
    closing the window).

**M1 status (2026-11-17):** everything on M1's list is built and tested on Linux: import
GP5–8; tab, standard and drum notation; horizontal and page view; multitrack with a track list;
playback with cursor, loop, speed, count-in and metronome; a mixer with VST3/CLAP inserts; the
SoundFont plus guitar engine v1 and the built-in amp; dark mode, HiDPI and size settings;
Windows and Linux installers (Release workflow). PRs #33–#50 merged on 2026-11-16/17; from
2026-11-17 on local checks only, because the Actions allowance for November ran out (CLAUDE.md).
M1 was to be done once the owner's Windows check passed, on the Studio 24c machine:

1. The installer (Release workflow; needs CI minutes or a self-hosted runner) installs, starts,
   and finds its sounds. **Passed 2026-11-17** with a locally built NSIS setup (36.6 MB,
   unsigned; CI had no minutes): installed per user without administrator rights
   (`%LOCALAPPDATA%\Taktloft`, Start menu entry), the owner opened and played a song, and
   `--check-sounds` found the bundled SoundFont from an unrelated folder (loaded in 0.99 s).
   The uninstaller removed the folder, the Apps entry and the Start menu entry, and asked
   whether to delete the app data (declined, kept).
2. Play → first sound under the budget, with the SoundFont still loading and loaded (§10.3,
   ADR 0002; SF3 load measured 1.9–2.8 s on Linux). The app prints it on every play
   (`play → first sound … ms` in `--report`, `apps/desktop/README.md`; 2026-11-17).
   **Measured 2026-11-17** (release build, WASAPI, which reports 32 ms output latency): the
   SoundFont loads in 1.04–1.08 s, done as the first page is drawn, so a play during the
   load hardly happens. **First play over budget:** 114–144 ms, of which building the
   instruments 43–56 ms, opening the device 9–16 ms, starting the stream 12–14 ms and a
   first block of 25–68 ms. **Later plays:** demo song 34–39 ms (within budget); a 15-track
   song 43–53 ms, half of them over (compile 4 ms, sequences 6–8 ms, first block 32–41 ms).
   Since then: the budget is 75 ms (§16), and the app builds the graph and starts the
   stream when a song opens, so the first play costs what later ones do: on the 15-track
   song the first play took 43.6 ms, later ones 43–51 ms; preparing took 85–87 ms in the
   background, after the SoundFont had loaded (release build, WASAPI). **Check 2 passes.**
3. CPU: 16 guitar tracks, 8 amped high-gain tracks and a plugin chain per track, through
   **WASAPI** (the app's default output) without dropouts; the Linux container showed isolated
   over-budget blocks under load. The owner moved this check from ASIO at 128 frames to
   WASAPI (2026-11-17): most users, the owner included for now, don't use ASIO. ASIO in the
   app comes later. **Passed 2026-11-17**, far above the spec: a 15-track song with every
   track ×4 (52 guitar-engine tracks: 8 high-gain, 4 crunch, 4 bass amp, 36 clean DI; plus 8
   SoundFont tracks) with Surge XT Effects → Dragonfly Room Reverb (CLAP) on all 60 tracks
   (`--test-inserts`), release build, WASAPI at 480 frames: 30.8 s at **30 % average load**,
   **0 overruns** (46 of 3,077 callbacks above 50 %, none above 100 %), 0 xruns, 1 late
   callback, no clicks heard. Open: the driver reported one "stream invalidated" error and a
   1,056-frame buffer while it played on; cause unknown. Loading the 120 plugins took 7 s,
   and a play pressed meanwhile waited for them.
4. Plugin editors (VST3 and CLAP) open, close and keep their state across a restart.
   **Passed 2026-11-19** (owner).
5. Interface size (CSS `zoom`) and page view in WebView2. **Not run yet;** the owner tests it
   later (open points below).

**M1 is done (owner, 2026-11-19).** Open points carried over from it, none blocking:

- **Check 5** (interface size and page view in WebView2): the owner tests it later. In
  Chromium, `npm run test:uisize` covers every size from 90 to 200 % at 1200 × 800 (2026-11-26,
  replaces the popover test of the closed PR #58). It found two faults, both fixed: the
  default layout left the score 348 × 147 px at 150 % and 100 × 100 px at 200 % (the side
  areas now shrink until the score has 40 % of the dock, `SCORE_SHARE` in `dock.ts`, but
  never below the panels' minimum), and the View menu ran off the bottom of the window from
  150 % (toolbar menus now scroll). Still to check on Windows: `CHROMIUM=…msedge.exe npm run
  test:uisize`, then a look at the app.
- **"Stream invalidated" seen once on WASAPI** (check 3): the driver reported the error and a
  1,056-frame buffer while playback went on, with no audible fault. Observed once, cause
  unknown; look into it when it shows up again or before 1.0.
- **The Release workflow has not built an installer yet**: no Actions minutes left in
  November. Run it in December at the earliest (or on a self-hosted runner); check 1 used a
  locally built setup.
- **Drum parts in `.gpx` files** import empty (accepted 2026-11-16, below).

**To do, not scheduled:** drum parts in `.gpx` files (they import empty: GP6 numbers drum notes
by element and variation; needs a test file with drums, ADR 0001). The owner accepted the gap
for now (2026-11-16).

### Starting M2

Owner's additions on 2026-11-19, on top of M2's list below (Editor core):

- **Modular panels, like VS Code.** The score is the centre; everything else is a panel that
  can be docked left, right, top or bottom, tabbed, resized and popped out into its own
  window: the mixer, the edit palette (note durations, effects, …), the sound and instrument
  inspector, playing style, and panels added later. **Default layout after Guitar Pro 8**
  ([guitar-pro-8-interface](../knowledge/guitar-pro-8-interface.md)): the mixer at the
  bottom, styled like an analog console (channel strips with a long fader, meter, pan,
  mute/solo, inserts); the edit palette on the left; the inspector for the song, the track
  and its sound on the right; the toolbar stays on top. Technical default (2026-11-19):
  `dockview-core` (MIT), pinned, with Solid components mounted into its panels; pop-outs
  through its pop-out groups, in the desktop app via Tauri's `on_new_window`
  ([docking-layout-and-windows](../knowledge/docking-layout-and-windows.md)). The layout is
  saved per user and can be reset. Drag and drop keeps a fixed shape (2026-11-26, #105): the
  score's edges dock, at most two panels per side (stacked at the left and right, side by side
  at the top and bottom), up to two by two in a separate window, a tab dragged out of the
  window opens one; where two splitters meet, a corner handle resizes both (#98).
- **One Edit panel instead of the edit palette and the inspector** (owner, 2026-11-26, #99
  M1, #106): a panel on the right with four tabs, Note · Bar · Track · Song, that follow the
  cursor's level (a note or beats: Note; whole bars: Bar); the Note tab is the palette's tiles
  showing what the selection has (pressed, dashed when mixed), More opens the rarer techniques
  in place, and the kinds, bend, whammy bar, chord and lyrics follow as details; the bar tools
  are on the Bar tab. Named "Edit"; F2 shows the Note tab, F6 the panel, Shift+F1…F4 the tabs
  (Alt+1…4 as proposed would break the rule that Alt never goes with a character, §5.5).
  The focus layout's More… opens the Note tab as a popover. A **search** in the title bar
  (Ctrl+K) finds bars, sections, lyrics (not frets), commands with their keys, Edit-panel
  settings and preferences (with synonyms in English and German), panels and tracks; prefixes
  `>` `@` `:` `#`. Handbook pages join it once the handbook has an address.
  Mockups and the decisions: `docs/design/issues/99/merge/`.
- **Track names beside the score** (owner, 2026-11-26, #95 option 1): a column at the left of
  the score with each track's icon, name and kind in its colour, sticky against both scroll
  directions, with a hairline per track boundary; off with the View menu or a setting.
- **Virtual instruments for drums and synths, moved from M5 into M2.** Technical defaults
  (2026-11-19, [virtual-instruments](../knowledge/virtual-instruments.md),
  [sound-content-licences](../knowledge/sound-content-licences.md)):
  - Drums play on **our own multisample player** (`crates/sampler`, a subset of SFZ, velocity
    layers, round robins, hi-hat chokes) instead of the SoundFont, which stays as a
    per-track way back. sfizz is archived and DrumGizmo has no VST3/CLAP, so owning it is the
    safer path (§12.3, tier 3). **Built 2026-11-19** (ADR 0006 steps 1 and 2): `crates/sampler`
    and `tools/kitbuild`; the kit is in the installers and loads in the background; drums
    play it (step 3, 2026-11-20), where it has their sounds.
  - **The default kit is built from MuldjordKit 3** (DrumGizmo, CC-BY-4.0, a rock/metal kit):
    `tools/kitbuild` mixes its 16 mic channels to stereo and keeps enough velocity layers and
    round robins for the installer, from the pinned original zip; the credit ships with it.
    Separate outputs per kit piece (as EZdrummer offers) come later.
  - **Any CLAP/VST3 instrument can play a track** (Surge XT for synths; commercial drum
    plugins such as EZdrummer with a General MIDI drum map), with its editor and state saved
    with the song. **Built 2026-11-20** (ADR 0006 steps 4 and 5): the Sound section of the
    inspector; Surge XT tested through the player.
  - **Surge XT is not in the installer yet:** its factory patches' licence and the use of its
    name in a bundle are unverified (§21). Until then the handbook explains how to install it
    and other free instruments.

First steps, in this order where they depend on each other (details in the work packages'
pull requests):

1. ✔ Close M1 (2026-11-19, PR #61).
2. ✔ Document operations for everything the editor changes, each with its undo; a format
   level per document (ADR 0003, decision 15); Loro 1.18; the engine's editing core: command
   protocol v2, Guitar Pro-style entry rules, selection, clipboard (insert, overwrite, merge,
   ASCII tab), bars, arranger (2026-11-19, PR #63). ✔ The native file format `.tlft`
   with the mixer, inserts and sounds inside the song, save and save as, a continuous
   autosave journal and session restore ([ADR 0007](adr/0007-native-file-format.md);
   2026-11-20, PR #67).
3. ✔ The panel shell (`dockview-core`), the Guitar Pro-like default layout, the console
   mixer with peak meters, pop-out windows (2026-11-19, PR #64).
4. ✔ The drum sampler and the Taktloft Rock Kit (PR #62); drums play on the kit, any
   CLAP/VST3 instrument as a track's sound (tested with Surge XT), the inspector's Sound
   section (2026-11-20, PR #65; [ADR 0006](adr/0006-virtual-instruments.md)).
5. ✔ Keyboard and mouse editing, selection, copy/paste v1, arranger v1, drum entry and the
   drum grid, the edit palette and the inspector's editing sections (2026-11-20, PR #66).

**M2 status (2026-11-20):** everything on M2's list and the owner's two additions are built
and tested on Linux (Chromium through the devserver, 453 Rust tests, Playwright suites for
keyboard, editing, inspector, panels, page view, sounds and sessions). Keystroke to frame
drawn: 3.4 / 4.1 / 6.8 ms (p50/p90/p99, `measure.mjs`, 1,000 keys, demo song), budget 8 ms.
CI couldn't run (no Actions minutes in November). **M2 is done once the owner's check
passes** on Windows and the Linux desktop:

1. Pop-out panel windows in the desktop app (WebView2 and WebKitGTK): pop out the mixer, move
   a fader, close the window (the panel docks back), quit with a pop-out open.
2. Save, save as and open with the native dialogs; the unsaved-changes prompt on closing;
   the `.tlft` file association (NSIS on Windows, `.deb` on Linux); session restore after
   killing the app.
3. Editing with the real system clipboard, and while a song plays.
4. Sounds: listen to the Taktloft Rock Kit (its stand-ins for rim shot, side stick, pedal
   and half-open hi-hat, ride edge, splash, high toms), an instrument plugin's window and
   its state after a restart, switching a track's sound while playing, live meters.
5. The German texts of the new UI and handbook pages (written by Claude).

Added after the status above (2026-11-20): several songs per window, one per tab, with New
song, Close song, switching, moving tabs and all tabs restored ([ADR 0007](adr/0007-native-file-format.md),
"Tabs"); its owner check: item 6 below.

6. Tabs in the desktop app: Ctrl+N, Ctrl+W, Ctrl+Tab (WebView2 and WebKitGTK may take some of
   these keys for themselves), closing the window with unsaved changes in two tabs, plugins
   coming back when a song returns to the front.

Owner's additions after trying M2 (2026-11-20), built the same day:
- The default bass stays Taktloft's simulated bass (Surge XT doesn't sound good; §21 q. 8).
- The mixer adds effects itself: an insert rack per strip modelled on Studio One's console
  (+ to add, power button to bypass, click the name for the plugin's window, drag to move).
- **DI | Amp** per guitar or bass track, in the mixer strip and the inspector's Sound section,
  so the DI can go through an amp plugin such as NAM in the inserts.
- A **Track overview** panel next to the mixer, like Guitar Pro's track panel: every track with
  a grid of the bars it plays in, the sections above, mute, solo and volume.
- The file extension is `.tlft` (§4.5).
- Without an audio device, plugins load at 48 kHz instead of failing, so inserts can be set up
  anyway (they are loaded again at the device's rate when music plays).

7. Owner check: NAM in a guitar track's inserts with the track on DI, by ear; the insert rack
   with real plugins and their windows; the track overview on a long song of the band.

**Owner checks run on Linux without a display (2026-11-20):** the desktop app (WebKitGTK
2.52.6) under Xvfb with real X key and mouse events, PulseAudio null sink for sound
([tauri-webview](../knowledge/tauri-webview.md)). Passed: check 1 (pop-outs: fader in the
pop-out, Alt+F4 docks back, quitting with one open); check 2 (save, save as and open through
the GTK dialogs, the prompt on closing, restore after `kill -9`, and the `.deb` association:
`xdg-open song.tlft` opens it); check 3 (system clipboard, an edit while playing is cued in
13 ms); check 6 (Ctrl+N, Ctrl+W, Ctrl+Tab, Ctrl+Shift+Tab, closing with two unsaved tabs).
Fixed on the way: Ctrl+Shift+Tab and Shift+Tab (WebKitGTK reports "Unidentified"), pasting
after copying elsewhere (WebKitGTK refuses clipboard reads), the `.deb` association (no `%f`,
no MIME type), pop-outs leaving an empty area after a restart, the prompt's song name, and
the demo's silent 7/8 part (meter regions weren't played). **Still for the owner:**
everything on Windows; on Linux, listening (checks 4 and 7), plugins and their windows
(check 6's last point, check 7), a real desktop with a clipboard manager, and the German texts
(check 5).

Known gaps, not blocking: the Release workflow waits for Actions minutes (the kit's release
asset `kit-rock-1` is published since 2026-11-26); Surge XT is
not bundled (§21 question 8); palette buttons use text and Unicode, not music-font glyphs.

### M3 status (2026-11-21)

Everything on M3's list is built and tested on Linux (Rust tests, Playwright suites through the
devserver; the playback suites with a PulseAudio null sink), one pull request per package; CI
couldn't run (no Actions minutes):

1. ✔ Repeats with counts, alternate endings, Segno/Coda/Fine and the jumps, editable in the
   inspector (PR #76).
2. ✔ All GP techniques with playback: bends, whammy, slides, vibrato and fades as pitch-bend and
   expression curves on the SoundFont player; harmonics at their pitches; trills and tremolo
   picking; bend and whammy presets (PR #77). Plugin instruments get the bends and fades as MIDI
   pitch bend and expression: CLAP instruments that take MIDI (bend range set to ±12 by RPN 0),
   VST3 instruments only if they map pitch bend or CC 11 to a parameter (`IMidiMapping`), at
   their own bend range. The guitar engine takes bends, slides, vibrato and the whammy bar as
   glide and vibrato actions, and its fades (in, out, swell) as expression events, a gain before
   the amp.
3. ✔ Chord diagrams: model, import (GP5, GPIF), names and fretboards above the score, editor,
   "chord from the notes" (C) (PR #78); every track with chords writes them above its own top
   staff, and the fingering is drawn under the diagram and set per string in the editor
   (2026-11-21).
4. ✔ Lyrics: import, layout, entry mode (Shift+L), pasting a text (PR #79).
5. ✔ Swing amount and groove templates per section, in playback and the inspector (PR #80).
6. ✔ Polymeter editing: create, change and remove meter regions, with re-barring; notes split by a former bar line join again (PR #81, 2026-11-21).
7. ✔ Copy/paste v2: paste special, drum filter and remap, fill, fan-out, keep pitch or frets
   across instruments (Ctrl+Shift+M) (PR #82).
8. ✔ Automation lanes: master and track volume and pan with four curve shapes, imported from GP,
   played through the mixer; the Automation panel (F4) with the tempo lane; automation travels
   with copy/paste and the arranger ([ADR 0008](adr/0008-automation-lanes.md); PRs #83, #84).

The native format is at level 3 (chords, lyrics, grooves, automation; ADR 0003, decision 15).
**Owner check, M3:** listen to the techniques and grooves (swing, shuffle and laid-back/pushed
values fit published measurements; funk, hip-hop, bossa and reggae shapes are by ear) and to imported volume/pan changes in the band's songs; chord diagrams, lyrics and the
polymeter editing on a real song; the German texts. The mixer's faders and pan knobs follow
the automation (ADR 0008, decision 14) and the tempo lane edits several points at once. The
gaps found after M3 are closed (2026-11-21: plugin bends and guitar fades, chords per track and
fingering, mixer follows automation, tempo multi-select, split notes join again; groove values
compared with published measurements in [groove-timing](../knowledge/groove-timing.md)). Open:
the GP5 mix-table duration unit (no reader defines it; a GP file with a ramp in 6/8 would
settle it), VST3 plugins bend over their own range, and the MusicXML clipboard and
plugin-parameter lanes (M4/M5).

### Recommended order after Phase 0
1. **M1 Player:** import GP5–8 (GP3–4 later, owner 2026-11-16); tab + standard + drum notation; horizontal + page view;
   multitrack; playback with cursor, loop, speed, count-in, metronome; mixer with VST3/CLAP
   inserts; SF3 + guitar engine v1 + a basic built-in amp and cabinet (moved from M5,
   owner 2026-11-16); dark mode, HiDPI; Windows and Linux builds. Read-only, and
   already a product.
2. **M2 Editor core:** keyboard tab entry (GP-style) **and mouse editing** (click to add, drag
   notes, rubber-band selection), drum entry incl. **drum grid**, durations, rests, dots,
   tuplets, voices, ties, undo/redo, bar insert/delete, time/key signatures, tuning/capo,
   **copy/paste v1** (selection, insert/overwrite/merge), **arranger v1** (duplicate/move/delete
   sections), native format with continuous autosave and **session restore**.
3. **M3 Notation depth:** all GP techniques with playback; repeats/endings/D.S./Coda; chord
   diagrams; lyrics; **automation lanes** (§5.3); swing and groove templates; **polymeter
   editing** (meter regions, §9); **copy/paste v2**
   (paste special, drum-piece filters and remapping, cross-instrument, fan-out).
4. **M4 Interop & output** (moved before 2a, owner 2026-11-25): paper pages, print, PDF, PNG,
   SVG, parts, stylesheet and design mode (breaks, bars per line, page defaults); MIDI in/out,
   MusicXML in/out, ASCII tab, audio export, GP3/GP4, MSCZ, PowerTab and TablEdit import;
   per-track notation choice; and the notation print needs (dynamics, tempo marks, text,
   hairpins). Items N1–N8, V1–V6, F1–F14 in §17.1.
5. **M4.5 Parity: notation and tools** (new, proposed): the rest of GP8's notation symbols and
   effects, transposition, scale tool, assistants, chord library, instrument views and MIDI
   input, speed trainer and the other practice tools, command palette, tuner (§17.1).
6. **M5 Sound v2: sound for every instrument** (moved before 2a, owner 2026-11-25): guitar
   engine v2 (the rest of S4's tuning: the clean sound's "snarl", the amped gap, sampled pick
   excitation; ADR 0005), the instrument catalogue, shipped sound packs and simulated
   instruments for every General MIDI family (§12.7), the sampler features they need, sound
   automation, own effects and more amps and cabinets (a basic one ships in M1), plugin delay
   compensation, VSTi articulation maps, freeze.
7. **M6a Audio track, Guitar Pro level** (§12.5): one audio file with sync points. Then the
   **parity gate** (§17.1).
8. **Phase 2a Cloud songs: first paid release** (§14.1), including the free viewer. Until
   2026-11-25 this stood after M3 "because it only needs a capable editor"; the owner moved it
   behind the parity gate because the desktop app has to replace Guitar Pro first.
9. **M6b Audio tracks v2:** many audio tracks, alignment, automatic tempo detection (§12.5).
10. **Phase 2b Live:** presence, live co-editing, follow-me playback.
11. **Phase 3 Recording & mixing** (§15).

macOS is not on this list on purpose: it follows when a Mac is available or demand justifies it
(§18).

**Present from day one:** stable IDs + domain ops + CRDT store, the time model, the engine/UI
command protocol, performance CI, licence check.

### 17.1 Guitar Pro parity gap (2026-11-25, issue #97)

**Why.** The owner wants the desktop app to be able to replace Guitar Pro completely *before*
the first paid release: "proper sound and support for all instruments that Guitar Pro supports,
via virtual instruments where possible to ship, or simulation" (owner, 2026-11-25). So M4
(Interop & output) and M5 (Sound v2) move in front of Phase 2a (§1, "Recommended order"), and
two milestones are added around them. This section lists what is missing, compared with Guitar
Pro 8's manual and with what Taktloft has after M3. **Facts and sources:**
[`knowledge/guitar-pro-feature-gap.md`](../knowledge/guitar-pro-feature-gap.md) (GP8 by manual
chapter, and the check of our code and handbook); free instrument libraries:
[`sound-content-licences`](../knowledge/sound-content-licences.md); simulation options:
[`virtual-instruments`](../knowledge/virtual-instruments.md).

**Milestones of the parity phase** (the *milestone names* M4.5 and M6a are proposals; see §21,
question 9):

| Milestone | Contents | Gap IDs |
|---|---|---|
| **M4 Interop & output** | Everything that gets a score out of or into Taktloft, and the notation that print needs: dynamics, tempo marks, text; paper pages, print, PDF/PNG/SVG, parts; stylesheet v1, design mode, breaks; MIDI, MusicXML, ASCII, audio export; GP3/4, MSCZ, PowerTab/TablEdit import; per-track notation choice | N1–N4, N6–N8, N22, V1–V6, F1–F14 |
| **M4.5 Parity: notation and tools** (new) | The rest of GP8's notation symbols and effects; tools (transposition, scales, assistants, chord library); instrument views, MIDI input; practice tools (speed trainer, visual metronome); command palette; tuner | N5, N9–N21, N23, E1–E10, P1–P5, A3 |
| **M5 Sound v2: sound for every instrument** | Guitar engine v2 (as before), plus the instrument catalogue, shipped sound packs and simulated instruments for every General MIDI family (§12.7), sound automation, effects, mixer parity | S1–S17, N13, N22 |
| **M6a Audio track, Guitar Pro level** (split from M6) | One audio file with sync points, as GP8 | A1 |
| **Parity gate** | Exit test below | all P1 |
| **Phase 2a Cloud songs** | First paid release (§14.1) | |
| **M6b Audio tracks v2** | Many audio tracks, automatic tempo detection (§12.5) | A2 |

**Priorities.** **P1** = needed for the parity gate (a Guitar Pro user would stop using
Taktloft without it). **P2** = should be built in that milestone, but may slip past Phase 2a
without blocking it. **P3** = nice to have, or only if cheap. **No** = deliberately not built.

**Parity gate (exit test, owner's check).** (1) `gpstat` over the whole private corpus lists
nothing under "not imported" that has a P1 item; every file opens and *looks* like GP's page
view (dynamics, tempo, text and the rest drawn). (2) Print, PDF, MIDI, MusicXML and audio
export of the corpus songs open correctly in other programs. (3) Every track of every corpus
song plays with a sound that belongs to its instrument family (no piano played by a guitar
sound, no unrecognizable "strings"), listened to by the owner. (4) The owner writes one song
from scratch in Taktloft without opening Guitar Pro.

Status columns: ✔ done, ◐ partly, ✘ missing (checked in code and handbook, 2026-11-25).

#### Notation and effects (N)

| ID | Gap (Guitar Pro 8 has it) | Taktloft now | Milestone | Prio |
|---|---|---|---|---|
| N1 | Dynamics drawn (ppp to fff) and the stylesheet switch "hide dynamics" | ◐ played, not drawn | M4 | P1 |
| N2 | Crescendo and decrescendo hairpins with a target dynamic, played | ✘ (fades only) | M4 | P1 |
| N3 | Tempo marks drawn (♩ = 120), tempo text; fixed tempo | ✘ tempo only in the display and the lane | M4 | P1 |
| N4 | Free text on a bar or beat | ✘ | M4 | P1 |
| N5 | Fermata (short, medium, long) across all tracks, played as a pause; imported from GP | ✘ (importer skips it) | M4.5 | P1 |
| N6 | Triplet-feel and free-time marks drawn, free time editable | ◐ in the model and played, not drawn | M4 | P2 |
| N7 | Stroke arrows (brush, arpeggio, pick direction) drawn | ◐ stored and played, not drawn | M4 | P1 |
| N8 | Per-track notation choice: standard, tab, slash, numbered, any combination; single or grand staff, split and merge staves | ◐ one global "standard above tab" switch | M4 | P1 |
| N9 | Slash (rhythmic) notation, also in standard and drum staves | ✘ | M4.5 | P2 |
| N10 | Numbered notation (Jianpu) | ✘ | later | P3 |
| N11 | Clef changes (treble, bass, C3, C4, octave clefs) | ◐ clef per bar in the model, no UI | M4.5 | P2 |
| N12 | Octave signs 8va, 8vb, 15ma, 15mb (drawn and played) | ✘ | M4.5 | P2 |
| N13 | Transposing instruments (written and sounding pitch, per-track tonality) | ✘ | M5 | P1 |
| N14 | Simile bars (single and double repeat sign) | ✘ | M4.5 | P2 |
| N15 | Ornaments: upper and lower mordent, turn, inverted turn | ◐ trill only | M4.5 | P2 |
| N16 | Nested and custom N-tuplets | ◐ one-level tuplets (3, 5, 7 in the palette) | M4.5 | P2 |
| N17 | Accidentals: enharmonic change, forced and courtesy accidentals | ✘ | M4.5 | P2 |
| N18 | Beaming and stems: stem direction, force, break and secondary break of beams, force groups | ✘ automatic only | M4.5 | P2 |
| N19 | Fingering marks (left hand T1234/P1234, right hand pimac and others) and string numbers | ◐ chord fingering only | M4.5 | P2 |
| N20 | Guitar effects: wide vibrato (hand and bridge), quarter-tone whammy, wah open/closed, rasgueado, golpe (finger, thumb), pick scrape, dead slap, legato slur mark | ✘ skipped on import | M4.5 | P2 (wah, dead slap: P3) |
| N21 | Extended barre mark, timer (elapsed time) | ✘ | M4.5 | P3 |
| N22 | Piano: grand staff with brace, sustain-pedal marks (played), piano fingering 1–5 | ◐ two separate staves, no pedal | M4 (brace), M5 (pedal) | P1 (brace), P2 |
| N23 | Chord library: search, all chord types, alternative diagrams, name styles (classical, jazz, rock), transposed with the song | ◐ diagrams and names from notes | M4.5 | P2 |

Already at parity (✔, not listed again): tab, standard and drum notation; four voices; durations
to the 256th; ties, dots, rests, grace notes, one-level tuplets; palm mute, let ring, dead and
ghost notes, hammer-on and pull-off, tapping, slides (all kinds), harmonics, bends, whammy bar,
trills, tremolo picking, slap, pop, fades, accents, staccato; repeats, endings, jumps, sections;
lyrics; chord diagrams; drum grid; swing and grooves (beyond GP); polymeter (beyond GP).

#### Instruments and sound (S)

| ID | Gap | Taktloft now | Milestone | Prio |
|---|---|---|---|---|
| S1 | Instrument catalogue: every instrument family GP offers (stringed, orchestra, drums, MIDI) with tunings, clefs, ranges, transposition; the Add Track window | ◐ five presets (electric, acoustic, bass, drums, piano) | M5 | P1 |
| S2 | A fitting sound for every General MIDI family: pianos, e-pianos, organs, mallets, strings, ensembles, brass, reeds, pipes, synths, ethnic, percussive, effects (§12.7) | ◐ GM SoundFont only (MuseScore General) | M5 | P1 |
| S3 | Guitar family: nylon, steel, 12-string, jazz, electric sitar; banjo, ukulele, mandolin | ◐ guitar engine plays acoustic and nylon without amp; no other string instruments | M5 | P1 |
| S4 | Bass variants: fingered, picked, slap and pop, fretless, upright, 5 and 6 strings | ◐ one bass model, 5 strings fine | M5 | P2 |
| S5 | Playing style per track (pick, fingers, picking, slap), palm-mute amount, accentuation, automatic let ring, automatic brush | ✘ ("later" in the inspector) | M5 | P2 |
| S6 | Effect chain per track (GP: 6 slots, 11 guitar and 3 bass amps, 39 pedals) | ◐ three amp presets plus 8 plugin inserts | M5 | P2: own overdrive, delay, chorus, wah, compressor, EQ |
| S7 | Sound library: browse by category, presets (GP: 265 signature sounds), save and copy user sounds | ✘ | M5 | P2 |
| S8 | Sound-change automation (clean to distorted at the chorus); imported from GP | ✘ (importer skips "sound changes") | M5 | P1 |
| S9 | Song mastering chain (GP: 3 of 14 studio effects: EQ, compressor, reverb) | ◐ plugins on the master only | M5 | P2 (built-in reverb, EQ, compressor) |
| S10 | Drum mix: volume and pan per drum; stick or brush stroke; more kits | ◐ one kit, no per-drum mix | M5 | P2 |
| S11 | Percussion sounds (congas, bongos, cowbell, shakers) | ◐ General MIDI stand-ins | M5 | P2 |
| S12 | Per-track program (bank and program) choice for the GM sound; MIDI out to external synths (GP: 4 ports) | ✘ | M5 | P2 (program), P3 (MIDI out) |
| S13 | Plugin delay compensation; articulation maps for third-party instruments | ✘ | M5 | P1 (PDC), P2 |
| S14 | Sampler features the libraries need: sustain loops, release samples, round robins, keyswitches, controllers | ◐ drum-oriented SFZ subset | M5 | P1 |
| S15 | Sample-pack management: download on demand, pinned, credits | ◐ kit ships in the installer | M5 | P1 |
| S16 | Guitar engine v2 (the clean sound's "snarl", amped gap, sampled pick excitation) | ◐ ADR 0005 | M5 | P1 |
| S17 | Mono/stereo and microphone positions of a sound bank; sound preview while playing | ✘ | later | P3 |

#### Editing tools (E)

| ID | Gap | Taktloft now | Milestone | Prio |
|---|---|---|---|---|
| E1 | Transposition: semitones, chromatic interval, diatonic; selection or all tracks; with chords and key | ✘ (tuning change only) | M4.5 | P1 |
| E2 | Scale tool (over 1,000 scales, play, "find scales in selection") and scale diagrams | ✘ | M4.5 | P2 |
| E3 | Assistants: Bar Arranger, Check Bar Duration, Automatic Finger Positioning, Move/Copy/Swap Voices, Let Ring and Palm Mute over a range | ◐ overfull bars are marked | M4.5 | P2 |
| E4 | Instrument views: fretboard (also left-handed), keyboard, drum staff and MIDI views, enter by mouse | ◐ drum grid only | M4.5 | P2 |
| E5 | MIDI input and beat-by-beat MIDI capture (keyboard, MIDI guitar) | ✘ | M4.5 | P2 |
| E6 | Command palette (Ctrl+E) | ◐ the search (Ctrl+K) runs commands, 2026-11-26 | M4.5 | P2 |
| E7 | Audio note settings: offset, duration, velocity per note | ◐ per-hit velocity (drums) | M4.5 | P3 |
| E8 | Mouse selection like GP: drag the edges of a selection, triple-click a track | ◐ | M4.5 | P3 |
| E9 | File protection (finalize, password for opening or editing) | ✘ | later | P3 |
| E10 | Tuning presets and alternate-tuning dialog | ◐ per-string buttons | M4.5 | P3 |

#### Views, layout and print (V)

| ID | Gap | Taktloft now | Milestone | Prio |
|---|---|---|---|---|
| V1 | Paper pages: size, margins, page breaks, header and footer | ✘ page view is one continuous scroll | M4 | P1 |
| V2 | Page modes (vertical, horizontal, grid, scroll) and screen modes | ◐ one horizontal line and one continuous page view | M4 | P2 |
| V3 | Stylesheet: page and score format, systems and staves, header and footer, texts and fonts, about 40 notation switches; saved as default | ✘ | M4 | P1 (page, header and footer, the most used switches); rest P2 |
| V4 | Design mode and breaks: bars per system, system and page breaks, bar widths, beat positions | ✘ | M4 | P1 (breaks, bars per line), P2 (dragging) |
| V5 | Parts: print or export one track or a selection | ✘ | M4 | P1 |
| V6 | Chord diagram size, position and style | ✘ | M4 | P2 |
| V7 | Focus and unfocus a track; full-screen key | ◐ (own Focus layout) | later | P3 |

#### Import, export, print (F)

| ID | Gap | Taktloft now | Milestone | Prio |
|---|---|---|---|---|
| F1 | Print | ✘ | M4 | P1 |
| F2 | PDF export | ✘ | M4 | P1 |
| F3 | PNG and SVG export (resolution, selection, transparent background) | ✘ | M4 | P2 |
| F4 | MIDI export and import (round-trip tested, §5.5) | ✘ | M4 | P1 |
| F5 | MusicXML import and export | ✘ | M4 | P1 |
| F6 | ASCII tab import and export | ◐ ASCII tab on the clipboard | M4 | P2 |
| F7 | Audio export: WAV, FLAC, MP3, OGG, selection, per-track files, with or without metronome and count-in | ✘ (offline render exists for tests) | M4 | P1 |
| F8 | GP3 and GP4 import (GP8 opens them) | ✘ ("later") | M4 | P1 |
| F9 | PowerTab and TablEdit import | ✘ | M4 | P2 |
| F10 | MuseScore import | ✘ | M4 | P2 |
| F11 | Write GP7/8 files (so a band member with Guitar Pro can open our songs) | ✘ | M4 | P2, opt-in (§13) |
| F12 | Batch converter | ✘ | M4 | P3 |
| F13 | GP6 `.gpx` drum parts (the importer leaves them empty) | ✘ | M4 | P1 |
| F14 | Everything else GP files hold that the importer skips (`gpstat` "not imported": sound changes, fermatas, hairpins, text, wah, fingering and so on) | ◐ | with N, S | P1 |

#### Playback and practice (P)

| ID | Gap | Taktloft now | Milestone | Prio |
|---|---|---|---|---|
| P1 | Speed trainer: start and end percent, repetitions, increment | ✘ | M4.5 | P1 |
| P2 | Speed from 10 to 300 %, fixed BPM mode, + and - keys during playback | ◐ 25 to 150 % presets | M4.5 | P2 |
| P3 | Fixed tempo that overrides tempo automation; decimal tempos and tempos below 30 bpm | ? tempo range unverified | M4.5 | P3 |
| P4 | Visual metronome and countdown; count-in options (several bars, silent) | ◐ one-bar audible count-in | M4.5 | P2 |
| P5 | Audio latency calibration between sound engines | ✘ (see S13) | M5 | P2 |

#### Audio (A)

| ID | Gap | Taktloft now | Milestone | Prio |
|---|---|---|---|---|
| A1 | Audio track, GP8 level: one file (MP3, M4A, WAV, FLAC, AIFF, OGG), manual sync points between entry and exit brackets, sync points to and from tempo automation, embedded in the song file, extract | ✘ | M6a | P1 |
| A2 | Many audio tracks and automatic tempo detection (beyond GP, §5.4) | ✘ | M6b | P2 |
| A3 | Polyphonic tuner (reads the instrument's strings from the track's tuning) | ✘ (needs audio input) | M4.5 | P2 |
| A4 | Line-in: play a real guitar through a track's sound, with gain, gate, limiter | ✘ (shares the audio input of Phase 3) | Phase 3 | P3 |

#### Other (O)

| ID | Gap | Decision |
|---|---|---|
| O1 | Preferences: audio/MIDI devices and calibration, notation error checks, user info | with the features they configure (P2) |
| O2 | Pinned recent files, welcome page | M4.5, P3 |
| O3 | Fretlight guitar support | **No** (hardware niche) |
| O4 | mySongBook (GP's paid song shop) | **No** (the opposite of our business model, §4.1) |
| O5 | GP's proprietary RSE sound banks | **No**: replaced by §12.7 |
| O6 | Activation and licence management | **No** (open source, §4.2) |


---

## 18. Platforms, CI, testing and documentation

- **Windows (first):** regular manual test sessions on the Windows test machine (audio drivers
  WASAPI/ASIO, plugins, WebView2, keyboard layouts). Code signing before the first public
  release, to avoid SmartScreen warnings.
- **Linux (second):** the development machine, so it gets daily use for free. Native Linux is a
  real differentiator (GP has none, §5.5). Watch WebKitGTK performance. Building needs the
  ALSA development package (`libasound2-dev`), because cpal always links ALSA (ADR 0002).
  PipeWire's default quantum decides the smallest glitch-free buffer. The desktop app needs
  WebKitGTK 4.1 and GTK 3 development packages and Node for the UI (ADR 0004). WebKitGTK met
  the keystroke budget on the VM even drawing in software; its webview takes about 0.8 s to
  start.
- **macOS (later):** no Mac available, so no macOS testing for now. The code stays portable
  (platform code only in the audio-device, plugin and shell crates; Tauri, cpal, VST3 and CLAP
  all support macOS), and an occasional manually triggered CI build checks that it still
  compiles. Before a macOS release: a Mac (used Mac mini), testers, and an Apple Developer
  account for signing and notarization.
- **CI with a private repository:** GitHub's Free plan includes $12 of runner time a month for
  private repositories: 2,000 Linux minutes at $0.006, Windows and macOS minutes cost more
  ([`knowledge/github-actions.md`](../knowledge/github-actions.md)). The first 8 days used
  about $9.40 of it, half on Windows, so (decided 2026-11-16):
  - Linux: build, tests, clippy and licence check once per commit: on pull requests, plus
    pushes to `main`. A new commit on a pull request cancels the older run.
  - Windows: only when started by hand (before a Windows test session, or for a change that
    touches Windows code). No nightly run.
  - **Optional self-hosted runner on the Windows test machine:** free, and it gives stable
    benchmark numbers (shared cloud runners vary from run to run). Only while the repository is
    private: on a public repository, anyone's pull request could run code on that machine.
  - macOS: manual trigger only.

### 18.1 Documentation (decided 2026-11-09)

Taktloft is for people who have never seen it: band members, many of them Guitar Pro users,
some not technical at all. An extensive, current handbook is part of the product, not an
extra. Sources for the tooling facts:
[`knowledge/documentation-tooling.md`](../knowledge/documentation-tooling.md).

**Rule: a user-facing change is not done until the handbook describes it**, in the same
commit or pull request. This applies to Claude in every session (`CLAUDE.md`).

**What the handbook contains** (sorted by what the reader wants to do):
- **Getting started:** install, open a song, play it, first edit. Short, with screenshots.
- **Coming from Guitar Pro:** where GP's features and shortcuts are in Taktloft, importing
  `.gp` files, what is different. ("Guitar Pro" used only descriptively, never in our name or
  logo: [`knowledge/trademark-gp-abbreviation.md`](../knowledge/trademark-gp-abbreviation.md).)
- **How-to guides:** one task per page (enter a drum part, add a plugin, share a song with the
  band, restore a version).
- **Reference:** every command, shortcut, setting, technique and file format. **Generated from
  the code** wherever possible, so it cannot go stale.
- **Self-hosting:** running the server (Docker, backups, upgrades) for admins (§14.3).
- **Developer docs:** architecture (this plan, ADRs), building, contributing, DCO (§4.2);
  `rustdoc` for the crates.
- **What's new:** user-facing release notes per version.

**Tooling:** **Starlight** (Astro, MIT) in `handbook/`: Markdown pages, built-in search, i18n
built in, the same npm toolchain as the UI. mdBook (MPL-2.0)
was the alternative; it is simpler, but translations need an extra tool and it suits developer
books more than end-user manuals. Licence of the content: CC-BY-4.0 (§4.2).

**Languages (decided 2026-11-09):** English is the main language; everything is written in
English first. The project is **translation-ready from the start**, and **version 1.0 ships
in English and German**, for both the app and the handbook.
- **App:** from the first UI code in M1, no user-visible text is hard-coded; every string goes
  through a message catalog with English as the source: **Paraglide JS** (decided 2026-11-16;
  `ui/messages/<locale>.json`, compiled into one typed function per message). Rust code shows no
  text itself: it reports what happened (error kinds with values), and the UI words it.
  Numbers, dates and units follow the user's locale. Layouts leave room for longer German
  words. The language can be switched in the settings.
- **Handbook:** Starlight's i18n, English as the default; a German page shows "not translated
  yet" with the English text until it exists.
- **Before 1.0, German may lag behind** so that it doesn't slow development. From 1.0 on,
  every release must be complete in both languages.

**Hosting:** while the repository is private, CI builds the handbook and keeps it as a
downloadable artifact; nothing is published (on GitHub's free plan, Pages needs a public
repository, and a Pages site is always public). Once the repository goes public: GitHub Pages,
deployed by a GitHub Actions workflow, under a custom domain such as `docs.taktloft.<tld>`.
GitHub forbids Pages as hosting for a commercial service, so the pricing and sign-up pages of
the hosted service live on the service's own site, not on Pages.

**CI checks** (in the Linux job, on every push):
1. **The handbook builds**, and **lychee** finds no broken links (internal on every push,
   external weekly in a separate workflow, so flaky sites don't block work; weekly saves CI minutes).
2. **Generated reference is current:** a `tools/docgen` command writes the reference pages
   (commands and shortcuts from the engine's command registry, settings, keyboard layouts,
   supported file formats, CLI `--help`). CI runs it and fails if the result differs from what
   is committed.
3. **Coverage:** every user-facing command in the registry carries a `docs` link to a handbook
   page and anchor; CI fails if one is missing or points nowhere. This is the mechanical part
   of "every feature is documented".
4. **Docs trailer:** a change that touches user-facing code (`crates/engine`, `ui/`, `apps/`,
   `server/` API) but not `handbook/` must say why in a commit trailer, e.g.
   `Docs: none needed (internal refactor)`. CI fails otherwise. This catches the cases checks
   2 and 3 can't (behaviour changes inside an existing command).
5. **Examples work:** the example songs used in tutorials live in `handbook/` and are opened
   by the test suite, so a tutorial can't refer to a file the app can no longer read.
6. **Translations:** every string in the English message catalog exists in the German one,
   and every handbook page has a German version. During development a gap is only reported
   (`docgen check` lists both); for a release build (from 1.0) it fails the build.
7. **Later (from M1):** screenshots are produced automatically from the app with Playwright on
   a fixed demo song, so they update with the UI; and a prose linter (Vale, MIT) for consistent
   wording.

What CI cannot check is whether the text is *good* and still *true* in detail. That stays a
review task: every pull request that changes behaviour is read against its handbook page.

**Set up (2026-11-16):** `handbook/` (Starlight 0.43, Astro 7) with English and German pages
for everything the app does so far. Check 1: `starlight-links-validator` fails the build on a
broken internal link or anchor; lychee checks external links weekly (`links.yml`). Check 2:
`tools/docgen` generates the file format reference from `io_gp::FORMATS`; commands and
shortcuts follow once M1 has a command registry (until then the shortcut page is written by
hand). Check 4: `docgen trailers`. Check 5: a test opens every `.gp` in `handbook/examples/`
(none yet). Check 6: `docgen check` lists English pages without a German one; the UI
catalog's completeness is enforced by its TypeScript type. A German page may link only to
German pages that exist: the link validator doesn't accept Starlight's fallback pages.

**When:** spikes (Phase 0) produce ADRs and READMEs, not handbook pages. The handbook skeleton
and checks 1–6 are set up as the first task of M1, before the first user-facing feature.

---

## 19. Proposed repository layout

```
taktloft/
├─ crates/
│  ├─ model/          domain types, IDs, meter regions
│  ├─ document/       CRDT store (Loro), ops, undo, sync, read model
│  ├─ timing/         rationals, tempo map, repeat unrolling
│  ├─ layout/         engraving, display lists, glyph atlas (fonts/)
│  ├─ playback/       score → performance events
│  ├─ audio/          engine, graph, transport, devices
│  ├─ plugins/        VST3 / CLAP hosting
│  ├─ synth/          guitar engine, SF2/SFZ, NAM, IR
│  ├─ io-gp/  io-musicxml/  io-midi/  io-mscz/  io-native/
│  ├─ sync/           (Phase 2)
│  └─ engine/         document + layout behind the binary command protocol (native; WASM later)
├─ tools/gpstat/      S0 command-line tool
├─ tools/audiocheck/  S3 command-line tool: devices, SoundFonts, plugins, load
├─ tools/docbench/    S1 command-line tool: times the document store on real songs
├─ tools/layoutbench/ S2 command-line tool: times layout and the engine's share of a keystroke
├─ tools/devserver/   S2: serves the UI and the engine over HTTP for browser tests
├─ ui/                shared TypeScript UI + score renderer (WebGL2); scripts/ for Playwright
├─ apps/desktop/      Tauri shell
├─ apps/web/          web companion (Phase 2a)
├─ server/            (Phase 2a)
├─ bench/             benchmarks; bench/corpus/ is git-ignored
├─ tools/docgen/      generates the handbook's reference pages from the code (§18.1)
├─ handbook/          user handbook (Starlight): guides, reference, self-hosting, dev docs
├─ knowledge/         research vault: sourced, dated facts (decisions stay in PLAN.md)
└─ docs/              internal: PLAN.md, adr/
```

`crates/document` was planned as part of `crates/model`; it is separate so that importers,
layout and playback don't depend on the CRDT library (ADR 0003).

`crates/timing` was planned as `crates/time`; renamed in S0 because a package named `time`
would clash with the crates.io crate of that name, which Tauri and others depend on.

Crate names are generic on purpose: the product name lives in one constant, the bundle ID and
the file extension, so the code doesn't care what the product is called.

---

## 20. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Scope: a GP8-level feature list is many person-years, and this is one developer | Never ships | Player first; strict milestones; since 2026-11-25 the paid release waits for the parity gate (§17.1), so the P1/P2/P3 split of the gap list is the scope control: P1 only before 2a, P2 may slip past it |
| Parity first delays the first income (2026-11-25) | Months of work before anyone pays; motivation and cash | Every milestone ships a usable desktop app (a free release is possible after M4); the gate is four checks, not "everything"; the owner can move any item between P1 and P2 (§21 question 9) |
| Sample libraries: licences, size, sound (M5) | A pack can't be shipped or sounds poor | Only CC0, MIT, CC-BY, public domain (§12.7); MuseScore General stays as the fallback; packs are downloads, each pinned and credited; listening test with the owner before each family is committed |
| Code written faster than it can be reviewed | Hidden bugs, design drift | Tests, benchmarks and clippy as CI gates; an architecture decision record per spike; plain code style (§8) |
| Guitar sound not convincing | Core promise fails | Spike S4 built the model; five blind tests closed the gap to GP8 to −1 to −13 points, and the owner accepted it (2026-11-16, ADR 0005); tuning continues in M5; fallback: sampled DI through our SFZ player and the same NAM chain; VSTi path; own NAM captures |
| NAM amp models are expensive (~20 % of a 128-frame block each with `nam-rs`) | Few amped guitar tracks play live | NAM's C++ core, built in since S4: 3–5× cheaper, same output (ADR 0005); parallel track processing (§12.1); freeze; lighter models |
| VST3 hosting from Rust immature | Plugin promise fails | Spike S3: our host on the `vst3` bindings runs Surge XT (JUCE), Dragonfly (DPF) and Airwindows with editors on Linux (ADR 0002); Windows and set B still to test. Fallback: C++ shim around the official SDK |
| Licence mistake (incompatible dependency, copied code without notice) | Code must be removed or rewritten | `cargo-deny`, npm licence check, `reuse lint` in CI; origin notes on copied code (§4.2) |
| Someone hosts a rival Taktloft service | Less income | AGPL server (changes must be published); trademark (forks must rename); being the original, maintained service (§4.2) |
| macOS deferred | Code drifts into Windows/Linux-only habits | Platform code isolated in three crates; occasional macOS CI build |
| WebKitGTK performance (Linux) | Poor Linux UX | Measured in S2: keystroke 5–6 ms p99 even drawing in software; IPC ≈ 2 ms per edit, webview start ≈ 0.8 s, ~190 MB private memory in its web process (ADR 0004). Electron stays the fallback |
| Webview overhead (all platforms) | Cold start and memory budgets missed for reasons outside our code | WebView2 measured (2026-11-13): 105–155 MB and 0.6–0.7 s cold start, within budget on Windows; WebKitGTK on the Linux VM is the one over. Add a cold-start budget; keep our share small (S2: drop item data in the UI once it is on the GPU) |
| CRDT overhead at open/import | Open-time promise | Retired by S1: with one value per beat the store takes 27 ms of the 500 ms import budget and 17 ms of the 300 ms open budget on the benchmark song (ADR 0003). Performance CI keeps watching it |
| Dependence on Loro (about 140 crates, four unmaintained; its undo manager too slow for us) | A bug or a stall upstream hits the core of the app | Only its core is used (maps, movable lists, snapshots, sync), behind `crates/document`; undo is ours; the convergence test runs on every change; Automerge remains the fallback (ADR 0003) |
| Polymeter support | More layout work, lossy export | Regions only on master bar lines and inside one section; time-aligned spacing from S2; editing UI not before M3 |
| Engraving below MuseScore/Dorico | Looks amateur | Tab-first focus; SMuFL; skylines; golden tests |
| GP format changes | Imports break | Corpus tests; alphaTab reference; MusicXML path |
| Plugin crashes | Data loss | Continuous CRDT autosave; session restore; out-of-process hosting later |
| Running a paid service alone | Outages, admin load | Managed Postgres/storage; boring tech; merchant-of-record payments |
| Name conflict found late | Forced rename | Taktloft chosen; manual TMview search before registering domains; trademark before release; runners-up kept (§4.5) |
| Speed matters less to casual tab users than to bands (§5.5) | Weak pitch for the mass market | Lead with "for bands"; speed is the reason to switch, sharing is the reason to stay |

---

## 21. Open questions [DECIDE]

1. **Name follow-up:** Taktloft is decided (§4.5). Still open: the manual TMview search (EU,
   Germany, UK), registering the domains and a GitHub organization. (The file extension is decided: `.tlft`,
   owner 2026-11-20; one constant, `io_native::EXTENSION`.)
2. **Plugin set B:** the drummer's list of plugins the band uses (§12.6). Also ask whether the
   band could re-amp their own amps for NAM captures.
3. **Free tier limits and prices** (§4.1, §4.3): the cloud quota of the free tier and the final
   prices, before the first paid release (2a).
4. **Optional:** the 5-minute GP8 check (§6, finding 6). Also optional: does GP8 open the
   monster file (`bench/corpus/monster.gp`), and how long does it take? That would give a GP8
   baseline for the monster column of §16 (ADR 0001).
5. **When does the repository go public?** The owner keeps it private until the legal questions
   around name and copyright are clarified (2026-11-09). Exactly which questions still has to be
   written down; likely candidates: the trademark search and registration for Taktloft
   (question 1), licence files and SPDX headers in place (§4.2), and a check that no code or
   content of unclear origin is in the history (including `bench/corpus/`, which must never be
   published).

6. **More test files** for the corpus: songs from other Guitar Pro versions (7.0–8.1), one with
   a piano or other two-staff part, one with repeats, endings or D.S./Coda. The benchmark file
   has none of these, so those import paths are only tested on a hand-made fixture (ADR 0001).

7. **Does the drummer's plugin list (set B) have plugins that weren't on the test machine?**
   The session loaded all 38 plugins installed there (ADR 0002); the list itself is still to
   get.

8. ~~**Surge XT in the installer?**~~ Answered (owner, 2026-11-20): no. Surge XT doesn't
   sound good enough for bass, and the default bass stays Taktloft's own simulated bass
   (guitar engine). Users can still install any instrument plugin themselves (handbook
   how-to). The file extension is decided too: `.tlft` (question 1).

9. **Parity phase, to confirm (issue #97, 2026-11-25).** The owner asked for M4 and M5 before
   2a and for "full Guitar Pro capability". Claude's reading, which the owner may cut or widen:
   (a) a new milestone **M4.5** for the notation and tools that are neither interop nor sound;
   (b) **M6a**, GP8's single audio track with sync points, also before 2a (GP8 has one; the
   plan listed audio tracks as GP parity, §5.4), with many tracks and tempo detection staying
   after 2a as M6b; (c) the priorities P1/P2/P3 and the "No" list of §17.1 (Fretlight,
   mySongBook, RSE banks, activation); (d) the four-point parity gate; (e) whether a **free
   release** after M4 (before M5) is wanted.
10. **Where do sound packs live?** M5 needs a download host for several hundred MB to some GB of
    packs (§12.7), as for the Rock Kit's release asset (§12.6): GitHub release assets while the
    repository is private, or the website later.
11. **Listening session for piano, strings and brass** (first step of M5): which free sets are
    good enough, and for which families a simulation is wanted instead (§12.7).

Resolved 2026-11-20: UI redesign direction: mockup A, **Studio**, built, plus a **Focus**
layout (mockup B's idea) for practising and basic editing; colours from one user-picked accent
([`docs/design/ui-redesign/`](design/ui-redesign/README.md),
[ui-design-and-colour](../knowledge/ui-design-and-colour.md)).
Resolved 2026-11-16: the session token may now change workflow files; the handbook's CI steps
are in (§18.1).
Resolved 2026-11-16: S4 is done by the owner's decision; the model is the default sound,
tuning continues in M5 (ADR 0005, §17). M1 imports GP5 and newer; GP3–4 later.
Resolved 2026-11-13: S4 after two no-go results (first test −42 with two bugs; retest after
fixing them −19 amped, −20 DI): the owner keeps iterating on the physical model and judges it
by another blind test, rather than switching to the sampled DI now (ADR 0005).
Resolved 2026-11-13: the Windows test session (all spikes' Windows checks; results in ADRs
0001–0005, §17).
Resolved 2026-11-11: a C++ build for NAM's core (ADR 0005, §12.6).
Resolved 2026-11-09: business model (open source + paid hosting) and licences (§4.1, §4.2);
languages (English first, translation-ready, English and German from 1.0, §18.1).
Resolved in v0.3: Windows test machine (yes), GP8 baseline (3.5 s open, ~1 s per edit),
public repository (no, stays private), macOS priority (last), polymeter (supported via meter
regions, §9).
