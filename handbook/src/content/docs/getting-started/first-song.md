---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Open a song and edit it
description: Open a Guitar Pro file, move around and change a note.
sidebar:
  order: 2
---

## The start page

When Taktloft starts, whenever you have closed the last song, and whenever you click the logo, it shows its start page:

- **New song** (<kbd>Ctrl</kbd>+<kbd>N</kbd>) starts an empty song with one guitar track
  ([work on several songs](/how-to/several-songs/#start-a-new-song)).
- **Open file…** (<kbd>Ctrl</kbd>+<kbd>O</kbd>) shows the open dialog (see below).
- **Demo song** opens a short example song to look around in.
- **Restore last session** brings back the songs that were open when you last closed Taktloft,
  each in its tab and with any unsaved changes. It is only there when there is something to
  restore, and names the songs ([save and restore](/how-to/save-and-restore/#after-a-crash-or-a-restart)).
- **Recent songs** lists the songs you opened or saved last, with their folder and when. Click
  one to open it. A song whose file has gone is crossed out and can't be opened; **×** takes a
  song out of the list.

Everything works with the keyboard: <kbd>Tab</kbd> and the arrow keys move between the buttons,
<kbd>Enter</kbd> chooses, and <kbd>Delete</kbd> takes the recent song that has the focus out of
the list.

You can also call the start page up while songs are open: click the logo at the top left of the
window. Your songs stay open in their tabs; click a tab, or open or start a song, to go back.

## Open a song

Press <kbd>Ctrl</kbd>+<kbd>O</kbd>, click **Open file…** on the start page or the folder button at the left of
the transport, and choose a Taktloft song (`.tlft`) or a Guitar Pro file (`.gp5`, `.gpx` or `.gp`). You can
also drop a file on the Taktloft window. The **Recent** button next to the folder button lists the songs you
opened recently (desktop app only; the start page lists them everywhere). The song opens in a tab of its own, next to the songs you have open,
and playback stops. If a file can't be opened, a message says why and the song you had stays in
front. Tabs, new songs and switching between songs are explained in [work on several
songs](/how-to/several-songs/).

You can also start Taktloft with the song file:

```sh
taktloft-desktop "My song.gp"
```

Then it opens the song straight away instead of the start page. Which files it can open is listed under
[file formats](/reference/file-formats/).

## Choose which tracks to show

The **Tracks** list is in the **Edit** panel on the left, on its **Song** tab (**View** menu, or
<kbd>F6</kbd>; see [the Edit panel](/getting-started/inspector/#the-song-tab)).

- **Click** a track to show only that track.
- <kbd>Ctrl</kbd>+click adds a track to the view or removes it again. <kbd>Shift</kbd>+click
  adds every track from the last one you clicked.
- **Show all** brings every track back.

Only the chosen tracks are drawn. Playback plays every track unless you mute or solo some in
the [mixer](/getting-started/play/#mix-the-tracks). Taktloft remembers where the Edit panel is
and whether it is open. In the list, use <kbd>↑</kbd> <kbd>↓</kbd> and
<kbd>Enter</kbd> (with the same <kbd>Ctrl</kbd> and <kbd>Shift</kbd> choices;
<kbd>Space</kbd> plays, as everywhere); <kbd>Esc</kbd> returns to the score.

The song appears in one long horizontal line. Every track with tablature shows the tab, and
standard notation and drum parts are drawn too. Besides the notes, you see repeat signs with
"×3", endings ("1.", "2."), jumps (Segno, Coda, D.C., D.S., Fine), ties and slurs,
hammer-ons and pull-offs ("H", "P" over the tab), slides, tuplet brackets, grace notes, bends
("full", "½"), vibrato, palm mute (P.M.), let ring, harmonics, dead notes (x), ghost notes in
brackets and accents. Also drawn: tremolo picking (slashes on the stem, also on the tab's
rhythm stems), trills ("tr"), slap, pop and tap ("S", "P", "T"), fade in, fade out and volume
swells (a hairpin), crescendo and decrescendo hairpins under the staff, the whammy bar's dips with their size ("-full"), and chord names with
their fretboard diagrams above the first staff ([Chord diagrams](/how-to/chord-diagrams/)), and
lyrics under the staff ([Lyrics](/how-to/lyrics/)). Not drawn yet:
fermatas, wide vibrato, wah-wah, fingering and rasgueado; Taktloft also skips
what these files store about them. Marks never overlap: ledger lines get room above and below
the staff, labels in one row move apart, and the section name is shortened when the next
section starts soon. Use the zoom buttons, or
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
Save with <kbd>Ctrl</kbd>+<kbd>S</kbd>: a Guitar Pro song is saved as a Taktloft file, and the
original stays as it is ([save and restore](/how-to/save-and-restore/)). All shortcuts are in
the [shortcut reference](/reference/keyboard-shortcuts/). More on typing notes, durations, rests,
ties and effects: [enter tab](/how-to/enter-tab/).
:::

Next: [play the song](/getting-started/play/).
