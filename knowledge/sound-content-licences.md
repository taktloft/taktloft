---
updated: 2026-11-25
area: sounds, legal
---

# Free sound content and engines: licences

**Summary:** What sound content and engines we may ship with a GPL-3.0 app (redistribution
and commercial use allowed, no NC/ND). MuseScore General (MIT, licence file read) ships in
the installers since 2026-11-16, with its licence file. **Drum kits (2026-11-19):** the
CC0 Karoryfer kits and Virtuosity (a jazz kit) and the CC-BY-4.0 kits from DrumGizmo
(MuldjordKit 3, a rock/metal kit; DRSKit; CrocellKit) and Wilkinson Audio's Naked Drums
allow bundling with credit. **MuldjordKit3 ships in the installers since 2026-11-19** as the
Taktloft Rock Kit (see "MuldjordKit3 zip" below). The CC-BY-SA-3.0 kits (AVL, Salamander) are not GPL-compatible. **Amp captures (2026-11-16):** the only bulk source with an explicit open licence is
`pelennor2170/NAM_models` (GPL-3.0, ~260 A1 captures from 2023, clean to high-gain), but the
licence was set by the collector, not visibly by each capturer. TONE3000 shows a licence per
tone (CC0 and CC-BY among the options), yet its site terms forbid bundling or redistributing
downloaded tones. **Cabinet IRs:** a CC0 4x12 set on Freesound (jesterdyne's BG412S) and
GPL-2.0+ cabinet IRs and tone stacks inside Guitarix's source; no clean 1x12/2x12 IR with a
verified free licence and known cabinet yet.

**Used by:** `docs/PLAN.md` §12.6 (shipped sounds), §8 (default sounds), spike S4,
[ADR 0002](../docs/adr/0002-audio-and-plugins.md) (MuseScore General in S3), M1 built-in amp,
the installers (`apps/desktop/tauri.bundle.json`, `apps/desktop/licenses/`)

**Related:** [guitar-pro-feature-gap](guitar-pro-feature-gap.md) (GP8's full feature set and what we lack), [dsp-amp-modelling](dsp-amp-modelling.md) (the built-in amp's sources, Guitarix cabinets, CC0 BG412S), [soundfont-sf3](soundfont-sf3.md) (MuseScore General's format, size and load
time), [plugin-formats-and-free-plugins](plugin-formats-and-free-plugins.md) (plugin and
SDK licences), [open-source-licences](open-source-licences.md) (Taktloft is GPL-3.0 since
2026-11-09: content must allow redistribution and commercial use, no NC/ND),
[nam-inference](nam-inference.md) (NAM inference libraries, CPU cost per architecture),
[gp-file-format](gp-file-format.md) (RSE amp ids in GP files, to pick clean/crunch/high-gain), [virtual-instruments](virtual-instruments.md) (engines that play these kits)

## Findings

### Engines and libraries

- MuseScore General (GM SoundFont, SF2/SF3): MIT, v0.2 of 2020-05-13, by S. Christian
  Collins, based on FluidR3Mono (Michael Cowgill) and FluidR3 (Frank Wen), plus instruments by
  Ethan Winer and Michael Schorsch; "The acknowledgements and copyright notices above must be
  included in any derivative work". **verified**: `MuseScore_General_License.md` on
  ftp.osuosl.org, 2026-11-10, re-read 2026-11-16 (unchanged since the mirror's 2020-07-10
  upload). **Shipped since 2026-11-16:** the installers carry that file unchanged as
  `sounds/MuseScore_General_License.md` next to the SoundFont, plus `licenses/NOTICES.md`
  naming the authors (`apps/desktop/licenses/`); MIT asks for the notice to travel with
  copies, not for credits in the UI
- NAM core: MIT; `nam-rs` 0.4.0: MIT. **verified**: licence files, 2026-11-11 (details in
  [nam-inference](nam-inference.md))
- NAM core's `example_models/` are test fixtures (no gear named except two tiny "Darkglass
  Microtubes 900 v2" captures); fine for benchmarks, not amp sounds to ship. **verified**: the
  files' metadata, v0.6.0, 2026-11-11
- `sfizz` (the usual open SFZ engine) was archived on 2026-06-21 (**verified**; details in
  [virtual-instruments](virtual-instruments.md))

### Drum kits (checked 2026-11-19)

Licences **verified** from the [SFZ Instruments drums list](https://sfzinstruments.github.io/drums)
and the kits' pages unless marked; licence texts not read in full.

| Kit | Licence | Format, size | Notes |
|---|---|---|---|
| MuldjordKit 3 (DrumGizmo) | CC-BY-4.0, credit "Drum samples provided by DrumGizmo.org" | DrumGizmo XML + WAV, 16 channels; [zip](https://drumgizmo.org/kits/MuldjordKit/MuldjordKit3.zip) 2,536,576,789 bytes (own download, 2026-11-19); SFZ port 347 MB | "should be considered a metal or rock kit" ([wiki](https://drumgizmo.org/wiki/doku.php?id=kits:muldjordkit)) |
| DRSKit 2.1 (DrumGizmo) | CC-BY-4.0 | DrumGizmo XML, 13 mics; SFZ port 754 MB | rock/pop (unverified) |
| CrocellKit 1.1 (DrumGizmo) | CC-BY-4.0 | DrumGizmo XML, 15 mics, 5.5 GB | |
| Naked Drums (Wilkinson Audio) | CC-BY-4.0 | SFZ, 1.3 GB; several mics, up to 5 velocity layers, 10 round robins | |
| Big Rusty Drums, Unruly, Swirly, Frankensnare (Karoryfer) | CC0-1.0 | SFZ (ARIA extensions), 0.9–2.3 GB | quirky, not metal kits |
| Virtuosity Drums (Versilian + Karoryfer) | CC0-1.0 | SFZ, ~1.5 GB (**reported**) | a jazz kit |
| AVL Black Pearl, Red Zeppelin | CC-BY-SA-3.0 ([repo](https://github.com/studiorack/avl-drumkits)) | SFZ, mono, 5 velocity layers | not GPL-compatible (only BY-SA 4.0 is); separate data at most |
| Salamander Drumkit | CC-BY-SA-3.0 | SFZ, ~370 MB | as above |
| SM Drums | "Public Domain", no licence text | WAV + SFZ, 2.2 GB | unclear; don't ship |

No kit states a General MIDI mapping; we map pieces to GM notes ourselves.

### General MIDI and other sample libraries (checked 2026-11-19)

- VCSL (Versilian Community Sample Library): CC0, ~5 GB, SFZ. **verified**:
  [vcsl](https://versilian-studios.com/vcsl/)
- GeneralUser GS: own licence (free use and bundling), but some samples came from other free
  banks of uncertain origin. **reported**: scancode licence DB, Debian-legal 2023
- VSCO 2 CE (CC0) and Sonatina (CC Sampling Plus 1.0, which restricts promotional use).
  **reported**: zynthian listing

### Instrument libraries for the General MIDI families (checked 2026-11-25)

Licences as listed on [sfzinstruments.github.io](https://sfzinstruments.github.io/) (category
pages pianos, strings, orchestra, brass, woodwinds, guitars, basses, keyboards, vocals, folk,
melodic percussion, percussion), read 2026-11-25. **reported**: a catalogue, not the licence
files; check each library's own licence file before shipping. Shippable under a GPL-3.0 app =
CC0, MIT, CC-BY (credit) or public domain; **not** CC-BY-SA (the kits' problem, above),
CC-BY-NC(-SA), "Commercial", "Custom", "Free", "Sampling Plus", or unlisted.

| Family | Shippable candidates (licence, size where listed) | Not usable |
|---|---|---|
| Grand/upright piano | Salamander Grand Piano (CC-BY-3.0, 394+ MB; Accurate-Salamander CC-BY, 1.6 GB), Splendid Grand Piano (public domain, 77 MB), Headroom Piano (CC-BY-4.0, 156 MB), VCSL Keys (CC0, 680 MB: Kawai, Steinway B, uprights, harpsichords) | LivingRoom Upright (CC-BY-SA-4.0), Maestro (custom), CFX/Estate/etc. (commercial) |
| E-piano | Greg Sullivan E-Pianos (CC-BY-3.0, 21.5 MB) | jRhodes (NC) |
| Strings, orchestra | VS Chamber Orchestra Community Edition (CC0, ~3 GB, ~3,000 samples; strings, brass, woodwinds, percussion: the instrument list was not on the page), Bigcat Cello, D. Smolken Double Bass, Meatbass, Sneakybass (CC0), String Cyborgs (CC0, effects) | Sonatina (Sampling Plus), Virtual Playing Orchestra (no licence listed), Vengeful series (commercial) |
| Brass | VS Chamber Orchestra CE, War Tuba (CC0) | VG series (commercial) |
| Woodwinds | VCSL (recorders, ocarina, saxello, tenor sax, harmonicas), Bear Sax, Weresax, Squidpipes (CC0), Ixox Flute, MTG Solo Sax (CC-BY-4.0), Party Pipes (MIT) | VG series (commercial) |
| Guitars (acoustic, nylon, electric) | Black_And_Green_Guitars, Emilyguitar, Shinyguitar (CC0), Blue Jeans And Moonbeams (MIT), Kay 5-String Banjo (GPL-3.0-or-later), ganjo (CC0) | Standard Guitar, Metal GTX, The Slapper (custom) |
| Bass | Growlybass, Fashionbass, Swagbass, Pastabass, Black And Blue Basses (CC0), Kalimbass (MIT) | Rickenbacker 4001 (NC-SA) |
| Organ, harp | VCSL pipe organ, concert and folk harp (CC0), Etherealwinds Harp II CE (CC0) | Garritan organs (commercial) |
| Mallets, percussion | VCSL (vibraphone, marimba, xylophone, glockenspiel, tubular bells, timpani and about 50 more; CC0, ~5 GB, >4,000 samples), MSLP Vibes (CC-BY-3.0), Gogodze Phu Vol I (CC0), Dim Cabasa (CC-BY-4.0) | Tubular Bells II (commercial) |
| Voices, choir | none found with a shippable licence: 272 Merry Orks (CC0, a novelty) only | Hadzi series (commercial) |
| Synth, pad, effects | none needed: our own synthesis (see virtual-instruments) | |

Not retrieved: licence files, per-instrument sizes for most entries, VSCO 2 CE's instrument
list (the Versilian page gives none), the Zynthian claim that the original Salamander is public
domain (not confirmed; the official page says CC-BY-3.0). MuseScore General (MIT, shipped)
stays the fallback for every program. **unverified** for all sampling quality: nobody has
listened to these in our player.

### NAM amp captures (checked 2026-11-16)

- **`pelennor2170/NAM_models`** (GitHub): repository licence GPL-3.0 (`COPYING`); README: the
  files "have been made by the Neural Amp Modeler community on the facebook group" and "are
  licenced under the GNU GPL v3". 752 stars; 258 `.nam` files; created 2023-02-06, last push
  2023-03-30. Every commit is by the maintainer, titled "Models courtesy of <capturer>"
  (11 capturers); no per-capturer licence statement in the repository. A 2023-03-30 commit
  removed "models of software due to IP concerns", though two Axe-FX II captures remain.
  **verified**: GitHub API and README, 2026-11-16
- Files from it we inspected are NAM 0.5.0 A1 WaveNet "standard" (two layer arrays, 16 and 8
  channels, ~407 KB), no metadata, no sample rate field (A1 default 48 kHz). The repository
  also has "lite" (~200 KB) and "feather" (~93 KB) files, mostly pedals. **verified**: the
  files, 2026-11-16. Candidates by name (amp only or amp + cab: not stated; needs listening):
  clean `Tim R Fender TwinVerb Norm Bright.nam`, `Tim R JCM2000 Clean.nam`,
  `Phillipe P VOXAC15-TopBoost.nam`; crunch `Tim R JCM2000 Crunch.nam`, `Phillipe P
  JVM-CR-OR-NoDrive-ESR0,017.nam`, `Phillipe P Bug333-Crunch-NoDrive-ESR0,002.nam`; high gain
  `Helga B 6505+ Red ch - NoBoost.nam`, `Helga B 5150 BlockLetter - NoBoost.nam`, `Tim R
  5152 Lead No Boost.nam`. Shipped names should be generic ("Clean", "Crunch", "High gain"),
  not amp brands (trademarks)
- **TONE3000 site:** every tone page shows a licence; the API's `License` enum is `t3k`,
  `cc-by`, `cc-by-sa`, `cc-by-nc`, `cc-by-nc-sa`, `cc-by-nd`, `cc-by-nc-nd`, `cco` (CC0); the
  search API has no licence filter. **verified**: [API docs](https://www.tone3000.com/api),
  2026-11-16. "T3K" on a tone page: users may use the file and publish outputs "without
  royalties or restrictions" but "may not upload, republish, or distribute the data file
  without the author's permission". **verified**: a tone page
  ([JCM 800 HD](https://www.tone3000.com/tones/jcm-800-trained-with-hd-model-96khz-5380)),
  2026-11-16. Some tones are CC-BY (e.g. a Marshall JMP 2203 page). **reported**: search
  snippet, page returned 404 to our fetcher, 2026-11-16
- **TONE3000 Terms** (effective 2025-03-12) forbid "packaging, bundling, or redistributing
  tones through third-party platforms" and bulk downloading; commercial distribution needs
  "explicit written permission from both the content owner and TONE3000". They don't mention
  per-tone Creative Commons licences. **verified**: [Terms](https://www.tone3000.com/terms),
  2026-11-16. **API terms** (effective 2026-07-07): no caching or bundling of catalog content
  without written permission; each tone's licence must be kept intact; the NAM format (A1, A2)
  "is open source and free to implement in any product". **verified**:
  [API terms](https://www.tone3000.com/api/terms), 2026-11-16. So even a CC-BY or CC0 tone is
  safest taken from its creator directly (or with TONE3000's written permission), not
  downloaded from the site and bundled. **unverified**: our reading, not legal advice
- TONE3000's own repositories: `tone3000-plugin` is MIT (answers the open question in
  [plugin-formats-and-free-plugins](plugin-formats-and-free-plugins.md)); its `test/files/`
  holds three A2 captures (a PRS HDRX20 crunch by "jroobz", a Marshall JTM-45 amp + cab by
  "amalgamaudio", one unnamed) and two 0.5 s cab IRs, added 2026-08-04. They are other users'
  captures used as fixtures; the repository's MIT licence doesn't show that their capturers
  agreed. `a2-mushra-data` is CC-BY-4.0 but holds only ratings (105,842 from 1,184
  listeners), no models. **verified**: GitHub API and the files' metadata, 2026-11-16
- **GuitarML `ToneLibrary`**: GPL-3.0 repository of Proteus/NeuralPi models (LSTM JSON, not
  `.nam`): clean, crunch and high-gain amps and pedals, many contributed. Would need an LSTM
  runner or a conversion to NAM's LSTM format. **verified**: repository and README via GitHub
  API, 2026-11-16 (contributor consent same caveat as above)
- **AIDA-X** (GPL-3.0) ships one model (`tw40_california_clean_deerinkstudios.json`, RTNeural
  format) and one IR (`V30-P2-audix-i5-deerinkstudios.wav`) in `files/`; no separate licence
  for them in the repository. **verified** (presence): GitHub API, 2026-11-16
- No other GitHub collection of `.nam` captures with an explicit licence found (GitHub search
  "nam models", 2026-11-16). NAM itself ships no models ("NAM does not come with any amp
  models or IRs by default"). **reported**: search summary of review articles, 2026-11-16

### Cabinet IRs (checked 2026-11-16)

- **Freesound, jesterdyne, "Brutal BG412S (V30+DV77) Cabinet IRs"** (6 IRs, 2022-02-10): a
  modded Behringer BG412S 4x12 (plywood, one Celestion V30, one Eminence DV77), SM57 (one with
  a Pyle mic); 48 kHz, 24-bit mono, ~1.3 s. The "Godmode DV77+V30 Mix" sound is **CC0**.
  **verified**: [sound page](https://freesound.org/people/jesterdyne/sounds/618897/). The
  pack page shows no licence; check each of the other five sounds' pages. Closed back:
  **unverified** (not stated)
- **Freesound, tosha73, "IR Brown Cab_Audix i5 Center"** (2020-02-29): CC0, 96 kHz 24-bit,
  0.5 s; cabinet model and size not stated. **verified**:
  [sound page](https://freesound.org/people/tosha73/sounds/507167/)
- **Freesound, mansardian, "Bristol"** (2022-08-28): CC-BY 4.0, a blend of two unnamed
  cabinets with four mics (R121, SM57, i5, C414), 48 kHz, 0.157 s. **verified**:
  [sound page](https://freesound.org/people/mansardian/sounds/648392/)
- Freesound's search for "guitar cabinet impulse response": 53 results, 18 CC0 and 35
  Attribution. **verified**: search page, 2026-11-16
- **Guitarix** (GPL-3.0-or-later as a whole; its own files GPL-2.0-or-later): built-in
  cabinet IRs as C arrays in `src/LV2/DSP/cab_data.cc` (© 2012 Hermann Meyer, Andreas
  Degert, Pete Shorthose, Steve Poskitt; GPL-2.0+), 48 kHz, short: 4x12 1,000 samples, 2x12
  256, 1x12 768, plus 4x10, 2x10, 1x15, 1x8, "HighGain", Twin, Bassman, Marshall, AC30,
  Princeton, Mesa and others. Where they were measured isn't stated. **verified**: source
  files via GitHub API, 2026-11-16
- Guitarix also carries `IR/BestPlugins_Amps` and `IR/BestPlugins_Bands` ("BESTPLUGINS MEGA
  PACK 2", © 2013 David Fau Casquel, GPL-2.0+ by their `LICENSE`). Named after commercial amps
  and after bands' albums (likely matched from records): legally doubtful content, avoid.
  **verified** (licence text): GitHub API, 2026-11-16
- Zach Weeks's "TL806 and 'Basement' 1960B" cab IRs (a Marshall 1960B is a 4x12) are
  pay-what-you-want under CC BY-SA 4.0. **reported**: search snippet; the Gumroad page
  rendered no text for our fetcher, 2026-11-16. Probably the CC-BY-SA pack noted on 2026-11-08
- TONE3000's sharing policy allows "openly licensed IRs" but not commercial IRs.
  **verified**: [policy](https://tone3000.com/policy), 2026-11-16

### Code for a non-neural amp (if no captures can be shipped)

- **Guitarix** amps (`gxamp*.cc`, Faust-generated), tube tables (12AX7, EL34, EL84, 6V6,
  6L6 …) and 28 tone-stack models (Bassman, JCM800, JCM2000, JTM45, AC15, AC30, Twin,
  Princeton, Mesa, Soldano, Engl …) in `src/LV2/faust/tonestack_*.dsp`; values "from CAPS
  plugin tonestack (based on work from D.T. Yeh)". Licence GPL-2.0+ per file, so usable in
  Taktloft. **verified**: GitHub API, 2026-11-16
- Yeh & Smith, "Discretization of the '59 Fender Bassman Tone Stack", DAFx-06: closed-form
  digital filter coefficients of the Bassman/Marshall tone stack (controls interact, so
  coefficients are derived symbolically). **verified** (abstract):
  [DAFx archive](https://dafx.de/paper-archive/details/bbvGpyU59H2nHvV3Iamezg); Yeh's notes
  at [ccrma.stanford.edu/~dtyeh/tonestack](https://ccrma.stanford.edu/~dtyeh/tonestack) say
  the formulas are specific to the Bassman/Marshall circuit, 2026-11-16
- ChowDSP BYOD ("Build-your-own guitar distortion"): GPL-3.0, 593 stars, last push
  2025-08-14. **verified**: GitHub API, 2026-11-16
- No review comparing Guitarix's sound with NAM captures found; reviews of NAM call good
  captures free of the "high-end fizz" some amp sims have, and the free TONE3000 library's
  quality control "non-existent". **reported**: Nail The Mix articles via search, 2026-11-16

## MuldjordKit3 zip: what is inside, and what we ship

Own inspection of the download, 2026-11-19, **verified**. SHA-256
`db94f910913185ee17c5abb77d285a27476dee979db0ccebdc7ed68404514c96`, 2,536,576,789 bytes,
357 zip entries (3.9 GB unpacked); the only text files are `README.TXT` and the XML files.

- **Licence text:** only in `README.TXT`: "The MuldjordKit drumkit source files are released under
  the Creative Commons Attribution 4.0 International License", by Lars Muldjord, version 3.0
  released 2018-08-07 (its heading reads "DRSKit" by mistake). No separate licence file. The
  README also says: left and right are as seen by the drummer; snare top and bottom
  microphones are out of phase.
- **Audio:** 17 instruments (KdrumL 25 hits, KdrumR 26, Snare 56, SnareRest 13, HihatClosed
  29, HihatOpen 30 (one file is 0 s long), Tom1 11, Tom2 13, Tom3 15, Tom4 20, RideL 10,
  RideLBell 3, RideR 10, RideRBell 8, CrashL 9, CrashR 12, China 12), each hit one 16-channel
  WAV, 32-bit float, 44.1 kHz; velocity is a continuous "power" per hit. No samples for pedal
  or half-open hi-hat, rim shot, side stick, splash or chokes.
- **What we ship (CC BY 4.0 conditions):** attribution "Drum samples provided by DrumGizmo.org",
  author, version and licence link, and an indication of changes, in the kit's own
  `CREDITS.md`, in `apps/desktop/licenses/NOTICES.md` (installed under `licenses/`), with
  `LICENSES/CC-BY-4.0.txt` as `licenses/CC-BY-4.0.txt`, and in the handbook's credits page
  (English and German). The changed kit is shared under CC BY 4.0. Changes: mixed to stereo,
  hits selected, tails cut and faded, 16-bit FLAC, some keys use other hits or changed
  copies of hits. Built by `tools/kitbuild` ([ADR 0006](../docs/adr/0006-virtual-instruments.md)).
- **"SnareRest" is not a side stick:** measured on the stereo mix, its spectrum matches the
  snare (centroid ~400 Hz) and it rings longer (-30 dB after 0.35 s against 0.15 s), so the
  side-stick keys use the softest snare hits instead. Not listened to yet (2026-11-19).

## Dead ends

- Kalthallen Cabs Free: licence is said to be in an "IR Readme.pdf" on cabs.kalthallen.de;
  the URL returned 404 (2026-11-16). Status still unknown
- Freesound's "Speaker Impulse Responses" pack (jesterdyne, 45 sounds, 2010): IRs of a Korg
  AX1500G modeler's cab simulations, i.e. copies of a commercial product; avoid (2026-11-16)
- Free IR packs found by search (Metal Cabs by Erik Ekholm, God's Cab, faIR, Devil's Lab):
  no licence stated on the pages found (2026-11-16)
- TONE3000 tone pages (e.g. "Friedman Mega Jam Pack", "marshall 79 jmp 2203") often return
  404 to automated fetches; the site has no licence filter (2026-11-16)
- Freesound rate-limits fast fetching (HTTP 429 after ~10 pages, 2026-11-16)
- GitHub searches "cabinet impulse responses", "guitar cab IR": no licensed IR collections
  (2026-11-16)

## Open questions

- (Done 2026-11-19: MuldjordKit3's zip has its licence only in README.TXT, see above.) Other
  kits' zips are unread.
- `NAM_models`: did the capturers agree to GPL-3.0? Ask the maintainer or a capturer (e.g.
  via the repository's issues); until then, shipping them carries some risk.
- Which of the candidate captures are amp-only and which include a cab? (Listen.)
- Licences of the other five BG412S IRs; any CC0/CC-BY 1x12 or 2x12 open-back IR with a
  named cabinet.
- Would a TONE3000 creator who chose CC0/CC-BY send us the file directly, or would TONE3000
  grant written permission for a few bundled tones?

## Changelog

- 2026-11-08: candidates collected (recorded in `docs/PLAN.md` §12.6 v0.3)
- 2026-11-09: moved into the vault; linked to open-source-licences after the GPL-3.0 decision
- 2026-11-10: MuseScore General licence verified (spike S3)
- 2026-11-11: nam-rs licence verified; NAM example models noted (spike S4); nam-rs vs C++ in
  nam-inference
- 2026-11-16: amp content for M1's built-in amp: NAM capture sources (NAM_models GPL-3.0,
  TONE3000 per-tone licences and terms, TONE3000/GuitarML/AIDA-X repositories), cabinet IRs
  (Freesound CC0/CC-BY, Guitarix), code for a DSP amp. Corrected: TONE3000 has per-tone
  licences (was "site-specific T3K licence"), its terms forbid bundling; "free IR packs
  mostly forbid redistribution" replaced by named findings. Condensed: content table split
  into drum kits, captures, IRs; summary rewritten
- 2026-11-16: MuseScore General licence re-read for the installers; how they ship its notice
- 2026-11-16: BG412S checked on its page (CC0 1.0, lossless download needs a login, so not
  shipped yet); Guitarix cabinets shipped, see dsp-amp-modelling
- 2026-11-19: drum kits re-checked for M2 (DrumGizmo kits, Naked Drums, Karoryfer, AVL, Salamander; Virtuosity is a jazz kit); sfizz archived (verified); GM-like libraries. Condensed: old drum-kit table replaced
- 2026-11-19: linked to virtual-instruments
- 2026-11-19: MuldjordKit3 zip inspected (licence only in README.TXT, hits, missing
  articulations) and shipped as the Taktloft Rock Kit with its credit; SnareRest is no side stick
- 2026-11-25: free instrument libraries per General MIDI family (sfzinstruments catalogue, VCSL, VSCO 2 CE), with what is shippable; linked to guitar-pro-feature-gap (issue #97)
