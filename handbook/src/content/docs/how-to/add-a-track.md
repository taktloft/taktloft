---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Add a track
description: Add a track of any General MIDI instrument or drum kit, with the SoundFont's variation and, for guitars and basses, the amp.
---

A new track starts from an instrument. Taktloft knows all 128 General MIDI instruments and the
drum kit, from pianos and violins to a gunshot, and the dialog **Add track** lists them by
family.

## Open the dialog

- In the [Edit panel's](/getting-started/inspector/#the-song-tab) **Song** tab
  (<kbd>Shift</kbd>+<kbd>F4</kbd>), press **Add track…**.
- Or press <kbd>Ctrl</kbd>+<kbd>K</kbd>, type *add track* and press <kbd>Enter</kbd>
  ([Search](/getting-started/search/)).

## Choose the instrument

The families are on the left (*Piano*, *Guitar*, *Strings*, *Brass*, *Synth pad*, … and
*Drums*), the instruments of the chosen family on the right. A new track starts on the electric
guitar.

The **search** field has the focus when the dialog opens. Type part of a name: the list shows
every instrument that matches in any family. The search also knows the SoundFont's names for
variations and kits, so *violins pizz* finds the *Pizzicato strings* with the *Violins
Pizzicato* variation, and *jazz* finds the *Drum kit* with the *Jazz* kit.

Under the lists:

- **Variation** (or **Kit**, for the drums) names the sound the new track plays. For most
  instruments it offers the SoundFont's own sound and its variations, such as *Slow Violin* next
  to the violin or *Mellow Grand Piano* next to the grand piano. Drums offer **Taktloft Rock
  Kit**, the default, and the SoundFont's 37 kits, such as *Jazz*, *Brush* and *TR-808*.
  Electric guitars and basses offer **Taktloft DI**, the default, and the SoundFont's sounds;
  acoustic guitars and the acoustic bass start on the SoundFont (the DI can be chosen in the
  track's Sound section later). A track
  that plays the SoundFont can be changed later in its
  [Sound section](/how-to/choose-a-sound/#variations-and-drum-kits-of-the-soundfont).
- **Amp**, for guitars and basses that play the Taktloft DI: **Clean**, **Crunch**,
  **High gain**, **Bass** or **No amp**. It starts on the preset that suits the instrument
  (an overdriven guitar *Crunch*, a distortion guitar *High gain*, the basses *Bass*, the
  others *Clean*). Acoustic and nylon-string guitars have no amp, and neither has a track that
  plays the SoundFont, so the picker isn't there for them. The amp is the track's first insert
  ([The amp](/getting-started/play/#the-amp)); you can change it any time in the mixer.
- **Name** starts with the instrument's name; type another.

**Add** (or <kbd>Enter</kbd>) adds the track at the end of the song, puts the cursor on it and
shows it in the Edit panel. **Cancel** or <kbd>Esc</kbd> closes the dialog and changes nothing.

## With the keyboard

Everything works without the mouse. The search field has the focus at first: <kbd>↑</kbd> and
<kbd>↓</kbd> choose an instrument of the list (<kbd>Page&nbsp;up</kbd> and
<kbd>Page&nbsp;down</kbd> jump by eight), <kbd>Enter</kbd> adds it, <kbd>Esc</kbd> closes the
dialog. <kbd>Tab</kbd> goes on to the families (<kbd>↑</kbd> and <kbd>↓</kbd> choose a family,
<kbd>→</kbd> goes to its instruments), the instruments, the variation, the amp, the name and
the buttons. What you type in the dialog never reaches the score: a space doesn't play.

## Undo

Adding a track is one change: <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes the track away, with its amp,
and <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> brings both back with the preset you chose.

A track can't change its instrument later; to play another one, add a new track and move the
notes (or remove the old track).
