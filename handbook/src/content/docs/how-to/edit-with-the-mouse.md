---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Edit with the mouse
description: Click, drag, double-click, triple-click and select with the mouse.
---

Click to put the cursor on a note, drag to select, double-click to select a bar or add a note,
and <kbd>Ctrl</kbd>+drag to move a note. The mouse and the [keyboard](/how-to/enter-tab/) edit
the same cursor and selection.

## Click

A click puts the cursor on the beat nearest to the pointer, on the string under it. A click to the
right of the last beat of a bar that is not full puts it on the end slot, where typing adds a
beat. In an empty bar a click goes to the end slot too.

## Select

**Drag** to draw a rectangle, wherever you start, on a note too: it selects every beat in it,
on every staff it touches. While you drag, the rectangle already covers the whole height of
those staves (notation and tab of a track), because that is what gets selected: all notes of
the beats, however high you draw it. Drag to an edge of the score, or past it, and the score
scrolls along, faster the further out you go, so you can select more than fits in the view
(let go past the edge, and the selection ends at the edge: it takes what you see).
Where the song is broken into lines, a drag over several of them selects like text, from where
you started to where you let go. **Shift+click** selects from the cursor, or from where the
selection started, to the beat you click. Both work across staves. See
[Copy, cut and paste](/how-to/copy-and-paste/).

### Select a bar

**Double-click** a beat to select its whole bar on that beat's track (notation and tab),
the same as a double-click on the bar in the
[track overview](/getting-started/panels/#the-track-overview). Copy it with
<kbd>Ctrl</kbd>+<kbd>C</kbd>, or with <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd> on all
tracks ([Copy all tracks](/how-to/copy-and-paste/#copy-all-tracks)).

### Select a whole track

**Triple-click** a beat to select the whole track it is on: every bar, notation and tab. It is
the same as dragging over the whole track in the track overview. Triple-click on a beat, not on
the end slot of a bar: the double-click that comes first adds a note there (<kbd>Ctrl</kbd>+<kbd>Z</kbd>
takes it back).

### Change a selection with its edges

A selection of beats or bars has a handle at each end: a line the height of its staves with a
grip in the middle. Point at it and the pointer turns into a double arrow; **drag** it to
move that end. With bars selected, the bar under the pointer becomes the first or last bar;
with beats, the beat nearest to the pointer does. Drag an edge past the other end and the
selection grows on the other side instead. The score scrolls along at its edge as it does
when you draw a rectangle. <kbd>Shift</kbd>+click and the keyboard extend a selection too, and a
click anywhere else, inside the selection or outside, clears it. Single notes
([below](#select-single-notes)) have no handles. The handles are there while **Loop** is on
too: dragging one changes the loop.

### Select single notes

Hold <kbd>Alt</kbd> and **drag** to select only the notes inside the rectangle, for example
the notes of one string in a riff. A note counts when its fret number on the tab, or its note
head on the standard staff, is inside. The selected notes are highlighted one by one.

- <kbd>Alt</kbd>+click on a note selects just that note.
- <kbd>Shift</kbd>+<kbd>Alt</kbd>+drag adds the notes in the rectangle to those already
  selected; <kbd>Shift</kbd>+<kbd>Alt</kbd>+click adds a note or takes it out again.
- <kbd>Esc</kbd> clears the selection.

Note effects (palm mute <kbd>P</kbd>, let ring, accents and the others), the note settings in
the Edit panel and <kbd>Delete</kbd> then change only those notes. Commands that work on beats
(note values, dots, tuplets, rests, beat effects, dynamics) change the beats that hold a
selected note. Copying takes the beats of the selection with their rhythm, but only the
selected notes in them.

On Linux some desktops move the window when you drag with <kbd>Alt</kbd>. If yours does, turn
that off in its settings (or change the window-move key to <kbd>Super</kbd>). <kbd>AltGr</kbd>
does not select single notes.

## Add a note

**Double-click** the end slot of a bar (right of its last beat, or anywhere in an empty bar)
on a string of the tablature to add a note with the fret you typed last.
Double-click on a standard or drum staff to add the note at that height: Taktloft works out
the pitch from the clef and key, and on a guitar it chooses the string that gives the lowest
fret among the free ones. A double-click on a beat that is already there selects its bar
instead ([Select a bar](#select-a-bar)); to add a note to that beat, click the string and type
the fret.

## Move a note

Hold <kbd>Ctrl</kbd> (<kbd>Cmd</kbd> on a Mac) and **drag a note** to another string of its beat
to move it with the same pitch (the fret changes to fit the new string). Hold <kbd>Shift</kbd>
as well when you let go to keep the fret instead. Drag it to another beat to move it there;
at the edge of the score, the view scrolls along.
A drag without <kbd>Ctrl</kbd> selects, also when it starts on a note. A note that would land on a string that already has a note is
refused.
