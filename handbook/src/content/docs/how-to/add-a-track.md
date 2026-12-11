---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Add a track
description: Add a track of any General MIDI instrument or drum kit, with the SoundFont's variation and, for guitars and basses, the amp; or give a track that exists another instrument and keep its notes.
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

## Change the instrument of a track

A track can be given another instrument later, say a synthesizer that becomes a piano, a guitar
that becomes a bass, or a piano that becomes a violin. Choose the track (click one of its notes
or its name), open the Edit panel's **Track** tab and press **Change instrument…**, or press
<kbd>Ctrl</kbd>+<kbd>K</kbd>, type *change instrument* and press <kbd>Enter</kbd>.

It is the same dialog as above, titled **Change instrument**, and it starts on the instrument,
the variation and the name the track has now. Choose an instrument, and the variation or kit and
the amp as for a new track, and press **Change** (or <kbd>Enter</kbd>). **Cancel** or
<kbd>Esc</kbd> changes nothing.

- **The notes stay.** They keep their pitch.
  - Becoming a guitar or a bass, each note gets a string and a fret, chords on different strings
    and close together. A note the strings can't reach (a guitar's high notes on a bass, a
    bass's low notes on a guitar) moves by whole octaves into the instrument's range. A note
    that finds no free string, such as one of ten notes of a piano chord on a four-string
    bass, is left out. Taktloft tells you how many notes were left out, or else how many were
    moved.
  - Becoming a piano, a violin or any other instrument without strings, string and fret become
    the sounding pitch, and the tab goes.
  - A guitar that becomes another guitar keeps its tuning, its capo and every fret as they
    are. A guitar and a bass have different strings, so the instrument you change to brings
    its own: six strings in standard tuning for a guitar, four for a bass.
- **Staves and clefs follow the instrument**, as for a new track of it: a piano has a grand
  staff, a violin one staff, a cello or a trombone a bass clef. Going from a grand staff to
  one staff moves the second staff's notes onto the first, as **Single staff** in the
  [Notation section](/getting-started/inspector/#the-track-tab) does; if a bar has no voice
  left for them, a track without strings keeps both staves, and a track that becomes a guitar
  or a bass says which bar and changes nothing.
- **The sound follows too.** A variation or kit chosen in the dialog makes the track play the
  SoundFont. Otherwise it plays the new instrument's own sound: Taktloft DI for an electric
  guitar or bass, the Taktloft Rock Kit for drums, the SoundFont for everything else. A track
  that gets the DI and has no amp gets one, with the preset you choose; a track that keeps its
  amp keeps its settings. A track that no longer plays the DI loses the Taktloft amp. Its other
  inserts stay, and so does an instrument plugin the track plays
  ([Choose a sound for a track](/how-to/choose-a-sound/)).
- **The name** changes with the instrument if it was still the old instrument's name; a name
  you chose stays, unless you type another in the dialog.
- **Drums are different.** Drum notes are the pieces of a kit, not pitches, so a track with
  notes can't change between drums and another instrument; Taktloft says so and changes
  nothing. A track without notes can become anything.

Changing the instrument is one change: <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes back the instrument,
the notes, the staves, the strings, the name, the sound and the amp together, and
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> does it all again. An amp that the change took
away comes back with its settings. An instrument plugin the track plays is not touched by the
change, so undo leaves it as it is too.
