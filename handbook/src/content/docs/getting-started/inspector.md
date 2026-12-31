---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: The Edit panel
description: Everything about the note, the bar, the track and the song in one panel.
sidebar:
  order: 7
---

The **Edit** panel (<kbd>F6</kbd>) has every setting of what you are editing, in four tabs. It
shows what the selected notes have, and a click changes it. It starts on the left and
[fits itself to wherever you put it](#beside-above-or-below-the-score).

| Tab | What it has | Key |
|---|---|---|
| [**Note**](#the-note-tab) | Note values, voice, strum, dynamics and techniques of the selected notes | <kbd>Shift</kbd>+<kbd>F1</kbd> |
| [**Bar**](#the-bar-tab) | Bars, time and key signature, tempo, section, repeats and jumps | <kbd>Shift</kbd>+<kbd>F2</kbd> |
| [**Track**](#the-track-tab) | The track's name, level, sound, effects, notation and tuning | <kbd>Shift</kbd>+<kbd>F3</kbd> |
| [**Song**](#the-song-tab) | The song's information, page and style, tracks and master effects | <kbd>Shift</kbd>+<kbd>F4</kbd> |

These keys show a tab and leave the focus where it is, so you keep typing in the score.
<kbd>F2</kbd> shows the Note tab and puts the focus in it.

**The tab follows the cursor:** click a note and the panel shows the Note tab; select whole bars
and it shows the Bar tab. While the cursor stays on the same level, the tab you chose stays. A
line under the tabs says where you are: *Guitar 1 › Bar 3 › Voice 1*, or *Bars 3–5 · 18 beats ·
40 notes*.

## The Note tab

![The Note tab, with the box of all techniques open beside it: each technique's sign with its name.](./edit-note.png)

A tile in the accent colour (pressed) is something the selected notes have; a **dashed** tile is
something only some of them have. A click gives it to all of them, a second click takes it away.
Rest the pointer on a tile to see its name and its key in the score.

**▾** at the end of a group opens a box with all its signs and their names; the rarer ones, below
the line, are only there. When the notes have one of those, ▾ is in the accent colour and its
tooltip names it.

From top to bottom:

- **Actions:** **+ Beat** and **− Beat**, copy, cut and paste; **▾** has the other paste modes
  ([Copy and paste](/how-to/copy-and-paste/)).
- **Note values:** whole to 32nd, rest, dot, tie, the tuplets 3, 6 and 5, double dot, **7:4** for
  [any other tuplet](/how-to/enter-tab/#note-values-dots-and-tuplets) and the
  [slash](/how-to/slash-notation/).
- **Technique:** palm mute, hammer-on or pull-off, slide, bend, vibrato, let ring, dead note,
  ghost note **(g)**, harmonic, pinch harmonic, tapping, tremolo picking,
  [fade in, fade out and volume swell](/how-to/enter-tab/#fades). **▾** has
  the whammy bar and the [rarer techniques](/how-to/guitar-techniques/).
- **Pedal** and **Fingering**, for instruments with a sustain pedal such as the piano
  ([Piano pedal and fingering](/how-to/piano/)).
- **Strum:** pick strokes, strums and arpeggios ([Strokes](/how-to/enter-tab/#strokes)).
- **Marks:** accent, staccato, crescendo, decrescendo
  ([Dynamics](/how-to/enter-tab/#crescendo-and-decrescendo)), [fermata](/how-to/fermatas/),
  [8va](/how-to/clefs-and-octave-signs/#octave-signs) and trill (to the note two frets up).
- **Dynamics:** *ppp* to *fff*. **Voice:** 1 to 4.
- **Pitch:** a string up or down, a semitone, an octave
  ([Move and transpose notes](/how-to/enter-tab/#move-and-transpose-notes)).
- Folded: **Strum**, with its length and position and the fingers of a rasgueado
  ([Strokes](/how-to/enter-tab/#strokes)), **Grace note** and when it plays
  ([Grace notes](/how-to/grace-notes/)), **Bend and whammy** ([Edit bends](/how-to/edit-bends/)), **Text**
  ([Text above a beat](/how-to/text-and-free-time/#text-above-a-beat)), **Chord**
  ([Chord diagrams](/how-to/chord-diagrams/)) and **Lyrics** ([Lyrics](/how-to/lyrics/)).

At the end slot of a bar the tab shows the ghost rest there
([Enter tab](/how-to/enter-tab/#move-the-cursor)).

## The Bar tab

- **Actions:** **Insert** a bar before the cursor's, **Delete** it, **Dupl.** (duplicate).
- **Time, key, clef:** the three as they stand on the staff. A click opens the choices beside the
  tile: the usual time signatures and [free time](/how-to/text-and-free-time/#free-time), the keys,
  or the [clefs](/how-to/clefs-and-octave-signs/#clefs). **A change reaches** says how far it goes:
  up to the next change, or only this bar.
- **Pickup bar**, in the first bar only ([Pickup bars](/how-to/pickup-bars/)).
- **Repeats:** repeat signs, endings and simile signs
  ([Repeats, endings and jumps](/how-to/repeats-and-jumps/)).
- **Section:** letter and name; empty, they remove the section.
- **Tempo:** the number and a text such as "Allegro"
  ([Tempo marks](/how-to/automation/#tempo-marks-in-the-score)); × removes a tempo change.
- **Triplet feel** with its mark
  ([The triplet feel of a bar](/how-to/swing-and-grooves/#the-triplet-feel-of-a-bar)).
- **Signs and jumps:** double bar line, Segno, Coda, *D.S.*, *D.C.* and *Fine*; **▾** has the longer
  jumps, such as *D.S. al Coda*.
- Folded: **Text on beat 1** ([Text above a beat](/how-to/text-and-free-time/#text-above-a-beat)),
  **Groove** ([Swing and grooves](/how-to/swing-and-grooves/)) and **Meter of this track**
  ([Different meters per track](/how-to/polymeter/)).

## The Track tab

The tab shows the selected track, which is always the one the cursor is on. Put the cursor on
its staff, or click the track in the Song tab's list, beside the score, in the mixer or in the
track overview.

- **Track:** name, short name, colour, **Change instrument…**
  ([Change the instrument](/how-to/add-a-track/#change-the-instrument-of-a-track)), remove the
  track, and **Humanize** ([Humanize a track](/how-to/humanize/)).
- **Level and pan:** the track's channel from the [mixer](/getting-started/mixer/#a-channel): input,
  effects, volume, pan, mute, solo, sends and output.
- **Sound:** what the track plays on ([Choose a sound for a track](/how-to/choose-a-sound/)).
- **Effects (inserts):** the track's plugins ([Add effect plugins](/getting-started/mixer/#add-effect-plugins)).
- **Notation:** **Standard notation**, **Tab** (guitars and basses) and
  **Slashes** ([Slash notation](/how-to/slash-notation/)); at least one stays on.
  For instruments other than drums, guitars and basses, **Staves**: **Single staff** or **Grand
  staff** (a second staff with a bass clef, joined by a brace;
  [Move notes to the other staff](/how-to/enter-tab/#move-notes-to-the-other-staff)). Back to a
  single staff, the second staff's notes join the first; if a bar has no voice left for them,
  Taktloft names the bar and changes nothing.
- **Tuning:** a preset menu, one row per string (the highest is string 1) with its note name,
  a semitone up or down, and **+ String above** and **+ String below** to add a string at either
  end, and the capo ([Change the strings and the tuning](/how-to/change-the-tuning/)).

## The Song tab

- **Information:** title, subtitle, artist, album, who wrote the words and the music, copyright and who tabbed
  it.
- **Page and style…** opens the panel for paper, header and footer, spacing, fonts and what the
  notation shows ([Page and style](/how-to/stylesheet/)).
- **Tracks:** the list of tracks to show
  ([Choose which tracks to show](/getting-started/first-song/#choose-which-tracks-to-show)); the
  track you click is the one the Track tab shows.
- **Add track…** ([Add a track](/how-to/add-a-track/)).
- **Master effects:** the plugins on the master.

Each change is one undo step.

## Beside, above or below the score

[Move the panel](/getting-started/panels/#move-a-panel) where you like, also into its own window.
Its layout follows its size, and every control is in all of them:

- **Narrow,** as at the side of the score: the tabs on top and one column.
- **Large,** as a floating panel or its own window: as many columns as fit.
- **Low and wide,** as above or below the score: the tabs at the side and the columns next to
  each other. Scroll sideways for more, also with the mouse wheel. A section that is folded or
  too tall for the panel is one line with its current value, and so are **Bend and
  whammy**, **Chord** and **Lyrics**: click a line to open its controls there, and press <kbd>Esc</kbd>
  or click elsewhere to close them.

Sections with a triangle beside their heading fold; Taktloft remembers which are open.

## With the keyboard

<kbd>←</kbd> and <kbd>→</kbd> on the tabs switch them (<kbd>↑</kbd> and <kbd>↓</kbd> when they
are at the side). Each group of tiles is one
<kbd>Tab</kbd> stop: the arrow keys (and <kbd>Home</kbd>, <kbd>End</kbd>) move within it,
<kbd>Enter</kbd> presses a tile, <kbd>Esc</kbd> closes an open box or returns to the score. Screen
readers announce each tile's name and whether it is pressed or mixed.
