---
updated: 2026-12-13
area: legal
---

# Open-source licences: compatibility, related projects, contributions

**Summary:** GPLv3 can absorb almost the whole Rust ecosystem (MIT, BSD, ISC, Zlib, Apache-2.0,
MPL-2.0), and GPLv3 §13 explicitly allows combining GPLv3 and AGPLv3 code, so a GPL app with an
AGPL server sharing the same crates is legal. MuseScore is **GPL-3.0-only**, TuxGuitar is
**LGPL**, alphaTab is **MPL-2.0**, so with a GPLv3 app all three can be reused. VST3, CLAP, clack
and NAM core are MIT; ASIO has a GPLv3 option since Oct 2025. A GPL host may load proprietary
plugins in the view of the Ardour developers. A CLA keeps the right to relicense but draws
criticism (Element 2023); a DCO is the low-friction alternative. `reuse lint` (REUSE 3.3) checks
that every file has a copyright and a licence; vendored code needs `REUSE.toml` rules.

**Used by:** `docs/PLAN.md` §4 (licence decision), §3.7, §12.6

**Related:** [plugin-formats-and-free-plugins](plugin-formats-and-free-plugins.md) (plugin and SDK
licences), [sound-content-licences](sound-content-licences.md) (content licences),
[documentation-tooling](documentation-tooling.md) (docs licence CC-BY-4.0, tool licences),
[rust-crates](rust-crates.md) (licences of the crates in use), [gp-file-format](gp-file-format.md)
(alphaTab as the format reference),
[music-fonts](music-fonts.md) (the OFL fonts we bundle), [ui-tooling](ui-tooling.md) (npm licences),
[nam-inference](nam-inference.md) (licences of the NAM inference libraries)

## Findings

### Licence texts and compatibility

- **GPLv3 §13** grants permission to "link or combine any covered work with a work licensed under
  version 3 of the GNU Affero General Public License into a single combined work"; the AGPL's
  network clause then applies to the combination. **verified**:
  [gpl-3.0.txt](https://www.gnu.org/licenses/gpl-3.0.txt), 2026-11-09
- **AGPLv3 §13:** whoever *modifies* the program and lets users interact with it over a network
  must offer those users the Corresponding Source of that version. **verified**:
  [agpl-3.0.txt](https://www.gnu.org/licenses/agpl-3.0.txt), 2026-11-09
- **Apache-2.0** is compatible with GPLv3, not with GPLv2. Apache code can go into a GPLv3 project,
  not the reverse. **verified**: [Apache: GPL compatibility](https://www.apache.org/licenses/GPL-compatibility),
  [FSF licence list](https://www.gnu.org/licenses/license-list.html), 2026-11-09 (via search summary)
- **MPL-2.0** is GPL-compatible unless a file carries the "Incompatible With Secondary Licenses"
  notice (Exhibit B). **verified**: MPL-2.0 text in alphaTab's LICENSE, 2026-11-09

### Licences of related projects

| Project | Licence | Source, checked 2026-11-09 |
|---|---|---|
| MuseScore Studio | **GPL version 3 only** (no "or later"); fonts under GNU FreeFont with a font exception | **verified**: [LICENSE.txt](https://raw.githubusercontent.com/musescore/MuseScore/main/LICENSE.txt) |
| TuxGuitar | "GNU Lesser General Public License" (version not stated in README) | **verified**: [README](https://github.com/helge17/tuxguitar); version still to check |
| alphaTab (reads GP3–GP8) | **MPL-2.0** | **verified**: [LICENSE](https://github.com/CoderLine/alphaTab/blob/develop/LICENSE) |
| VST3 SDK | **MIT**, © 2026 Steinberg | **verified**: [vst3sdk LICENSE.txt](https://github.com/steinbergmedia/vst3sdk/blob/master/LICENSE.txt) |
| CLAP | **MIT** | **verified**: [clap LICENSE](https://github.com/free-audio/clap/blob/main/LICENSE) |
| clack (Rust CLAP) | MIT (LICENSE-MIT present) | **verified**: [clack](https://github.com/prokopyl/clack) |
| NeuralAmpModelerCore | **MIT** | **verified**: [LICENSE](https://github.com/sdatkinson/NeuralAmpModelerCore/blob/main/LICENSE) |
| Eigen (NAM core's maths library) | **MPL-2.0** ("primarily"; a few files BSD/Apache/MINPACK, one LGPL-derived sparse solver NAM doesn't use): GPL-compatible | **verified**: `COPYING.README` and `COPYING.MPL2` in NAM core v0.6.0's submodule, 2026-11-11 |
| JUCE | modules dual-licensed **AGPLv3** or commercial JUCE 9 licence | **verified**: [JUCE LICENSE.md](https://github.com/juce-framework/JUCE/blob/master/LICENSE.md) |
| ASIO SDK | dual: Steinberg proprietary **or GPLv3**, announced 2025-10-15 (with OBS partnership) | **reported**: [heise](https://heise.de/-10963451), [CDM](https://cdm.link/open-steinberg-vst3-and-asio/), [Steinberg press release PDF](https://ocl-steinberg-live.steinberg.net/_storage/asset/808575/storage/master/Press%20Release%20-%202025-10-15%20-%20OBS%20Partnership-%20EN.pdf) |

### Plugins and the GPL

- Ardour (GPL-2.0-or-later) states in its COPYING a "Plugin Clarification": plugins loaded through
  a third-party API (VST, AudioUnits, LV2, LADSPA, CLAP) have no derivative relationship with the
  host, so Ardour may load arbitrarily licensed plugins. It is the developers' understanding, not a
  court ruling. **verified**: [Ardour COPYING](https://github.com/Ardour/ardour/blob/master/COPYING), 2026-11-09
- Ardour's old problem with VST was Steinberg's former SDK licence, not the GPL. **reported**:
  [Ardour manual, VST plugins](https://git.ardour.org/ardour/livetrax/raw/commit/04db4c788c8bf5070eb13b9165277ea81ab50070/manual/xml/vst_plugins.xml),
  2026-11-09. Since VST3 SDK 3.8 is MIT, this no longer applies.

### REUSE: checking every file's licence

All **verified** by running it in this repository, 2026-12-13.

- The FSFE tool `reuse` 6.3.0 checks REUSE Specification 3.3: every file has copyright and
  `SPDX-License-Identifier` information, and every licence used has its text in `LICENSES/`.
  `reuse download <id>` fetches the texts from the SPDX list (works through the cloud proxy).
- The information comes from the file's own header, a `<file>.license` next to it, or
  `REUSE.toml` annotations. `precedence = "closest"` only fills gaps; `"override"` wins over the
  file's own header (for the few files in a vendored tree that differ from the rest); the last
  matching annotation counts. Files named `LICENSE*` or `COPYING*` and files ignored by git are
  skipped.
- Text that looks like a licence tag (a string literal in code that writes headers, or a note
  quoting one: the tag name, a colon, then an identifier) is read as the file's licence and can
  be an invalid expression; wrap it in `REUSE-IgnoreStart` and `REUSE-IgnoreEnd` comments, or
  rephrase it.
- Ubuntu 24.04's pip is externally managed: install with `pipx` (apt package, 1.4.3).
- Eigen 3.5.0 as vendored (415 files kept): 348 name MPL-2.0 in the header, 45 (mostly
  `InternalHeaderCheck.h`) have no header, 21 are Intel's LAPACKE/BLAS/MKL wrappers under
  3-clause BSD, `Core/arch/Default/BFloat16.h` is Apache-2.0 (TensorFlow), and `Half.h` and
  `Geometry/AlignedBox.h` are MPL-2.0 plus BSD-style code. Counted by grepping the headers.
- The CI step uses `fsfe/reuse-action@v5`: **unverified**, not run yet.

### App stores

- Apple removed VLC for iOS in January 2011 after a VLC developer complained that the App Store
  terms (DRM, usage rules) conflict with the GPL. **reported**:
  [TechSpot](https://www.techspot.com/news/41908-apple-removes-vlc-app-from-app-store-gpl-to-blame.html),
  [Heather Meeker](https://heathermeeker.com/2011/01/09/gpl-apps-pulled-from-iphone-store/), 2026-11-09.
  VLC returned in 2013 after relicensing to a more permissive licence (**unverified**, one source).
- Microsoft Store policy on GPL apps: not found (see dead ends).
- Why the App Store clashes with the GPL, from the GPLv3 text: §10 "You may not impose any
  further restrictions on the exercise of the rights granted"; §6 requires "Installation
  Information" for User Products (what is needed to install modified versions on the device).
  Apple's store terms add usage rules (DRM, device limits) and iOS limits installing modified
  builds. **verified** (GPL text: [gpl-3.0.txt](https://www.gnu.org/licenses/gpl-3.0.txt),
  2026-11-09); Apple's current terms **not read**.
- A copyright holder is not bound by their own licence: an app made only of the owner's code can
  be published anywhere. The conflict arises with GPL code from others (contributors, MuseScore).
  **unverified** as legal advice; standard reading of copyright licensing.

### Contributions: CLA vs DCO

- **DCO** (Developer Certificate of Origin, Linux Foundation 2004): a `Signed-off-by` line per
  commit certifying the right to contribute under the project's licence; enforceable on GitHub
  with the DCO app. No relicensing right. **reported**:
  [opensource.com](https://opensource.com/article/18/3/cla-vs-dco-whats-difference),
  [CERN OSPO](https://ospo.docs.cern.ch/recommendations/CLAs-and-DCOs), 2026-11-09
- **CLA**: a separate agreement granting the project licence (or copyright) rights, which allows
  relicensing and dual licensing. Chef (2016) and GitLab (2017) moved from CLA to DCO to reduce
  friction. **reported**: same sources, 2026-11-09
- **Element/Synapse (Nov 2023):** relicensed from Apache-2.0 to AGPLv3 and required a CLA so it
  could sell AGPL exceptions; criticised by the community and the FSF for enabling a later
  proprietary relicence; Element later added a CLA clause promising to keep distributing under an
  OSI licence. **reported**: [Element blog](https://element.io/blog/element-to-adopt-agplv3/),
  [The Register](https://www.theregister.com/2023/11/06/element_moves_to_agplv3), 2026-11-09

## Dead ends

- `raw.githubusercontent.com/musescore/MuseScore/master/...` 404s: the default branch is `main`.
  (2026-11-09)
- The ASIO SDK is not on Steinberg's GitHub organization (checked the org's repo list); it is a
  download from steinberg.net, so its licence file was not read. (2026-11-09)
- Search for the Microsoft Store's GPL policy returned nothing. (2026-11-09)

## Open questions

- Read the ASIO SDK licence file in the download; which TuxGuitar LGPL version (2.1 or 3)?
- Microsoft Store and GPL (only matters if we ever want the Store; direct download is the plan).
- Apple's current App Store terms; whether EU alternative app distribution (Digital Markets Act)
  avoids the conflict.

## Changelog

- 2026-11-09: created (licence decision after choosing open source + hosting, PLAN §4)
- 2026-11-09: App Store conflict explained from the GPLv3 text
- 2026-11-09: linked to documentation-tooling
- 2026-11-09: linked rust-crates and gp-file-format (spike S0)
- 2026-11-11: links to the notes of spike S2
- 2026-11-11: linked to nam-inference (spike S4)
- 2026-11-11: Eigen's licence (spike S4)
- 2026-12-13: REUSE section (#254); summary and `updated` brought current
