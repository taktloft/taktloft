---
updated: 2026-11-09
area: plugins, legal
---

# Plugin formats, SDK licences and free plugins

**Summary:** The VST3 and CLAP SDKs are MIT-licensed and the ASIO SDK is available under
GPLv3 or Steinberg's own licence, so all three fit Taktloft's GPL-3.0 licence. Six free plugins
are candidates for recommended downloads and the shippable test set; three of them are GPL,
which is fine now that the app itself is GPL.

**Used by:** `docs/PLAN.md` §4.2 (keeping the licence choice open), §8 (tech stack), §12.6
(recommended plugins, test sets), spike S3

**Related:** [sound-content-licences](sound-content-licences.md) (licences of the sounds
and engines we would bundle), [open-source-licences](open-source-licences.md) (licence
compatibility, GPL hosts and plugins)

## Findings

**SDKs**

- VST3 SDK: MIT (licence file © 2026 Steinberg). **verified**:
  [vst3sdk LICENSE.txt](https://github.com/steinbergmedia/vst3sdk/blob/master/LICENSE.txt), 2026-11-09
- CLAP: MIT; usable from Rust through `clack` (also MIT). **verified**: licence files, 2026-11-09;
  details in [open-source-licences](open-source-licences.md)
- ASIO SDK: GPLv3 or Steinberg's proprietary licence, since 2025-10-15. **reported**: press
  coverage, 2026-11-09; sources in [open-source-licences](open-source-licences.md)

**Free plugins** (**reported**, checked 2026-11-08)

| Plugin | Type | Licence | Windows formats |
|---|---|---|---|
| Neural Amp Modeler | Amp model player | MIT | VST3 |
| TONE3000 plugin | NAM player + tone library | Open source; exact licence not identified | VST3, CLAP |
| AIDA-X | Amp model player | GPL-3.0+ | VST3, CLAP (Windows release files not checked) |
| Surge XT | Synth + effects | GPL-3.0 | VST3, CLAP |
| Dragonfly Reverb | Reverbs | GPL-3.0+ | VST3, CLAP |
| Airwindows Consolidated | Hundreds of effects | MIT | VST3, CLAP |

**Hosting and licensing**

- Whether a closed-source app may bundle GPL plugins that load into its own process is legally
  unclear. **unverified**: our own assessment. Moot since 2026-11-09: Taktloft is GPL-3.0
  (PLAN §4), so GPL-3.0 plugins can be bundled.
- A GPL host may load proprietary plugins, in the view of the Ardour developers ("Plugin
  Clarification" in Ardour's COPYING). **verified** (as their stated position): see
  [open-source-licences](open-source-licences.md)
- The plugins that break hosts most often are commercial ones: copy protection, large editor
  windows, and drum instruments with many separate outputs (kick, snare, toms to their own
  mixer channels). **unverified**: general experience, no source recorded

## Open questions

- Read the ASIO SDK licence file (download from steinberg.net) and the licence file of every
  plugin above.
- TONE3000 plugin: which licence exactly?
- AIDA-X: are there Windows VST3 and CLAP release files?
- Which plugins does the band use (test set B)? Ask the drummer.

## Changelog

- 2026-11-08: plugin candidates collected (recorded in `docs/PLAN.md` §12.6 v0.3)
- 2026-11-09: moved into the vault, together with the SDK licence facts from plan §4.2 and §8
- 2026-11-09: SDK licences verified from licence files (ASIO still reported); GPL bundling question moot after the GPL decision
