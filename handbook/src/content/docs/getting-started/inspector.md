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

A tile in the accent colour (pressed) is something the selected notes have; a **dashed** tile is
something only some of them have. A click gives it to all of them, a second click takes it away.
Every tile has a key in the score (hover over it to see it). From top to bottom:

- **Actions:** **+ Beat** and **− Beat**, copy, cut and paste; **▾** has the other paste modes
  ([Copy and paste](/how-to/copy-and-paste/)).
- **Note values:** whole to 64th, dot, double dot, the tuplets 3, 5, 6 and 7, **n:m** for
  [any other tuplet](/how-to/enter-tab/#note-values-dots-and-tuplets), rest, tie and
  [slash](/how-to/slash-notation/); **−** and **+** make the note shorter or longer.
- **Voice** 1 to 4, and **Strum** ([Strokes](/how-to/enter-tab/#strokes)).
- **Dynamics:** *ppp* to *fff*, **Crescendo** and **Decrescendo**
  ([Dynamics](/how-to/enter-tab/#dynamics)), the three [fermatas](/how-to/fermatas/) and the
  [octave signs](/how-to/clefs-and-octave-signs/#octave-signs).
- **Technique:** palm mute, let ring, dead note, ghost note, hammer-on or pull-off, slide, bend,
  vibrato, accent, harmonic and tremolo picking. **More…** shows the rest: tapping, staccato,
  tenuto, heavy accent, artificial and pinch harmonic, legato slide, pre-bend, release, whammy
  bar dive and dip, and the [guitar techniques](/how-to/guitar-techniques/) from wide vibrato to
  pick scrape.
- **Pitch:** a string up or down, a semitone, an octave
  ([Move and transpose notes](/how-to/enter-tab/#move-and-transpose-notes)).
- **Details,** shown when they matter: the strum's length and position
  ([Strokes](/how-to/enter-tab/#strokes)), the kind of slide, accent and harmonic, the fingers
  of a rasgueado, the **Bend**
  ([Edit bends](/how-to/edit-bends/)), and the folded rows **Whammy bar**, **Text**
  ([Text above a beat](/how-to/text-and-free-time/#text-above-a-beat)), **Chord**
  ([Chord diagrams](/how-to/chord-diagrams/)) and **Lyrics** ([Lyrics](/how-to/lyrics/)).

At the end slot of a bar the tab shows the ghost rest there
([Enter tab](/how-to/enter-tab/#move-the-cursor)).

## The Bar tab

- **Actions:** **Insert** a bar before the cursor's, **Delete** it, **Dupl.** (duplicate).
- **Time signature** (with **Presets**), **Free time**
  ([Free time](/how-to/text-and-free-time/#free-time)), **key signature** and minor, the
  **Clef** ([Clefs](/how-to/clefs-and-octave-signs/#clefs)), and **A change reaches**: up to the next change, or only this bar.
- **Pickup bar**, in the first bar only ([Pickup bars](/how-to/pickup-bars/)).
- **Tempo** (× removes a tempo change) and **Tempo text** ("Allegro"; [Tempo marks](/how-to/automation/#tempo-marks-in-the-score)).
- **Text on beat 1** ([Text above a beat](/how-to/text-and-free-time/#text-above-a-beat)).
- **Section** name and letter; empty, they remove the section.
- **Repeats and endings**, simile signs, marks and jumps ([Repeats, endings and jumps](/how-to/repeats-and-jumps/)),
  double bar and **triplet feel** with its mark
  ([The triplet feel of a bar](/how-to/swing-and-grooves/#the-triplet-feel-of-a-bar)).
- Folded: **Groove** ([Swing and grooves](/how-to/swing-and-grooves/)) and **Meter of this
  track** ([Different meters per track](/how-to/polymeter/)).

## The Track tab

The tab shows the chosen track: click it in the Song tab's list, its name beside the score, or
its name tape in the mixer; otherwise the cursor's track.

- **Track:** name, short name, colour, **Change instrument…**
  ([Change the instrument](/how-to/add-a-track/#change-the-instrument-of-a-track)), remove the
  track, and **Humanize** ([Humanize a track](/how-to/humanize/)).
- **Level and pan:** fader, pan knob, mute and solo, as in the [mixer](/getting-started/mixer/).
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
  too tall for the panel is one line with its current value, and so are **Whammy bar**,
  **Chord** and **Lyrics**: click a line to open its controls there, and press <kbd>Esc</kbd>
  or click elsewhere to close them.

Sections with a triangle beside their heading fold; Taktloft remembers which are open.

## With the keyboard

<kbd>←</kbd> and <kbd>→</kbd> on the tabs switch them (<kbd>↑</kbd> and <kbd>↓</kbd> when they
are at the side). Each group of tiles is one
<kbd>Tab</kbd> stop: the arrow keys (and <kbd>Home</kbd>, <kbd>End</kbd>) move within it,
<kbd>Enter</kbd> presses a tile, <kbd>Esc</kbd> returns to the score. Screen readers announce
pressed and mixed tiles.
