# GP Studio — Product & Architecture Plan

Status: **v0.3 draft**, 2026-11-08. Nothing is implemented yet.
v0.2 recorded the owner's first decisions (§1) and the benchmark file analysis (§6).
v0.3 adds the owner's second round of answers, the measured GP8 baseline (§6), research into
common Guitar Pro complaints (§5.5), a name shortlist (§4.5), the plugin/sound candidates (§12.6)
and the polymeter design (§9).
Items marked **[DECIDE]** are still open (collected in §21).
"GP Studio" is a working title; the name is being decided now (§4.5).

---

## 0. TL;DR

- **Product:** *Guitar Pro for bands.* A tab-first notation editor that is the fastest in its
  class at **opening files and responding to input**. It hosts **real plugins (VST3 + CLAP)**,
  lets a band share songs with comments and versions, and lets each member replace their
  synthesized part with a demo recording.
- **The gap is measured:** on the benchmark song GP8 needs **3.5 s to open** and **~1 s per
  note edit**. Targets: **< 0.5 s** to import and show the same file, **< 8 ms** per keystroke.
- **Business model: undecided.** All licence options are kept open until the first public beta
  by using only permissively licensed dependencies and content (§4).
- **Stack:** one **Rust engine** with a **TypeScript UI** in a **Tauri** desktop app.
  **Windows first, Linux second, macOS later** (no Mac available). The repository stays private.
- **From day one:** the document is stored in a CRDT (collaboration-ready). The audio clock
  drives the transport, while notes are stored in musical time.
- **Order:** Phase 0 spikes (doubling as a Rust learning path) → M1 Player → M2 Editor →
  M3 Notation depth → **2a Cloud songs (first paid release)** → M4 Interop → M5 Sound v2 →
  M6 Audio tracks → 2b Live co-editing → Phase 3 Recording & mixing.

---

## 1. Decisions

| Date | Topic | Decision | What it means for the plan |
|---|---|---|---|
| 11-08 | Team | Solo with Claude; learning Rust | Rust engine in deliberately simple Rust; UI in TypeScript; spikes ordered from easy to hard Rust (§8, §17) |
| 11-08 | Performance focus | GP8 is slow to **open** and has **input lag**; scrolling and playback start are fine | Open time and keystroke latency are the headline budgets (§16) |
| 11-08 | Users | Bands | Drums, bass, an arranger (section editing across all tracks), extended-range instruments and per-member tracks are first-class (§2) |
| 11-08 | Hosting | Hosted service + self-hosting possible | Server ships as one binary: SQLite + local disk, or Postgres + object storage (§14) |
| 11-08 (v0.3) | Business model & licence | **Undecided** (replaces "open source" from v0.2) | Keep every option open: permissive dependencies only, no ported GPL code, all copyright with the owner (§4) |
| 11-08 (v0.3) | Platforms | **Windows → Linux → macOS**; macOS deprioritized | Windows test machine available for regular sessions; Linux is the dev machine; macOS kept compilable, not tested (§18) |
| 11-08 (v0.3) | Repository | **Private** for now | CI runs on private-repo minutes; Windows test machine can act as a CI runner (§18) |
| 11-08 (v0.3) | Plugins | Prefer **free plugins that may be shipped** with the app | Built-in sound core uses only redistributable code and content; the drummer's plugin list becomes a second test set (§12.6) |
| 11-08 (v0.3) | Name | Decide **now**, not before release | Shortlist and checks in §4.5 |
| 11-08 (v0.3) | Polymeter | **Support it**, although the band doesn't need it now | A track can run in its own meter for a range of bars ("meter regions"); layout aligns tracks by time, not by bar (§9, §11) |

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
**Keep from MuseScore (as ideas, not code, §4.2):** engraving approach (skyline collision
avoidance, spring-based spacing), command-based undo, MusicXML depth, palettes, accessibility.

---

## 3. Challenges to the original idea, and how the plan resolves them

### 3.1 "Phase 1 = rebuild Guitar Pro 8"
GP8 is the result of roughly two decades of work by a dedicated company. As a single
milestone it never ships, least of all for a solo developer.
**Resolution:** ship a **read-only Player** first (import GP files, render fast, play great
with plugins). It is already useful, validates the two hardest promises (speed and sound), and
grows into the editor in milestones (§17).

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
Ideas and behaviour can be taken from anywhere; code is different. MuseScore is GPL-3.0:
copying its code would make our app GPL for good, which would decide the business model by
accident. **Resolution:** until the model is decided (§4), study MuseScore's approach but write
our own code. alphaTab (MPL-2.0) is usable under any model, because MPL only applies to the
files it covers.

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

### 3.14 Learning Rust on the hardest kind of Rust
Real-time audio and plugin hosting are among the hardest Rust there is (threads, lock-free
code, `unsafe` foreign-function calls). **Resolution:** the work is ordered so the hard parts
come last (§17), the code style is deliberately simple (§8), and the UI is TypeScript.

### 3.15 "Test only with free plugins we can ship"
Right for what we **ship**, wrong as the only **test**. The plugins that break hosts are the
commercial ones bands actually own: copy protection, heavy editor windows, drum instruments with
many separate outputs (kick, snare, toms to their own mixer channels). Users will judge us by
whether *their* drum plugin works. **Resolution:** two test sets, shippable and "what the band
owns" (§12.6).

---

## 4. Business model, licence and name

### 4.1 Business model: undecided [DECIDE before the first public beta]

The architecture (CRDT, sync server, desktop engine) is the same for every option, so nothing
before M1 depends on this choice, as long as §4.2 holds.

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

### 4.2 Keeping the choice open (applies from the first commit)
- **Copyright:** all code is written by the owner (with Claude). No outside contributions until
  the model is decided; the repository is private anyway.
- **Dependencies:** permissive licences only: MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0,
  Unicode. No GPL, LGPL or AGPL. Enforced in CI with `cargo-deny` (Rust) and a licence check
  for npm packages.
- **No copied GPL code** (MuseScore, TuxGuitar). Reading it to understand an approach is fine.
- **Bundled content** (sounds, drum kits, amp models, IRs): MIT, BSD, CC0 or CC-BY only (§12.6).
- **SDKs:** VST3 (MIT since 3.8) and CLAP (MIT) work with every option. The ASIO SDK is
  available under GPLv3 or Steinberg's own licence, so it works with every option too.

If the decision is open source, everything above remains compatible. If it is closed source,
nothing has to be removed.

### 4.3 If open source: the v0.2 proposal
App and engine **GPL-3.0-or-later**, sync server **AGPL-3.0**, name and logo as a trademark
(the only thing that stops a fork from presenting itself as the official service). Billing code
in a private module of the hosted deployment. Outside contributions to the server need a
**contributor licence agreement** to keep that freedom. Free tier: the complete desktop app plus
read-only share links; paid: shared editing, comments, cloud versions, audio storage; priced
**per band**.

### 4.4 Running a paid service from the EU
Privacy policy and data-processing agreements (GDPR), EU data location, imprint/legal notice,
and EU VAT on digital services. A merchant-of-record payment provider (e.g. Paddle) handles VAT
and invoicing. Distribution: direct downloads with auto-update; app stores are not needed. If
licences are sold (options B/D): self-service device management (GP has a 5-computer limit and
no page to manage activations, §5.5).

### 4.5 Name [DECIDE now]

A rename gets expensive once the name is in public places: domain, file extension, settings
folder, installer and bundle ID, trademark, search results, users' memory. In the code it's
cheap: crate names are generic (§19) and the product name lives in one constant.

**Criteria:** no "GP", "Guitar" or "Pro" (Arobas trademarks; "GP" alone is also out because
guitarists read it as Guitar Pro, see
[`knowledge/trademark-gp-abbreviation.md`](../knowledge/trademark-gp-abbreviation.md); the
codename must go before any release); says band or music; easy to say and spell in English
**and** German; domains available; no music product with the same name found; not guitar-only
(drummers, bassists and keyboardists use it too).

**Shortlist** (checked 2026-11-08: domains via registry lookups, web search for existing
products and bands. **Not** a trademark search, see below):

| Name | Idea | .com | .app | .io | .de | Notes |
|---|---|---|---|---|---|---|
| **Tightband** | A "tight" band plays precisely together; also our no-lag promise | free | free | free | free | Works in both languages ("die Band ist tight"); drummer vocabulary; no product found |
| **Riffloft** | The loft where the band rehearses | free | free | free | free | "Riff" leans rock/guitar; crowded prefix (Riffusion, Riffstation, Riffle) |
| **Riffraum** | Riff + Raum (room); a nod to "riff-raff" | free | free | free | free | Fun in German; English speakers may misspell it after hearing it |
| **Riffhive** | Many members working on one song | free | free | free | free | "Hive" is common in tech names |
| **Riffwerk** | Riff + Werk (works, factory) | taken | free | free | free | No .com |
| **Stavecraft** | Crafting notation | free | free | free | free | Notation-focused, not band-focused; "craft" is overused |

Rejected because the .com/.app are taken or the name is in use: Backline, Woodshed, Lockstep,
Bandroom, Riffle, Unisono, Tutti, Barline, Stagehand, Ostinato, Tabforge, Bandstack, and others.

**Recommendation: Tightband.** It says both promises at once (a band, and tight timing with no
lag), works in English and German, isn't tied to one instrument, and every domain checked is
free. Risk: "tight band" describes live music, so a trademark in class 41 (entertainment) may
be refused or collide with bands of that name; register it for software (classes 9 and 42),
where it is suggestive rather than descriptive. Possible file extension: `.tband`.

**To lock a name in (in this order):**
1. Say it to the bandmates once; can they spell it without seeing it?
2. Free trademark search on **TMview** (tmdn.org) in classes 9, 41 and 42, for the EU, Germany,
   the UK and the US. A conflict in class 9 rules a name out.
3. Register the domains (.com, .app, .de: a few tens of euros a year) and a GitHub organization.
4. Before the first public release: file the trademark. EUIPO (whole EU) costs €850 for one
   class online, +€50 for a second class; Germany only (DPMA) is cheaper.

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

### 5.4 Audio
- **Multiple audio tracks**, sample-accurate alignment, per-track volume/pan/plugins.
- **Alignment tools:** offset; **sync points** that bend the tempo map to a recording that wasn't
  played to a click; later, automatic tempo detection that proposes sync points.
- Misalignment usually comes from unhandled latency, rounding in tempo conversion, or a recording
  that doesn't follow the click. The design covers all three: sample-accurate transport and
  latency compensation (§10, §12), exact tempo-map math (§10), sync points.
- **Import and playback** move into Phase 1 (M6, GP8 parity); **recording** stays in Phase 3.

### 5.5 What other Guitar Pro users complain about (research, 2026-11-08)

**Method:** about 120 Trustpilot reviews (mostly 2024–2026), Thomann and Guitar Gear Finder
reviews, Arobas support pages and Arobas's own replies to reviews. Reddit and the KVR forum
block automated reading, and Capterra refused access, so this is review-based. Counts are
approximate and show tendency, not statistics. Most reviews are positive (4–5 stars); the list
below is what the critical ones say.

| # | Complaint | Evidence | Our answer | When |
|---|---|---|---|---|
| 1 | Built-in sounds weak or limited; no third-party plugins | Most frequent theme (~9 reviews): "the majority of the midi voices are pretty terrible"; Thomann: "RSE sounds even worse than standard MIDI"; no sound improvement over GP7 | VST3/CLAP hosting, NAM, guitar engine (§12) | S3, M1, M5 |
| 2 | Mouse editing and selection are fiddly | ~9 reviews: "Selecting a specific group of bars is like picking a lock with your mouse cursor"; Arobas: dragging a note with the mouse is not possible; sticky mixer faders | Mouse as a full input method next to the keyboard: click to add, drag notes across strings, frets and pitches, rubber-band and shift-click selection, "select bars 17–32"; faders with fine drag and typed values | M2 |
| 3 | UI: GP7/8 redesign disliked, no dark mode, poor 4K scaling | ~7 + ~4 reviews; Arobas: dark mode is planned, 4K scaling is limited by their UI framework (Qt) | Dark mode and HiDPI from the first UI; adjustable UI and score text size | S2, M1 |
| 4 | Only one audio track; manual sync is hard | ~6 reviews: "getting the tempo just right is often difficult"; "Only one audio file can be added per Guitar Pro file" | §5.4: many audio tracks, sync points, later automatic tempo detection | M6 |
| 5 | Layout control is unintuitive (line breaks, bar markings, page defaults, chord diagram size) | ~5 reviews | Explicit system and page breaks, "N bars per line", saved default page setup, movable/resizable chord diagrams | M4 |
| 6 | Crashes; no session restore | Crash reports on Windows 11; request to reopen all open files after a crash | Continuous CRDT autosave; **session restore** (all files and views come back after a crash or restart); plugin crash isolation later | M2 |
| 7 | Keyboard shortcuts break on non-English keyboard layouts | Trustpilot; Arobas says it is investigating | Shortcuts bound to physical keys with labels shown for the active layout; tested on German QWERTZ and French AZERTY | S2 |
| 8 | No different meters per track at the same time (polymeter) | Arobas: "the time signature applies to the entire score" | Meter regions: a track can run in its own meter for a range of bars (§9) | model S1, editing M3 |
| 9 | File interop: no MuseScore import; MIDI export and external-synth playback buggy for years | Trustpilot; Thomann: MIDI issues "reported by email over 4+ years" | MSCZ import, MIDI in/out with round-trip tests | M4 |
| 10 | Drum entry is awkward for non-guitarists | Capterra review (via search summary): Sibelius felt more intuitive for drums | **Drum grid** (step-sequencer view) as an input next to notation; per-hit velocity | M2/M3 |
| 11 | No free viewer; mobile costs extra; no iPhone | "unless the student buys the full software, I can't even share it with them" | Free share links and web viewer that works on phones (§14.1) | 2a |
| 12 | Only shuffle, no adjustable swing | Blog comment | Swing amount and groove templates per section | M3 |
| 13 | No Linux version | Arobas: not supported, no plans; Wine runs it unreliably | Native Linux build (it's the dev machine) | M1 |
| 14 | Subscriptions disliked | ~8 reviews about the mySongBook subscription; one-time price praised | Business principle §4.1 | — |
| 15 | Licences: 5-computer limit, no self-service; old versions stop working | Arobas support pages; reviews | Self-service device list if licences are sold (§4.4); never break old files: native format versioned and documented | — |

Notably rare in reviews: input lag and slow opening. Reviewers mostly work on small files; the
problem shows up with full band arrangements like the benchmark song. So speed is the reason
for bands to switch, but it won't be what casual tab users notice first. That favours the "for
bands" positioning over a general "faster Guitar Pro" pitch.

**Sources:** [Trustpilot](https://www.trustpilot.com/review/www.guitar-pro.com) (pages 1–4,
6, 8), [Thomann reviews](https://www.thomannmusic.com/arobas_music_guitar_pro_8_reviews.htm),
[Guitar Gear Finder review](https://guitargearfinder.com/reviews/guitar-pro-8-review/),
[Capterra](https://www.capterra.com/p/166265/Guitar-Pro/reviews) (via search summaries only),
[Arobas: Linux](https://support.guitar-pro.com/hc/en-us/articles/360000415029-GP8-Guitar-Pro-and-Linux-is-Guitar-Pro-compatible-with-Linux),
[Arobas: activations](https://support.guitar-pro.com/hc/en-us/articles/360000573165-GP8-How-can-I-manage-my-activation-count),
[Arobas blog: dark mode](https://www.guitar-pro.com/blog/p/48507-namm-show-2025-the-prototype-of-the-new-guitar-pro-mobile-app-unveiled).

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
| Structure | 39 sections, no repeats, 6 tempo changes |
| As displayed | 2,541 bars, 16,677 beats, **25,407 notes** |
| As stored | 904 unique beats, 406 unique notes |
| Notes per track | rhythm guitars ~7.0k each, drums 6.3k (4.9k beats), bass 3.3k, lead 1.2k, acoustic 458, synth 152 |
| **GP8 open time** | **~3.5 s** (GP8 already running, from its start page) |
| **GP8 input lag** | **~1 s per note change**; unchanged with "play sound during editing" switched off |

**Findings**
1. **Moderate size.** GP8's slowness here is not data volume (§3.12).
2. **GP deduplicates content.** Identical bars, beats and notes are stored once and referenced by
   ID (904 stored beats → 16,677 displayed). Our importer must expand them into separate objects
   with their own IDs; otherwise editing one bar would change every identical copy.
3. **GP8 stores its own view/layout data** (`ScoreViews/*.gpsv`, ~1.4 MB, binary). Not needed to
   import the music; ignored at first.
4. **Monster benchmark:** generated from this file by multiplying tracks ×4 and bars ×2 (28
   tracks, 726 bars, ≈ 200k notes).
5. **What the baseline says.** One second for a single note on a 25k-note song, with sound
   switched off, means GP8 most likely re-processes the whole score (layout and/or its playback
   model) on every edit. That is exactly the cost incremental layout (§11) removes. Targets
   against GP8: import and first page **~7× faster** (3.5 s → < 0.5 s), keystroke **> 100×
   faster** (~1 s → < 8 ms).
6. **Optional 5-minute check [DECIDE: optional]:** in a *copy* of the file, delete all tracks but
   one (or all bars after bar 40) and time a note edit again. If the lag shrinks roughly in
   proportion, GP8's cost per edit grows with song size, which confirms finding 5. Comparing page
   view with screen view also shows whether layout is the cause.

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
| UI | **TypeScript** + a light framework (Solid or Svelte) | Most productive for complex panels; shared with the web companion |
| Score canvas | Custom **WebGL2** renderer (WebGPU where available) | Instanced glyph quads from an MSDF atlas; sharp at any zoom and on HiDPI screens |
| Audio I/O | **cpal** | WASAPI by default; ASIO optional; CoreAudio; ALSA/JACK/PipeWire |
| Plugin hosting | **VST3** (MIT since v3.8) and **CLAP** (MIT, via `clack`) | AU (macOS) and LV2 (Linux) later |
| CRDT | **Loro** (MIT); Automerge as fallback | Movable lists/trees, version checkout, local-only undo |
| Music font | **Bravura** (SMuFL, SIL OFL) | Standard notation font |
| Default sounds | MuseScore General SF3 (MIT), own SFZ player, NAM core (MIT), own convolution for cab IRs | All redistributable under any business model (§12.6) |
| Server (Phase 2) | Rust (axum); SQLite or Postgres; local disk or S3-compatible storage; WebSocket sync | One binary for hosted and self-hosted |
| Licence policy | `cargo-deny` + npm licence check in CI | Keeps the business model open (§4.2) |

**Alternatives considered:** C++ with JUCE + Tracktion Engine (fastest route to DAW features,
but JUCE needs a commercial licence for closed source and it's not Rust); an all-native Rust GUI
(less mature widgets, second UI for the web); Electron instead of Tauri (fallback if WebKitGTK
on Linux disappoints).

**Rust conventions (chosen for a developer who is learning Rust)**
- Plain structs, enums and functions. Generics only where they remove real duplication. No
  custom macros. No `async` in the engine (threads and channels instead); `async` only in the
  server.
- `unsafe` only inside the plugin and audio-device crates, each block with a comment explaining
  why it is sound.
- `cargo fmt` and `cargo clippy -- -D warnings` on every change; tests next to the code.
- Errors: `thiserror` in libraries, `anyhow` in binaries.
- When a change introduces a Rust concept for the first time (ownership, borrowing, lifetimes,
  traits, `Arc`/`Mutex`, channels, atomics…), the change summary explains it in plain words.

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
│           └─ Notes  set: string+fret | pitch | drum piece; tie; velocity; note effects
│                     (bend curve, slide, hammer/pull, harmonic, vibrato, palm mute,
│                      let ring, ghost, dead, accent, grace, …)
├─ Mixer           channels, plugin chains                    (own CRDT container)
├─ Audio tracks    clips → content-addressed blob refs        (M6)
└─ Comments        threads anchored to element IDs            (Phase 2a)
```

**Rules**
1. Every object has a stable, globally unique ID. Edits reference IDs, never positions.
2. Beat positions are **derived** (sum of preceding durations), not stored.
3. Bars are keyed by MasterBarId, so inserting a bar inserts it in every track atomically. The
   one exception is a meter region (below), whose local bars belong to the region.
4. Bars may be **incomplete or overfull** (GP tolerates this and marks them red). That keeps
   CRDT merges safe: a merge that overfills a bar shows a warning, never a corrupt document.
5. All edits go through a small set of **domain ops** that translate to CRDT operations.
   Undo/redo uses the CRDT's undo manager, which undoes only the local user's own changes.
6. **Two representations:** the CRDT store is the source of truth; a compact **read model**
   (arena-allocated, IDs mapped to dense indices) is updated from CRDT change events and used by
   layout and playback.
7. Fretted instruments store string+fret and derive pitch from tuning and capo; others store
   pitch; drums store a drum-piece ID.
8. **CRDT granularity is a tuning knob.** If one CRDT entry per note property makes opening or
   importing too slow (spike S1), a note's core properties are stored as one value instead. Two
   people editing different properties of the same note at the same moment is not a real case.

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
- **Cost later:** the editing UI for regions (M3), and export: GP and most MusicXML importers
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

---

## 12. Audio engine and sound generation

### 12.1 Engine
- No allocation, locks or I/O on the audio thread; lock-free queues; compiled event streams
  swapped atomically when the score changes, so editing during playback never glitches.
- Graph: instruments and audio clips → insert chain → channel strip → buses → master.
  Independent tracks processed in parallel; plugin delay compensation; multi-output instruments
  (drum plugins with separate kick/snare/tom outputs) routed to their own channels.
- Offline render (export WAV/FLAC/MP3); track freeze.
- Plugin host behind an interface: in-process first, out-of-process later.

### 12.2 Playback compiler: score → performance events (not MIDI)
Events carry note ID, string, fret, pitch, velocity, technique, and continuous per-note curves
(bend, vibrato, slide, whammy). For third-party instruments they are converted to MIDI 1.0 /
MPE / MIDI 2.0 plus keyswitches via **articulation maps**. Compiled per bar and cached, so an
edit recompiles one bar. Swing and groove templates are applied here.

### 12.3 Sound sources

| Tier | Source | Gives | Effort |
|---|---|---|---|
| 0 | SF2/SF3 sampler + MuseScore General SF3 | Every General MIDI instrument immediately, web included | Low |
| 1 | VSTi/CLAP instruments + articulation maps | Pro sound for users who own libraries (drum VSTis matter most for bands) | Medium |
| 2 | **Built-in guitar/bass DI engine** + built-in NAM amp + cab IR | Good guitar tone with zero third-party plugins | High: **the core sound bet** |
| 3 | Own SFZ sampler + free drum kits (§12.6) | Many free sampled guitars and drum kits | Medium |

**Guitar DI engine: physical modelling first** (extended Karplus-Strong / digital waveguide,
sampled pick excitation, pickup model). A tab already contains the physical parameters the model
needs; bends, slides, vibrato and legato are natural for a model; it's small enough for the web.
Must handle 7/8-string and 5/6-string bass ranges. Main risk: realism; spike S4 tests it.
**Drums:** samples via the SFZ player; drum maps for GM and common drum VSTis.

### 12.4 Plugins and collaboration
Plugins exist per machine. When a collaborator lacks one: show it as missing, bypass it, or play
the owner's **frozen stem** (bounced audio shared with the song).

### 12.5 Audio tracks (M6)
Import WAV/FLAC/MP3/OGG; any number of audio tracks; clips on absolute time (§10.4);
sample-accurate playback; offset and sync points; per-track mixer and plugins. Recording builds
on this in Phase 3.

### 12.6 Shipped sounds and the plugin test sets

**Rule:** what we ship must be redistributable under every business model (§4.2). If the app
is closed source, bundling GPL plugins that load into its process is legally unclear. So the
**built-in sound core** uses MIT/BSD code and CC0/CC-BY content, and GPL plugins are offered as
recommended downloads, not bundled.

**Built in (no plugin needed)**
- General MIDI: MuseScore General SF3 (MIT).
- Amp: a NAM model player. NAM's core is MIT; a Rust port (`nam-rs`) exists and is evaluated in
  S4 against embedding the C++ core.
- Cabinet: our own impulse-response convolution.
- Drums: our own SFZ player with a free kit (below). The `sfizz` library, the usual open SFZ
  engine, had its main repository archived in June 2026 (search result, verify), which is one
  more reason to own this piece.

**Content candidates (check each licence file before shipping)**

| Content | Licence (as reported) | Note |
|---|---|---|
| Virtuosity Drums | CC0 | Strong acoustic kit, ~1.2 GB: download on demand, not in the installer |
| Big Rusty Drums (Karoryfer) | CC0 | |
| MuldjordKit | CC-BY 4.0 | Rock kit; credit Lars Muldjord |
| Amp models from TONE3000 | Site-specific "T3K" licence, redistribution unclear | Not shippable until clarified |
| **The band's own amps, captured with NAM** | Ours | Cleanest licence, unique default sound, good story; needs a re-amping session |
| Cab IRs | Most free packs forbid redistribution; a few are CC (e.g. one CC-BY-SA pack) | Prefer own IRs, captured together with the amps |

**Recommended free plugins (one-click download; candidates for test set A)**

| Plugin | Type | Licence | Windows formats |
|---|---|---|---|
| Neural Amp Modeler | Amp model player | MIT | VST3 |
| TONE3000 plugin | NAM player + tone library | Open source (licence to check) | VST3, CLAP |
| AIDA-X | Amp model player | GPL-3.0+ | VST3, CLAP (verify the Windows release files) |
| Surge XT | Synth + effects | GPL-3.0 | VST3, CLAP |
| Dragonfly Reverb | Reverbs | GPL-3.0+ | VST3, CLAP |
| Airwindows Consolidated | Hundreds of effects | MIT | VST3, CLAP |

**Test sets for spike S3**
- **Set A, shippable/free:** NAM (VST3 effect, heavy processing), Surge XT loaded **both** as
  VST3 and CLAP (same plugin, two formats: a clean comparison; instrument with a complex editor
  window), Airwindows Consolidated (CLAP effect), Dragonfly (reverb tail, latency reporting),
  our SFZ player with a CC0 kit (large sample loading).
- **Set B, what the band owns:** the drummer's list (drum instruments, amp sims). These are the
  plugins with copy protection, big editor windows and multi-output routing that break hosts
  most often. [DECIDE: list from the drummer]

---

## 13. File formats

| Format | Read | Write | Priority | Notes |
|---|---|---|---|---|
| GP7/8 `.gp` (ZIP + GPIF XML) | ✔ | later | P1 | Most current files; expand deduplicated objects (§6) |
| GP6 `.gpx` (compressed container + GPIF) | ✔ | – | P1 | |
| GP3/4/5 (binary) | ✔ | – | P1 | Huge legacy corpus |
| MusicXML 4 | ✔ | ✔ | P1 | Interchange with MuseScore/Dorico/Sibelius/Finale; meter regions exported on the shared grid with ties |
| MIDI (SMF) | ✔ | ✔ | P1 | GP's MIDI export is a known complaint (§5.5); round-trip tested |
| Native | ✔ | ✔ | P1 | ZIP: manifest + CRDT snapshot/updates + blobs; versioned and documented |
| MuseScore `.mscz` | ✔ | – | P2 | Requested by GP users (§5.5); changes between 3.x and 4.x |
| PDF / print / SVG / PNG | – | ✔ | P2 | |
| Audio (WAV/FLAC/MP3/OGG) | ✔ | ✔ | P2 | Import for M6; export mixdown/stems |
| ASCII tab | maybe | ✔ | P3 | Also used by the clipboard (§5.2) |
| TuxGuitar `.tg`, PowerTab `.ptb` | ✔ | – | P3 | |
| GP7/8 export | – | ✔ | P3 | Undocumented, moving target; opt-in |
| DAWproject | – | ✔ | Phase 3 | Hand-off to Studio One / Bitwig |

**Testing:** a private corpus of real files (git-ignored), fuzzing for every binary importer,
import → export → import round trips, golden-image rendering tests.

---

## 14. Collaboration (Phase 2)

### 14.1 Phase 2a: Cloud songs (first paid release)
- Accounts; songs stored in the cloud; offline editing merges on reconnect.
- Share with bandmates: owner, editor, commenter, viewer; read-only share links.
- **Track ownership:** each track can have an owner; changes by others are highlighted.
- **Comments:** threads anchored to element IDs (note, beat range, bar range, section, track);
  survive edits; resolve/reopen; @mentions; optional link to a playback time.
- **Versions:** named versions; view any version read-only; **restore** writes the old state as
  a new change (history is never rewritten); **visual diff** (changed bars highlighted, author per
  change).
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
| Play → first sound | fine | < 50 ms | < 50 ms |
| Edit during playback → audible | – | < 100 ms, no dropout | < 100 ms, no dropout |
| Audio (built-in instruments, all tracks) | – | 128 samples @ 48 kHz, < 50 % DSP | 128 samples @ 48 kHz, < 70 % DSP |
| Memory (excluding samples) | – | < 150 MB | < 500 MB |
| Save | – | < 100 ms | < 200 ms |

**CI gates:** benchmarks on every change with regression alerts (on the Windows test machine
for stable numbers, §18); the 1,000-keystroke test (§5.1); golden-image rendering tests;
property tests that random concurrent edits on several replicas converge; importer fuzzing;
audio null tests; licence check (§4.2).

---

## 17. Roadmap

Each step ends with something usable and measured against §16.

### Phase 0: Spikes, ordered as a Rust learning path (easy → hard)

| Spike | What | Rust you learn | Exit |
|---|---|---|---|
| **S0 GP importer** | Read GP7/8 into Rust structs; `gpstat` command-line tool prints §6's numbers; monster generator | cargo, structs, enums, `Result`, iterators, XML parsing, tests | Benchmark file imported in < 50 ms, counts match §6 |
| **S1 Model + CRDT** | Load the score into Loro + read model; edit ops; undo; two replicas sync | Ownership, borrowing, collections, traits | Open/import within §16 budgets; granularity decided (§9 rule 8); meter regions in the model, with tests (§9) |
| **S2 Render** | Horizontal layout with time-aligned spacing + WebGL renderer in a Tauri app; one edit (change a fret); dark/light theme | Rust ↔ TypeScript, serialization, threads | First page and keystroke latency within budget on the Windows test machine and Linux; shortcuts work on QWERTZ |
| **S3 Audio + plugins** | cpal output, SF3 synth, host VST3 and CLAP effects and instruments, open their editors | Threads, atomics, lock-free queues, `unsafe` FFI | Stable at 128 samples on Windows; test set A plays; set B loads (§12.6) |
| **S4 Guitar sound** | Physical-model prototype → NAM (`nam-rs` vs C++ core) → blind A/B against GP8 and a sampled DI | DSP in Rust | Go/no-go on the physical model |

Output: architecture decision records in `docs/adr/`.

### Recommended order after Phase 0
1. **M1 Player:** import GP3–8; tab + standard + drum notation; horizontal + page view;
   multitrack; playback with cursor, loop, speed, count-in, metronome; mixer with VST3/CLAP
   inserts; SF3 + guitar engine v1; dark mode, HiDPI; Windows and Linux builds. Read-only, and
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
4. **Phase 2a Cloud songs: first paid release** (§14.1), including the free viewer. Placed here
   because it only needs a capable editor, and it turns the project into something bands pay
   for as early as possible.
5. **M4 Interop & output:** MusicXML in/out, MIDI in/out, MSCZ import, PDF/print, parts,
   stylesheets, layout controls (breaks, bars per line, page defaults), audio export.
6. **M5 Sound v2:** guitar engine v2, SFZ, VSTi articulation maps, built-in NAM + IR, freeze.
7. **M6 Audio tracks:** multi-track import, alignment, sync points, automatic tempo detection
   (§12.5).
8. **Phase 2b Live:** presence, live co-editing, follow-me playback.
9. **Phase 3 Recording & mixing** (§15).

macOS is not on this list on purpose: it follows when a Mac is available or demand justifies it
(§18).

**Present from day one:** stable IDs + domain ops + CRDT store, the time model, the engine/UI
command protocol, performance CI, licence check.

---

## 18. Platforms, CI and testing

- **Windows (first):** regular manual test sessions on the Windows test machine (audio drivers
  WASAPI/ASIO, plugins, WebView2, keyboard layouts). Code signing before the first public
  release, to avoid SmartScreen warnings.
- **Linux (second):** the development machine, so it gets daily use for free. Native Linux is a
  real differentiator (GP has none, §5.5). Watch WebKitGTK performance.
- **macOS (later):** no Mac available, so no macOS testing for now. The code stays portable
  (platform code only in the audio-device, plugin and shell crates; Tauri, cpal, VST3 and CLAP
  all support macOS), and an occasional manually triggered CI build checks that it still
  compiles. Before a macOS release: a Mac (used Mac mini), testers, and an Apple Developer
  account for signing and notarization.
- **CI with a private repository:** GitHub's free plan includes a limited Actions allowance for
  private repositories (reported as 2,000 minutes a month or an equivalent dollar credit; check
  GitHub's billing page when setting up). Windows minutes cost roughly twice as much as Linux
  minutes, macOS minutes several times more. Plan:
  - Linux: build, tests, clippy and licence check on every push (cheap).
  - Windows: on every push to `main`, plus nightly.
  - **Optional self-hosted runner on the Windows test machine:** free, and it gives stable
    benchmark numbers (shared cloud runners vary from run to run). Only while the repository is
    private: on a public repository, anyone's pull request could run code on that machine.
  - macOS: manual trigger only.

---

## 19. Proposed repository layout

```
gp-studio/                (renamed once the name is decided, §4.5)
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
├─ tools/gpstat/      S0 command-line tool
├─ ui/                shared TypeScript UI + score renderer
├─ apps/desktop/      Tauri shell
├─ apps/web/          web companion (Phase 2a)
├─ server/            (Phase 2a)
├─ bench/             benchmarks; bench/corpus/ is git-ignored
└─ docs/              PLAN.md, adr/
```

Crate names are generic on purpose: the product name lives in one constant, the bundle ID and
the file extension, so the code doesn't care what the product is called.

---

## 20. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Scope: a GP8-level feature list is many person-years, and this is one developer | Never ships | Player first; strict milestones; paid release after M3 |
| Learning Rust on hard problems | Slow progress, fragile code | Spikes ordered easy → hard; simple Rust conventions; UI in TypeScript |
| Guitar sound not convincing | Core promise fails | Spike S4; VSTi path; SFZ; own NAM captures |
| VST3 hosting from Rust immature | Plugin promise fails | Spike S3; CLAP first; C++ shim around the official SDK |
| Business model decided by accident | Can't go closed, or can't go open | Licence policy in CI; no copied GPL code; no outside contributions (§4.2) |
| macOS deferred | Code drifts into Windows/Linux-only habits | Platform code isolated in three crates; occasional macOS CI build |
| WebKitGTK performance (Linux) | Poor Linux UX | Electron fallback |
| CRDT overhead at open/import | Open-time promise | Read model; granularity knob; spike S1 |
| Polymeter support | More layout work, lossy export | Regions only on master bar lines and inside one section; time-aligned spacing from S2; editing UI not before M3 |
| Engraving below MuseScore/Dorico | Looks amateur | Tab-first focus; SMuFL; skylines; golden tests |
| GP format changes | Imports break | Corpus tests; alphaTab reference; MusicXML path |
| Plugin crashes | Data loss | Continuous CRDT autosave; session restore; out-of-process hosting later |
| Running a paid service alone | Outages, admin load | Managed Postgres/storage; boring tech; merchant-of-record payments |
| Name conflict found late | Forced rename | Decide now; TMview search before registering domains; trademark before release (§4.5) |
| Speed matters less to casual tab users than to bands (§5.5) | Weak pitch for the mass market | Lead with "for bands"; speed is the reason to switch, sharing is the reason to stay |

---

## 21. Open questions [DECIDE]

1. **Name:** pick from §4.5 (recommendation: Tightband), then run the TMview search and register
   the domains.
2. **Plugin set B:** the drummer's list of plugins the band uses (§12.6). Also ask whether the
   band could re-amp their own amps for NAM captures.
3. **Business model** (§4.1): before the first public beta. Free tier, pricing unit and CLA
   follow from it.
4. **Optional:** the 5-minute GP8 check (§6, finding 6).

Resolved in v0.3: Windows test machine (yes), GP8 baseline (3.5 s open, ~1 s per edit),
public repository (no, stays private), macOS priority (last), polymeter (supported via meter
regions, §9).
