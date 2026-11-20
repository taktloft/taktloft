---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Copy and paste
description: Select, copy, cut, paste over, insert or merge, and duplicate bars.
---

## Select

- <kbd>Shift</kbd>+<kbd>←</kbd> <kbd>→</kbd> extend the selection by a beat,
  <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>←</kbd> <kbd>→</kbd> by a bar,
  <kbd>Shift</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> to the staff above or below.
- Drag a rectangle, or Shift+click ([mouse](/how-to/edit-with-the-mouse/)).
- <kbd>Ctrl</kbd>+<kbd>A</kbd> selects the whole song; <kbd>Esc</kbd> clears the selection.

The selection is shown on the staves it covers. Looping uses its bars
([looping](/getting-started/play/#loop-a-passage)).

## Copy, cut and paste

<kbd>Ctrl</kbd>+<kbd>C</kbd> copies the selection, <kbd>Ctrl</kbd>+<kbd>X</kbd> cuts it (the
content becomes rests), <kbd>Ctrl</kbd>+<kbd>V</kbd> pastes at the cursor. The first copied
staff goes to the cursor's staff, the next ones to the staves below it. Drums can't go onto
strings, and the other way round; those staves are skipped with a message. Frets are kept as
they are when the tuning differs.

Taktloft also puts the notes on the system clipboard as ASCII tab, so you can paste them into
a text. Pasting back into Taktloft uses the exact copy. If you have copied something else
since (a text in another program), the clipboard holds that, and
<kbd>Ctrl</kbd>+<kbd>V</kbd> says there is nothing to paste: Taktloft doesn't read ASCII tab
yet.

## Paste modes

- **Overwrite** (<kbd>Ctrl</kbd>+<kbd>V</kbd>): the pasted notes replace what is in their time
  span.
- **Insert** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd>): whole bars are inserted before the
  cursor's bar in all tracks, with their time signatures and tempo changes; anything else
  is inserted before the cursor beat and pushes the rest to the right.
- **Merge** (<kbd>Ctrl</kbd>+<kbd>M</kbd>): the pasted notes are combined with the notes
  already there. Copy a hi-hat pattern of eighth notes and merge it onto a kick and snare
  groove of quarter notes, and you get one bar with all three; the kick and snare keep their
  places. If the rhythms can't be written together, the pasted beats go into a free voice and
  Taktloft says so.

A paste is one undo step.

## Duplicate

<kbd>Ctrl</kbd>+<kbd>D</kbd> copies the selected bars, in all tracks, right after the last of
them, with their time signatures, tempo changes and section marks. Without a selection it
duplicates the cursor's bar.
