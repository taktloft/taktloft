---
updated: 2026-12-23
area: sounds, plugins
---

# Virtual instruments: open drum samplers and synths

**Summary:** No maintained open drum sampler fits our needs as a bundled plugin. sfizz (the
usual SFZ engine) was archived on 2026-06-21. DrumGizmo has no VST3/CLAP and its last release
was in 2022. Drumlabooh (GPL-3) is alive but has one maintainer. So the drum player is our
own Rust sampler reading SFZ kits (plan §12.3, tier 3), built 2026-11-19 with a 15.6 MB kit from
MuldjordKit3. For synths, Surge XT (GPL-3, VST3 +
CLAP on Windows and Linux) is the strongest open choice. Its factory-content licence and the
use of its name in a bundle are not stated anywhere we read (as of 2026-11-19). It is not
bundled: the owner listened to it playing the demo bass and found it doesn't sound good for
bass (2026-11-20); bass stays on our guitar engine. Since 2026-11-29 (#339, #383) it is
**downloaded for the user** from the Surge team's release, with its factory data beside it
(facts below, 2026-12-03). Into Taktloft's own plugin folder first; since 2026-12-11 (#510,
owner's decision) into the user's standard plugin folder, as all downloaded plugins will be.

**Used by:** `docs/PLAN.md` §12.3, §12.6, §1 (virtual instruments in M2, 2026-11-19)

**Related:** [drum-editors](drum-editors.md) (how drum editors enter hits); [guitar-pro-feature-gap](guitar-pro-feature-gap.md) (GP8's full feature set and what we lack), [sound-content-licences](sound-content-licences.md) (licences of the drum kits
and sample libraries), [plugin-formats-and-free-plugins](plugin-formats-and-free-plugins.md)
(Surge XT releases and Linux builds), [plugin-hosting](plugin-hosting.md) (how we host
CLAP/VST3)

## Findings

### Drum engines

- **sfizz** (BSD-2-Clause) and **sfizz-ui** (its plugins: VST3, LV2, AU; no CLAP) were both
  archived by their owner on 2026-06-21. We found no maintained fork. The code stays usable
  under BSD-2. **verified**: [sfizz](https://github.com/sfztools/sfizz),
  [sfizz-ui](https://github.com/sfztools/sfizz-ui), 2026-11-19
- **DrumGizmo**: LGPL-3; latest release 0.9.20 of 2022-09-08. Builds exist for LV2 and Linux
  VST, plus VST2 (VSTi) zips for Windows and macOS; no VST3 or CLAP. It reads its own XML kit
  format (multi-channel, velocity by "power"). **verified**:
  [wiki](https://drumgizmo.org/wiki/doku.php?id=getting_drumgizmo), 2026-11-19
- **Drumlabooh** (Peter Semiletov): GPL-3.0 (JUCE). Builds: LV2 and VST3 on Linux, VST3 on
  Windows. It loads its own kits, Hydrogen kits and SFZ. **verified**: licence and formats in
  [the repository](https://github.com/psemiletov/drumlabooh), 2026-11-19. Version 12.2 of
  2026-05-05. **reported**: KVR news
- **LSP Plugins** (Multisampler, Sampler): LGPL-3. Formats: CLAP, LV2, VST2, VST3. Windows
  builds are sold through a separate store since 2026-08 (**reported**); basic SFZ import in
  Multisampler (**reported**). **verified** (licence, formats):
  [download page](https://lsp-plug.in/?page=download), 2026-11-19
- **Rust:** `nidhi` 1.1.0 (GPL-3.0-only, 2026-03-29, 347 downloads) is a sample engine with
  SFZ/SF2 import. **verified**: crates.io API, 2026-11-19. `sofiza` 0.3.1 (2022-09-30) is an
  SFZ parser only. **reported**: crates.io search, 2026-11-19
- How other apps do it: Ardour and Mixbus ship their own LV2 set, and Harrison documents the
  AVL drum kits with an SFZ player. Zrythm sells installers with bundled plugins.
  MuseScore 4's Muse Sounds are a proprietary download through Muse Hub. **reported**:
  search summaries, 2026-11-19

### Synths (VST3/CLAP, Windows and Linux)

| Synth | Licence | Latest | Notes | Confidence |
|---|---|---|---|---|
| **Surge XT** | GPL-3 | 1.3.4, 2024-08-11 (nightlies to 2026-11) | VST3 + CLAP on Windows and Linux. Plugins-only download: 49.1 MB (Windows x64 zip; corrected 2026-12-03, 43 MB was too low), 97.3 MB (Linux tar.gz). README, FAQ and LICENSE say nothing about factory patches or wavetables, or about the name | verified: [releases](https://github.com/surge-synthesizer/releases-xt/releases), [FAQ](https://surge-synthesizer.github.io/faq), 2026-11-19 |
| Dexed (DX7) | GPL-3 (engine msfa Apache-2.0) | 1.1.0, 2026-10-31 | README names VST3 and CLAP; DX7 cartridges are of mixed origin | verified (licence, version) |
| Odin 2 | GPL-3 | stable on thewavewarden.com | README: VST3, CLAP, AU, LV2 | verified (licence) |
| OB-Xf (continues OB-Xd) | GPL-3 | 1.0.3, 2026-03-27 | Linux .deb 36.7 MB; Windows x64 asset not seen | verified (version) |
| Vital / Vitalium | GPL-3 source, but free presets may not be redistributed, the "Vital" name is reserved, and the public source is older than the product | — | not recommended | reported |
| Helm | GPL-3 | archived 2025-02-08 | dead | verified |
| Cardinal | GPLv3+, some artwork under other licences | 26.02, 2026-02-28 | ~1 GB per tarball | verified |

## Instruments without a good free sample set: simulation (2026-11-25)

For issue #97 (sound for every instrument GP8 plays). Which families have a shippable sample
library is in [sound-content-licences](sound-content-licences.md); where there is none, or
where a simulation is smaller and more playable, the options are our own DSP. All of this is
**unverified** design judgement (no prototype yet), except where marked:

- **Plucked and struck strings** (nylon, steel, harp, banjo, mandolin, sitar, koto, ukulele):
  the existing waveguide string engine ([guitar-physical-model](guitar-physical-model.md))
  with other bodies, excitations and tunings. Closest to what exists.
- **Electric and electronic keys:** FM (DX7-style) electric piano, additive drawbar organ with
  a rotary-speaker effect, subtractive synth for pads and leads: small, no samples, standard
  textbook DSP.
- **Bowed strings, winds, brass, voices:** physical modelling (bowed-string and bore/reed/lip
  models) is research-grade and sounds worse than good samples; use the CC0 samples
  (VS Chamber Orchestra CE, VCSL) and keep MuseScore General as fallback.
- **Percussion and mallets:** VCSL (CC0) covers most; modal synthesis for bells and chimes if a
  sample is missing.
- **Surge XT** (GPL-3.0, VST3 and CLAP) is not the bass (owner, 2026-11-20), but it is the
  one synth Taktloft downloads for the user on request or at install (#383, owner 2026-11-29).

Sample size is the real cost: the CC0 libraries are 3 to 5 GB as a whole; we would ship
reduced, SF3/FLAC-compressed subsets as downloads on demand, as the drum kit was reduced from
the original (15.6 MB zip).

## Dead ends

- The GitHub API was not available to the research session (2026-11-19). Licence files were
  read on github.com pages through a summarizing fetcher, so release dates and per-OS assets
  are partly missing
- `DISTRHO/Ninjas2` and `drumgizmo/drumgizmo` on GitHub: 404 (2026-11-19)
- Not researched: Hydrogen, Geonkick, Sitala, ACE Fluidsynth, Vaporizer2, Tunefish

## Our sampler (`crates/sampler`, built 2026-11-19)

- Design and the exact SFZ subset: [ADR 0006](../docs/adr/0006-virtual-instruments.md). Own
  code, no dependency on an SFZ engine; claxon, hound and flacenc for the audio files
  ([rust-crates](rust-crates.md)). Tests (synthetic WAV and FLAC kits) cover parser,
  layers, round robins, random ranges, chokes, polyphony, pitch (441 Hz within 0.1 %), gain,
  envelopes, loading from a folder, an .sfz and a zip; a counting-allocator test shows no
  allocation on the audio thread. **verified**: own tests, 2026-11-19.
- Debug build, 64 voices for 1,000 blocks of 128 frames: 0.23 s (4 shared cores).
  **verified**: own test, 2026-11-19.
- Positions are fixed point (32 fractional bits): that took the cost per voice-frame from
  15 ns to 10 ns (float positions converted twice per frame).
- Release build, 48 kHz, 128-frame blocks, 4 shared cores (load average 6),
  `audiocheck kit`, 2026-11-19, **verified**: 9.8-12.4 ns per voice-frame at 40, 80 and 140
  voices (stereo samples, cubic interpolation); a dense pattern (200 bpm 16th double kick, 16th
  ride, crash every bar, fills; 875 notes in 30 s, 29 voices at most) costs 1.1 % median and
  2.3-2.6 % p99 of a block, no allocation on the audio thread; peak -1.7 dBFS, -22.2 LUFS.
- Design finding: sfizz-style round robins count per key; a drummer alternating accents
  between two velocity layers would then hear only half of a layer's round robins. We count
  per velocity layer instead.

## The Taktloft Rock Kit (`tools/kitbuild`, built 2026-11-19)

Built from MuldjordKit3 (licence and contents: [sound-content-licences](sound-content-licences.md)).
All numbers **verified** (own build and measurements, 2026-11-19).

- Recipe: 15 microphone channels mixed to stereo (constant-power pans, snare bottom inverted,
  Trigger left out; values in `tools/kitbuild/src/recipe.rs`, chosen by reasoning, not yet by
  ear), 182 hits kept in 16 instruments (up to 8 velocity layers by `127 * (p/pmax)^0.5`, up
  to 4 round robins per layer; the source has fewer hits than layers x round robins for most
  instruments, so e.g. kick layers hold 2-3 hits), trimmed (onset -40 dB, tail -60 dB RMS,
  capped at 1-5 s, 50 ms or 400 ms fade), one gain (-5.1 dB) so the loudest hit peaks at -3 dBFS
  (headroom for +2 dB stand-ins), 16-bit TPDF dither, 44.1 kHz stereo FLAC (flacenc, LPC order
  12). 303 regions, 182 samples, 390.9 s.
- Size: **15.6 MB zip** (the plan estimated 53 MB for 530 s; this kit has 391 s and the quiet
  tails compress to ~23 % of 16-bit PCM), **69.0 MB decoded** in memory (17.2 M frames). FLAC
  bytes per instrument: kicks 0.53 MB each (17 s), snare 1.74 MB (47.9 s), hi-hats 0.46 and
  1.38 MB, toms 0.59-0.69 MB (20-24 s), cymbals 0.98-1.78 MB (23-38 s). Room for longer cymbal
  tails (the budget is 60 MB zip and 100 MB decoded).
- Load: 0.43-0.59 s on 4 cores (decoding 0.42-0.57 s) in a release build while other
  processes ran; ~1.1-1.9 s in a debug build.
- Build: ~8-10 s on 4 cores (the zip is 2.5 GB compressed); output **byte-identical** across
  builds and thread counts (SHA-256 `668b5cfc0de1f2d0bbf2f2be6853e1412ccebfbb8513f24136f05c07e71134ef`
  for the recipe of this date).
- Checks on the kit (`audiocheck kit`): snare peak rises with velocity (-20.1, -10.2, -6.3,
  -3.5 dBFS at 0.2, 0.5, 0.8, 1.0); eight equal hits give 6 different snare samples, 3 kick, 2
  closed hi-hat; a closed hit at 0.2 s removes the open hi-hat's ring completely (a 6 ms
  fade); a crash choke ends the crash.
- Stand-ins: rim shot = loudest 2 snare layers +2 dB; side stick = softest 2 snare layers
  -6 dB; pedal hi-hat = softest closed layers -6 dB; half-open = open hat with a 0.45 s decay;
  ride edge = loudest ride layers +2 dB; splash = crash +3 semitones, 1 s decay; high tom keys =
  toms +1.5 semitones. All to be judged by ear.

## Drums on the kit and instrument plugins as a track's sound (ADR 0006 steps 3-5, 2026-11-20)

All numbers **verified** (own measurements, release build, 48 kHz, blocks of 128 frames, shared
4-core machine, 2026-11-20).

- **KIT_GAIN = 0.33** (-9.6 dB): the demo song's drum track (kick, snare, hi-hat, crash) renders
  at -28.5 LUFS on the kit at gain 1.0 and -38.2 LUFS on the SoundFont's General MIDI kit, so the
  kit at 0.33 matches it (-38.2 / -38.2 LUFS; the kit's peak is -15.6 dBFS against -18.1). With
  the three guitars the demo mix measures -28.8 LUFS on the kit and -29.0 on the SoundFont.
  Measured on the demo song only; the private corpus and the fixtures `drum-tabs.gp` and
  `percussion-all.gp5` (which stay on the SoundFont: their coverage is 52 % and below 90 %) were
  not used. `audiocheck transport --demo --offline --track 3 --kit K` vs `--no-kit`.
- **Cost of the kit track:** 0.9-1.1 % median and 1.5-1.8 % 99th percentile of a 128-frame block
  over 40-70 s of the demo drums; the first block of a render can cost 120-130 % (cold pages, a
  one-off, not seen in the later ones). 0 allocations on the audio thread.
- **Coverage rule:** a drum track plays the kit automatically when the kit has the sounds of
  at least 90 % of its notes (by Guitar Pro articulation key); `drum-tabs.gp`, a catalog of
  every Guitar Pro percussion piece, covers 52 %.
- **Surge XT 1.3.4 as a track's instrument**, tested through the player
  (`audiocheck transport --demo --offline --track 2 --instrument "0=clap:Surge XT"`, and
  `vst3:`): the bass track of the demo song played on Surge XT's default patch renders at
  -23.8 LUFS (CLAP) and -23.9 LUFS (VST3), peak -6.2 and -7.6 dBFS, 0 allocations, median 1.3 %
  of a block. The notes reach the plugin (onsets at 0.04, 0.12, 0.14 s, as written). Source:
  `surge-xt-linux-1.3.4-pluginsonly.tar.gz`, 97,294,804 bytes, SHA-256
  `dd431b75f5fa197c4bffa6ca27ca46970f0a94c834119bb1db7decdeec4c28db`, from
  github.com/surge-synthesizer/releases-xt/releases/download/1.3.4/. It holds `Surge XT.clap`,
  `Surge XT.vst3`, `Surge XT.lv2` and the same for `Surge XT Effects`, as bundles to copy to
  `~/.clap` and `~/.vst3` (verified by extracting it, 2026-11-20).
- **Surge XT download** (#383; checked 2026-12-03; first for a private plugin folder, since #510
  for the user's standard one: the data lookup below works the same there, because the
  `SurgeXTData` folder stays beside the plugin in `Surge XT/`):
  - **1.3.4 is still the latest stable** (published 2024-08-11; GitHub API `releases/latest`
    of surge-synthesizer/releases-xt). Verified.
  - The API gives no SHA-256 for the assets (`digest: null`); there is only an MD5 list. So the
    pins below are our own downloads. Verified.
  - **Windows x64:** `surge-xt-win64-1.3.4-pluginsonly.zip`, 49,093,875 bytes, SHA-256
    `564e162c560af07ad4ed47fe1bfcd827cf97a575de30d06c48249aad2e7c35e6`. It holds
    `Surge XT.clap`, the `Surge XT.vst3` bundle, `Surge XT.exe`, `surge-xt-cli.exe` and the
    Effects variants, but **no factory data**. Verified by extracting it.
  - **Linux x64:** the same pluginsonly `.tar.gz` and SHA-256 as above; downloaded again
    2026-12-03, hash unchanged. Verified.
  - **Factory data** (patches, wavetables, skins, tunings): `surge-xt-portable-content-1.3.4.tar.gz`,
    252,763,750 bytes, SHA-256
    `7ed24822eab69f73101d8558222979b1bceb4882a780292bb7087309b7b101bd`, 5,036 entries, under
    `Surge Synth Team/SurgeXTData/`. Verified.
  - **Where the plugin looks for its data, on Windows and Linux:** a `SurgeXTData` folder beside
    the plugin binary or in any parent folder. On Linux, `SURGE_DATA_HOME` also overrides it.
    Otherwise it uses the system folders: `%PROGRAMDATA%\Surge XT`, `/usr/share/surge-xt`.
    Verified in `src/common/SurgeStorage.cpp` at tag `release-xt/1.3.4` and in the archive's
    README.txt.
  - So a private folder can hold `Surge XT.clap` next to `SurgeXTData/`, about 300 MB in all.
  - **Licences:**
    - Code: GPL-3.0 (the repository's LICENSE). Verified.
    - Factory content: it is in the same repository. No separate licence statement was found,
      so this is unverified. Since we download it from the Surge team's own release and don't
      redistribute it, this matters less.
    - VST2 and ASIO builds may not be redistributed (README); the pluginsonly CLAP and VST3 are
      neither.
    - No trademark or name-use policy was found (dead end: README and FAQ).
  - **Downloads** go from github.com to `release-assets.githubusercontent.com` or
    `objects.githubusercontent.com`, so redirects must be followed. Rate limits were not
    researched.
- **Install locations used in the handbook how-to** (standard, not looked up per product):
  VST3 `C:\Program Files\Common Files\VST3` and CLAP `...\CLAP` on Windows; `~/.vst3`,
  `~/.clap`, `/usr/lib/vst3`, `/usr/lib/clap` on Linux (the folders our scanner reads,
  `plugin-hosting.md`). **Unverified** and therefore not stated in the how-to: the exact Windows
  installer file names of Surge XT, whether Dexed, OB-Xf and Odin 2 offer both formats on both
  systems, the OB-Xf download URL, and where each commercial drum plugin installs. The how-to
  names the projects and says to check each project's page.
- **Instrument plugin behaviour in the player:** an instrument is loaded on the plugin host
  thread, parked while no graph runs and handed back by `Graph::take_instruments`; a plugin that
  fails to load leaves the track on its automatic sound; switching sound while the music plays
  restarts at the current bar (the graph is rebuilt, a plugin load takes as long as the plugin).
  Drum plugins get General MIDI notes on channel 10 without chokes; pitched tracks get channel 1.

## How loud a velocity is (measured 2026-12-23, #390)

The gain of a note struck at velocity *v* (0 to 1) is about *v* to a power that differs between
our sound sources. **verified** (own measurement or code):

| Source | Power | *p* (0.45) to *f* (0.75) |
|---|---|---|
| Bundled MuseScore General through our patched RustySynth, GM programs 0-119, keys 45, 57 and 69, RMS from 0.1 to 1 s | median 1.66 (half of them 1.62-1.80; 80 % 1.46-2.00) | 7.4 dB |
| The SoundFont 2 default (velocity to attenuation, 960 cB); CC 7 and CC 11 have the same curve | 2 | 8.9 dB |
| Our guitar and bass engine (`crates/guitar/src/string.rs`) | 1.3 | 5.8 dB |

Instrument plugins can do anything; the SoundFont default is the best guess. So a hairpin stays
a ramp in velocity, and each source turns it into its own gain.

The same measurement found the bundled pianos silent at velocities 57 and 58: the font's
modulators take the filter's resonance below 0 dB, where RustySynth's filter is unstable (#734,
fixed in our copy).

## Dynamics in Surge XT (2026-12-28, #829)

- **Velocity** changes the loudness only as far as the patch's **Amp Vel** slider is turned down: it "has
  no effect at the maximum position of 0 dB". **reported**:
  [manual, scene controls](https://surge-synth-team.org/surge-xt/manual/scene-controls/), 2026-12-28.
- **Expression (CC 11)** is one of the modulators; it does nothing until a patch routes it to a
  parameter. **reported**:
  [manual, modulation routing](https://surge-synth-team.org/surge-xt/manual/modulation-routing/), 2026-12-28.
- **Measured** (**verified**, 2026-12-29, 1.3.4 for Linux, CLAP and VST3 alike, through our player and
  plugin host): the start patch plays *ppp* to *fff*, a crescendo and a fade-in all at −19.9 dB. Its *Amp
  Vel* is 0 dB and Expression isn't routed. With *Amp Vel* at −24 dB the same song goes from −38.3
  (*ppp*) to −19.9 dB (*fff*); with Expression routed to *VCA Gain* (24 dB) crescendo and fade are heard.
- **Expression starts at 0 in Surge**, not at 127: until the first CC 11 comes, a patch with Expression on
  the gain plays 24 dB too soft. Since #834 we send full
  expression before the first note, which cures it. **verified** (same measurement).

## Open questions

- How do the kit's stand-ins and the mix sound? (Listen to `audiocheck kit --tour`.)
- Surge XT's factory content licence: no separate statement found (2026-12-03). It matters less
  because users download it from the Surge team's own release (#383), and we don't redistribute it.
- Dexed and OB-Xf: which Windows x64 VST3/CLAP files exist?

## Changelog

- 2026-11-19: created for M2 (drums and synths as virtual instruments; research by a
  subagent, sources above)
- 2026-11-19: our sampler (`crates/sampler`) built; section added
- 2026-11-19: the kit built and measured; sampler cost figures (fixed-point positions); summary
  updated
- 2026-11-20: drums on the kit (KIT_GAIN, coverage), instrument plugins as a track's sound
  (Surge XT tested through the player), install facts for the how-to; open question on the
  stand-ins and mix still open
- 2026-11-20: the owner's verdict on Surge XT for bass (not good; not bundled); summary and
  open question updated
- 2026-11-25: simulation options for instruments without a free sample set (issue #97)
- 2026-12-03: Surge XT download facts for #383: Windows asset, factory data, data-path lookup,
  hashes. The open question on its licence is corrected: Surge XT is now downloaded, not
  "not relevant"
- 2026-12-11: the download goes into the user's standard plugin folder instead of Taktloft's
  own (#510, owner's decision; reverses #383). Summary and the heading of the download facts
  updated; no new outside facts.
- 2026-12-23: how loud a velocity is on each of our sound sources (#390); the rest of the note
  unchecked since 2026-12-11.
- 2026-12-28: velocity and expression in Surge XT (#829). The rest not reviewed.
- 2026-12-29: dynamics in Surge XT measured (#829); it was only read in the manual before. The rest not reviewed.
