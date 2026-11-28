---
updated: 2026-11-28
area: competitors, users
---

# Guitar Pro 8's screen layout, and console-style mixers

**Summary:** GP8 has a fixed five-area layout: toolbar and file tabs on top, the Editing
Palette on the left, the score in the centre, the Inspector (Song and Track sections, with the
track's sound and effect chain) on the right, and the Global View at the bottom (bar overview
plus a compact mixer table). The docs say nothing about floating or re-docking panels. Its
mixer is a table, not console strips.

**Used by:** `docs/PLAN.md` §1 (modular panels, 2026-11-19)

**Related:** [guitar-pro-feature-gap](guitar-pro-feature-gap.md) (GP8's full feature set and what we lack), [docking-layout-and-windows](docking-layout-and-windows.md) (how we build
movable panels), [guitar-pro-user-complaints](guitar-pro-user-complaints.md) (the UI
complaints), [guitar-pro-8-baseline](guitar-pro-8-baseline.md),
[ui-design-and-colour](ui-design-and-colour.md) (design principles and the redesign mockups),
[guitar-pro-bend-editor](guitar-pro-bend-editor.md) (the Bend and Whammy Bar windows),
[guitar-pro-tab-entry](guitar-pro-tab-entry.md) (keyboard entry and the shortcut table)

## Findings

All **verified** from the official GP8 docs, checked 2026-11-19, unless marked otherwise:
[main screen](https://www.guitar-pro.com/docs/gp8/basics/first-steps/main-screen),
[panels](https://www.guitar-pro.com/docs/gp8/display-options/panels),
[mix table](https://www.guitar-pro.com/docs/gp8/audio/mixtable),
[sound settings](https://www.guitar-pro.com/docs/gp8/audio/soundsetup/sound-settings),
[track settings](https://www.guitar-pro.com/docs/gp8/score/track-settings). The pages were
read through a summarizing fetcher.

- **Toolbar** (in order): home, show/hide panels, zoom, display mode, undo/redo, print,
  navigation and playback, an "LCD" with position and tempo, loop and speed, global tonality,
  audio track, instrument views, tuner, line-in, Fretlight. Buttons drop out at narrow widths.
  A file tab bar sits below it.
- **Panels** are toggled from the View menu: F2 for the palette, F8 for the Global View,
  F5/F6 for the inspectors. Other panels: Audio Track, Effects Pedalboard, and instrument
  views (fretboard, keyboard, drums).
- **Editing Palette (left):** buttons that apply to the selection, in groups: edited voice,
  multivoice, design mode, lyrics, chords, bar symbols (clefs, key and time signatures,
  repeats, directions), note symbols (duration, pitch, dynamics), effect symbols (bends,
  slides, vibrato, palm mute, tremolo picking, accents, staccato, trills …), notation-only
  symbols, automation (tempo, volume, pan). The exact note-symbol buttons (dots, tuplets,
  rests, ties) were not retrieved.
- **Inspector (right)** has two sections:
  - Song: information, notation settings, song sound (mastering, up to 3 effects).
  - Track: information (name, icon); notation (standard, tab, slash, tuning, transposition);
    sound (library by category, RSE or MIDI engine, bank, effect chain of up to 6 slots,
    "Show Pedalboard"); interpretation (playing style).
  
  There is no Bar, Beat or Note inspector.
- **Global View (bottom):** per track: add, name and icon, move, visibility, mute, solo,
  volume fader, pan, automation toggles, a 3-band EQ, plus a bar overview. Clicking a bar
  jumps there; selecting several tracks allows multi-track copy and paste.
- **Console-style mixer conventions** (all **reported**, from desk and meter docs:
  [Mackie DL806 manual](https://www.manualslib.com/manual/1026504/Mackie-Dl806.html?page=39),
  [OBS mixer](https://obsproject.com/kb/audio-mixer-technical-details),
  [Rane](https://www.rane.com/how-to-properly-set-rane-mixer-level-controls/)):
  - Strip order, top to bottom: gain, EQ, sends, pan, mute/solo, a long fader beside a
    meter, and the name strip at the bottom.
  - Fader range −∞ to +6 or +10 dB, with 0 dB about three quarters up; marks at
    +10/+5/0/−5/−10/−20/−30/−40/−∞.
  - Meters run green, yellow, red. Thresholds vary, e.g. yellow at −18 dBFS and red at
    −3 dBFS on the DL806.

## Dead ends

- Guessed GP8 guide URLs under `/support/user-guide/` return 404; the docs live under
  `/docs/gp8/` (2026-11-19)
- Not retrieved: Song Inspector details, exact palette button lists, Preferences →
  Audio/MIDI, Reaper and Studio One manuals, a sourced strip width (2026-11-19)

## Changelog

- 2026-11-28: linked the tab entry note; reviewed, nothing outdated
- 2026-11-26: linked the bend editor note; reviewed, nothing outdated
- 2026-11-20: linked the UI design note; reviewed, nothing outdated
- 2026-11-19: created for M2's default layout (research by a subagent)
- 2026-11-25: linked to guitar-pro-feature-gap; reviewed, nothing outdated
