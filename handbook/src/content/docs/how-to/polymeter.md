---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Different meters per track (polymeter)
description: Let one track play in its own time signature while the others stay in the song's.
---

Most songs have one time signature at a time, shared by all tracks. Some don't: a guitar riff in
7/8 can circle over drums that stay in 4/4, and the two only meet again after a few bars. Guitar
Pro can't write that. Taktloft can: a track gets its **own meter** for a range of bars.

## How it works

- The song's bars (the *master bars*) stay the shared grid. Sections, repeats, tempo changes and
  the arranger all work on them, as always.
- Over a range of master bars, one track can have **local bars** of its own, in a time signature
  of your choice. Its bar lines then fall between the others' bar lines, and everything is lined
  up by time: a note that sounds together with a drum hit is drawn above it.
- The local bars fill the range exactly. Two bars of 4/4 are two whole notes; in 7/8 that is two
  bars of 7/8 and a last, shorter bar of 2/8. That last bar is how such a part is written by
  hand (a riff of 23/16 over 4/4 ends in a 13/16 bar).
- The range has to start and end on a master bar line and stay inside **one section**, so that
  duplicating or moving a section can't cut it in two.
- The tempo is the same for all tracks.

## Give a track its own meter

1. Click a bar of the track, or select the bars it should cover (<kbd>Shift</kbd>+<kbd>click</kbd>).
   The selection is whole master bars even if you only picked some notes.
2. In the Edit panel's **Bar** tab, open **Meter of this track** (folded, at the bottom).
3. Choose the time signature of the new bars (for instance 7 / 8).
4. Press **Own meter over bars … to …**.

The notes the track had in those bars are kept, flowing over the new bar lines: a note that
crosses a new bar line is split in two notes joined by a tie. The cursor goes to the first local
bar. It is one undo step.

The button is greyed out, with the reason below it, when the range crosses the start of a
section or the track already has its own meter there.

## Work inside local bars

Everything works as in any other bar: type frets, change note values, copy and paste, use the
drum grid. The cursor keys walk through the local bars in time order, and
<kbd>Ctrl</kbd>+<kbd>Left</kbd> and <kbd>Ctrl</kbd>+<kbd>Right</kbd> jump from local bar to local
bar. A local bar can be drawn across a master bar line; its bar lines are drawn in a different
colour.

Copying and pasting works by time: what you copy from a local bar is pasted at the same place in
the bars of the target, whichever kind they are, and a note that crosses a bar line is split with a tie.

## Change the time signature of a local bar

With the cursor in a local bar, the group shows the bar's number in its region and its time
signature. Change it there. The region is filled again so that the bars still add up to the
master bars: the setting **A change reaches** decides whether only this bar changes or this bar
and the ones after it, up to the next change.

## Back to the shared meter

With the cursor in a local bar, press **Back to the shared meter**. The notes are put back on
the master bars, split with ties where they cross the master bar lines. Notes that an earlier
change of the meter had split come together again where the result fits in one bar, and so do
plain rests that follow each other (where the joined rest still starts on a multiple of its length): a half note cut by a 3/4 bar line is a half note again in 4/4.
Two tied notes inside one bar also become one longer note, and a tied note with a lyric, a chord
or its own technique is left alone, as are tuplets. The same happens when you change a signature
back. It is one undo step.

## When the bars don't add up

If the master bars change under a region (you changed the time signature of a master bar, or a
band mate inserted a bar into it while you both worked on the song), the local bars no longer
add up to the bars they replace. Taktloft doesn't change your notes: it draws the bar lines of
that track in the warning colour and the **Meter of this track** group says by how much the
totals differ. Press **Make the bars add up** to fill the region again: the last, short bar is
made again, or more bars are added.

## Inserting and deleting bars

Bars inserted after a local bar go after the whole region. You can't insert bars inside a
track's own meter, or delete only a part of it: Taktloft says so and does nothing. Take the
meter back to the shared one first, or delete all of its bars (the region goes with them).

## Limits

- Other programs expect the same bar lines in all tracks. Taktloft can't export to Guitar Pro or
  MusicXML yet; when it can, local bars will be written on the shared grid, with ties, and
  Taktloft will warn that the own meter is lost.
- The tempo can't differ between tracks.
