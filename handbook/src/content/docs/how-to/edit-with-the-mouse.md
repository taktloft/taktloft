---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Edit with the mouse
description: Click, drag, double-click and select with the mouse.
---

The mouse and the [keyboard](/how-to/enter-tab/) edit the same cursor and selection.

## Click

A click puts the cursor on the beat nearest to the pointer, on the string under it. A click to the
right of the last beat of a bar that is not full puts it on the end slot, where typing adds a
beat. In an empty bar a click goes to the end slot too.

## Select

**Drag** on an empty place to draw a rectangle: it selects every beat in it, on every staff it
touches. **Shift+click** selects from the cursor, or from where the selection started, to the
beat you click. Both work across staves. See [Copy, cut and paste](/how-to/copy-and-paste/).

## Add a note

**Double-click** a string of the tablature to add a note with the fret you typed last.
Double-click on a standard or drum staff to add the note at that height: Taktloft works out
the pitch from the clef and key, and on a guitar it chooses the string that gives the lowest
fret among the free ones.

## Move a note

**Drag a note** to another string of its beat to move it with the same pitch (the fret changes
to fit the new string). Hold <kbd>Shift</kbd> when you let go to keep the fret instead. Drag it
to another beat to move it there. A note that would land on a string that already has a note is
refused.
