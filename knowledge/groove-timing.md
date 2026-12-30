---
updated: 2026-11-21
area: audio
---

# Swing and groove timing

**Summary:** Published measurements support our swing range (50–75 %, triplet at 66.7 %) and
the size of our laid-back and pushed offsets (about 10–25 ms at 120 bpm). Swing ratios fall as
the tempo rises, so a fixed 66.7 % fits medium tempos best. We found no figures for funk or
hip-hop sixteenth swing, hi-hat accent patterns, a backbeat snare delay in ms, bossa or reggae.
Those template values stay chosen by ear.

**Used by:** `docs/PLAN.md` §12.2 (grooves); `crates/model/src/groove.rs`

**Related:** [playback-order](playback-order.md) (alphaTab plays swing only on exact eighth
pairs), [rock-songwriting](rock-songwriting.md) (syncopation and wanting to move)

## Findings

- Swing ratio is not constant across tempo: roughly linear for beat durations of 250–350 ms,
  levelling off near 2.2:1 (about 69 %) at slower tempos; tested about 100–240 bpm.
  **verified**: [Honing & de Haas 2008](https://mcg.uva.nl/mcg-2023/papers/honing-haas-2008.pdf),
  checked 2026-11-21
- Swing ratio falls with tempo (about 110–330 bpm); drummers swing above 2:1 at medium tempos,
  soloists below. **verified** (qualitative; exact figures only in plots):
  [Friberg & Sundström 2002](https://doi.org/10.1525/mp.2002.19.3.333),
  [KTH summary](https://www.speech.kth.se/music/performance/Texts/ensemble_swing.htm), checked
  2026-11-21
- Jazz swing ratios range from 1:1 to 3:1 by tempo and player; microtiming noise about σ 18.5 ms.
  **verified**: [Frieler et al., "Does it swing?"](https://arxiv.org/pdf/1904.03442), checked
  2026-11-21
- Shifting bass against drums by up to ±24 ms did not change groove ratings; shifting only the
  snare by ±8 to ±24 ms lowered them. **verified**:
  [Senn et al. 2017](https://frontiersin.org/articles/10.3389/fpsyg.2017.01709/pdf), checked
  2026-11-21
- Rock drummers' beat-to-beat deviations are about ±10–17 ms. **reported**:
  [Revue musicale OICRM 12(2)](https://revuemusicaleoicrm.org/vol12-n2/microtiming-tempo-variability-rock-drummers/),
  checked 2026-11-21
- Drummers asked to play laid-back or pushed also play the snare longer and the snare and
  hi-hat louder (no ms offsets found). **reported**: Câmara et al. 2020, Music Perception 38(1),
  [listing](https://duo.uio.no/bitstream/handle/10852/79965/MP3801_01_Camara.pdf), checked
  2026-11-21
- MPC swing runs from 50 % (straight) to 75 %, about 66 % being triplet feel; this is the same
  definition as ours. **reported**: [MusicRadar](https://www.musicradar.com/news/pioneers-j-dilla),
  checked 2026-11-21
- Ableton's groove pool has Base, Quantize, Timing, Random and Velocity (−100…+100) per groove
  and a global amount up to 130 %. Template names such as "Swing 16-55" (16th grid, 55 %) are not
  defined in the manual. **verified**: [Ableton manual](https://www.ableton.com/en/manual/using-grooves/);
  the name reading **reported**: [Ableton forum](https://forum.ableton.com/viewtopic.php?p=1797145),
  checked 2026-11-21

Our templates compared (2026-11-21): Shuffle (66.7 %) and HipHop (about 58 %) match the MPC
convention; LaidBack (+8…+20 % of a sixteenth) and Pushed (−8…−16 %) give about +10…+25 ms and
−10…−20 ms at 120 bpm, inside the measured ranges; Backbeat has no offset, in line with Senn's
finding that moving the snare alone hurts. Funk16ths, Bossa, Reggae and all velocity shapes
have nothing to compare against.

## Dead ends

- Full texts of Friberg & Sundström and of Câmara/Danielsen: paywalled or blocked; several PDFs
  unreadable (2026-11-21)
- Empirical Musicology Review (Frane 2017; snare delay in backbeats): blocked by a bot check
  (2026-11-21)
- Measured funk/hip-hop sixteenth swing, hi-hat accent profiles, Logic's swing scale and the
  often quoted J Dilla "54 % / 62 %": nothing citable found (2026-11-21)

## Open questions

- A tempo-dependent swing default (about 70 % up to 120 bpm, falling towards 60 % at 200 bpm)?
  The interpolation is ours, not from a source.
- Offsets in ms instead of a share of the grid step, so laid-back feel doesn't grow at slow
  tempos? No source either way; owner's ear.

## Changelog

- 2026-11-21: created (M3 gap: groove templates had been chosen by ear; compared with published
  measurements)
