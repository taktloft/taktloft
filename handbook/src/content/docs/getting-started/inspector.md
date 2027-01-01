---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: The Edit panel
description: The panel with all buttons and settings for notes, bars, tracks and the song.
sidebar:
  order: 7
---

The **Edit** panel has a button for everything you can do with a note, a bar, a track or the song. It is on
the left of the score. To close or open it, click the pen at the left edge (<kbd>F6</kbd> or
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>). It has four tabs:

| Tab | What it is for | Keys |
|---|---|---|
| [**Note**](#the-note-tab) | Note values, techniques, dynamics | <kbd>Shift</kbd>+<kbd>F1</kbd> |
| [**Bar**](#the-bar-tab) | Time signature, key, tempo, repeats, sections | <kbd>Shift</kbd>+<kbd>F2</kbd> |
| [**Track**](#the-track-tab) | Instrument, sound, effects, tuning | <kbd>Shift</kbd>+<kbd>F3</kbd> |
| [**Song**](#the-song-tab) | Title, page layout, list of tracks | <kbd>Shift</kbd>+<kbd>F4</kbd> |

The panel follows your work. Click a note, and you see the **Note** tab. Select whole bars, and you see the
**Bar** tab.

## The Note tab

![The Note tab, with the box of all techniques open beside it: each technique's sign with its name.](./edit-note.png)

Select one or more notes and click a button, such as palm mute. Click it again to remove the palm mute. To see
the name and the key of a button, rest the mouse on it.

- **Coloured button:** all selected notes have it.
- **Dashed button:** only some of them have it.
- **▾** at the end of a group: shows all its signs with their names, also the rarer ones.

| Group | What you find there |
|---|---|
| The buttons at the top | Add and remove beats, [copy and paste](/how-to/copy-and-paste/) |
| **Note values** | [Note values, rests, dots, ties and tuplets](/how-to/enter-tab/#note-values-dots-and-tuplets) |
| **Technique** | [Palm mutes, bends, slides, fades and more](/how-to/techniques/) |
| **Pedal**, **Fingering** | Only for the [piano](/how-to/piano/) and similar instruments |
| **Strum** | [Strokes, strums and arpeggios](/how-to/strums-and-dynamics/#strokes) |
| **Marks** | Accent, staccato, [crescendo](/how-to/strums-and-dynamics/#crescendo-and-decrescendo), [fermata](/how-to/fermatas/), [8va](/how-to/clefs-and-octave-signs/#octave-signs), trill |
| **Dynamics** | [How loud a note is](/how-to/strums-and-dynamics/#dynamics) |
| **Voice** | [Two or more parts on one track](/how-to/enter-tab/#voices) |
| **Pitch** | [Move notes to another string or pitch](/how-to/enter-tab/#move-and-transpose-notes) |

Below the buttons are sections that you open with a click: **Strum**,
[**Grace note**](/how-to/grace-notes/), [**Bend and whammy**](/how-to/edit-bends/),
[**Text**](/how-to/text-and-free-time/#text-above-a-beat), [**Chord**](/how-to/chord-diagrams/) and
[**Lyrics**](/how-to/lyrics/).

## The Bar tab

| Group | What you find there |
|---|---|
| The buttons at the top | Insert, delete and duplicate bars |
| **Time, key, clef** | Time signature, key and [clef](/how-to/clefs-and-octave-signs/#clefs). **A change reaches** sets if a change is for this bar only, or up to the next change |
| [**Pickup bar**](/how-to/pickup-bars/) | Only in the first bar of a song |
| **Repeats** | [Repeat signs and endings](/how-to/repeats-and-jumps/) |
| **Section** | The letter and the name of a part, such as *A* and *Verse* |
| **Tempo** | The tempo from this bar on, and a [word for it](/how-to/automation/#tempo-marks-in-the-score). **×** removes the change |
| **Triplet feel** | [Swing for this bar](/how-to/swing-and-grooves/#the-triplet-feel-of-a-bar) |
| **Signs and jumps** | Double bar line, Segno, Coda and [jumps](/how-to/repeats-and-jumps/) such as *D.S. al Coda* |

Below are sections for a [text on the first beat](/how-to/text-and-free-time/#text-above-a-beat), the
[groove](/how-to/swing-and-grooves/) and a [different meter for this track](/how-to/polymeter/).

## The Track tab

This tab shows the track with the cursor. To see another one, click its name beside the score.

| Section | What you find there |
|---|---|
| **Track** | Name, colour, [**Change instrument…**](/how-to/change-the-instrument/), [**Humanize**](/how-to/humanize/), **Remove track** |
| **Level and pan** | The controls of the track from the [mixer](/getting-started/mixer/) |
| **Sound** | [What you hear on this track](/how-to/choose-a-sound/) |
| **Plugin chain** | Save all effects of the track to a file, or load them from one |
| **Notation** | Show or hide standard notation, tab and [slashes](/how-to/slash-notation/). One of them always stays on |
| **Tuning** | [Strings, tuning and capo](/how-to/change-the-tuning/) |

### One staff or two

A piano, an organ and other instruments without frets can have two staves, as in piano music. Under **Staves**, choose
**Single staff** or **Grand staff**. Drums, guitars and basses don't have this setting.

If you go back to **Single staff**, the notes of the lower staff move into the upper one. They become another
[voice](/how-to/enter-tab/#voices), a part that plays at the same time. If a bar has no room for them, Taktloft tells
you and changes nothing.

## The Song tab

| Section | What you find there |
|---|---|
| **Information** | Title, artist, album, and who wrote the song and the tab |
| **Page and style…** | [Paper, fonts and spacing](/how-to/stylesheet/) |
| **Tracks** | [The tracks you see in the score](/how-to/show-tracks/), and [**Add track…**](/how-to/add-a-track/) |
| **Master plugin chain** | Save the [effects](/how-to/effect-plugins/) for the whole song to a file, or load them from one |

## Beside, above or below the score

You can [move the panel](/getting-started/panels/#move-a-panel) to another side or into its own window. Its
buttons then arrange themselves in columns. Above or below the score, scroll sideways to see more, and click a
closed section to open it.

## With the keyboard

Press <kbd>F2</kbd> to go to the **Note** tab from the score.

| Key | In the tabs | In a group of buttons | In the list of tracks |
|---|---|---|---|
| <kbd>←</kbd> <kbd>→</kbd> | Go to the next tab | Go to the next button | |
| <kbd>↑</kbd> <kbd>↓</kbd> | | Go to the button above or below | Go to the next track |
| <kbd>Home</kbd> <kbd>End</kbd> | Go to the first or last tab | Go to the first or last button | Go to the first or last track |
| <kbd>Tab</kbd> | Go into the panel | Go to the next group | Go on |
| <kbd>Shift</kbd>+<kbd>Tab</kbd> | | Go to the group before | Go back |
| <kbd>Enter</kbd> | | Press the button | Show only this track |
| <kbd>Esc</kbd> | Back to the score | Back to the score | Back to the score |
