---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Edit with the mouse
description: Select, move and add notes in the score with the mouse.
---

| To | Do this |
|---|---|
| Put the cursor on a beat | Click it |
| Select beats | Drag over them |
| Select a bar | Double-click a beat in it |
| Select a whole track | Triple-click a beat of the track |
| Select single notes | Hold <kbd>Alt</kbd> and drag over them |
| Add a note | Double-click after the last beat of a bar |
| Move a note | Hold <kbd>Ctrl</kbd> and drag it |

## Select

Drag over the score, also across several tracks. Everything you touch is selected with all notes of its beats. If you
drag to the edge, the score scrolls along.

To select a long part, click its first beat. Then hold <kbd>Shift</kbd> and click its last beat.

To remove the selection, click anywhere in the score.

### Select a bar

Double-click a beat. Its bar is selected on this track. You can now [copy it](/how-to/copy-and-paste/), for example.

### Select a whole track

Triple-click a beat. If you triple-click after the last beat of a bar, you add a note there. Press
<kbd>Ctrl</kbd>+<kbd>Z</kbd> to remove it.

### Change a selection with its edges

A selection has a line with a handle at each end. Drag a line to make the selection longer or shorter. While a
loop is on, this also changes the loop.

### Select single notes

Hold <kbd>Alt</kbd> and drag over the notes, such as the notes on one string of a riff. Only the notes inside the
rectangle are selected.

- **One note:** hold <kbd>Alt</kbd> and click it.
- **More notes:** hold <kbd>Shift</kbd>+<kbd>Alt</kbd> and drag over them. To add or remove one note, click it.
- **No notes:** press <kbd>Esc</kbd>.

Palm mute, accents and other signs for notes now change only the selected notes, and <kbd>Delete</kbd> removes only
them. Settings for a beat, such as the note value, still change the whole beat.

On some Linux systems, dragging with <kbd>Alt</kbd> moves the window. Choose another key for that in the settings of
your desktop, such as <kbd>Super</kbd>.

## Add a note

Double-click a string in the tab, after the last beat of a bar or in an empty bar. The new note gets the fret you
typed last.

You can also double-click between the lines of the standard notation or a drum staff. The height sets the note. On a
guitar, Taktloft chooses the string with the lowest fret.

To add a note to a beat that is already there, click the string and type the fret.

## Move a note

Hold <kbd>Ctrl</kbd> and drag the note:

- **To another string:** the note keeps its pitch, and Taktloft changes the fret. To keep the fret instead, hold
  <kbd>Shift</kbd> too when you let go.
- **To another beat:** the note moves there.

You can't move a note to a string that already has one on this beat.
