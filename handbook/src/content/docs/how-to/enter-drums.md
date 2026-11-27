---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Enter drums
description: Type drum notes with their General MIDI numbers.
---

## Type drum numbers

On a drum staff the digits are General MIDI drum numbers, not frets: <kbd>3</kbd>
<kbd>6</kbd> is the kick (36), <kbd>3</kbd> <kbd>8</kbd> the snare, <kbd>4</kbd>
<kbd>2</kbd> the closed hi-hat. Type both digits within about half a second. A number that is
not in the song's drum kit is refused with a message.
<kbd>↑</kbd> <kbd>↓</kbd> move through the notes of the beat, from the top of the staff
down. <kbd>Delete</kbd> removes the note the cursor is on.

All other keys work as on strings: [enter tab](/how-to/enter-tab/). To build a groove from
parts, copy a pattern and [merge](/how-to/copy-and-paste/#paste-modes) it. With
[paste special](/how-to/copy-and-paste/#paste-special) you can paste only some pieces (say the
kick and snare), fill bars with a pattern, and remap a piece, the closed hi-hat to the ride for
instance.

## The drum grid

The **Drum grid** panel (**View** menu, or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd>) shows
a drum track as a grid: one row per drum piece, one column per step of the bar. It is tabbed
with the mixer along the bottom and comes up by itself the first time the cursor goes onto a
drum staff. It follows the cursor's bar.

Which drum track it shows picks itself. A song with one drum track needs no choice: the grid
shows that track, whatever track the cursor is on, and names it. With several drum tracks, a
**Track** drop-down lists them by name. It starts on the cursor's track if that is a drum
track, else on the first one. Choosing a track moves the score's cursor to it, in the bar the
cursor is in, and scrolls the score there. When the cursor moves onto another drum track in the
score, the drop-down follows it. A song without a drum track shows a hint instead: add one with
**Add track** in the [Edit panel's Song tab](/getting-started/inspector/#the-song-tab).

- **Click** a cell to set a hit (at mf), click a set cell to clear it. The score changes at
  once, and each click is one undo step.
- **Shift+click** sets a loud hit (f) with an accent.
- The **mouse wheel** over a set cell, or <kbd>Page up</kbd> and <kbd>Page down</kbd> on a
  focused one, change its velocity from ppp to fff; the colour of the cell shows it.
- The arrow keys move between the cells, <kbd>Enter</kbd> presses one,
  <kbd>Esc</kbd> goes back to the score.
- **Step** chooses the grid: sixteenths, eighths, thirty-seconds, or the triplet grids 1/12 and
  1/24. **Bars** shows one, two or four bars. Hits that are not on the chosen grid (a triplet
  on a sixteenth grid) are not shown; the panel counts them.

A hit on a step that a longer rest or note covers splits it, and clearing a hit joins the rests
next to it again (up to a quarter rest). Only the beat you touch changes, so a bandmate's edits
elsewhere in the same bar survive. Every hit has its own velocity, shown in the
[Edit panel's Note tab](/getting-started/inspector/#the-note-tab) as the note's dynamic.
