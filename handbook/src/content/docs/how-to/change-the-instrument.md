---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Change the instrument of a track
description: Turn a guitar track into a bass, a piano or any other instrument, and keep the notes.
---

You can turn a guitar into a piano, for example, and keep what you have written.

1. Click the name of the track.
2. On the **Track** tab of the **Edit** panel (<kbd>Shift</kbd>+<kbd>F3</kbd>), click
   **Change instrument…**.
3. Choose the instrument and click **Change** (<kbd>Enter</kbd>).

To go back, press <kbd>Ctrl</kbd>+<kbd>Z</kbd>.

## What happens to the notes

- **Pitch:** the notes keep their pitch. A note that is too high or too low for the new instrument moves
  by an octave or more.
- **Big chords:** if the new instrument has too few strings for a chord, some of its notes are left out.
- **Tuning:** if both instruments have the same strings, the tuning, the capo and the frets stay. Otherwise
  the track gets the strings of the new instrument.

A message tells you how many notes were moved or left out.

A track with notes can't change between drums and another instrument. An empty track can.

## What happens to the sound and the name

- **Sound:** the track plays the usual sound of the new instrument. If you choose a **Variation** or a
  **Kit** in the window, it plays that one from the
  [SoundFont](/how-to/choose-a-sound/#variations-and-drum-kits-of-the-soundfont) instead. An
  [instrument plugin](/how-to/instrument-plugins/) stays.
- **Amp:** an electric guitar or bass with Taktloft's own sound gets an amp if it has none. For all other
  instruments, the **Taktloft Amp** is removed. The other effects stay.
- **Name:** if you named the track yourself, the name stays. Otherwise it changes with the instrument.
- **Staves:** a piano gets two staves, for example. If the notes of two staves don't fit on one, a message
  names the bar and nothing changes.
