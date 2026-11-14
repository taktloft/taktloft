---
updated: 2026-11-14
area: sounds, legal
---

# Free sound content and engines: licences

**Summary:** Candidate drum kits, amp models, cabinet IRs and sound engines for the built-in
sound core, with the licences reported on 2026-11-08. Two drum kits are CC0 and one is CC-BY.
TONE3000 amp models and most free IR packs can't be shipped as things stand. None of these
licences has been checked against the actual licence file yet: do that before shipping
anything.

**Used by:** `docs/PLAN.md` §12.6 (shipped sounds), §8 (default sounds), spike S4,
[ADR 0002](../docs/adr/0002-audio-and-plugins.md) (MuseScore General in S3)

**Related:** [soundfont-sf3](soundfont-sf3.md) (MuseScore General's format, size and load
time), [plugin-formats-and-free-plugins](plugin-formats-and-free-plugins.md) (plugin and
SDK licences), [open-source-licences](open-source-licences.md) (Taktloft is GPL-3.0 since
2026-11-09: content must allow redistribution and commercial use, no NC/ND),
[nam-inference](nam-inference.md) (NAM inference libraries and their cost)

## Findings

All **reported** (licence as stated by the project or a search result), checked 2026-11-08,
unless marked otherwise.

**Engines and libraries**

- MuseScore General (General MIDI SoundFont, SF2 and SF3): MIT, version 0.2 of 13 May 2020,
  based on FluidR3Mono and FluidR3 (Frank Wen), adapted by S. Christian Collins; a few
  instruments from other authors. "The acknowledgements and copyright notices above must be
  included in any derivative work": shipping it means shipping that text (e.g. in the
  app's credits). **verified**: `MuseScore_General_License.md` on ftp.osuosl.org, 2026-11-10
- Neural Amp Modeler (NAM) core: MIT.
- `nam-rs` 0.4.0 (pure-Rust NAM inference): MIT. **verified**: crates.io and its repository,
  2026-11-11. In use since spike S4; details and the alternatives in
  [nam-inference](nam-inference.md).
- NAM's C++ core ships example models in `example_models/` (test fixtures such as
  `wavenet_a1_standard.nam`, `lstm.nam`, `A2.nam`; no gear named except two marked as a
  Darkglass Microtubes 900 v2 test capture). Fine for benchmarks; not amp sounds to ship.
  **verified**: the files' metadata, v0.6.0, 2026-11-11
- `sfizz` (the usual open-source SFZ engine): main repository archived in June 2026.
  **unverified**: search result only
- NVIDIA BigVGAN (neural vocoder): code MIT ("Copyright (c) 2024 NVIDIA CORPORATION"); the
  BigVGAN-v2 checkpoints (e.g. `bigvgan_v2_44khz_128band_512x`, 122 M parameters, 489 MB)
  are listed as MIT on their Hugging Face model card (metadata tag; no separate weights
  licence text). Used by the learned DI model on branch `neural-sound`; shipping it would
  mean shipping the MIT notice. **verified** for the code (LICENSE file), **reported** for the
  weights (card metadata), 2026-11-14; details in
  [neural-audio-generation](neural-audio-generation.md)

**Content**

| Content | Licence | Notes |
|---|---|---|
| Virtuosity Drums | CC0 | Strong acoustic kit, ~1.2 GB |
| Big Rusty Drums (Karoryfer) | CC0 | |
| MuldjordKit | CC-BY 4.0 | Rock kit; credit Lars Muldjord |
| Amp models from TONE3000 | Site-specific "T3K" licence | Redistribution unclear |
| Free cabinet IR packs | Mostly no redistribution allowed | A few are Creative Commons, e.g. one CC-BY-SA pack (name not recorded) |

## Open questions

- Read the licence file of each kit and engine above (MuseScore General done, 2026-11-10).
- Which IR pack is CC-BY-SA, and does share-alike affect anything we bundle it with?
- Is `sfizz` really archived, and is there an active fork?
- TONE3000: does the T3K licence allow bundling any models?

## Changelog

- 2026-11-08: candidates collected (recorded in `docs/PLAN.md` §12.6 v0.3)
- 2026-11-09: moved into the vault
- 2026-11-09: linked to open-source-licences after the GPL-3.0 decision
- 2026-11-10: MuseScore General licence verified from its licence file (spike S3)
- 2026-11-11: nam-rs licence verified; NAM example models noted (spike S4)
- 2026-11-11: nam-rs vs C++ core answered in nam-inference (same output; C++ 3–5× faster)
- 2026-11-14: BigVGAN-v2 vocoder licence (learned DI model, branch neural-sound)
