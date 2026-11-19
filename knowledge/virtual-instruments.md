---
updated: 2026-11-19
area: sounds, plugins
---

# Virtual instruments: open drum samplers and synths

**Summary:** No maintained open drum sampler fits our needs as a bundled plugin. sfizz (the
usual SFZ engine) was archived on 2026-06-21. DrumGizmo has no VST3/CLAP and its last release
was in 2022. Drumlabooh (GPL-3) is alive but has one maintainer. So the drum player is our
own Rust sampler reading SFZ kits (plan §12.3, tier 3), built 2026-11-19 with a 15.6 MB kit from
MuldjordKit3. For synths, Surge XT (GPL-3, VST3 +
CLAP on Windows and Linux) is the strongest open choice. Its factory-content licence and the
use of its name in a bundle are not stated anywhere we read (as of 2026-11-19).

**Used by:** `docs/PLAN.md` §12.3, §12.6, §17 ("Starting M2": virtual instruments)

**Related:** [sound-content-licences](sound-content-licences.md) (licences of the drum kits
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
| **Surge XT** | GPL-3 | 1.3.4, 2024-08-11 (nightlies to 2026-11) | VST3 + CLAP on Windows and Linux. Plugins-only download: 43 MB (Windows zip), 92.8 MB (Linux tar.gz). README, FAQ and LICENSE say nothing about factory patches or wavetables, or about the name | verified: [releases](https://github.com/surge-synthesizer/releases-xt/releases), [FAQ](https://surge-synthesizer.github.io/faq), 2026-11-19 |
| Dexed (DX7) | GPL-3 (engine msfa Apache-2.0) | 1.1.0, 2026-10-31 | README names VST3 and CLAP; DX7 cartridges are of mixed origin | verified (licence, version) |
| Odin 2 | GPL-3 | stable on thewavewarden.com | README: VST3, CLAP, AU, LV2 | verified (licence) |
| OB-Xf (continues OB-Xd) | GPL-3 | 1.0.3, 2026-03-27 | Linux .deb 36.7 MB; Windows x64 asset not seen | verified (version) |
| Vital / Vitalium | GPL-3 source, but free presets may not be redistributed, the "Vital" name is reserved, and the public source is older than the product | — | not recommended | reported |
| Helm | GPL-3 | archived 2025-02-08 | dead | verified |
| Cardinal | GPLv3+, some artwork under other licences | 26.02, 2026-02-28 | ~1 GB per tarball | verified |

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

## Open questions

- How do the kit's stand-ins and the mix sound? (Listen to `audiocheck kit --tour`.)
- Surge XT: under what licence are the factory patches and wavetables, and may an installer
  ship it under its own name? Ask the Surge Synth Team, or read the notes in `resources/data`.
- Dexed and OB-Xf: which Windows x64 VST3/CLAP files exist?

## Changelog

- 2026-11-19: created for M2 (drums and synths as virtual instruments; research by a
  subagent, sources above)
- 2026-11-19: our sampler (`crates/sampler`) built; section added
- 2026-11-19: the kit built and measured; sampler cost figures (fixed-point positions); summary
  updated
