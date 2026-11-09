---
updated: 2026-11-09
area: sounds, legal
---

# Free sound content and engines: licences

**Summary:** Candidate drum kits, amp models, cabinet IRs and sound engines for the built-in
sound core, with the licences reported on 2026-11-08. Two drum kits are CC0 and one is CC-BY.
TONE3000 amp models and most free IR packs can't be shipped as things stand. None of these
licences has been checked against the actual licence file yet: do that before shipping
anything.

**Used by:** `docs/PLAN.md` §12.6 (shipped sounds), §8 (default sounds), spike S4

**Related:** [plugin-formats-and-free-plugins](plugin-formats-and-free-plugins.md) (plugin and
SDK licences), [open-source-licences](open-source-licences.md) (Taktloft is GPL-3.0 since
2026-11-09: content must allow redistribution and commercial use, no NC/ND)

## Findings

All **reported** (licence as stated by the project or a search result), checked 2026-11-08,
unless marked otherwise.

**Engines and libraries**

- MuseScore General SF3 (General MIDI SoundFont): MIT.
- Neural Amp Modeler (NAM) core: MIT.
- `nam-rs`: a Rust port of NAM exists. Licence and maturity not recorded.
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

- Read the licence file of each kit and engine above.
- Which IR pack is CC-BY-SA, and does share-alike affect anything we bundle it with?
- `nam-rs`: licence, accuracy against the C++ core, CPU cost (spike S4).
- Is `sfizz` really archived, and is there an active fork?
- TONE3000: does the T3K licence allow bundling any models?

## Changelog

- 2026-11-08: candidates collected (recorded in `docs/PLAN.md` §12.6 v0.3)
- 2026-11-09: moved into the vault
- 2026-11-09: linked to open-source-licences after the GPL-3.0 decision
