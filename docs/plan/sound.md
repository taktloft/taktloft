<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Taktloft plan: audio engine and sound generation (§12)

Part of [`docs/PLAN.md`](../PLAN.md); same section numbers (§12.1–§12.7). The guitar engine's
measurements and decisions are in [ADR 0005](../adr/0005-guitar-sound.md).

## 12. Audio engine and sound generation

### 12.1 Engine
- No allocation, locks or I/O on the audio thread (counting-allocator tests); lock-free queues;
  compiled event streams swapped atomically, so editing during playback never glitches.
- Graph: instruments and audio clips → inserts → channel strip → buses → master. Tracks are
  processed in parallel on a worker pool with real-time priority, summed in track order
  (ADR 0002). Still to come: plugin delay compensation (#236), multi-output instruments
  (#241), sends and buses (#284), offline render for export (#157) and freeze (#240).
- Plugin host behind an interface: out-of-process on Windows desktop (#293), in-process elsewhere.

### 12.2 Playback compiler: score → performance events (not MIDI)
Events carry note ID, string, fret, pitch, velocity, technique and continuous per-note curves
(bend, vibrato, slide, whammy, fades). For third-party instruments they become MIDI pitch bend
and expression today, articulation maps later (#237). Swing and groove templates are applied
here.

**Built** (`crates/playback`): repeats, endings and jumps unroll with alphaTab's rules (all 55
of its playback-order cases pass, [playback-order](../../knowledge/playback-order.md)); every
technique of M03 plays (trills and tremolo picking expanded by `playback::repeat`; harmonics at
their partial; bends, whammy, slides, vibrato and fades as one `NoteCurve` per note); automation
lanes ([ADR 0008](../adr/0008-automation-lanes.md)); swing and eight groove templates per section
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

**Guitar engine** ([ADR 0005](../adr/0005-guitar-sound.md)): a digital waveguide per string with a
pickup model, driven by guitar events rather than MIDI, in tune to 0.02 cents, about 0.1 % of a
128-frame block per sounding string. Five blind tests against GP8 closed the gap to −1 to −13
points; the owner declared it the default sound (2026-11-16). Pickup from the file's RSE sound.
Remaining tuning: #213. Fallback: a sampled DI through our sampler and the same amp chain.
**Guitar DI** is the instrument of guitar and bass tracks; the **amp is an insert** ("Taktloft
Amp") in the track's rack like any plugin, on by default with the preset from the file, with
Gain, Volume and a 3-band EQ stored as structured values (#382).
The learned DI model was dropped: the simulated DI sound is good enough (#294).
**Acoustic guitars** (#344): steel-string and nylon tracks play the same strings, read at the
bridge (the force on it) instead of through a pickup, into a **filter-bank body**: resonant
peaks at measured mode frequencies (A0 ≈ 100 Hz, T(1,1) ≈ 190–230 Hz, plate modes to ~800 Hz)
and broad treble bands. No amp. Chosen over a convolved body response (needs licensed recordings)
and commuted synthesis (folds the body into a sampled excitation, which the parametric pick
doesn't have). They are the default for GM 24/25 and the "Steel"/"Nylon" sound banks; the
acoustic bass stays on the SoundFont (#512). Facts: [`acoustic-guitar-body`](../../knowledge/acoustic-guitar-body.md).

**Drums:** our own SFZ-subset player (`crates/sampler`: velocity layers, round robins, hi-hat
chokes) with the Taktloft Rock Kit ([ADR 0006](../adr/0006-virtual-instruments.md)); any CLAP or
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
[`sound-content-licences`](../../knowledge/sound-content-licences.md),
[`plugin-formats-and-free-plugins`](../../knowledge/plugin-formats-and-free-plugins.md).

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
  downloaded from the Surge team's own release (pinned by SHA-256) when the user asks: when it is
  missing, it is offered in the instrument picker, for a song that uses it and in the settings.
  **Not at installation and not at the first start** (owner, 2026-12-13, #583): the owner wants
  the Surge team's agreement before the installer or the first start offers the download;
  until then those two offers are off, and the code for them stays (`downloads::OFFER_AT_START`,
  the installer hook's history). Other instruments are researched within their sound issues. **Where it goes (owner,
  2026-12-11, #510; this reverses the own-folder rule of #383, an intermediate decision):**
  the **user's standard plugin folder** (`~/.clap`, on Windows
  `%LOCALAPPDATA%\Programs\Common\CLAP`), as all plugins downloaded for the user from now
  on, so other hosts see it too. An install in Taktloft's old own folder moves over without a
  download. Another copy of the plugin on the computer is never changed or removed: the user
  is warned that the versions may differ; a folder Taktloft didn't create is never replaced.
  The marker file in a package's folder records that Taktloft installed it; the Windows
  uninstaller lists such packages, with an option (off) to remove each one (owner, #518).
  Facts:
  [`virtual-instruments`](../../knowledge/virtual-instruments.md).

**Plugin test sets:** **A**, shippable (NAM, Surge XT as VST3 and CLAP, Airwindows, Dragonfly):
passed on Linux and Windows. **B**, what the band owns: all 38 plugins on the Windows test
machine load and open their editors (2026-11-13); the drummer's list is still to get (#244).

### 12.7 Sound for every instrument (M07; owner, 2026-11-25)

**Goal:** every instrument Guitar Pro 8 plays gets a fitting sound without a third-party
plugin: **shipped virtual instruments where a licence allows, our own simulation where it
doesn't or where a simulation is smaller and more playable.** GP itself plays everything but
guitars, basses and drums on General MIDI
([guitar-pro-feature-gap](../../knowledge/guitar-pro-feature-gap.md)), so "better than GM" is GP's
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
