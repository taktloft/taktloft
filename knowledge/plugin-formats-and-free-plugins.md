---
updated: 2026-11-19
area: plugins, legal
---

# Plugin formats, SDK licences and free plugins

**Summary:** The VST3 and CLAP SDKs are MIT-licensed and the ASIO SDK is available under
GPLv3 or Steinberg's own licence, so all three fit Taktloft's GPL-3.0 licence. Six free plugins
are candidates for recommended downloads and the shippable test set; three of them are GPL,
which is fine now that the app itself is GPL.

**Used by:** `docs/PLAN.md` §4.2 (keeping the licence choice open), §8 (tech stack), §12.6
(recommended plugins, test sets), spike S3

**Related:** [plugin-hosting](plugin-hosting.md) (how we host them from Rust, S3 results),
[sound-content-licences](sound-content-licences.md) (licences of the sounds
and engines we would bundle), [open-source-licences](open-source-licences.md) (licence
compatibility, GPL hosts and plugins), [nam-inference](nam-inference.md) (NAM inference
libraries, what the built-in amp uses), [virtual-instruments](virtual-instruments.md) (open drum samplers and synths as instruments, M2)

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
| TONE3000 plugin | NAM player + tone library | MIT (**verified**: `tone-3000/tone3000-plugin` via GitHub API, 2026-11-16) | VST3, CLAP |
| AIDA-X | Amp model player | GPL-3.0+ | VST3, CLAP (Windows release files not checked) |
| Surge XT | Synth + effects | GPL-3.0 | VST3, CLAP |
| Dragonfly Reverb | Reverbs | GPL-3.0+ | VST3, CLAP |
| Airwindows Consolidated | Hundreds of effects | MIT | VST3, CLAP |

**Releases and Linux builds** (**verified**: GitHub releases API, 2026-11-10)

| Plugin | Latest release | Linux build |
|---|---|---|
| Surge XT | 1.3.4, 2024-08-11 (`surge-synthesizer/releases-xt`) | yes: VST3, CLAP, LV2 (`pluginsonly` tarball, 97 MB) |
| Airwindows Consolidated | rolling "DAWPlugin" release, build 2026-11-08 (`baconpaul/airwin2rack`), version 1.2026.313 | yes: VST3, CLAP, LV2 (zip, 33 MB) |
| Dragonfly Reverb | 3.2.10, 2023-04-23 (`michaelwillis/dragonfly-reverb`) | yes: VST3, CLAP, LV2, VST2 (four reverbs) |
| Neural Amp Modeler | v0.7.15, 2026-06-02 (`sdatkinson/NeuralAmpModelerPlugin`); v0.7.14 and v0.7.15 have no files attached on GitHub, v0.7.13 (2024-12-21) has Windows and macOS builds | no |

All three Linux builds load their shared libraries on Kali (no missing libraries in `ldd`)
and expose 14 plugins between them (7 CLAP, 7 VST3). **verified**: own check, 2026-11-10

**Getting a current NAM plugin on Windows** (checked 2026-11-13)

- NAM plugin v0.7.13 (the newest release with a Windows build) can't load A2
  `SlimmableContainer` models such as current TONE3000 captures: "Model config is an
  unsupported version 0.7.0". **verified**: Windows test session, 2026-11-13
- v0.7.15 updates NAM core to 0.5.3; core 0.5.3 and 0.6.0 both contain `NAM/container.cpp`
  (SlimmableContainer). **verified**: release notes and core repository via GitHub API,
  2026-11-13
- The README now sends people who want installers to "Gateway", a fork, at
  `https://neuralampmodeler.com/users`. **verified** (README text):
  [README](https://github.com/sdatkinson/NeuralAmpModelerPlugin), 2026-11-13
- Gateway on that page: one line ("The plugin behind the NAM revolution. Load and play
  snapshot models of your favorite gear."), a "Windows Installer" link to a Google Drive file
  named `Gateway-v1.0.1-win.zip` (a zip, not an installer), and a macOS link; footer
  "©2026 by Steven Atkinson". Not stated: release date, licence, source code, plugin
  formats, signing, A2 support, installed plugin name, whether downloading needs an account.
  The same page also offers "ParametricOD", a concept plugin. **verified** (page text):
  [neuralampmodeler.com/users](https://neuralampmodeler.com/users), 2026-11-13
- No Gateway source on GitHub: not among `sdatkinson`'s repositories, nothing found by a
  repository search for "Gateway NAM". **verified**: GitHub API, 2026-11-13
- The repository's "Build Native" workflow builds `main` about weekly; the 2026-11-10 run
  (`fee982a`, NAM core v0.6.0) has a `NeuralAmpModeler-win` artifact (18 MB, kept until
  2027-02-08), downloadable by a logged-in GitHub user. **verified**: GitHub API, 2026-11-13
- Dead end: a web search for a 0.7.15 Windows installer found only forks, KVR's 0.7.13
  listing and other NAM players (2026-11-13)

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
- Gateway: licence, source, A2 support, plugin name? Is it the plugin's successor for end
  users, and should our recommended-plugins list (plan §12.6) point to it?
- AIDA-X: are there Windows VST3 and CLAP release files?
- Which plugins does the band use (test set B)? Ask the drummer.

## Changelog

- 2026-11-08: plugin candidates collected (recorded in `docs/PLAN.md` §12.6 v0.3)
- 2026-11-09: moved into the vault, together with the SDK licence facts from plan §4.2 and §8
- 2026-11-09: SDK licences verified from licence files (ASIO still reported); GPL bundling question moot after the GPL decision
- 2026-11-10: release dates and Linux builds of the test-set-A plugins (spike S3)
- 2026-11-11: linked to nam-inference (spike S4)
- 2026-11-13: NAM 0.7.13 can't load A2 models; where to get a newer Windows build (Gateway, CI artifacts); what the Gateway page says (little)
- 2026-11-16: TONE3000 plugin licence verified (MIT); its tone licences are in sound-content-licences
- 2026-11-19: linked to virtual-instruments (M2 instrument research)
