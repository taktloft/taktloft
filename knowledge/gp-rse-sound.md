---
updated: 2026-12-05
area: formats, sounds
---

# Guitar Pro's sound data (RSE): sounds, effect chains, pickups, mixer

**Summary:** Each Guitar Pro track names the sound Guitar Pro's engine (RSE) plays: a sound bank
and pickup setting, up to six effects (amp, stomps, studio) with parameters 0–1, and mixer start
values (pan, volume). `.gp` stores them in the track's `Sounds` and `RSE/ChannelStrip`; `.gpx`
in the track `RSE`; `.gp5` in a 64-channel table and a 16-byte RSE bank. Taktloft maps the amp
ids and pickup setting to its own amp preset and pickup (`crates/io-gp/src/sound.rs`,
`crates/amp/src/builtin/select.rs`) and takes pan and volume as the mixer's start values
(`crates/player/src/mix.rs`). None of this is documented by Guitar Pro; the facts come from the
test files and alphaTab.

**Used by:** `docs/PLAN.md` §12.6 (built-in amp), [ADR 0005](../docs/adr/0005-guitar-sound.md)
("Brightness", "Built-in amp"), M1 step 5 (pickup) and step 11 (mixer start values)

**Related:** [gp-file-format](gp-file-format.md) (the GPIF structure),
[gp-legacy-formats](gp-legacy-formats.md) (GP6 and GP5 layouts),
[guitar-physical-model](guitar-physical-model.md) (pickups and brightness),
[sound-content-licences](sound-content-licences.md) (the amp captures and IRs an amp id maps to),
[dsp-amp-modelling](dsp-amp-modelling.md)

Split out of `gp-file-format` on 2026-12-05 (#405). Sources: "own analysis" = the 49 GP7 test
files of alphaTab, 2026-11-16; "alphaTab" = its `GpifParser.ts` (`_parseSound`, `_parseRSE`), develop branch,
2026-11-16.

## GP7/8 (`.gp`)

- **A track's sound:** `Sounds/Sound` (one per sound; a second one plus a `Sound` track
  automation switches sound during the song) has `Name` (the preset, e.g. "Overdrive"), `Path`
  (library path, e.g. "Stringed/Electric Guitars/Distortion Guitar"), `Role` (Factory/User),
  `MIDI/Program`, `RSE/SoundbankPatch` (the sampled instrument), `RSE/Pickups/OverloudPosition`
  (pickup setting), `Volumes` and `Tones` (always "1 1" seen), and `RSE/EffectChain` of up to
  six `Effect id="…"` with `Parameters`. **verified**: own analysis
- **Mixer start values:** `Track/RSE/ChannelStrip` has `Parameters`, 16 space-separated values
  0–1, and `Automations` (`Type` `DSPParam_<n>`, `Bar`, `Position`, `Value`). Index 11 is the
  **pan** (0.5 = centre in all 64 tracks of the 49 files) and 12 the **volume** fader (seen
  0.58, 0.755, 0.76, 0.785, 0.795). Every track also has a bar 0 automation of `DSPParam_11` and
  `_12`; its volume is usually *not* the parameter's (0.795 with 0.72 or 0.67), and the
  automation is what GP shows, so the importer takes the bar 0 automation and falls back to the
  parameter. **verified**: own analysis, 2026-11-16 (that 11 is pan and 12 volume: **reported**,
  alphaTab, from memory; consistent with the centred values and automations). Not known: the
  fader's taper to decibels; Taktloft uses the MIDI controller's square law with 0 dB at 0.8,
  **unverified**. Later automations of these two parameters are imported as automation lanes
  since 2026-11-21 (volume relative to the start fader, `Linear` → linear ramp;
  [ADR 0008](../docs/adr/0008-automation-lanes.md)); none of the 49 files has one after bar 0.
- **Effect chain:** six `<Effect>` slots (empty ones `<Effect />`), each with an `id` and
  `<Parameters>` (0–1). Ids carry a family prefix: `A` amps, `E` stomps/EQ, `M` studio effects
  (also in `MasterTrack/RSE/Master`), `I01_VolumeAndPan` on the master. In alphaTab's 222
  public `.gp` files: amps `A01_ComboTop30` (clean Strat preset), `A02_ComboAmericanClean`
  (jazz), `A05_StackBritishVintage` (with `E03_OverdriveScreamer`: "Overdrive Guitar" preset),
  `A06_StackBritishStack` (with `E03`: "Distortion Guitar"), `A10_StackClassic` (bass); stomps
  `E03_OverdriveScreamer`, `E15_ChorusEnsemble`, `E30_EqGEq`, `E31_EqBEq` (bass EQ); studio
  `M01`–`M09`, `M13`. The commonest guitar chain there: `E03`, `A06`, `E30`; basses `E31`,
  `M06_DynamicAnalogDynamic`, `A10`.
  **verified**
- **Telling clean, crunch and high gain:** the preset `Path`
  (`Stringed/Electric Guitars/{Clean,Overdrive,Distortion,Jazz} Guitar`, GM programs 27, 29, 30,
  26) alone can mislead (`audio-generation.gp`: Path "Clean Guitar", program 30 and the
  British Stack + Screamer chain). Choose from the amp id (and a Screamer in front), then the
  program. What each amp parameter means (which is gain) is not documented. Public sources only
  say "up to 6 effects per track, 3 on the master" (**verified**: [GP8 Track Sound
  docs](https://www.guitar-pro.com/docs/gp8/audio/soundsetup/sound-settings), 2026-11-16).
  alphaTab reads only the sound's Name/Path/Role/MIDI and the channel strip's pan and volume,
  not the chain.
- **Sound banks seen** (settings in brackets): electric guitars Strat-Guitar (1, 2, 3, 4),
  Classic-Guitar (0, 2), Baritone-Guitar (2); basses Sting-Bass (2), Pre-Bass (0); acoustic
  D-Steel, Peacock-Steel, Concerto-Nylon, 5-Banjo (0); plus drum, synth and orchestral banks.
  Tracks often play a bank that doesn't match their instrument type (an "electricGuitar" track
  on D-Steel): the bank is what sounds. **verified**
- **Pickup numbering** isn't documented. Our reading, used by the importer: counted from the
  neck; a Strat's five-way switch 0 neck, 1 neck + middle, 2 middle, 3 middle + bridge, 4
  bridge; a two-pickup guitar 0 neck, 1 both, 2 bridge. Evidence: our listener heard
  Classic-Guitar setting 2 as the bridge pickup ([guitar-physical-model](guitar-physical-model.md),
  "Pickups and brightness"); GP6's `Pickup id="1"` (one pickup, the middle of three) became
  setting 2 in the GP7 version of the same file (lyrics-template), which fits "one pickup p =
  2p" but can't tell neck from bridge. **unverified**

- **A file without a sound of its own** (`Path` `Midi/27`, no `RSE`) gets one when GP8 saves it:
  program 27 the bank `Strat-Guitar` with pickup 0 (neck), `A01_ComboTop30` and `E30_EqGEq`; 29 the same
  guitar with `E03_OverdriveScreamer` and `A05_StackBritishVintage`; 33 `Pre-Bass` with `A10_StackClassic`;
  48 `Violin1-Ensemble`. The faders stay. **verified**: our test song before and after, 2026-12-28.
  So our export names a sound for electric guitars (#835): `Classic-Guitar` 2 for the bridge humbucker,
  `Strat-Guitar` for single coils, and the program's amp chain. That Guitar Pro 8 keeps these is
  **unverified** (the owner checks it).

## GP6 (`.gpx`)

Track `RSE` holds `Bank` (the same sound bank names as GP7's `SoundbankPatch`), `BankChanges`
(each with `Pickups`), `EffectChains` (four named chains, "Variation 2–4" usually empty, each a
`Rail` of `Effect id`) and `Pickups` with two `Pickup id="…" volume tone` slots: the index of a
sounding pickup or −1 (seen `0 −1`, `1 −1`). **verified** for the test files. GP6 mixer values
were not checked.

## GP5 (`.gp5`)

- The file's table of 4 ports × 16 channels holds per channel the program, then **volume** and
  **balance** bytes (0–16; a new channel has 13 and 8 = centre; alphaTab and TuxGuitar scale
  them, **reported**, from memory), then chorus, reverb, phaser, tremolo; a track points to its
  channel by port and channel number. **verified**: all GP5 test files read 13 and 8;
  `repeat-close.gp5` has 15 on its channel.
- The track's RSE bank (16 bytes): four int32, the RSE instrument as a General MIDI-like number
  (25, 29, 33, 40, 128 seen; −1 none), a 1, a 1, an effect number; 5.10 adds the effect
  preset's name and category ("British Vintage - Screamer Overdrive" / "Amp Tones", "Acoustic -
  Default" / "Acoustic Tones", "Bass - Default" / "Bass Tones"). No pickup selector.
  **verified**: the 46 GP5 test files, 2026-11-16

## Dead ends

- How GP numbers its pickup settings: searches found nothing beyond GP6's note that the sound
  bank list shows the pickup-selector position (2026-11-15); a GP6 support article's example
  names a "Strat guitar (MB pickup)", i.e. middle + bridge (search snippet of
  support.guitar-pro.com article 200738511; the page answers 403 to automated fetches); GP8's
  Track Sound docs say nothing about pickups (2026-11-16).
- GPIF `EffectChain` ids and GP7/8 amp model names: no list found online (only hardware manuals
  and Logic's amp names); the ids come from test files only (2026-11-16).

## Open questions

- How the pickup settings are numbered and which pickups each sound bank has: switch the pickup
  selector of a Strat-Guitar and a Classic-Guitar track in GP8 and save (needs the Windows
  machine).
- GP's volume fader taper (0–1 to dB) and its 0 dB position: move a fader to known dB values and
  save (Windows machine).
- Which amp ids exist beyond those seen, and which parameter of each is gain (one file per amp
  preset from GP8).

## Changelog

- 2026-12-05: split out of gp-file-format (#405) and condensed. Earlier history, in short:
  2026-11-15 pickup setting and sound bank patch found; 2026-11-16 effect-chain ids, banks and
  pickups across all three formats, mixer start values (importer reads them); 2026-11-21 later
  volume/pan automations imported as lanes.
- 2026-12-28: what GP8 adds to a file without sounds. The rest not reviewed.
- 2026-12-29: what our export writes for electric guitars (#835). The rest not reviewed.
