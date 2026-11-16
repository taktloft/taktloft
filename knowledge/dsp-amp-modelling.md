---
updated: 2026-11-16
area: sounds, audio
---

# DSP guitar amp modelling (sources for the built-in amp)

**Summary:** The built-in amp (`crates/amp/src/builtin`) follows Guitarix's published circuit
models (GPL-2.0-or-later, ported under GPL-3.0-or-later) for the 12AX7 stage and tone stack
component values, and Yeh/Smith's tone stack paper. Cabinets are three Guitarix IRs; the CC0
Freesound 4x12 IR is licence-checked but not downloadable without a login.

**Used by:** `docs/PLAN.md` §12.6 and "Starting M1" step 8,
[ADR 0005](../docs/adr/0005-guitar-sound.md) "Built-in amp"

**Related:** [sound-content-licences](sound-content-licences.md), [nam-inference](nam-inference.md),
[open-source-licences](open-source-licences.md)

## Findings

- Guitarix `tube_transfer.py` tabulates a common-cathode 12AX7 stage with Norman Koren's triode
  equation plus a grid-current law (Virtual Air Guitar project); `guitarix.lib` `tubestageF`
  adds the cathode bypass lowpass. Copyright 2009-2011 Meyer, Warden, Degert, Shorthose.
  **verified**: Guitarix source tree (github.com/brummer10/guitarix), read 2026-11-16
- Tone stack: D. T. Yeh, J. O. Smith, "Discretization of the '59 Fender Bassman Tone Stack",
  DAFx-06, third-order filter, bilinear transform; Guitarix `tonestack.dsp` holds the
  component values per amp (from the CAPS plugin). Needs f64 coefficients. **verified**: same
  source, 2026-11-16
- Guitarix cabinet data (`cab_data.cc`: 1x12, 2x12, 4x12, AC30, Bassman, Princeton, Twin) is
  GPL-2.0-or-later, (c) 2012 Meyer, Degert, Shorthose, Poskitt. **verified**: file header,
  2026-11-16
- Freesound 618897 "Cabinet IR BG412S Godmode DV77+V30 Mix" (jesterdyne) is CC0 1.0.
  **verified**: sound page, 2026-11-16. Its lossless download redirects to the login page;
  only lossy previews are public.
- Our measurements (`tonecheck ampcheck`, 2026-11-16): see ADR 0005 "Built-in amp".

## Dead ends

- Downloading the Brutal BG412S WAV without a Freesound login (2026-11-16): 302 to login;
  lossy previews are unfit as an IR.

## Open questions

- Do the owner's ears accept the presets? (listening WAVs rendered 2026-11-16)
- A CC0 4x12 for the closed-back high-gain sound: needs a Freesound login to fetch.

## Changelog

- 2026-11-16: created (built-in amp provenance)
