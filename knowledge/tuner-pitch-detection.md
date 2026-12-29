---
updated: 2026-12-29
area: audio
---

# Hearing the strings of a guitar for the tuner

**Summary:** Hearing several strings at once means fitting all their notes together; the Rust pitch
crates found hear one note at a time, so the tuner (#202) has its own detector (crate `tuner`),
which uses the known tuning. With generated strings it is within about 2 cents. No real instrument
has been measured yet.

**Used by:** crate `tuner`, #202

**Related:** [audio-devices-and-latency](audio-devices-and-latency.md) (the input device),
[string-synthesis-research](string-synthesis-research.md) (how strings decay and are stiff)

## Findings

- Fitting all notes together by nonlinear least squares is the maximum-likelihood estimate in white
  noise. **reported**: [Christensen et al. 2008](https://vbn.aau.dk/ws/files/62680311/esp2008mpitch.pdf)
  and [ICASSP 2007](https://vbn.aau.dk/ws/files/62684773/icassp2007.pdf), checked 2026-12-25
- Stiff strings have overtones sharper than whole multiples, which the fit has to allow for.
  **reported**: [Barbancho et al.](https://riuma.uma.es/bitstreams/89ab6cc3-f197-4c4e-8876-e44e5fc87905/download),
  [Elvander's thesis](https://lup.lub.lu.se/search/files/26854757/thesis_FilipElvander.pdf), checked 2026-12-25
- Rust crates, all one note at a time: pitch-detection 0.3.0 (MIT/Apache-2.0), pitch-estimate, pyin
  1.2.0, pyin-rs 0.1.0, autopitch 0.1.0 (MIT). **reported**: docs.rs, checked 2026-12-25
- A hardware polyphonic tuner states ±1 cent for all strings and ±0.5 for one. **reported**:
  [Sound on Sound, PolyTune](https://www.soundonsound.com/reviews/tc-electronic-polytune), checked 2026-12-25
- Our detector with generated strings, 13 tunings: at most 0.44 % of the values shown are more than 2
  cents off, the worst 2.1 cents. **verified**: measured 2026-12-25 (`crates/tuner/tests/accuracy.rs`)
- Listening for all strings, our detector also shows those that only ring along: with the others at a
  tenth of the level of the string that is played, never that one alone (0 of 39 strings in 7 tunings).
  Looking for one fundamental (`crates/tuner/src/one.rs`, #827) it is right for all 39, also with the
  lows below 300 Hz weakened; at a fifth of the level for 36. **verified**: own measurement with
  generated strings, 2026-12-29
- A very stiff string (3e-4) can make a fit settle on the wrong stiffness: 1 of 1008 generated single
  strings was 5 cents off. Trying other stiffnesses where the partials don't line up cures it (all
  within 1.5 cents, also 1,500 random ones). **verified**: own measurement, 2026-12-29
- cpal 0.18.2 has `PermissionDenied`, and ALSA maps to it; WASAPI's "access denied" becomes
  `BackendError`, so on Windows a blocked microphone looks like any other error. **verified**: cpal's
  source, 2026-12-25
- Windows has a separate switch, "Let desktop apps access your microphone". **reported**:
  learn.microsoft.com answers, checked 2026-12-25

## Dead ends

- A string exactly at 50 or 60 Hz can't be told from mains hum, and one whose notes all lie in
  another string's overtones can't be told from those: the tuner shows nothing for them (2026-12-25)

## Open questions

- Accuracy with a real guitar and bass through an interface and a microphone: on the checklist
  `docs/testing/m06/05b-tuner.md`

## Changelog

- 2026-12-25: created (research and measurements for the tuner, #202)
- 2026-12-29: one string at a time (#827); note reviewed, the rest is as of 2026-12-25
