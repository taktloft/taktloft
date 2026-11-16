---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Open a song and edit it
description: Open a Guitar Pro file, move around and change a note.
sidebar:
  order: 2
---

## Open a song

Start Taktloft with the song file:

```sh
taktloft-desktop "My song.gp"
```

Without a file, Taktloft shows a short demo song. Which files it can open is listed under
[file formats](/reference/file-formats/).

The song appears in one long horizontal line. Every track with tablature shows the tab, and
standard notation and drum parts are drawn too. Besides the notes, you see repeat signs with
"×3", endings ("1.", "2."), jumps (Segno, Coda, D.C., D.S., Fine), ties and slurs,
hammer-ons and pull-offs ("H", "P" over the tab), slides, tuplet brackets, grace notes, bends
("full", "½"), vibrato, palm mute (P.M.), let ring, harmonics, dead notes (x), ghost notes in
brackets and accents. Not drawn yet: tremolo picking and a few rarer marks. Use the zoom buttons, or
<kbd>Ctrl</kbd>+<kbd>+</kbd> and <kbd>Ctrl</kbd>+<kbd>-</kbd>, to make it bigger or smaller.
The button at the top switches between a light and a dark theme; Taktloft starts in the one
your system uses.

## Change a note

1. **Click a note** in the tablature. A cursor marks it.
2. **Type the new fret number.** For a two-digit fret, type both digits quickly one after the
   other (within about half a second): <kbd>1</kbd> <kbd>2</kbd> gives fret 12. Frets go up to
   30.
3. **Move on** with the arrow keys: <kbd>←</kbd> and <kbd>→</kbd> go to the previous or next
   beat, <kbd>↑</kbd> and <kbd>↓</kbd> to the string above or below. With <kbd>Ctrl</kbd>,
   <kbd>←</kbd> and <kbd>→</kbd> jump a whole bar.
4. Typing a number on an empty string adds a note there. <kbd>Delete</kbd> or
   <kbd>Backspace</kbd> removes the note under the cursor.

Made a mistake? <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes it, and <kbd>Ctrl</kbd>+<kbd>Y</kbd> or
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> redoes it. The **Undo** and **Redo** buttons do
the same.

:::note
Changes are not saved yet: saving comes with the editor (milestone M2). All shortcuts are in
the [shortcut reference](/reference/keyboard-shortcuts/).
:::

Next: [play the song](/getting-started/play/).
