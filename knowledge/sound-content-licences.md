---
updated: 2026-11-16
area: sounds, legal
---

# Free sound content and engines: licences

**Summary:** Candidate drum kits, amp models, cabinet IRs and sound engines for the built-in
sound core, with the licences reported on 2026-11-08. Two drum kits are CC0 and one is CC-BY.
TONE3000 amp models and most free IR packs can't be shipped as things stand. Checked against
the actual licence file: MuseScore General (MIT, shipped in the installers since 2026-11-16,
with its licence file) and nam-rs (MIT). The rest is still unchecked: do that before shipping
anything.

**Used by:** `docs/PLAN.md` §12.6 (shipped sounds), §8 (default sounds), spike S4,
[ADR 0002](../docs/adr/0002-audio-and-plugins.md) (MuseScore General in S3), the installers
(`apps/desktop/tauri.bundle.json`, `apps/desktop/licenses/`)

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
  instruments from other authors (Temple Blocks: Ethan Winer 2002; Drumline Cymbals: Michael
  Schorsch 2016). "The acknowledgements and copyright notices above must be included in any
  derivative work"; the file also carries FluidR3's README (contributor list) and the MIT
  text (COPYING). **verified**: `MuseScore_General_License.md` on ftp.osuosl.org, 2026-11-10,
  re-read 2026-11-16 (3,419 bytes, SHA-256 `5ad8d737…50b4b9`, unchanged since the mirror's
  2020-07-10 upload)
- How we meet that: the installers carry the licence file unchanged as
  `sounds/MuseScore_General_License.md` next to the SoundFont, plus `licenses/NOTICES.md`
  naming the authors (`apps/desktop/licenses/`, `tauri.bundle.json`). MIT asks only that the
  notice travel with copies; no attribution in the UI is required. **verified**: licence
  text, 2026-11-16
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
- An "About / credits" view in the app listing MuseScore General's authors would be friendly;
  the licence doesn't require it (the file in the installer is enough).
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
- 2026-11-16: MuseScore General licence re-read for the installers; how we ship its notice
