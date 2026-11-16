---
updated: 2026-11-16
area: sounds, formats
---

# SoundFonts: SF3 format and MuseScore General

**Summary:** SF3 is SF2 with Ogg Vorbis samples. `rustysynth` reads only SF2, so we decode
SF3 ourselves. MuseScore General SF3 (39.9 MB, MIT) decodes to 107.7 M frames (215 MB) in
about 1.9 s on 4 cores (0.95 s on 16 threads, ADR 0002), which is too slow to do on every
open; the app loads it in the background at start. Since 2026-11-16 the installers ship it,
fetched at build time and checked against a pinned SHA-256.

**Used by:** [ADR 0002](../docs/adr/0002-audio-and-plugins.md), `docs/PLAN.md` §8, §12.3, §12.6,
`apps/desktop/scripts/fetch-sounds.sh` (download and hash for the installers)

**Related:** [sound-content-licences](sound-content-licences.md) (licences of sound content),
[rust-crates](rust-crates.md) (rustysynth, lewton), [tauri-webview](tauri-webview.md)
(installers and where they put resources)

## Findings

### Format

- In an SF3, a compressed sample has bit `0x10` set in its `shdr` sample type; its `start`
  and `end` are byte offsets of an Ogg Vorbis stream in the `smpl` chunk, and its loop start
  and end count frames from the start of the decoded sample. **verified** for MuseScore
  General: decoding all 1,246 samples with that reading puts every loop point inside its
  sample (own measurement, `audiocheck soundfont`, 2026-11-10); the format rule itself is
  from memory of MuseScore's and FluidSynth's SF3 code, not re-read this session
- Every SF2 sample must be followed by at least 46 zero frames; the `shdr` list ends with a
  terminal "EOS" record. **reported**: SF2 spec as remembered; rustysynth also skips the last
  record
- rustysynth 1.3.8 rejects SF3 (`SoundFontError::UnsupportedSampleFormat`, "SoundFont3 is not
  yet supported") by checking for `OggS` at the start of the sample data. Its synthesizer
  needs all samples as one `Vec<i16>` in memory. **verified**: crate source, 2026-11-10

### MuseScore General

- `MuseScore_General.sf3`: 39.9 MB, 309 presets, 1,246 samples, all Vorbis; decoded 107.7 M
  frames = 215 MB as 16-bit. **verified**: own measurement, 2026-11-10
- Decoding with `lewton` on 4 threads (KVM VM, 4 vCPUs of a Ryzen 7 3800X): 1.89–1.91 s;
  the whole load including SF2 parsing 1.95–1.98 s. **verified**: own measurement, 2026-11-10
- Download: `https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/` has
  `MuseScore_General.sf2`, `.sf3`, `_Changelog.md`, `_License.md`, `_Readme.md`,
  `_Sample_Sources.csv` and `VERSION` (`0.2.0`); all dated 2020-07-10 (VERSION 2020-07-08),
  so the files are stable. **verified**: directory listing, 2026-11-10 and 2026-11-16
- `MuseScore_General.sf3`: 39,900,972 bytes, SHA-256
  `5b85b6c2c61d10b2b91cddd41efcce7b25cd31c8271d511c73afafbef20b6fa3` (pinned in
  `apps/desktop/scripts/fetch-sounds.sh`); the copy used in S3 has the same hash.
  **verified**: own download, 2026-11-16
- The licence file says MIT, version 0.2 (13 May 2020), derived from FluidR3Mono and FluidR3
  (Frank Wen), and requires that its acknowledgements and copyright notices be included in
  any derivative work. Details in [sound-content-licences](sound-content-licences.md).
  **verified**: licence file, 2026-11-10

- Load in the installed app (`taktloft-desktop --check-sounds`, release build, read + decode
  + SF2 parse, 12 threads of a Ryzen 7 3800X in WSL2): 2.6–2.8 s in 7 runs, **with the
  machine fully busy** (load average ≈ 12 from parallel builds), so an upper bound; not
  comparable to the idle 1.9 s on 4 vCPUs. A debug build takes ~11 s (our crates
  unoptimized). **verified**: own measurement, 2026-11-16

## Dead ends

- `MuseScore_General-License.md` (with a hyphen) does not exist on the mirror; the file is
  `MuseScore_General_License.md` (2026-11-10)

## Open questions

- How fast is decoding only the presets one song uses (7 programs for the benchmark song)?
- How long does loading the SF2 (~200 MB, no decoding) take, from disk?

## Changelog

- 2026-11-10: created during spike S3
- 2026-11-16: mirror files and SHA-256 for the installers; load time in the installed app
