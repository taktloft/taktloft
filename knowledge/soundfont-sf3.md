---
updated: 2026-12-11
area: sounds, formats
---

# SoundFonts: SF3 format and MuseScore General

**Summary:** SF3 is SF2 with Ogg Vorbis samples. `rustysynth` reads only SF2, so we decode
SF3 ourselves. MuseScore General SF3 (39.9 MB, MIT) decodes to 107.7 M frames (215 MB) in
about 1.9 s on 4 cores (0.95 s on 16 threads, ADR 0002), which is too slow to do on every
open; the app loads it in the background at start. Since 2026-11-16 the installers ship it,
fetched at build time and checked against a pinned SHA-256. Its 309 presets include 37 drum
kits and 52 variations of GM programs; its 92 "Expr." presets need CC 2, which rustysynth
ignores, so Taktloft hides them (#487). rustysynth 1.3.8 also discarded the font's modulators,
which the pianos need; Taktloft ships a patched copy (#505, ADR 0010).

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
- On Windows, Git for Windows' curl (7.78, OpenSSL with its own CA bundle) refused the mirror
  with "unable to get local issuer certificate", while Windows' `curl.exe` and Git's curl with
  `CURL_SSL_BACKEND=schannel` (Windows' certificate store) downloaded it. So `fetch-sounds.sh`
  uses Schannel under Git Bash. Whether the cause is the old bundle or a CA added by local
  software was not checked. **verified**: own test on the owner's Windows 11 machine, 2026-11-27
- The licence file says MIT, version 0.2 (13 May 2020), derived from FluidR3Mono and FluidR3
  (Frank Wen), and requires that its acknowledgements and copyright notices be included in
  any derivative work. Details in [sound-content-licences](sound-content-licences.md).
  **verified**: licence file, 2026-11-10

- Load in the installed app (`taktloft-desktop --check-sounds`, release build, read + decode
  + SF2 parse, 12 threads of a Ryzen 7 3800X in WSL2): 2.6–2.8 s in 7 runs, **with the
  machine fully busy** (load average ≈ 12 from parallel builds), so an upper bound; not
  comparable to the idle 1.9 s on 4 vCPUs. A debug build takes ~11 s (our crates
  unoptimized). **verified**: own measurement, 2026-11-16

### Pitch bend and expression in rustysynth

- `Synthesizer::process_midi_message(channel, 0xE0, lsb, msb)` sets a channel's pitch bend
  (14 bits, ±8192 → ±1 × the bend range); the default range is 2 semitones. RPN is honoured:
  CC 101/100 select the parameter, CC 6/38 (data entry coarse/fine) set it, and RPN 0 is the
  pitch-bend sensitivity in semitones and cents (RPN 1/2 fine and coarse tuning). A bend moves
  the pitch of every voice on the channel, already sounding ones too (applied per render block
  of 64 frames). **verified**: crate source (`channel.rs`, `synthesizer.rs`, `voice.rs`,
  rustysynth 1.3.8) and a test that renders key 60 bent 7 semitones with RPN 0 set to 12
  (`crates/synth`), 2026-11-20
- CC 11 (expression, coarse; fine is CC 43) scales the channel's gain: the gain is
  `(volume × expression)²`, so a factor `f` on the amplitude needs CC 11 = 127·√f.
  **verified**: crate source `voice.rs` (`channel_gain = ve * ve`) and a test (a CC 11 for
  amplitude 0.25 gives 1/16 of the energy), 2026-11-20
- All 16 channels exist; channel 9 (index) plays drum kits only when bank 128 is selected.
  **verified**: crate source, 2026-11-10 / 2026-11-20

### Presets by bank (MuseScore General 0.2)

- 309 presets: bank 0 the 128 General MIDI programs; bank 128 37 drum kits (Standard 0–7,
  Room 8–15, Power 16–19, Electronic 24, TR-808 25, Jazz 32–36, Brush 40–42, Orchestra Kit 48,
  marching kits 56–59, 95, 96); banks 1–51 144 more. **verified**: `audiocheck soundfont
  --presets`, 2026-12-10
- Of banks 1–51, 92 are "… Expr." presets (bank 17: 66, 18: 10, 21: 4, and 3 each in 26, 31, 41
  and 51); the other 52 are variations of a GM program in the same program slot:
  bank 8 (29, e.g. Mellow Grand Piano 8:0, 12-String Guitar 8:25, Church Bell 8:14), Mandolin
  16:25, Temple Blocks 1:115, and the orchestral string articulations in banks 20, 25, 30, 40,
  50 (Violins/Violins2/Violas/Celli/Basses Tremolo 44, Pizzicato 45, Fast 48, Slow 49).
  **verified**: same listing, 2026-12-10
- **"Expr." presets play like their bank-0 program in rustysynth.** Rendered with
  `audiocheck play --bank 17 --program P --offline` (riff, 6 s) for programs 19, 40, 52, 56,
  65, 73: sample for sample identical to bank 0; 18:21 identical to 8:21. rustysynth 1.3.8
  reads only the zone indexes of the modulator chunks and discards the modulators themselves
  (`soundfont_parameters.rs`; corrected 2026-12-11, this note said it parsed them), and doesn't
  handle CC 2, which MuseScore uses to shape these presets (MuseScore's use of CC 2 as reported
  in #487, not re-checked). Measured before the modulator patch (#505); controller-driven
  modulators such as CC 2 are still not applied, so the result should stand, unchecked since. So Taktloft hides them (`crates/player/src/presets.rs`, #487).
  **verified**: own measurement and crate source, 2026-12-10
- Some variations also render identical to bank 0 for the test riff (20:44 Violins Tremolo =
  0:44), likely the same samples in that range; Mellow Grand Piano 8:0 differs from 0:0.
  **verified** for those two pairs, 2026-12-10
- rustysynth adds 128 to a bank select on channel 10 (index 9), so a drum kit is selected
  there with CC 0 = 0 and the kit as program; sending 128 selects bank 256, which falls back
  to Standard (128:0) whatever the program. An unknown melodic bank falls back to the same
  program in bank 0. **verified**: crate source (`channel.rs` `set_bank`, `synthesizer.rs`
  note-on lookup) and a test (TR-808 renders unlike Standard), 2026-12-10

### Modulators: the grand piano (#505)

- **MuseScore General builds its pianos on modulators.** Preset 0:0 "Grand Piano" has 15
  preset zones. The instrument (`Piano MF-low` and its siblings) sets `initialFilterFc` to 6237
  cents (300 Hz); preset zones add `modEnvToFilterFc` of -2350 cents (the 75–107 velocity layer,
  i.e. about 77 Hz) or +900; modulators (note-on velocity, linear or convex, to
  `modEnvToFilterFc`, +6500…+12000 cents), (key number, amount from velocity, to
  `releaseModEnv` and `releaseVolEnv`, +1900…+2500 cents), (key number, bipolar, to
  `initialFilterFc`, ±1929 cents) and a velocity-to-attenuation curve of 700–800 cB (concave)
  open the sound again; the instrument's global zone replaces the default velocity-to-filter
  modulator (-2400 cents) with amount 0. **verified**: own parse of the `pdta` chunks of
  `MuseScore_General.sf3` (`pmod` 752 records, `imod` 1,004), 2026-12-11
- **Effect of ignoring them** (`synth` crate, key 60, no reverb): peak -35 dBFS at velocity 70,
  -51 at 80 (the layer with the 77 Hz filter), -25 at 110; a C major chord at velocity 0.65
  (mf): grand piano -47 dBFS, the other programs -18…-23; Electric Grand and Honky-tonk
  (0:2, 0:3) also affected. **verified**: own measurement, 2026-12-11
- **With the modulators applied** (patched rustysynth, ADR 0010): the chord peaks at -17.9
  (grand piano), -17.1 (bright), -17.4 (honky-tonk); median of all 128 programs -17.8, range
  -25…-10. Only 4 of 128 programs change by more than 3 dB (0, 1, 3 up by 23–30 dB; lead 87
  down by 3.5 dB). The grand piano's peak by velocity (key 60) rises from -57 at 10 to -15 at
  127 with one 2 dB step down at the 60/70 layer change. **verified**: own measurement,
  2026-12-11
- **What the spec says** (SF2.04 §8, from memory and checked against FluidSynth's behaviour as
  remembered, not re-read): a preset modulator adds to an identical instrument modulator and
  is added as new when there is none; a modulator in the instrument zone with the same source
  and destination as a default one replaces it; the concave curve is `-40/96 log10((127 - i) /
  127)`, which makes the default velocity-to-attenuation (960 cB) equal to rustysynth's
  built-in `40 log10(127 / v)` dB. **reported**
- rustysynth scales the attenuation generators by 0.4 ("Polyphone's implementation", also
  FluidSynth's "alternate attenuation scale"); the patch adds the attenuation *modulators*
  unscaled, as I understand FluidSynth does. **unverified** against FluidSynth

## Dead ends

- `MuseScore_General-License.md` (with a hyphen) does not exist on the mirror; the file is
  `MuseScore_General_License.md` (2026-11-10)

## Open questions

- Should Taktloft apply the SF2 default modulator "velocity to filter cutoff" (-2400 cents)?
  FluidSynth does, rustysynth doesn't; MuseScore General's pianos switch it off, other
  instruments in it might rely on it. Not judged by ear.
- An upstream pull request for the patch (would let us drop the vendored copy).

- How fast is decoding only the presets one song uses (7 programs for the benchmark song)?
- How long does loading the SF2 (~200 MB, no decoding) take, from disk?

## Changelog

- 2026-11-10: created during spike S3
- 2026-11-16: mirror files and SHA-256 for the installers; load time in the installed app
- 2026-11-20: pitch bend, RPN 0 and expression in rustysynth (M3-1, bends on SoundFonts)
- 2026-11-27: the download fails with Git for Windows' curl; Schannel works (build scripts)
- 2026-12-11: modulators and the grand piano (#505): cause, measurements before and after, the
  patch (ADR 0010); corrected the claim that rustysynth parses modulators
- 2026-12-10: presets by bank, "Expr." presets sound like plain ones in rustysynth (hidden), drum bank
  select on channel 10 (#487)
