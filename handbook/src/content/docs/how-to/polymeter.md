---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Use a different meter for one track
description: Let a riff in 7/8 run over drums in 4/4.
---

One track can have its own time signature while the others stay in that of the song. This is called **polymeter**. A
riff in 7/8 over drums in 4/4, for example, starts at another beat each time.

## Give a track its own meter

1. Select the bars on the track.
2. On the **Bar** tab of the **Edit** panel (<kbd>Shift</kbd>+<kbd>F2</kbd>), open **Meter of this track**.
3. Choose the time signature, such as 7/8.
4. Click **Own meter over bars … to …**.

Your notes stay. If a note crosses a new bar line, it becomes two notes with a tie.

The new bars fill exactly the bars you selected. If they don't fit evenly, the last one is shorter. Two bars of 4/4
become two bars of 7/8 and one of 2/8.

If you can't click the button, the reason is below it. All bars must be in the same
[section](/how-to/arrange-sections/), and the track can't have its own meter there already.

## Write in these bars

Everything works as in other bars. Their bar lines have another colour. <kbd>Ctrl</kbd>+<kbd>←</kbd> and
<kbd>Ctrl</kbd>+<kbd>→</kbd> go from bar to bar.

To change the time signature again, put the cursor in the bar and change it under **Meter of this track**. This also
changes the bars after it, up to the next change.

## Go back to the meter of the song

Put the cursor in one of the bars and click **Back to the shared meter**. Notes that were split become one note
again where they fit into a bar.

## If the bars don't add up

If you change the time signature of the song there, the bars of the track may not fit. Their bar lines then
have a warning colour. To fix this, click **Make the bars add up** under **Meter of this track**.

## Insert and delete bars

You can't insert bars in the middle of a part with its own meter, or delete only some of them. Go back to the meter of
the song first, or delete all bars of the part.

## Limits

- The tempo is the same for all tracks.
- Other programs need the same bar lines in all tracks. In [MusicXML and Guitar Pro
  files](/how-to/print-and-export/), the notes are therefore split at the bar lines of the song.
