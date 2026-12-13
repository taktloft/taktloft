---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Add a track
description: Add a track of any General MIDI instrument or drum kit, with strings and tab to enter its notes, the SoundFont's variation and, for guitars and basses, the amp; or give a track that exists another instrument and keep its notes.
---

A new track starts from an instrument. Taktloft knows all 128 General MIDI instruments and the
drum kit, from pianos and violins to a gunshot, and the dialog **Add track** lists them by
family.

## Open the dialog

- In the [Edit panel's](/getting-started/inspector/#the-song-tab) **Song** tab
  (<kbd>Shift</kbd>+<kbd>F4</kbd>), press **Add track…**.
- Or press <kbd>Ctrl</kbd>+<kbd>K</kbd>, type *add track* and press <kbd>Enter</kbd>
  ([Search](/getting-started/search/)).

## Add above or below, move and remove

A new track goes to the end of the song, unless you ask for another place. Right-click the name
of a track in the [track overview](/getting-started/panels/#the-track-overview) and choose **Add
track below this track** or **Add track above this track**: the same dialog opens, and the new
track goes right there. The overview's **+ Add track** button adds one at the end.

The same menu moves a track (**Move track up**, **Move track down**, one place each), gives it
another instrument (**Change instrument…**, see [below](#change-the-instrument-of-a-track)) and
removes it (**Remove track**; the last track of a song stays). Each is one change that
<kbd>Ctrl</kbd>+<kbd>Z</kbd> takes back.

A track keeps its volume, pan, mute and solo, its sound, its amp and its plugins when it moves,
and when tracks are added above it or removed above it; undo gives them back too. The music
stops when the order of the tracks changes: press <kbd>Space</kbd> to play it again.

All of them are also in the search (<kbd>Ctrl</kbd>+<kbd>K</kbd>): type *add track below*, *move
track up*, *remove track* and press <kbd>Enter</kbd>. There they act on the track at the cursor.
They have no key of their own, but you can give each one in the
[settings](/getting-started/settings/) (*Keyboard shortcuts*).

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
- **Short name** starts with the usual abbreviation of the instrument, as a score prints it:
  *Vln.* for the violin, *Vc.* for the cello, *Cb.* for the contrabass, *Tpt.* for the trumpet,
  *E.Gtr.* for the electric guitars, *Bs.* for the basses, *Pno.* for the pianos, *Dr.* for the
  drum kit. It follows the instrument you choose until you type your own. The short name of a
  track can also be changed in the [Track tab](/getting-started/inspector/#the-track-tab).

**Add** (or <kbd>Enter</kbd>) adds the track at the end of the song (or where you asked for it, see above), puts the cursor on it and
shows it in the Edit panel. **Cancel** or <kbd>Esc</kbd> closes the dialog and changes nothing.

## Strings and tab for every instrument

Notes are entered as frets on tab ([Enter tab](/how-to/enter-tab/)), so every instrument but
the drums gets strings and shows tab, with standard notation above it, as in Guitar Pro. A
piano, a trumpet or a synthesizer is written like a guitar:

- **Six strings in guitar tuning** (E A D G B E) for most instruments.
- **Four strings in bass tuning** (E A D G, an octave lower) for the low ones: timpani,
  trombone, tuba, baritone saxophone and bassoon.
- **Their own strings** for string instruments: violin and fiddle G D A E, viola C G D A, cello
  C G D A (an octave below the viola), contrabass like a bass, and the banjo in open G with its
  short fifth string.
- **A piano's grand staff** (and an organ's or a harp's) has two tab staves: the right hand on
  guitar strings, the left hand on bass strings.

The strings only help to enter notes: the sound is still the instrument's, and only electric
guitars and basses play the Taktloft DI. The tuning can be changed in the
[Track tab](/getting-started/inspector/#the-track-tab), and its **Notation** can hide the tab or
the standard notation. Drums have no strings: they are written in the
[drum grid](/how-to/enter-drums/). Entering notes on a staff without tab, by their pitch, isn't
possible yet.

## With the keyboard

Everything works without the mouse. The search field has the focus at first: <kbd>↑</kbd> and
<kbd>↓</kbd> choose an instrument of the list (<kbd>Page&nbsp;up</kbd> and
<kbd>Page&nbsp;down</kbd> jump by eight), <kbd>Enter</kbd> adds it, <kbd>Esc</kbd> closes the
dialog. <kbd>Tab</kbd> goes on to the families (<kbd>↑</kbd> and <kbd>↓</kbd> choose a family,
<kbd>→</kbd> goes to its instruments), the instruments, the variation, the amp, the name, the short name and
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
the variation, the name and the short name the track has now. Choose an instrument, and the variation or kit and
the amp as for a new track, and press **Change** (or <kbd>Enter</kbd>). **Cancel** or
<kbd>Esc</kbd> changes nothing.

- **The notes stay.** They keep their pitch.
  - Every instrument but the drums has strings ([Strings and tab for every
    instrument](#strings-and-tab-for-every-instrument)), so each note gets a string and a fret,
    chords on different strings and close together. A note the strings can't reach (a guitar's
    high notes on a bass, a bass's low notes on a violin) moves by whole octaves into the
    instrument's range. A note that finds no free string, such as one of ten notes of a piano
    chord on a four-string bass, is left out. Taktloft tells you how many notes were left out,
    or else how many were moved.
  - A track keeps its tuning, its capo and every fret where the new instrument has the same
    strings as the old one: a guitar in drop D that becomes another guitar or a piano stays in
    drop D. Otherwise the instrument you change to brings its own strings: a bass that becomes a
    violin gets a violin's.
  - A track that showed no tab (a piano from a file, say) shows it now.
- **Staves and clefs follow the instrument**, as for a new track of it: a piano has a grand
  staff, a violin one staff, a cello or a trombone a bass clef. Going from a grand staff to
  one staff moves the second staff's notes onto the first, as **Single staff** in the
  [Notation section](/getting-started/inspector/#the-track-tab) does; if a bar has no voice
  left for them, Taktloft says which bar and changes nothing.
- **The sound follows too.** A variation or kit chosen in the dialog makes the track play the
  SoundFont. Otherwise it plays the new instrument's own sound: Taktloft DI for an electric
  guitar or bass, the Taktloft Rock Kit for drums, the SoundFont for everything else. A track
  that gets the DI and has no amp gets one, with the preset you choose; a track that keeps its
  amp keeps its settings. A track that no longer plays the DI loses the Taktloft amp. Its other
  inserts stay, and so does an instrument plugin the track plays
  ([Choose a sound for a track](/how-to/choose-a-sound/)).
- **The name** changes with the instrument if it was still the old instrument's name; a name
  you chose stays, unless you type another in the dialog. The **short name** works the same
  way: it changes to the new instrument's abbreviation if it was still the old one's (or the
  first letters of the name, as tracks added before had), and a short name you chose stays.
- **Drums are different.** Drum notes are the pieces of a kit, not pitches, so a track with
  notes can't change between drums and another instrument; Taktloft says so and changes
  nothing. A track without notes can become anything.

Changing the instrument is one change: <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes back the instrument,
the notes, the staves, the strings, the name, the sound and the amp together, and
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> does it all again. An amp that the change took
away comes back with its settings. An instrument plugin the track plays is not touched by the
change, so undo leaves it as it is too.
